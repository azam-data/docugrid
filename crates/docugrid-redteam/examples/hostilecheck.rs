//! Phase 6 gate: the hostile `.dgd` corpus.
//!
//! Builds every booby-trapped file, opens each one through the app core
//! with the sandboxed workers that sit next to this program (as in a
//! release build), and prints one line per file. Exits 1 if any file got
//! through, or if a helper program is missing (so no case is skipped).
//!
//! ```text
//! hostilecheck [--keep DIR] [--only TEXT] [--allow-skips]
//! ```
//!
//! `--keep DIR` leaves the corpus files in `DIR/cases` to try by hand in
//! the app.
#![allow(clippy::print_stdout)]

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use docugrid_redteam::runner::{self, Options, Verdict, Workers};

fn main() -> ExitCode {
    let mut opts = Options::default();
    let mut allow_skips = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--keep" => opts.keep = args.next().map(PathBuf::from),
            "--only" => opts.filter = args.next(),
            "--allow-skips" => allow_skips = true,
            other => {
                println!("unknown option {other}");
                return ExitCode::from(2);
            }
        }
    }
    // target/release/examples/hostilecheck.exe -> target/release
    let dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent()?.parent().map(PathBuf::from))
        .unwrap_or_default();
    opts.workers = Workers::in_dir(&dir);
    println!(
        "data worker: {}\nrender worker: {}",
        found(opts.workers.data.as_ref()),
        found(opts.workers.render.as_ref())
    );
    if !allow_skips && (opts.workers.data.is_none() || opts.workers.render.is_none()) {
        println!("FAIL: both workers must be built next to this program");
        return ExitCode::FAILURE;
    }
    let _ = std::io::stdout().flush();
    let outcomes = match runner::run(&opts) {
        Ok(o) => o,
        Err(e) => {
            println!("FAIL: could not set up the run: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut group = "";
    let (mut pass, mut fail, mut skip) = (0, 0, 0);
    for o in &outcomes {
        if o.group != group {
            group = o.group;
            println!("\n== {group}");
        }
        let (tag, note) = match &o.verdict {
            Verdict::Pass(n) => {
                pass += 1;
                ("PASS", n)
            }
            Verdict::Fail(n) => {
                fail += 1;
                ("FAIL", n)
            }
            Verdict::Skipped(n) => {
                skip += 1;
                ("SKIP", n)
            }
        };
        println!(
            "{tag} {:<28} {:>6} ms  {} -> {note}",
            o.id,
            o.elapsed.as_millis(),
            o.what
        );
    }
    println!(
        "\n{pass} blocked or contained, {fail} got through, {skip} skipped, of {} hostile files",
        outcomes.len()
    );
    if fail > 0 || (skip > 0 && !allow_skips) {
        println!("FAIL");
        ExitCode::FAILURE
    } else {
        println!("PASS: every hostile file was refused or kept harmless");
        ExitCode::SUCCESS
    }
}

fn found(p: Option<&PathBuf>) -> &'static str {
    if p.is_some() { "found" } else { "missing" }
}
