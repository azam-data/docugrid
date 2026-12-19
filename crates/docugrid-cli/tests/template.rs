//! `dgd template` (part 6-6): check, schema, and a report made from the
//! shipped letter example.

use std::path::{Path, PathBuf};

use docugrid_cli::template;
use docugrid_core::SessionConfig;

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates/formal-letter/formal-letter.json")
}

fn run(args: &[&str]) -> (Result<bool, String>, String) {
    let args: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
    let mut out = Vec::new();
    let r = template::main(&args, SessionConfig::default(), &mut out);
    (r, String::from_utf8(out).expect("utf-8"))
}

#[test]
fn check_says_the_example_is_fine() {
    let file = example();
    let (r, out) = run(&["check", file.to_str().expect("path")]);
    assert_eq!(r, Ok(true), "{out}");
    assert_eq!(out, "The template is fine.\n");
    let (r, out) = run(&["validate", file.to_str().expect("path"), "--json"]);
    assert_eq!(r, Ok(true));
    let v: serde_json::Value = serde_json::from_str(&out).expect("json");
    assert_eq!(v["ok"], true);
}

#[test]
fn check_lists_problems_and_fails() {
    let dir = tempfile::tempdir().expect("dir");
    let file = dir.path().join("bad.json");
    std::fs::write(
        &file,
        r#"{"format":"docugrid-template","version":1,"name":"Bad","document":{"sections":[{"master_page":"nope","blocks":[]}]}}"#,
    )
    .expect("write");
    let (r, out) = run(&["check", file.to_str().expect("path")]);
    assert_eq!(r, Ok(false));
    assert!(
        out.contains("error: document.sections[0].master_page: names the Master Page \"nope\""),
        "{out}"
    );
    assert!(
        out.contains("1 error(s): fix them all, then check again."),
        "{out}"
    );
}

#[test]
fn new_makes_a_report_that_opens_and_keeps_existing_files() {
    let dir = tempfile::tempdir().expect("dir");
    let target = dir.path().join("letter.dgd");
    let file = example();
    let base = [
        "new",
        file.to_str().expect("path"),
        "--out",
        target.to_str().expect("path"),
    ];
    // Required fields first.
    let (r, out) = run(&base);
    assert_eq!(r, Ok(false));
    assert!(out.contains("\"Recipient's name\" is needed"), "{out}");
    let mut args = base.to_vec();
    args.extend([
        "--set",
        "date=19 December 2026",
        "--set",
        "recipient_name=Ms Farhana Rahman",
        "--set",
        "subject=Renewal",
        "--set",
        "sender_name=Abul Hasan",
    ]);
    let (r, out) = run(&args);
    assert_eq!(r, Ok(true), "{out}");
    assert!(target.exists());
    // The report opens, with the fields filled in.
    let mut session =
        docugrid_core::Session::new(Opens(Some(target.clone())), SessionConfig::default())
            .expect("session");
    let doc = session.call(r#"{"cmd":"open_document"}"#);
    assert!(doc.contains("Dear [Greeting name],"), "{doc}");
    assert!(doc.contains("Ms Farhana Rahman"), "{doc}");
    // Not written over without --replace.
    let (r, _) = run(&args);
    assert!(r.expect_err("exists").contains("already exists"));
    args.push("--replace");
    assert_eq!(run(&args).0, Ok(true));
}

#[test]
fn schema_is_json_with_the_format_name() {
    let (r, out) = run(&["schema"]);
    assert_eq!(r, Ok(true));
    let v: serde_json::Value = serde_json::from_str(&out).expect("json");
    assert!(v.to_string().contains("docugrid-template"));
}

struct Opens(Option<PathBuf>);

impl docugrid_core::Host for Opens {
    fn pick_open(&mut self, _: docugrid_core::FileKind) -> Option<PathBuf> {
        self.0.take()
    }
    fn pick_save(&mut self, _: docugrid_core::FileKind, _: &str) -> Option<PathBuf> {
        None
    }
    fn open_link(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
}
