//! The worker as DocuGrid runs it: a separate process, sandboxed on Windows.
//!
//! On Windows these tests are the Phase 2 exit gate: the worker reports Low
//! integrity and Job membership, cannot start programs or write to
//! Documents, cannot allocate past 512 MB, and still aggregates a
//! 500,000-row Parquet file under that cap. Since part 4b-6c it also runs in
//! an AppContainer: it cannot connect anywhere, not even to this PC, and
//! cannot open the user's files; it reads private copies of approved ones.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use dgd_dataworker::client::{ClientError, Worker, WorkerOptions};
use dgd_dataworker::fixtures::{fixture_lib, write_loans_parquet};
use dgd_dataworker::protocol::{
    EngineSettings, PROTOCOL_VIOLATION, Request, Response, START_FAILED, read_frame, write_frame,
};
use dgd_dataworker::sandbox::{self, DEFAULT_MEMORY_BYTES, Isolation, Limits};
use docugrid_pipeline::{DataQueries, ExternalPath, Id, Limits as QueryLimits};
use serde_json::json;

fn worker_exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_docugrid-dataworker"))
}

fn start(allowed: &[&Path]) -> Worker {
    let mut opts = WorkerOptions::new(worker_exe());
    opts.settings = EngineSettings {
        allowed_paths: allowed
            .iter()
            .map(|p| ExternalPath::new(p.to_str().unwrap()).unwrap())
            .collect(),
        ..EngineSettings::default()
    };
    Worker::start(opts).expect("worker starts")
}

fn queries(v: serde_json::Value) -> DataQueries {
    DataQueries::from_json(v.to_string().as_bytes(), &QueryLimits::default()).unwrap()
}

#[test]
fn worker_starts_locked_and_sandboxed() {
    let mut w = start(&[]);
    assert_eq!(w.duckdb_version(), "v1.5.4");
    assert_eq!(
        Some(w.duckdb_sha256()),
        dgd_dataworker::duck::expected_sha256()
    );
    assert_eq!(w.sandboxed(), cfg!(windows));

    let Response::SelfTest(r) = w.request(&Request::SelfTest).unwrap() else {
        panic!("expected a self-test report");
    };
    println!("{r:#?}");
    assert_eq!(r.external_access, "false");
    assert_eq!(r.configuration_locked, "true");
    assert_eq!(r.extension_autoload, "install=false load=false");
    assert!(r.unlock_refused);
    if cfg!(windows) {
        assert_eq!(
            w.isolation(),
            Isolation::AppContainer,
            "{:?}",
            w.fallback_reason()
        );
        assert_eq!(r.app_container, Some(true));
        assert_eq!(r.integrity_level.as_deref(), Some("low"));
        assert_eq!(r.in_job, Some(true));
        assert_eq!(r.child_process_blocked, Some(true));
        assert_ne!(r.documents_write_blocked, Some(false));
    } else {
        assert_eq!(w.isolation(), Isolation::None);
    }
    assert_eq!(w.shutdown(), Some(0));
}

fn probe(w: &mut Worker, req: &Request) -> bool {
    match w.request(req).unwrap() {
        Response::Probe { blocked } => blocked,
        other => panic!("{other:?}"),
    }
}

#[test]
fn app_container_closes_the_network_and_the_users_files() {
    // A listener on this PC, and a file only the user may read.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let dir = tempfile::tempdir().unwrap();
    let private = dir.path().join("private.txt");
    std::fs::write(&private, "not for the worker").unwrap();

    let mut w = start(&[]);
    let windows = cfg!(windows);
    assert_eq!(
        probe(&mut w, &Request::NetworkProbe { port }),
        windows,
        "connect to 127.0.0.1 (Windows Firewall enforces the AppContainer's network block)"
    );
    assert_eq!(
        probe(
            &mut w,
            &Request::ReadProbe {
                path: private.to_str().unwrap().to_owned()
            }
        ),
        windows,
        "read a file in the user's temp folder"
    );
    // The worker can still read its own program files.
    assert!(!probe(
        &mut w,
        &Request::ReadProbe {
            path: worker_exe().to_str().unwrap().to_owned()
        }
    ));
    assert_eq!(w.shutdown(), Some(0));
}

#[cfg(windows)]
#[test]
fn without_the_app_container_the_phase_2_sandbox_still_holds() {
    let mut opts = WorkerOptions::new(worker_exe());
    opts.limits = Limits {
        app_container: false,
        ..Limits::default()
    };
    let mut w = Worker::start(opts).unwrap();
    assert_eq!(w.isolation(), Isolation::LowIntegrity);
    assert!(w.fallback_reason().is_some());
    let Response::SelfTest(r) = w.request(&Request::SelfTest).unwrap() else {
        panic!("expected a self-test report");
    };
    assert_eq!(r.app_container, Some(false));
    assert_eq!(r.integrity_level.as_deref(), Some("low"));
    assert_eq!(r.in_job, Some(true));
    assert_eq!(r.child_process_blocked, Some(true));
    assert_eq!(w.shutdown(), Some(0));
}

#[test]
fn linked_files_are_read_through_fresh_private_copies() {
    let dir = tempfile::tempdir().unwrap();
    let csv = dir.path().join("rates.csv");
    std::fs::write(&csv, "rate\n1\n2\n").unwrap();
    let mut w = start(&[&csv]);
    let q = queries(json!({
        "version": 1,
        "sources": [{"id": "rates", "display_name": "rates.csv",
                     "kind": {"type": "csv", "path": csv.to_str().unwrap()}}],
        "pipelines": [{"id": "all", "input": {"source": "rates"}}]
    }));
    w.request(&Request::RegisterSources {
        sources: q.sources.clone(),
    })
    .unwrap();
    let count = |w: &mut Worker| {
        w.request(&Request::Count {
            queries: q.clone(),
            pipeline: Id::new("all").unwrap(),
        })
    };
    assert!(matches!(count(&mut w), Ok(Response::Count { rows: 2 })));
    // The copy lives in the worker's own folder, not next to the file.
    let copies: Vec<_> = std::fs::read_dir(w.spill_dir().join("inputs"))
        .unwrap()
        .collect();
    assert_eq!(copies.len(), 1);

    // A changed file reaches the worker on its next request (the time
    // stamp can be coarse, so the size changes too).
    std::thread::sleep(Duration::from_millis(50));
    std::fs::write(&csv, "rate\n1\n2\n3\n").unwrap();
    assert!(matches!(count(&mut w), Ok(Response::Count { rows: 3 })));

    // A deleted file fails, and the message names the user's file, never
    // the private copy.
    std::fs::remove_file(&csv).unwrap();
    match count(&mut w) {
        Err(ClientError::Worker(m)) => {
            assert!(!m.contains("inputs"), "{m}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(w.shutdown(), Some(0));
}

#[cfg(windows)]
#[test]
fn job_object_caps_memory_at_512_mb() {
    let mut w = start(&[]);
    assert_eq!(w.job_memory_limit(), Some(DEFAULT_MEMORY_BYTES));
    let probe = |w: &mut Worker, mebibytes| match w.request(&Request::AllocateProbe { mebibytes }) {
        Ok(Response::Allocation { allocated }) => allocated,
        other => panic!("unexpected {other:?}"),
    };
    assert!(probe(&mut w, 64), "64 MB must fit");
    assert!(
        !probe(&mut w, 700),
        "700 MB must be refused by the Job Object"
    );
    // The worker survives a refused allocation.
    assert!(probe(&mut w, 64));
    let peak = w.peak_memory_bytes().unwrap();
    assert!(peak < DEFAULT_MEMORY_BYTES, "peak {peak}");
}

#[test]
fn large_parquet_stays_under_the_cap() {
    let dir = tempfile::tempdir().unwrap();
    let parquet = dir.path().join("loans.parquet");
    write_loans_parquet(&fixture_lib().unwrap(), &parquet, 500_000).unwrap();
    let mut w = start(&[&parquet]);
    let q = queries(json!({
        "version": 1,
        "sources": [{"id": "loans", "display_name": "loans.parquet",
                     "kind": {"type": "parquet", "path": parquet.to_str().unwrap()}}],
        "pipelines": [
            {"id": "all", "input": {"source": "loans"}},
            {"id": "by_branch", "input": {"source": "loans"}, "steps": [
                {"op": "group", "by": ["branch", "product"], "aggregates": [
                    {"name": "Balance", "function": "sum", "column": "balance"},
                    {"name": "Median", "function": "median", "column": "balance"},
                    {"name": "Loans", "function": "count_distinct", "column": "loan_id"}]},
                {"op": "sort", "by": [{"column": "Balance", "descending": true}]}
            ]},
            {"id": "largest", "input": {"source": "loans"}, "steps": [
                {"op": "calculated_column", "name": "Label", "expr": {"kind": "call",
                    "function": "concat", "args": [
                        {"kind": "column", "name": "branch"},
                        {"kind": "literal", "value": " / "},
                        {"kind": "column", "name": "product"}]}},
                {"op": "sort", "by": [{"column": "balance", "descending": true},
                                       {"column": "loan_id"}]}
            ]}
        ]
    }));
    w.request(&Request::RegisterSources {
        sources: q.sources.clone(),
    })
    .unwrap();
    let count = |w: &mut Worker, p: &str| match w
        .request(&Request::Count {
            queries: q.clone(),
            pipeline: Id::new(p).unwrap(),
        })
        .unwrap()
    {
        Response::Count { rows } => rows,
        other => panic!("{other:?}"),
    };
    assert_eq!(count(&mut w, "all"), 500_000);
    assert_eq!(count(&mut w, "by_branch"), 97 * 4);
    match w
        .request(&Request::Materialize {
            queries: q.clone(),
            pipeline: Id::new("by_branch").unwrap(),
            max_rows: 50_000,
        })
        .unwrap()
    {
        Response::Rows(r) => assert_eq!(r.rows.len(), 388),
        other => panic!("{other:?}"),
    }
    // A full sort of all 500,000 rows, first page.
    match w
        .request(&Request::Preview {
            queries: q.clone(),
            pipeline: Id::new("largest").unwrap(),
            offset: 0,
            limit: 100,
        })
        .unwrap()
    {
        Response::Rows(r) => assert_eq!(r.rows.len(), 100),
        other => panic!("{other:?}"),
    }
    // The raw table is refused for "Send to Calc Table".
    match w
        .request(&Request::Materialize {
            queries: q.clone(),
            pipeline: Id::new("all").unwrap(),
            max_rows: 50_000,
        })
        .unwrap()
    {
        Response::TooManyRows { rows, limit } => assert_eq!((rows, limit), (500_000, 50_000)),
        other => panic!("{other:?}"),
    }
    let peak = w.peak_memory_bytes().expect("peak memory");
    println!("peak worker memory: {} MiB", peak / (1024 * 1024));
    assert!(peak < DEFAULT_MEMORY_BYTES, "peak {peak} bytes");
    assert_eq!(w.shutdown(), Some(0));
}

#[test]
fn files_are_not_readable_until_approved() {
    let dir = tempfile::tempdir().unwrap();
    let csv = dir.path().join("secret.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let mut w = start(&[]);
    let q = queries(json!({
        "version": 1,
        "sources": [{"id": "secret", "display_name": "secret.csv",
                     "kind": {"type": "csv", "path": csv.to_str().unwrap()}}]
    }));
    match w.request(&Request::RegisterSources { sources: q.sources }) {
        Err(ClientError::Worker(m)) => assert!(m.contains("not trusted"), "{m}"),
        other => panic!("{other:?}"),
    }
}

/// Speaks to a worker directly, below the client, to send bytes the client
/// never would.
fn raw_worker(exe: &Path) -> (sandbox::Spawned, PathBuf) {
    let spill = sandbox::create_spill_dir().unwrap();
    let s = sandbox::spawn(exe, &["--worker".as_ref()], &Limits::default(), &spill).unwrap();
    (s, spill)
}

#[test]
fn sql_text_is_a_protocol_violation() {
    for body in [
        r#"{"type":"sql","sql":"COPY (SELECT 1) TO 'x.csv'"}"#,
        r#"{"type":"count","queries":{"version":1},"pipeline":"p","sql":"SELECT 1"}"#,
    ] {
        let (mut s, spill) = raw_worker(&worker_exe());
        write_frame(
            &mut s.stdin,
            &Request::Hello {
                settings: EngineSettings::default(),
            },
        )
        .unwrap();
        let ready: Response = read_frame(&mut s.stdout, 1 << 20).unwrap();
        assert!(matches!(ready, Response::Ready { .. }), "{ready:?}");
        s.stdin
            .write_all(&(body.len() as u32).to_le_bytes())
            .unwrap();
        s.stdin.write_all(body.as_bytes()).unwrap();
        s.stdin.flush().unwrap();
        let code = s.process.wait_timeout(Duration::from_secs(20)).unwrap();
        assert_eq!(code, Some(i32::from(PROTOCOL_VIOLATION)), "{body}");
        drop(s);
        let _ = std::fs::remove_dir_all(spill);
    }
}

#[test]
fn tampered_duckdb_library_is_refused() {
    // A copy of the worker next to a DuckDB library with one byte changed.
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join(dgd_dataworker::client::WORKER_FILE_NAME);
    std::fs::copy(worker_exe(), &exe).unwrap();
    let lib = fixture_lib().unwrap();
    let mut bytes = std::fs::read(lib.path()).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    std::fs::write(
        dir.path().join(dgd_dataworker::duck::LIBRARY_FILE_NAME),
        bytes,
    )
    .unwrap();

    let (mut s, spill) = raw_worker(&exe);
    write_frame(
        &mut s.stdin,
        &Request::Hello {
            settings: EngineSettings::default(),
        },
    )
    .unwrap();
    let r: Response = read_frame(&mut s.stdout, 1 << 20).unwrap();
    match r {
        Response::Error { message } => assert!(message.contains("hash mismatch"), "{message}"),
        other => panic!("{other:?}"),
    }
    let code = s.process.wait_timeout(Duration::from_secs(20)).unwrap();
    assert_eq!(code, Some(i32::from(START_FAILED)));
    drop(s);
    let _ = std::fs::remove_dir_all(spill);

    // And through the client, the start fails.
    match Worker::start(WorkerOptions::new(exe)) {
        Err(ClientError::Worker(m)) => assert!(m.contains("hash mismatch"), "{m}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn worker_dies_with_its_owner() {
    let w = start(&[]);
    let pid = w.pid();
    drop(w);
    std::thread::sleep(Duration::from_millis(500));
    if cfg!(target_os = "linux") {
        let alive = std::fs::read_to_string(format!("/proc/{pid}/status"))
            .is_ok_and(|s| !s.contains("State:\tZ"));
        assert!(!alive, "worker {pid} still running");
    }
}

#[test]
fn data_panel_sql_runs_in_the_worker_and_its_checks_hold() {
    let mut w = start(&[]);
    let r = w.request(&Request::ImportText {
        source: Id::new("src1").unwrap(),
        text: "Branch\tLoans\nGulshan\t10\nMotijheel\t20\n".into(),
        delimiter: docugrid_pipeline::Delimiter::Auto,
        header: None,
    });
    assert!(matches!(r, Ok(Response::Imported(_))), "{r:?}");
    let q = queries(json!({
        "version": 1,
        "sources": [{"id": "src1", "display_name": "Loans", "kind": {"type": "clipboard"}}],
        "pipelines": [{"id": "p1", "input": {"source": "src1"}}]
    }));
    let sql = |text: &str| Request::Sql {
        queries: q.clone(),
        sql: text.into(),
        limit: 100,
        timeout_secs: 30,
        new_source: None,
    };
    match w.request_within(
        &sql("select sum(Loans) from loans"),
        Duration::from_secs(35),
    ) {
        Ok(Response::SqlRows { rows, total, .. }) => {
            assert_eq!(total, 1);
            assert_eq!(rows.rows[0][0], dgd_dataworker::duck::Cell::Int(30));
        }
        other => panic!("{other:?}"),
    }
    // The parent's check is not trusted: the worker refuses on its own.
    for text in [
        "copy loans to 'x.csv'",
        "select * from src_src1",
        "pragma version",
    ] {
        match w.request(&sql(text)) {
            Err(ClientError::Worker(m)) => assert!(!m.is_empty(), "{text}"),
            other => panic!("{text}: {other:?}"),
        }
    }
    // A SQL table made in the sandboxed worker comes back as Parquet (through
    // the worker's own folder) and loads again.
    let new = Id::new("src5").unwrap();
    let made = match w.request(&Request::Sql {
        queries: q.clone(),
        sql: "create table kept as select * from loans".into(),
        limit: 10,
        timeout_secs: 30,
        new_source: Some(new.clone()),
    }) {
        Ok(Response::SqlChanged {
            table,
            rows,
            parquet: Some(p),
            ..
        }) => {
            assert_eq!((table, rows), (new, 2));
            dgd_dataworker::protocol::from_hex(&p).unwrap()
        }
        other => panic!("{other:?}"),
    };
    assert!(made.starts_with(b"PAR1"));
    match w.request(&Request::ImportSnapshot {
        source: Id::new("src6").unwrap(),
        parquet: dgd_dataworker::protocol::to_hex(&made),
    }) {
        Ok(Response::Done) => {}
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        w.request(&Request::ImportSnapshot {
            source: Id::new("src7").unwrap(),
            parquet: "not hex".into(),
        }),
        Err(ClientError::Worker(_))
    ));
}

/// Temporary diagnostic (removed before merge): which files a Low-integrity
/// worker and an AppContainer worker can open, with and without an
/// AppContainer entry in the file's access list. Prints only.
#[cfg(windows)]
#[test]
#[ignore = "diagnostic, run by hand in CI"]
fn diagnostic_acl_probe() {
    use std::process::Command;
    const CONTAINER: &str =
        "*S-1-15-2-1734454366-1553601977-789878343-2388130025-2309013360-61200984-2036504133";
    let exe = worker_exe();
    let debug = exe.parent().unwrap().to_path_buf();
    let dir = debug.join(format!("aclprobe-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let dll = debug.join(dgd_dataworker::duck::LIBRARY_FILE_NAME);
    let files = [
        ("plain.txt", None),
        ("container.txt", Some(CONTAINER)),
        ("allpackages.txt", Some("*S-1-15-2-1")),
        ("users.txt", Some("*S-1-5-32-545")),
        ("plain.dll", None),
        ("container.dll", Some(CONTAINER)),
    ];
    let mut paths = vec![("debug/duckdb.dll".to_owned(), dll.clone())];
    for (name, grant) in files {
        let p = dir.join(name);
        if name.ends_with(".dll") {
            std::fs::copy(&dll, &p).unwrap();
        } else {
            std::fs::write(&p, "x").unwrap();
        }
        if let Some(sid) = grant {
            let out = Command::new("icacls")
                .arg(&p)
                .arg("/grant")
                .arg(format!("{sid}:(RX)"))
                .output()
                .unwrap();
            println!("icacls {name}: {}", out.status);
        }
        paths.push((name.to_owned(), p));
    }
    for (label, container) in [("low-integrity", false), ("appcontainer", true)] {
        let limits = Limits {
            app_container: container,
            ..Limits::default()
        };
        let spill = sandbox::create_spill_dir().unwrap();
        let mut s = match sandbox::spawn(&exe, &["--worker".as_ref()], &limits, &spill) {
            Ok(s) => s,
            Err(e) => {
                println!("{label}: spawn failed: {e}");
                continue;
            }
        };
        println!(
            "{label}: isolation {:?}, fallback {:?}",
            s.process.isolation(),
            s.process.fallback_reason()
        );
        for (name, p) in &paths {
            write_frame(
                &mut s.stdin,
                &Request::ReadProbe {
                    path: p.to_str().unwrap().to_owned(),
                },
            )
            .unwrap();
            let r: Response = read_frame(&mut s.stdout, 1 << 20).unwrap();
            println!("{label}: read {name}: {r:?}");
        }
        let _ = write_frame(&mut s.stdin, &Request::Shutdown);
        let _ = s.process.wait_timeout(Duration::from_secs(10));
        let _ = std::fs::remove_dir_all(&spill);
    }
    for (name, p) in &paths {
        let out = Command::new("icacls").arg(p).output().unwrap();
        println!("{name}: {}", String::from_utf8_lossy(&out.stdout));
    }
}
