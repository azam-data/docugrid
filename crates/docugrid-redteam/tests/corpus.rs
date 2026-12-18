//! The whole hostile corpus, run as a test (data cases need the data
//! worker built in the same target folder; without it they are skipped).
#![allow(clippy::unwrap_used, clippy::print_stdout)]

use std::path::PathBuf;

use docugrid_redteam::corpus::{Ctx, Expect, corpus};
use docugrid_redteam::runner::{self, Options, Verdict, Workers};

fn target_dir() -> PathBuf {
    // tests run from target/<profile>/deps
    let exe = std::env::current_exe().unwrap();
    exe.parent().unwrap().parent().unwrap().to_path_buf()
}

#[test]
fn ids_are_unique_and_file_name_safe() {
    let ctx = Ctx {
        canary: "/tmp/x/secret.csv".into(),
        drop_dir: "/tmp/x/drop".into(),
    };
    let cases = corpus(&ctx);
    assert!(cases.len() >= 90, "{} cases", cases.len());
    let mut seen = std::collections::BTreeSet::new();
    for c in &cases {
        assert!(seen.insert(c.id.clone()), "duplicate id {}", c.id);
        assert!(
            c.id.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
            "{}",
            c.id
        );
        if let Expect::Refused = c.expect {
            assert!(!c.bytes.is_empty() || c.id == "empty", "{} is empty", c.id);
        }
    }
}

#[test]
fn every_hostile_file_is_refused_or_harmless() {
    let opts = Options {
        workers: Workers::in_dir(&target_dir()),
        filter: std::env::var("REDTEAM_ONLY").ok(),
        ..Options::default()
    };
    let outcomes = runner::run(&opts).unwrap();
    let mut failures = Vec::new();
    for o in &outcomes {
        println!(
            "{:?} {} ({} ms): {:?}",
            o.group,
            o.id,
            o.elapsed.as_millis(),
            o.verdict
        );
        if let Verdict::Fail(why) = &o.verdict {
            failures.push(format!("{}: {why}", o.id));
        }
    }
    assert!(failures.is_empty(), "got through:\n{}", failures.join("\n"));
}
