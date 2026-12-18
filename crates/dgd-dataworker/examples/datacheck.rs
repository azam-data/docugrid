//! `datacheck`: the Phase 2 Windows gate, as one command.
//!
//! Run from the unpacked CI artefact (it needs `docugrid-dataworker.exe` and
//! `duckdb.dll` in the same folder, or one folder up):
//!
//! ```text
//! datacheck.exe
//! ```
//!
//! It prints one line per check and exits with 1 if any fails.
#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use dgd_dataworker::client::{WORKER_FILE_NAME, Worker, WorkerOptions};
use dgd_dataworker::fixtures::{fixture_lib, write_loans_parquet};
use dgd_dataworker::protocol::{EngineSettings, Request, Response};
use dgd_dataworker::sandbox::DEFAULT_MEMORY_BYTES;
use docugrid_pipeline::{DataQueries, ExternalPath, Id, Limits as QueryLimits};

const MIB: u64 = 1024 * 1024;

struct Report {
    failed: u32,
}

impl Report {
    fn check(&mut self, ok: bool, what: &str, detail: impl std::fmt::Display) {
        if !ok {
            self.failed += 1;
        }
        println!("[{}] {what}: {detail}", if ok { "PASS" } else { "FAIL" });
    }
}

fn find_worker() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let mut dir = exe.parent();
    for _ in 0..2 {
        let d = dir?;
        let candidate = d.join(WORKER_FILE_NAME);
        if candidate.is_file() {
            return Some(candidate);
        }
        dir = d.parent();
    }
    None
}

fn start(exe: &Path, allowed: &[&Path]) -> Result<Worker, String> {
    let mut opts = WorkerOptions::new(exe.to_path_buf());
    let mut paths = Vec::new();
    for p in allowed {
        let s = p.to_str().ok_or("temporary path is not valid text")?;
        paths.push(ExternalPath::new(s).map_err(|e| e.to_string())?);
    }
    opts.settings = EngineSettings {
        allowed_paths: paths,
        ..EngineSettings::default()
    };
    Worker::start(opts).map_err(|e| e.to_string())
}

fn queries(parquet: &str) -> Result<DataQueries, String> {
    let json = serde_json::json!({
        "version": 1,
        "sources": [{"id": "loans", "display_name": "loans.parquet",
                     "kind": {"type": "parquet", "path": parquet}}],
        "pipelines": [
            {"id": "all", "input": {"source": "loans"}},
            {"id": "by_branch", "input": {"source": "loans"}, "steps": [
                {"op": "group", "by": ["branch", "product"], "aggregates": [
                    {"name": "Balance", "function": "sum", "column": "balance"},
                    {"name": "Median", "function": "median", "column": "balance"}]},
                {"op": "sort", "by": [{"column": "Balance", "descending": true}]}]},
            {"id": "largest", "input": {"source": "loans"}, "steps": [
                {"op": "sort", "by": [{"column": "balance", "descending": true}]}]}
        ]
    });
    DataQueries::from_json(json.to_string().as_bytes(), &QueryLimits::default())
        .map_err(|e| e.to_string())
}

fn run(r: &mut Report) -> Result<(), String> {
    let exe = find_worker().ok_or(format!("{WORKER_FILE_NAME} not found next to datacheck"))?;
    println!("worker: {}", exe.display());
    if !cfg!(windows) {
        println!("note: only Windows builds are sandboxed; the sandbox checks fail elsewhere");
    }

    // 1. Locked, sandboxed start-up with a verified DuckDB.
    let mut w = start(&exe, &[])?;
    r.check(
        Some(w.duckdb_sha256()) == dgd_dataworker::duck::expected_sha256(),
        "DuckDB library hash",
        format!("{} {}", w.duckdb_version(), w.duckdb_sha256()),
    );
    r.check(
        w.sandboxed(),
        "worker runs sandboxed",
        format!("pid {}", w.pid()),
    );
    match w.request(&Request::SelfTest).map_err(|e| e.to_string())? {
        Response::SelfTest(s) => {
            r.check(
                s.app_container == Some(true),
                "runs in its AppContainer",
                format!(
                    "{:?}{}",
                    s.app_container,
                    w.fallback_reason()
                        .map(|why| format!(" ({why})"))
                        .unwrap_or_default()
                ),
            );
            r.check(
                s.integrity_level.as_deref() == Some("low"),
                "low integrity level",
                format!("{:?}", s.integrity_level),
            );
            r.check(
                s.in_job == Some(true),
                "inside a Job Object",
                format!("{:?}", s.in_job),
            );
            r.check(
                s.child_process_blocked == Some(true),
                "cannot start programs (cmd.exe)",
                format!("{:?}", s.child_process_blocked),
            );
            r.check(
                s.documents_write_blocked != Some(false),
                "cannot write to Documents",
                format!("{:?}", s.documents_write_blocked),
            );
            r.check(
                s.external_access == "false"
                    && s.configuration_locked == "true"
                    && s.unlock_refused,
                "DuckDB external access off and configuration locked",
                format!(
                    "external_access={} locked={} unlock_refused={}",
                    s.external_access, s.configuration_locked, s.unlock_refused
                ),
            );
        }
        other => return Err(format!("unexpected answer {other:?}")),
    }
    // No network, not even to this PC; none of the user's files.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let blocked = |w: &mut Worker, req: &Request| {
        matches!(w.request(req), Ok(Response::Probe { blocked: true }))
    };
    let net = blocked(&mut w, &Request::NetworkProbe { port });
    r.check(
        net,
        "cannot connect to the network (127.0.0.1)",
        if net {
            format!("port {port}")
        } else {
            format!("port {port}; Windows Firewall enforces this block, is it switched on?")
        },
    );
    drop(listener);
    let private = std::env::temp_dir().join(format!("docugrid-private-{}.txt", std::process::id()));
    std::fs::write(&private, "private").map_err(|e| e.to_string())?;
    r.check(
        blocked(
            &mut w,
            &Request::ReadProbe {
                path: private.to_string_lossy().into_owned(),
            },
        ),
        "cannot read your files",
        private.display(),
    );
    let _ = std::fs::remove_file(&private);

    // 2. The 512 MB Job Object cap.
    #[cfg(windows)]
    r.check(
        w.job_memory_limit() == Some(DEFAULT_MEMORY_BYTES),
        "Job Object memory limit",
        format!("{:?} MiB", w.job_memory_limit().map(|b| b / MIB)),
    );
    for (mib, expect) in [(64, true), (700, false), (64, true)] {
        let got = matches!(
            w.request(&Request::AllocateProbe { mebibytes: mib }),
            Ok(Response::Allocation { allocated: true })
        );
        r.check(
            got == expect,
            &format!("allocate {mib} MB"),
            if got { "allowed" } else { "refused" },
        );
    }
    w.shutdown();

    // 3. 500,000 rows of Parquet under the cap, and the Trust Gate.
    let dir = std::env::temp_dir().join(format!("docugrid-datacheck-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let parquet = dir.join("loans.parquet");
    let lib = fixture_lib().map_err(|e| e.to_string())?;
    write_loans_parquet(&lib, &parquet, 500_000).map_err(|e| e.to_string())?;
    drop(lib);
    let path = parquet.to_str().ok_or("temporary path is not valid text")?;
    let q = queries(path)?;

    let mut untrusted = start(&exe, &[])?;
    let refused = untrusted
        .request(&Request::RegisterSources {
            sources: q.sources.clone(),
        })
        .is_err();
    r.check(refused, "file refused before approval", "Trust Gate");
    untrusted.shutdown();

    let mut w = start(&exe, &[&parquet])?;
    w.request(&Request::RegisterSources {
        sources: q.sources.clone(),
    })
    .map_err(|e| e.to_string())?;
    let id = |s: &str| Id::new(s).map_err(|e| e.to_string());
    let count = w
        .request(&Request::Count {
            queries: q.clone(),
            pipeline: id("all")?,
        })
        .map_err(|e| e.to_string())?;
    r.check(
        matches!(count, Response::Count { rows: 500_000 }),
        "count 500,000 rows",
        format!("{count:?}"),
    );
    let grouped = w
        .request(&Request::Materialize {
            queries: q.clone(),
            pipeline: id("by_branch")?,
            max_rows: 50_000,
        })
        .map_err(|e| e.to_string())?;
    r.check(
        matches!(&grouped, Response::Rows(rows) if rows.rows.len() == 388),
        "group by branch and product",
        "388 rows expected",
    );
    let sorted = w
        .request(&Request::Preview {
            queries: q.clone(),
            pipeline: id("largest")?,
            offset: 0,
            limit: 100,
        })
        .map_err(|e| e.to_string())?;
    r.check(
        matches!(&sorted, Response::Rows(rows) if rows.rows.len() == 100),
        "sort all 500,000 rows",
        "first 100 rows",
    );
    let raw = w
        .request(&Request::Materialize {
            queries: q,
            pipeline: id("all")?,
            max_rows: 50_000,
        })
        .map_err(|e| e.to_string())?;
    r.check(
        matches!(
            raw,
            Response::TooManyRows {
                rows: 500_000,
                limit: 50_000
            }
        ),
        "50,000-row guardrail for Send to Calc Table",
        format!("{raw:?}"),
    );
    let peak = w.peak_memory_bytes();
    r.check(
        peak.is_some_and(|p| p < DEFAULT_MEMORY_BYTES),
        "peak worker memory under 512 MB",
        format!("{:?} MiB", peak.map(|p| p / MIB)),
    );
    // Blueprint §8: a 500,000-row Data Panel should use 40–150 MB.
    r.check(
        peak.is_some_and(|p| p <= 150_000_000),
        "peak worker memory within the blueprint target for a 500,000-row Data Panel (40–150 MB)",
        format!("{:?} MB", peak.map(|p| p / 1_000_000)),
    );
    w.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

fn main() -> ExitCode {
    let mut r = Report { failed: 0 };
    if let Err(e) = run(&mut r) {
        r.check(false, "datacheck", e);
    }
    if r.failed == 0 {
        println!("All Phase 2 checks passed.");
        ExitCode::SUCCESS
    } else {
        eprintln!("{} check(s) failed.", r.failed);
        ExitCode::FAILURE
    }
}
