//! `dgd` end to end: folders, refusals and the agent log.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;
use std::time::Duration;

use docugrid_cli::{Agent, Grants, Level};
use docugrid_core::SessionConfig;
use serde_json::{Value, json};

struct Dirs {
    _root: tempfile::TempDir,
    read: std::path::PathBuf,
    edit: std::path::PathBuf,
    export: std::path::PathBuf,
    outside: std::path::PathBuf,
}

fn dirs() -> Dirs {
    let root = tempfile::tempdir().unwrap();
    let mk = |n: &str| {
        let p = root.path().join(n);
        std::fs::create_dir_all(&p).unwrap();
        p
    };
    Dirs {
        read: mk("in"),
        edit: mk("work"),
        export: mk("out"),
        outside: mk("private"),
        _root: root,
    }
}

fn agent(d: &Dirs) -> Agent {
    let mut g = Grants::default();
    g.add(&d.read, Level::Read).unwrap();
    g.add(&d.edit, Level::Edit).unwrap();
    g.add(&d.export, Level::Export).unwrap();
    let config = SessionConfig {
        layout_in_app: Some(docugrid_core::layout_in_app()),
        preview_timeout: Duration::from_secs(120),
        export_timeout: Duration::from_secs(300),
        app_version: "test".into(),
        crash_guard: false,
        ..SessionConfig::default()
    };
    Agent::new(g, config).unwrap()
}

fn run(a: &mut Agent, req: &Value) -> Value {
    serde_json::from_str(&a.run_line(&req.to_string())).unwrap()
}

fn kind(v: &Value) -> &str {
    v["kind"].as_str().unwrap_or("")
}

fn message(v: &Value) -> &str {
    v["message"].as_str().unwrap_or("")
}

fn with_file(req: Value, path: &Path) -> Value {
    let mut req = req;
    req["file"] = Value::from(path.to_string_lossy().into_owned());
    req
}

static NEXT_ID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);

fn add_paragraph(a: &mut Agent, text: &str) -> Value {
    let n = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let id = format!("b{n:024x}");
    let doc = run(a, &json!({"cmd":"document"}));
    let section = doc["document"]["sections"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    run(
        a,
        &json!({"cmd":"edit","label":"Agent adds a line","commands":[
            {"op":"insert_block","section":section,"index":1,"block":{
                "id":id,
                "content":{"type":"paragraph","inlines":[{"type":"text","text":text}]}}}
        ]}),
    )
}

#[test]
fn people_only_commands_are_refused_and_logged() {
    let d = dirs();
    let mut a = agent(&d);
    for req in [
        json!({"cmd":"trust_approve_all"}),
        json!({"cmd":"generate_passphrase"}),
        json!({"cmd":"open_link","url":"https://example.com"}),
        json!({"cmd":"data_sql_clear_log"}),
    ] {
        let r = run(&mut a, &req);
        assert_eq!(kind(&r), "error", "{req}");
        assert!(message(&r).contains("for people only"), "{r}");
    }
    let log = run(&mut a, &json!({"cmd":"agent_log"}));
    assert_eq!(kind(&log), "agent_log");
    let entries = log["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 4);
    assert!(entries.iter().all(|e| e["outcome"] == "refused"));
    assert_eq!(entries[0]["command"], "trust_approve_all");
}

#[test]
fn unknown_fields_and_misplaced_files_are_refused() {
    let d = dirs();
    let mut a = agent(&d);
    assert_eq!(kind(&run(&mut a, &json!({"cmd":"format_disk"}))), "error");
    assert_eq!(
        kind(&run(&mut a, &json!({"cmd":"undo","extra":1}))),
        "error"
    );
    assert_eq!(
        kind(&run(&mut a, &json!({"cmd":"state","file":7}))),
        "error"
    );
    let r = run(
        &mut a,
        &with_file(json!({"cmd":"undo"}), &d.edit.join("x.dgd")),
    );
    assert!(message(&r).contains("doesn't take"), "{r}");
    assert_eq!(
        kind(&serde_json::from_str::<Value>(&a.run_line("[1]")).unwrap()),
        "error"
    );
}

#[test]
fn work_stays_inside_the_given_folders() {
    let d = dirs();
    let mut a = agent(&d);
    assert_eq!(kind(&add_paragraph(&mut a, "Quarterly note")), "edited");

    // A file must be named.
    let r = run(&mut a, &json!({"cmd":"save_as"}));
    assert!(message(&r).contains("needs \"file\""), "{r}");

    // Not in a read-only folder, an export folder or outside.
    for bad in [
        d.read.join("r.dgd"),
        d.export.join("r.dgd"),
        d.outside.join("r.dgd"),
    ] {
        let r = run(&mut a, &with_file(json!({"cmd":"save_as"}), &bad));
        assert_eq!(kind(&r), "error", "{r}");
        assert!(!bad.exists());
    }
    // Wrong extension.
    let r = run(
        &mut a,
        &with_file(json!({"cmd":"save_as"}), &d.edit.join("r.txt")),
    );
    assert_eq!(kind(&r), "error", "{r}");

    // The edit folder is fine.
    let doc = d.edit.join("report.dgd");
    let r = run(&mut a, &with_file(json!({"cmd":"save_as"}), &doc));
    assert_ne!(kind(&r), "error", "{r}");
    assert!(doc.exists());
    // Plain save goes back to the same file; naming another is refused.
    assert_ne!(kind(&run(&mut a, &json!({"cmd":"save"}))), "error");
    let r = run(
        &mut a,
        &with_file(json!({"cmd":"save"}), &d.edit.join("other.dgd")),
    );
    assert!(message(&r).contains("save_as"), "{r}");

    // A copy in the read-only folder opens, but can't be saved over.
    std::fs::copy(&doc, d.read.join("copy.dgd")).unwrap();
    let r = run(
        &mut a,
        &with_file(json!({"cmd":"open_document"}), &d.read.join("copy.dgd")),
    );
    assert_eq!(kind(&r), "document", "{r}");
    assert_eq!(kind(&add_paragraph(&mut a, "more")), "edited");
    let r = run(&mut a, &json!({"cmd":"save"}));
    assert!(message(&r).contains("--edit"), "{r}");

    // Files outside the folders can't be opened, even by `..`.
    std::fs::copy(&doc, d.outside.join("secret.dgd")).unwrap();
    let sneaky = d.read.join("..").join("private").join("secret.dgd");
    let r = run(&mut a, &with_file(json!({"cmd":"open_document"}), &sneaky));
    assert!(message(&r).contains("outside"), "{r}");
    // Answers never carry the folder.
    assert!(!r.to_string().contains(&*d.outside.to_string_lossy()));
}

#[test]
fn the_agent_log_is_saved_with_the_file() {
    let d = dirs();
    let mut a = agent(&d);
    add_paragraph(&mut a, "From an agent");
    run(&mut a, &json!({"cmd":"trust_approve_all"}));
    let doc = d.edit.join("logged.dgd");
    assert_ne!(
        kind(&run(&mut a, &with_file(json!({"cmd":"save_as"}), &doc))),
        "error"
    );

    // Open it in a fresh session, as a person would.
    let mut b = agent(&d);
    let r = run(&mut b, &with_file(json!({"cmd":"open_document"}), &doc));
    assert_eq!(kind(&r), "document", "{r}");
    let sec = run(&mut b, &json!({"cmd":"security"}));
    // edit, refused trust_approve_all, save_as, then this open_document.
    assert_eq!(sec["agent_actions"], 4, "{sec}");
    assert!(sec["agent_last"].as_str().unwrap().ends_with('Z'));
    let log = run(&mut b, &json!({"cmd":"agent_log"}));
    let cmds: Vec<&str> = log["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["command"].as_str().unwrap())
        .collect();
    assert_eq!(
        cmds,
        ["edit", "trust_approve_all", "save_as", "open_document"]
    );
    assert_eq!(log["entries"][0]["detail"], "Agent adds a line");
    assert!(
        log["entries"][0]["tool"]
            .as_str()
            .unwrap()
            .starts_with("dgd ")
    );
    // No path is ever written into the log.
    assert!(!log.to_string().contains(&*d.edit.to_string_lossy()));
}

#[test]
fn exports_go_only_to_the_export_folder() {
    let d = dirs();
    let mut a = agent(&d);
    add_paragraph(&mut a, "Exported by an agent");
    let r = run(
        &mut a,
        &with_file(
            json!({"cmd":"export_pdf","preset":"digital"}),
            &d.edit.join("r.pdf"),
        ),
    );
    assert!(message(&r).contains("--export"), "{r}");
    let pdf = d.export.join("r.pdf");
    let r = run(
        &mut a,
        &with_file(json!({"cmd":"export_pdf","preset":"digital"}), &pdf),
    );
    assert_ne!(kind(&r), "error", "{r}");
    let bytes = std::fs::read(&pdf).unwrap();
    assert!(bytes.starts_with(b"%PDF-"));
}
