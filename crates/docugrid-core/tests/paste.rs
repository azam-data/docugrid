//! Pasting without the window: what a copy from Word, Excel, a web page or a
//! report becomes, at each kind of place (`docs/samples/paste-cases.json`),
//! and how an agent pastes into the sample report.
//!
//! The cases were made with the window's own code of before 2026-12-30, when
//! pasting moved into the core: people see what they saw then.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use docugrid_core::{FileKind, Host, Session, SessionConfig};
use serde_json::{Value, json};

const SAMPLE: &str = include_str!("../../../docs/samples/gaps-4-9-outline.jsonl");
const CASES: &str = include_str!("../../../docs/samples/paste-cases.json");
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

struct NoDialogs;

impl Host for NoDialogs {
    fn pick_open(&mut self, _: FileKind) -> Option<PathBuf> {
        None
    }
    fn pick_save(&mut self, _: FileKind, _: &str) -> Option<PathBuf> {
        None
    }
    fn open_link(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

type App = Session<NoDialogs>;

fn call(s: &mut App, req: &Value) -> Value {
    serde_json::from_str(&s.call(&req.to_string())).unwrap()
}

fn ok(s: &mut App, req: &Value) -> Value {
    let r = call(s, req);
    assert_ne!(r["kind"], "error", "{req}: {r}");
    r
}

fn document(s: &mut App) -> Value {
    ok(s, &json!({"cmd": "document"}))["document"].clone()
}

/// The reason why `req` is refused; the document must stay as it was.
fn refused(s: &mut App, req: &Value) -> String {
    let before = document(s);
    let r = call(s, req);
    assert_eq!(r["kind"], "error", "{req}: {r}");
    assert_eq!(document(s), before, "{req}");
    r["message"].as_str().unwrap().to_owned()
}

fn app() -> App {
    let config = SessionConfig {
        layout_in_app: Some(docugrid_core::layout_in_app()),
        crash_guard: false,
        ..SessionConfig::default()
    };
    Session::new(NoDialogs, config).unwrap()
}

/// The sample report, made by the sample's own commands.
fn sample() -> App {
    let mut s = app();
    for line in SAMPLE.lines() {
        let req: Value = serde_json::from_str(line).unwrap();
        if req["cmd"] != "save_as" && req["cmd"] != "outline" {
            ok(&mut s, &req);
        }
    }
    s
}

fn edit(s: &mut App, command: &Value) {
    let req = json!({"cmd": "edit", "label": "Test", "commands": [command]});
    ok(s, &req);
}

/// The IDs, times and pictures that differ each time as `new`, `T` and
/// `PICTURE`; the case's own blocks are `a` and `z`.
fn settled(v: &mut Value) {
    match v {
        Value::Object(o) => {
            for (key, v) in o {
                match key.as_str() {
                    "id" if v != "a" && v != "z" => *v = json!("new"),
                    "at" if v.is_string() => *v = json!("T"),
                    "asset" => *v = json!("PICTURE"),
                    _ => settled(v),
                }
            }
        }
        Value::Array(all) => all.iter_mut().for_each(settled),
        _ => {}
    }
}

/// The cells of the tables that were pasted: text and look.
fn table_cells(s: &mut App) -> Value {
    let of = ok(s, &json!({"cmd": "calc_overview"}));
    let mut out = Vec::new();
    for t in of["tables"].as_array().unwrap() {
        let r = ok(
            s,
            &json!({"cmd": "calc_cells", "sheet": t["sheet"], "top": t["header_row"],
                "left": t["left_col"], "rows": t["rows"].as_i64().unwrap() + 1,
                "cols": t["columns"].as_array().unwrap().len()}),
        );
        let cell = |c: &Value| match &c["look"] {
            Value::Null => c["text"].clone(),
            look => json!([c["text"], look]),
        };
        let rows = r["cells"].as_array().unwrap().iter();
        let rows: Vec<Vec<Value>> = rows
            .map(|r| r.as_array().unwrap().iter().map(cell).collect())
            .collect();
        out.push(json!(rows));
    }
    json!(out)
}

fn run(case: &Value) -> (App, Value, Value) {
    let mut s = app();
    let section = json!({"id": "case", "master_page": "report-body", "blocks": case["blocks"]});
    edit(
        &mut s,
        &json!({"op": "insert_section", "index": 0, "section": section}),
    );
    if case["track"] == true {
        edit(&mut s, &json!({"op": "set_track_changes", "on": true}));
    }
    let (block, at, path) = (&case["at"][0], &case["at"][1], &case["at"][2]);
    let slot = match path {
        Value::Null => json!("body"),
        path => json!({"item": path}),
    };
    let at = json!({"block": block, "slot": slot, "start": at, "end": at});
    let mut req = json!({"cmd": "paste", "at": at});
    for key in ["html", "text", "look"] {
        if let Some(value) = case.get(key) {
            req[key] = value.clone();
        }
    }
    let before = document(&mut s);
    ok(&mut s, &req);
    let mut after = document(&mut s)["sections"][0]["blocks"].clone();
    settled(&mut after);
    let tables = table_cells(&mut s);
    ok(&mut s, &json!({"cmd": "undo"}));
    assert_eq!(document(&mut s), before, "{}: one undo step", case["name"]);
    (s, after, tables)
}

#[test]
fn a_copy_becomes_the_reports_own_wherever_it_goes() {
    let cases: Vec<Value> = serde_json::from_str(CASES).unwrap();
    for case in &cases {
        let (_, after, tables) = run(case);
        assert_eq!(after, case["after"], "{}", case["name"]);
        let wanted = case.get("tables").cloned().unwrap_or_else(|| json!([]));
        assert_eq!(tables, wanted, "{}", case["name"]);
    }
}

#[test]
fn an_agent_pastes_after_a_block_or_under_a_heading() {
    let mut s = sample();
    let html = "<h3>New loans</h3><p>Up <b>12%</b></p>\
        <table><tr><th>Branch<th>Total<tr><td>Dhaka<td>1,250.50</table>";
    let r = ok(
        &mut s,
        &json!({"cmd": "paste", "html": html, "under": "h-loans"}),
    );
    assert_eq!(r["kind"], "pasted");
    let kinds: Vec<&Value> = r["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| &b["content"]["type"])
        .collect();
    assert_eq!(kinds, ["heading", "paragraph", "table"]);
    let table = r["blocks"][2]["content"]["table"]
        .as_str()
        .unwrap()
        .to_owned();
    // It is a table like any other: the outline has it, with numbers in it.
    let outline = ok(&mut s, &json!({"cmd": "outline", "table": table}));
    assert_eq!(
        outline["tables"][0]["columns"][1]["type"], "number",
        "{outline}"
    );

    // Another one gets a name of its own, and only its block comes after.
    let first = r["blocks"][0]["id"].clone();
    let r = ok(
        &mut s,
        &json!({"cmd": "paste", "html": "<table><tr><td>a<td>b<tr><td>1<td>2</table>", "after": first}),
    );
    assert_ne!(r["blocks"][0]["content"]["table"], table);
    let doc = document(&mut s);
    let all: Vec<&Value> = doc["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["blocks"].as_array().unwrap())
        .map(|b| &b["id"])
        .collect();
    let place = all.iter().position(|id| **id == first).unwrap();
    assert_eq!(all[place + 1], &r["blocks"][0]["id"]);

    // Plain text: a paragraph a line, and a brace is a brace.
    let r = ok(
        &mut s,
        &json!({"cmd": "paste", "text": "One {Loans[Amount]}\n\nদুই\n"}),
    );
    let texts: Vec<&Value> = r["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| &b["content"]["inlines"][0]["text"])
        .collect();
    assert_eq!(texts, ["One {Loans[Amount]}", "দুই"]);
}

#[test]
fn what_cannot_be_pasted_changes_nothing_and_says_why() {
    let mut s = sample();
    for (req, why) in [
        (
            json!({"text": "x", "after": "nowhere"}),
            "No block called nowhere",
        ),
        (json!({"text": "x", "under": "nowhere"}), "nowhere"),
        (
            json!({"text": "x", "after": "h-loans", "under": "h-loans"}),
            "not both",
        ),
        (
            json!({"text": "x", "after": "h-loans", "at": {"block": "h-loans", "start": 0, "end": 0}}),
            "one place",
        ),
        (
            json!({"text": "x", "at": {"block": "h-loans", "start": 99, "end": 99}}),
            "no text at that place",
        ),
        (
            json!({"text": "x", "at": {"block": "t-loans", "start": 0, "end": 0}}),
            "no text at that place",
        ),
        (json!({}), "nothing to paste"),
        (json!({"html": "<script>x</script>"}), "nothing to paste"),
        (
            json!({"html": "<p>x</p>", "look": "picture"}),
            "gave no picture",
        ),
        (
            json!({"picture_base64": PNG, "look": "text"}),
            "no text in it",
        ),
        (json!({"picture_base64": "AAAA"}), "could not be read"),
        (
            json!({"html": "<img src=\"https://e.example/x.png\">"}),
            "never downloads",
        ),
    ] {
        let mut req = req;
        req["cmd"] = json!("paste");
        let said = refused(&mut s, &req);
        assert!(said.contains(why), "{req}: {said}");
    }
    let said = refused(
        &mut s,
        &json!({"cmd": "paste", "text": "x", "after": "nowhere"}),
    );
    assert!(said.contains("h-loans"), "it lists the choices: {said}");
}

#[test]
fn pictures_come_from_the_copy_or_its_rtf_and_never_from_the_web() {
    let mut s = sample();
    let hex: String = [
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, 0x49, 0x48, 0x44, 0x52, 0,
        0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1f, 0x15, 0xc4, 0x89, 0, 0, 0, 0x0d, 0x49, 0x44,
        0x41, 0x54, 0x78, 0xda, 0x63, 0x64, 0xf8, 0xcf, 0x50, 0x0f, 0, 3, 0x86, 1, 0x80, 0x5a,
        0x34, 0x7d, 0x6b, 0, 0, 0, 0, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ]
    .iter()
    .map(|b: &u8| format!("{b:02x}"))
    .collect();
    let html = "<p>See <img width=300 alt=\"Trend\" src=\"file:///C:/Temp/1.png\"></p>\
        <img src=\"https://e.example/x.png\"><img width=1 height=1 src=\"https://e.example/t.gif\">";
    let rtf = format!("{{\\rtf1 {{\\*\\shppict{{\\pict\\pngblip {hex}}}}}}}");
    let r = ok(&mut s, &json!({"cmd": "paste", "html": html, "rtf": rtf}));
    let picture = &r["blocks"][1]["content"];
    assert_eq!(
        (&picture["type"], &picture["alt"]),
        (&json!("image"), &json!("Trend"))
    );
    let width = picture["width"].as_u64().unwrap();
    assert!(
        (40..60).contains(&width),
        "300 pixels of the column: {width}"
    );
    let left = r["left_out"].as_array().unwrap();
    assert_eq!(left.len(), 1);
    assert!(
        left[0]
            .as_str()
            .unwrap()
            .starts_with("1 picture was left out"),
        "{left:?}"
    );

    // Without the RTF only its place in Word is known.
    let r = ok(&mut s, &json!({"cmd": "paste", "html": html}));
    assert_eq!(r["blocks"].as_array().unwrap().len(), 1);
    assert_eq!(r["left_out"].as_array().unwrap().len(), 2);

    // Excel gives a picture of its cells too.
    let r = ok(
        &mut s,
        &json!({"cmd": "paste", "html": "<table><tr><td>a<td>b</table>",
        "picture_base64": PNG, "look": "picture"}),
    );
    assert_eq!(r["blocks"][0]["content"]["type"], "image");
}

#[test]
fn words_that_are_selected_give_way_to_the_paste() {
    let mut s = sample();
    let section = json!({"id": "case", "master_page": "report-body", "blocks": [
        {"id": "a", "content": {"type": "paragraph", "inlines": [{"type": "text", "text": "Up 5% now"}]}}]});
    edit(
        &mut s,
        &json!({"op": "insert_section", "index": 0, "section": section}),
    );
    let at = json!({"block": "a", "start": 3, "end": 5});
    let r = ok(&mut s, &json!({"cmd": "paste", "text": "7%", "at": at}));
    assert_eq!(
        r["blocks"][0]["content"]["inlines"],
        json!([{"type": "text", "text": "Up 7% now"}])
    );
    assert_eq!(
        (&r["end"]["block"], &r["end"]["start"]),
        (&json!("a"), &json!(5))
    );
    ok(&mut s, &json!({"cmd": "undo"}));

    // Tracked, they stay as taken out.
    edit(&mut s, &json!({"op": "set_track_changes", "on": true}));
    let r = ok(&mut s, &json!({"cmd": "paste", "text": "7%", "at": at}));
    let inlines = r["blocks"][0]["content"]["inlines"].as_array().unwrap();
    let said: Vec<String> = inlines
        .iter()
        .map(|i| {
            let track = &i["marks"]["track"];
            let sign = if track["deleted"].is_object() {
                "-"
            } else if track["inserted"].is_object() {
                "+"
            } else {
                ""
            };
            format!("{sign}{}", i["text"].as_str().unwrap())
        })
        .collect();
    assert_eq!(said, ["Up ", "-5%", "+7%", " now"]);
}
