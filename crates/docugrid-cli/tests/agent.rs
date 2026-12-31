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

    // Unsaved work isn't dropped for another file.
    let r = run(
        &mut a,
        &with_file(json!({"cmd":"open_document"}), &d.read.join("copy.dgd")),
    );
    assert!(message(&r).contains("discard_unsaved"), "{r}");

    // Files outside the folders can't be opened, even by `..`.
    std::fs::copy(&doc, d.outside.join("secret.dgd")).unwrap();
    let sneaky = d.read.join("..").join("private").join("secret.dgd");
    let open = json!({"cmd":"open_document","discard_unsaved":true});
    let r = run(&mut a, &with_file(open, &sneaky));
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

fn text(id: &str, words: &str) -> Value {
    json!({"id": id, "content": {"type": "paragraph", "inlines": [{"type": "text", "text": words}]}})
}

/// Runs a change that has to work.
fn change(a: &mut Agent, req: &Value) {
    let answer = run(a, req);
    assert_eq!(kind(&answer), "edited", "{req}: {answer}");
}

fn refused(a: &mut Agent, req: &Value, why: &str) {
    let answer = run(a, req);
    assert_eq!(kind(&answer), "error", "{req}: {answer}");
    assert!(message(&answer).contains(why), "{answer}");
}

/// The ids of the blocks of section `at`, in reading order.
fn block_ids(a: &mut Agent, at: usize) -> Vec<String> {
    let doc = run(a, &json!({"cmd": "document"}));
    let blocks = doc["document"]["sections"][at]["blocks"].as_array();
    blocks
        .unwrap()
        .iter()
        .map(|b| b["id"].as_str().unwrap().to_owned())
        .collect()
}

/// Text that runs from frame to frame (Phase 15).
#[test]
fn frames_are_linked_and_unlinked() {
    let d = dirs();
    let mut a = agent(&d);
    run(&mut a, &json!({"cmd": "new_document"}));
    add_paragraph(&mut a, "The report itself.");
    change(
        &mut a,
        &json!({"cmd": "add_free_layout", "id": "flyer", "before": true}),
    );
    let rect = json!({"x": 200, "y": 300, "w": 800, "h": 400});
    let frame = |id: &str, page: u8, key: &str, value: Value| {
        let mut f = json!({"id": id, "section": "flyer", "page": page, "rect": rect});
        f[key] = value;
        json!({"cmd": "add_frame", "frame": f})
    };
    change(
        &mut a,
        &frame("a", 1, "blocks", json!([text("t1", "First")])),
    );
    change(
        &mut a,
        &frame("other", 1, "blocks", json!([text("t2", "Aside")])),
    );
    change(
        &mut a,
        &frame("b", 1, "blocks", json!([text("t3", "Second")])),
    );
    change(&mut a, &frame("band", 1, "shape", json!("rectangle")));
    change(&mut a, &frame("c", 2, "continues", json!("b")));

    let link = |from: &str, to: &str| json!({"cmd": "link_frames", "from": from, "to": to});
    change(&mut a, &link("a", "b"));
    assert_eq!(block_ids(&mut a, 0), ["t1", "t3", "t2"]);
    let frames = |a: &mut Agent| {
        let list = run(a, &json!({"cmd": "frames"}));
        list["sections"][0]["frames"].clone()
    };
    let list = frames(&mut a);
    assert_eq!(list[0]["frame"]["content"]["blocks"], json!(["t1", "t3"]));
    assert_eq!(
        list[2]["frame"]["content"],
        json!({"type": "linked", "from": "a"})
    );
    assert_eq!(list[2]["read"], Value::Null);

    refused(&mut a, &link("a", "other"), "runs on to b already");
    refused(&mut a, &link("c", "a"), "itself");
    refused(&mut a, &link("c", "band"), "is a shape");
    refused(&mut a, &link("c", "other"), "later one");
    let blocks = json!({"blocks": [text("t9", "x")]});
    refused(
        &mut a,
        &json!({"cmd": "change_frame", "frame": "c", "change": blocks}),
        "Name a instead",
    );
    refused(
        &mut a,
        &json!({"cmd": "change_frame", "frame": "a", "change": {"page": 2}}),
        "later one",
    );

    // The text stays as long as it has a frame.
    change(&mut a, &json!({"cmd": "delete_frame", "frame": "a"}));
    assert_eq!(block_ids(&mut a, 0), ["t1", "t3", "t2"]);
    change(
        &mut a,
        &json!({"cmd": "delete_frame_page", "section": "flyer", "page": 1}),
    );
    assert_eq!(block_ids(&mut a, 0), ["t1", "t3"]);
    assert_eq!(
        frames(&mut a)[0]["frame"]["content"]["blocks"],
        json!(["t1", "t3"])
    );
    change(&mut a, &json!({"cmd": "delete_frame", "frame": "c"}));
    assert!(block_ids(&mut a, 0).is_empty());
}

#[test]
fn frames_are_drawn_moved_filled_and_taken_out() {
    let d = dirs();
    let mut a = agent(&d);
    run(&mut a, &json!({"cmd": "new_document"}));
    add_paragraph(&mut a, "The report itself.");
    change(
        &mut a,
        &json!({"cmd": "add_free_layout", "id": "cover", "title": "Cover", "before": true}),
    );
    let rect = json!({"x": 200, "y": 300, "w": 1700, "h": 400});
    let frame = |id: &str, more: Value| {
        let mut f = json!({"id": id, "section": "cover", "page": 1, "rect": rect});
        for (k, v) in more.as_object().unwrap() {
            f[k] = v.clone();
        }
        json!({"cmd": "add_frame", "frame": f})
    };
    let line = json!({"color": "#1F4E79", "width": 5});
    change(
        &mut a,
        &frame(
            "one",
            json!({"blocks": [text("t1", "Annual report"), text("t2", "2026")]}),
        ),
    );
    change(
        &mut a,
        &frame(
            "two",
            json!({"blocks": [text("t3", "Read first")], "read_before": "one"}),
        ),
    );
    change(
        &mut a,
        &frame(
            "band",
            json!({"shape": "rectangle", "look": {"fill": "#EEF3F8", "line": line}, "layer": "back"}),
        ),
    );
    change(
        &mut a,
        &frame(
            "three",
            json!({"page": 2, "blocks": [text("t4", "Page two")]}),
        ),
    );
    assert_eq!(block_ids(&mut a, 0), ["t3", "t1", "t2", "t4"]);

    let list = run(&mut a, &json!({"cmd": "frames"}));
    let section = &list["sections"][0];
    assert_eq!(section["pages"], 2, "{list}");
    assert_eq!(section["paper_mm"], json!([210.0, 297.0]));
    let seen: Vec<_> = section["frames"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["frame"]["id"].as_str().unwrap(),
                f["page"].as_u64().unwrap(),
                f["read"].as_u64(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            ("band", 1, None),
            ("one", 1, Some(2)),
            ("two", 1, Some(1)),
            ("three", 2, Some(1))
        ]
    );
    assert_eq!(section["frames"][1]["shows"], "Annual report / 2026");
    // "one" lies under "two" in the layers and is read after it.
    assert_eq!(section["clashes"], json!([["two", "one"]]));

    // To another page, it is read last there; its blocks go along.
    change(
        &mut a,
        &json!({"cmd": "change_frame", "frame": "two", "change": {"page": 2}}),
    );
    assert_eq!(block_ids(&mut a, 0), ["t1", "t2", "t4", "t3"]);
    change(
        &mut a,
        &json!({"cmd": "change_frame", "frame": "two", "change": {"read_before": "three"}}),
    );
    assert_eq!(block_ids(&mut a, 0), ["t1", "t2", "t3", "t4"]);
    // Other blocks: one stays in a new place, one goes, one is new.
    let blocks = json!([text("t5", "New"), text("t1", "Annual report")]);
    change(
        &mut a,
        &json!({"cmd": "change_frame", "frame": "one", "change": {"blocks": blocks, "locked": true}}),
    );
    assert_eq!(block_ids(&mut a, 0), ["t5", "t1", "t3", "t4"]);

    let moved = json!({"cmd": "change_frame", "frame": "one", "change": {"rect": rect}});
    refused(&mut a, &moved, "locked");
    refused(
        &mut a,
        &json!({"cmd": "delete_frame", "frame": "one"}),
        "locked",
    );
    refused(
        &mut a,
        &json!({"cmd": "delete_frame", "frame": "none"}),
        "No frame called none. Frames here: ",
    );
    refused(
        &mut a,
        &frame("four", json!({"page": 5, "shape": "line"})),
        "2 free-layout pages",
    );
    refused(&mut a, &frame("four", json!({})), "blocks or a shape");

    change(&mut a, &json!({"cmd": "delete_frame", "frame": "two"}));
    change(
        &mut a,
        &json!({"cmd": "delete_frame_page", "section": "cover", "page": 2}),
    );
    assert_eq!(block_ids(&mut a, 0), ["t5", "t1"]);

    // A saved text joins the frame of the block it is put after.
    let saved = json!({"name": "Note", "blocks": [text("n1", "Kept words")]});
    change(
        &mut a,
        &json!({"cmd": "edit", "label": "x", "commands": [{"op": "save_text", "text": saved}]}),
    );
    change(
        &mut a,
        &json!({"cmd": "insert_saved_text", "name": "Note", "after": "t5"}),
    );
    assert_eq!(block_ids(&mut a, 0).len(), 3);
    let list = run(&mut a, &json!({"cmd": "frames"}));
    assert_eq!(
        list["sections"][0]["frames"][1]["shows"],
        "New / Kept words / Annual report"
    );

    // Each was one step: the last one back.
    run(&mut a, &json!({"cmd": "undo"}));
    assert_eq!(block_ids(&mut a, 0), ["t5", "t1"]);

    let file = with_file(
        json!({"cmd": "export_pdf", "preset": "digital"}),
        &d.export.join("cover.pdf"),
    );
    assert_eq!(kind(&run(&mut a, &file)), "exported");
}

#[test]
fn pictures_and_sidebars_change_without_sending_their_block() {
    let d = dirs();
    let mut a = agent(&d);
    run(&mut a, &json!({"cmd": "new_document"}));
    add_paragraph(&mut a, "Beside this.");
    let first = block_ids(&mut a, 0).remove(0);
    // A PNG of one grey pixel.
    let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAAAAAA6fptVAAAACklEQVR4nGNoAAAAggCBd81ytgAAAABJRU5ErkJggg==";
    let added = run(&mut a, &json!({"cmd": "add_image", "data_base64": png}));
    let asset = added["image"]["asset"].as_str().or(added["asset"].as_str());
    let asset = asset.unwrap_or_else(|| panic!("{added}")).to_owned();
    let section = run(&mut a, &json!({"cmd": "document"}))["document"]["sections"][0]["id"].clone();
    let picture = json!({"id": "pic", "content": {"type": "image", "asset": asset, "alt": "Grey"}});
    change(
        &mut a,
        &json!({"cmd": "edit", "label": "x", "commands": [
            {"op": "insert_block", "section": section, "index": 1, "block": picture}]}),
    );
    let image = |a: &mut Agent| {
        run(a, &json!({"cmd": "document"}))["document"]["sections"][0]["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["id"] == "pic")
            .unwrap()["content"]
            .clone()
    };
    let set = |more: Value| json!({"cmd": "set_figure", "block": "pic", "change": more});
    let crop = json!({"left": 100, "top": 0, "right": 0, "bottom": 50});
    let border = json!({"color": "#0B3D6B", "width": 5});
    change(
        &mut a,
        &set(json!({"wrap": true, "crop": crop, "rotate": -15, "border": border})),
    );
    let now = image(&mut a);
    assert_eq!(
        (&now["place"], &now["wrap"], &now["width"], &now["rotate"]),
        (&json!("right"), &json!(true), &json!(50), &json!(345)),
    );
    assert_eq!((&now["crop"], &now["border"]), (&crop, &border));
    let none = json!({"left": 0, "top": 0, "right": 0, "bottom": 0});
    let no_line = json!({"color": "#0B3D6B", "width": 0});
    change(
        &mut a,
        &set(json!({"place": "center", "crop": none, "rotate": 0, "border": no_line, "width": 0})),
    );
    assert_eq!(image(&mut a), picture["content"]);
    refused(&mut a, &set(json!({"chart_width": "half"})), "chart");
    refused(
        &mut a,
        &json!({"cmd": "set_figure", "block": first, "change": {}}),
        "not a picture",
    );

    change(
        &mut a,
        &json!({"cmd": "add_sidebar", "after": first, "text": "key_figure",
            "blocks": [text("k1", "42%"), text("k2", "of all deposits")]}),
    );
    let sidebar = |a: &mut Agent, at: usize| {
        run(a, &json!({"cmd": "document"}))["document"]["sections"][0]["blocks"][at]["sidebar"]
            .clone()
    };
    assert_eq!(sidebar(&mut a, 1)["text"], "key_figure");
    assert_eq!(sidebar(&mut a, 1)["line"]["width"], 5);
    // Another box after a block of this one goes below all of it.
    change(
        &mut a,
        &json!({"cmd": "add_sidebar", "after": "k1", "blocks": [text("s1", "Note")]}),
    );
    assert_eq!(block_ids(&mut a, 0)[1..4], ["k1", "k2", "s1"]);
    // Naming one block changes the box it is in, and no other.
    let look = json!({"side": "left", "width": 500});
    change(
        &mut a,
        &json!({"cmd": "set_sidebar", "blocks": ["k2"], "look": look}),
    );
    assert_eq!(
        (sidebar(&mut a, 1), sidebar(&mut a, 2)),
        (look.clone(), look)
    );
    assert_eq!(sidebar(&mut a, 3)["fill"], "#EEF3F8");
    change(&mut a, &json!({"cmd": "set_sidebar", "blocks": ["k1"]}));
    assert_eq!(
        (sidebar(&mut a, 1), sidebar(&mut a, 2)),
        (Value::Null, Value::Null)
    );
    refused(
        &mut a,
        &json!({"cmd": "set_sidebar", "blocks": ["pic"], "look": {"width": 500}}),
        "paragraphs",
    );
}

/// Gap fix 2: a command of any kind is one step of `undo`, which says what
/// it took back, and unsaved work is only dropped when told to.
#[test]
fn an_agent_takes_back_any_change_in_one_step() {
    let d = dirs();
    let mut a = agent(&d);
    run(&mut a, &json!({"cmd": "new_document"}));
    let changes = [
        json!({"cmd": "calc_set_cells", "sheet": "Sheet1", "top": 1, "left": 1, "rows": [["Item"], ["Cash"]]}),
        json!({"cmd": "chart_save", "spec": {"kind": "bar", "title": "T", "name": "Cash", "categories": ["a"],
            "series": [{"name": "n", "values": [1]}]}}),
        json!({"cmd": "data_paste", "name": "Rates", "text": "Tenor\tRate\n1M\t7"}),
        json!({"cmd": "set_report_look", "look": {"body_size_pt": 12}}),
        json!({"cmd": "add_document", "title": "Memo"}),
    ];
    for change in &changes {
        let r = run(&mut a, change);
        assert_ne!(kind(&r), "error", "{r}");
    }
    let r = run(&mut a, &json!({"cmd": "new_document"}));
    assert!(message(&r).contains("discard_unsaved: true"), "{r}");
    for (label, changed) in [
        ("Add document Memo", json!(["documents", "text"])),
        ("Report look", json!(["look"])),
        ("Paste data Rates", json!(["data"])),
        ("New chart Cash", json!(["calc"])),
        ("Paste in Calc", json!(["calc"])),
    ] {
        let r = run(&mut a, &json!({"cmd": "undo"}));
        assert_eq!(r["undone"], json!({"label": label, "changed": changed}));
    }
    let r = run(&mut a, &json!({"cmd": "undo"}));
    assert!(
        r["undone"].is_null() && r["state"]["can_redo"] == true,
        "{r}"
    );
    let r = run(
        &mut a,
        &json!({"cmd": "new_document", "discard_unsaved": true}),
    );
    assert_eq!(kind(&r), "document", "{r}");
}
