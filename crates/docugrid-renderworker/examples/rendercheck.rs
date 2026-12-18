//! Phase 6 part 1 gate: the render worker is sandboxed, a stuck render is
//! force-stopped, the memory cap holds, and the older Windows 10 fallback
//! works.
//!
//! Run from the test build (it finds `docugrid-renderworker(.exe)` next to
//! itself or one folder up):
//!
//! ```text
//! rendercheck.exe
//! ```
//!
//! Prints one line per check and exits with 0 when all pass, 1 otherwise.

#![allow(clippy::print_stdout)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use docugrid_renderworker::client::{PoolOptions, RenderPool, WORKER_FILE_NAME};
use docugrid_typeset::{Job, JobOutput, LocalRunner, Prepared, Runner, TypesetError};

const LIMIT: Duration = Duration::from_secs(120);
const SAMPLE: &str = "#set document(title: \"Check\")\n#set text(lang: \"en\")\n= Render check\n\nThe quick brown fox.\n\nআমাদের প্রতিবেদন।\n\n#pagebreak()\n\nPage two.";

fn worker() -> Option<PathBuf> {
    let me = std::env::current_exe().ok()?;
    let here = me.parent()?;
    [
        here.join(WORKER_FILE_NAME),
        here.parent()?.join(WORKER_FILE_NAME),
    ]
    .into_iter()
    .find(|p| p.exists())
}

fn doc(markup: &str) -> Prepared {
    Prepared {
        markup: markup.into(),
        files: BTreeMap::new(),
        fonts: Vec::new(),
        figures: Vec::new(),
        chunks: None,
    }
}

struct Report {
    failed: usize,
}

impl Report {
    fn check(&mut self, ok: bool, what: &str, detail: &str) {
        if ok {
            println!("PASS  {what}{detail}");
        } else {
            self.failed += 1;
            println!("FAIL  {what}{detail}");
        }
    }
}

fn main() -> ExitCode {
    let Some(exe) = worker() else {
        println!("FAIL  {WORKER_FILE_NAME} not found next to rendercheck or one folder up");
        return ExitCode::FAILURE;
    };
    let mut r = Report { failed: 0 };

    // 1. The worker starts in its sandbox.
    let pool = match RenderPool::new(PoolOptions::new(exe.clone())) {
        Ok(p) => p,
        Err(e) => {
            println!("FAIL  render worker path: {e}");
            return ExitCode::FAILURE;
        }
    };
    match pool.warm_up() {
        Ok(s) => {
            println!(
                "      isolation: {}, inside job: {:?}, AppContainer token: {:?}, integrity: {:?}",
                s.isolation.label(),
                s.report.in_job,
                s.report.app_container,
                s.report.integrity_level
            );
            if let Some(why) = &s.fallback_reason {
                println!("      fell back because: {why}");
            }
            if s.relaxed.is_empty() {
                println!("      every sandbox setting accepted by this Windows version");
            } else {
                println!(
                    "      left out on this Windows version: {}",
                    s.relaxed.join(", ")
                );
            }
            let windows = cfg!(windows);
            r.check(
                !windows || s.report.in_job == Some(true),
                "worker runs inside a Job Object",
                "",
            );
            r.check(
                !windows || s.report.child_process_blocked == Some(true),
                "worker cannot start other programs",
                "",
            );
            r.check(
                !windows || s.report.documents_write_blocked != Some(false),
                "worker cannot write to Documents",
                "",
            );
        }
        Err(e) => r.check(false, "render worker starts", &format!(": {e}")),
    }

    // 2. Same result as layout inside the app.
    let job = Job::Preview { max_pages: 5 };
    let here = LocalRunner.run(doc(SAMPLE), &job, LIMIT);
    let there = pool.run(doc(SAMPLE), &job, LIMIT);
    r.check(
        matches!((&here, &there), (Ok(a), Ok(b)) if a == b),
        "preview from the worker matches layout in the app",
        "",
    );

    // 3. A stuck render is force-stopped, and the next one works.
    let stuck = "#for i in range(100000) { for j in range(100000) { } }";
    let started = Instant::now();
    let out = pool.run(doc(stuck), &job, Duration::from_secs(3));
    let took = started.elapsed();
    r.check(
        matches!(out, Err(TypesetError::Timeout(_))) && took < Duration::from_secs(15),
        "stuck render stopped at its 3 s limit",
        &format!(" (took {:.1} s)", took.as_secs_f64()),
    );
    r.check(
        matches!(
            pool.run(doc(SAMPLE), &Job::PageMap, LIMIT),
            Ok(JobOutput::PageMap(_))
        ),
        "next render works after the stop",
        "",
    );

    // 4. The memory cap holds (Windows).
    if cfg!(windows) {
        let mut opts = PoolOptions::new(exe.clone());
        opts.limits.memory_bytes = 256 * 1024 * 1024;
        match RenderPool::new(opts) {
            Ok(small) => {
                let out = small.run(doc("#let a = range(100000000)\n#a.len()"), &job, LIMIT);
                let msg = out
                    .as_ref()
                    .err()
                    .map(ToString::to_string)
                    .unwrap_or_default();
                r.check(
                    msg.contains("more memory"),
                    "256 MB cap stops a document that needs more",
                    &format!(" ({msg})"),
                );
            }
            Err(e) => r.check(false, "256 MB pool", &format!(": {e}")),
        }

        // 5. Older Windows 10: newer settings refused, worker still runs.
        let mut opts = PoolOptions::new(exe);
        opts.limits.pretend_old_windows = true;
        opts.limits.cpu_percent = 50;
        let old = RenderPool::new(opts).map_err(|e| e.to_string());
        match old.and_then(|p| p.warm_up().map(|s| (s, p)).map_err(|e| e.to_string())) {
            Ok((s, p)) => {
                let all = [
                    dgd_sandbox::RELAXED_CPU,
                    dgd_sandbox::RELAXED_IME,
                    dgd_sandbox::RELAXED_MITIGATIONS,
                ]
                .iter()
                .all(|x| s.relaxed.contains(x));
                let works = p.run(doc(SAMPLE), &Job::PageMap, LIMIT).is_ok();
                r.check(
                    all && works && s.report.in_job == Some(true),
                    "older Windows 10 fallback: starts, still in its job, lists what it left out",
                    "",
                );
            }
            Err(e) => r.check(false, "older Windows 10 fallback", &format!(": {e}")),
        }
    }

    if r.failed == 0 {
        println!("All render worker checks passed.");
        ExitCode::SUCCESS
    } else {
        println!("{} check(s) failed.", r.failed);
        ExitCode::FAILURE
    }
}
