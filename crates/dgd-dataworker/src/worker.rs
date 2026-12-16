//! Request handling inside the worker process.

use crate::duck::DuckLib;
use crate::engine::{Engine, SqlRun};
use crate::protocol::{Request, Response, SandboxReport};

/// Worker state: nothing until `Hello`, then a locked engine.
#[derive(Debug, Default)]
pub struct Worker {
    engine: Option<Engine>,
}

fn error(e: impl std::fmt::Display) -> Response {
    Response::Error {
        message: e.to_string(),
    }
}

impl Worker {
    /// Whether `Hello` succeeded.
    #[must_use]
    pub fn ready(&self) -> bool {
        self.engine.is_some()
    }

    /// Handles one request.
    pub fn handle(&mut self, req: Request) -> Response {
        match req {
            Request::Hello { settings } => {
                if self.engine.is_some() {
                    return error("already started");
                }
                let lib = match DuckLib::load_default() {
                    Ok(l) => l,
                    Err(e) => return error(e),
                };
                match Engine::open(&lib, settings) {
                    Ok(engine) => {
                        let resp = Response::Ready {
                            duckdb_version: lib.version(),
                            duckdb_sha256: lib.sha256().to_owned(),
                        };
                        self.engine = Some(engine);
                        resp
                    }
                    Err(e) => error(e),
                }
            }
            Request::Shutdown => Response::Done,
            Request::AllocateProbe { mebibytes } => Response::Allocation {
                allocated: allocate_and_touch(mebibytes),
            },
            Request::NetworkProbe { port } => Response::Probe {
                blocked: network_blocked(port),
            },
            Request::ReadProbe { path } => Response::Probe {
                blocked: read_blocked(&path),
            },
            other => {
                let Some(engine) = self.engine.as_mut() else {
                    return error("the worker has not been started");
                };
                handle_engine(engine, other)
            }
        }
    }
}

fn handle_engine(engine: &mut Engine, req: Request) -> Response {
    match req {
        Request::RegisterSources { sources } => match engine.register_sources(&sources) {
            Ok(()) => Response::Done,
            Err(e) => error(e),
        },
        Request::ImportText {
            source,
            text,
            delimiter,
            header,
        } => match engine.import_text(&source, &text, delimiter, header) {
            Ok(s) => Response::Imported(s),
            Err(e) => error(e),
        },
        Request::ImportExcel { source } => match engine.import_excel(&source) {
            Ok(s) => Response::Imported(s),
            Err(e) => error(e),
        },
        Request::Preview {
            queries,
            pipeline,
            offset,
            limit,
        } => match engine.preview(&queries, &pipeline, offset, limit) {
            Ok(r) => Response::Rows(r),
            Err(e) => error(e),
        },
        Request::Count { queries, pipeline } => match engine.count(&queries, &pipeline) {
            Ok(rows) => Response::Count { rows },
            Err(e) => error(e),
        },
        Request::Materialize {
            queries,
            pipeline,
            max_rows,
        } => match engine.materialize(&queries, &pipeline, max_rows) {
            Ok(Ok(r)) => Response::Rows(r),
            Ok(Err((rows, limit))) => Response::TooManyRows { rows, limit },
            Err(e) => error(e),
        },
        Request::ImportSnapshot { source, parquet } => {
            match crate::protocol::from_hex(&parquet)
                .ok_or_else(|| crate::engine::EngineError("bad SQL table bytes".into()))
                .and_then(|b| engine.import_snapshot(&source, &b))
            {
                Ok(()) => Response::Done,
                Err(e) => error(e),
            }
        }
        Request::Sql {
            queries,
            sql,
            limit,
            timeout_secs,
            new_source,
        } => match engine.run_sql(&queries, &sql, limit, timeout_secs, new_source.as_ref()) {
            Ok(SqlRun::Rows(o)) => Response::SqlRows {
                rows: o.rows,
                total: o.total,
                millis: o.millis,
            },
            Ok(SqlRun::Changed(c)) => Response::SqlChanged {
                table: c.table,
                rows: c.rows,
                parquet: c.parquet.as_deref().map(crate::protocol::to_hex),
                millis: c.millis,
            },
            Err(e) => error(e),
        },
        Request::SelfTest => {
            let mut r = SandboxReport {
                platform: std::env::consts::OS.to_owned(),
                integrity_level: crate::sandbox::integrity_level(),
                in_job: crate::sandbox::in_job(),
                child_process_blocked: crate::sandbox::child_process_blocked(),
                documents_write_blocked: crate::sandbox::documents_write_blocked(),
                app_container: crate::sandbox::app_container(),
                ..SandboxReport::default()
            };
            engine.report(&mut r);
            Response::SelfTest(r)
        }
        Request::Hello { .. }
        | Request::Shutdown
        | Request::AllocateProbe { .. }
        | Request::NetworkProbe { .. }
        | Request::ReadProbe { .. } => error("unexpected request"),
    }
}

/// Allocates `mebibytes` and writes to every page. `false` when the
/// allocation is refused (the Job Object cap on Windows).
fn allocate_and_touch(mebibytes: u32) -> bool {
    let mib = mebibytes.clamp(1, 4096) as usize;
    let mut v: Vec<u8> = Vec::new();
    if v.try_reserve_exact(mib * 1024 * 1024).is_err() {
        return false;
    }
    // Commit every page.
    v.resize(mib * 1024 * 1024, 1);
    let sum: u64 = v.iter().step_by(4096).map(|&b| u64::from(b)).sum();
    std::hint::black_box(sum) > 0
}

/// Tries a TCP connection to `127.0.0.1:port`; `true` if it was refused by
/// the system (an AppContainer without network capabilities cannot connect,
/// not even to this PC).
fn network_blocked(port: u16) -> bool {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_secs(3)).is_err()
}

/// Tries to open `path` for reading; `true` if refused. Nothing is read.
fn read_blocked(path: &str) -> bool {
    if path.is_empty() || path.len() > 1024 || path.contains('\0') {
        return true;
    }
    std::fs::File::open(path).is_err()
}
