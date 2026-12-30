//! `insert` without the window: the cases that the window's own test runs too
//! (`docs/samples/insert-cases.json`), and how an agent uses it on the sample
//! report of `docs/samples/gaps-4-9-outline.jsonl`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use docugrid_ast::Block;
use docugrid_core::{FileKind, Host, Session, SessionConfig};
use serde_json::{Value, json};

const SAMPLE: &str = include_str!("../../../docs/samples/gaps-4-9-outline.jsonl");
const CASES: &str = include_str!("../../../docs/samples/insert-cases.json");
/// A small picture, as `add_image` takes it.
const SVG: &str = "PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIxMCIgaGVpZ2h0PSIxMCI+PHJlY3Qgd2lkdGg9IjEwIiBoZWlnaHQ9IjEwIiBmaWxsPSIjMDAwIi8+PC9zdmc+";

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

/// The reason why `insert` with `fields` is refused; the document stays.
fn refused(s: &mut App, fields: &Value) -> String {
    let mut req = fields.clone();
    req["cmd"] = "insert".into();
    let before = document(s);
    let r = call(s, &req);
    assert_eq!(r["kind"], "error", "{req}: {r}");
    assert_eq!(document(s), before, "{req}");
    r["message"].as_str().unwrap().to_owned()
}

/// The sample report, with a picture: the app, its asset and its chart.
fn sample() -> (App, String, String) {
    let config = SessionConfig {
        layout_in_app: Some(docugrid_core::layout_in_app()),
        crash_guard: false,
        ..SessionConfig::default()
    };
    let mut s = Session::new(NoDialogs, config).unwrap();
    for line in SAMPLE.lines() {
        let req: Value = serde_json::from_str(line).unwrap();
        if req["cmd"] != "save_as" && req["cmd"] != "outline" {
            ok(&mut s, &req);
        }
    }
    let asset = ok(&mut s, &json!({"cmd": "add_image", "data_base64": SVG}))["asset"]
        .as_str()
        .unwrap()
        .to_owned();
    let outline = ok(&mut s, &json!({"cmd": "outline"}));
    let chart = outline["charts"][0]["id"].as_str().unwrap().to_owned();
    (s, asset, chart)
}

fn blocks(s: &mut App) -> Vec<Value> {
    let doc = document(s);
    let sections = doc["sections"].as_array().unwrap();
    sections
        .iter()
        .flat_map(|s| s["blocks"].as_array().unwrap().clone())
        .collect()
}

fn after_of(s: &mut App, id: &str) -> Value {
    let all = blocks(s);
    let at = all.iter().position(|b| b["id"] == id).unwrap();
    all[at + 1].clone()
}

/// `value` with an ID, as a block.
fn block(mut value: Value) -> Block {
    value["id"] = "b-case".into();
    serde_json::from_value(value).unwrap()
}

#[test]
fn each_case_makes_its_block() {
    let cases: Value = serde_json::from_str(CASES).unwrap();
    let (mut s, asset, chart) = sample();
    for case in cases["cases"].as_array().unwrap() {
        let text = case
            .to_string()
            .replace("$picture", &asset)
            .replace("$chart", &chart);
        let case: Value = serde_json::from_str(&text).unwrap();
        let mut req = case["ask"].clone();
        req["cmd"] = "insert".into();
        req["after"] = "p-loans".into();
        let r = ok(&mut s, &req);
        assert_eq!(r["kind"], "text_changed", "{}", case["name"]);
        let made = &r["blocks"][0];
        assert_eq!(
            after_of(&mut s, "p-loans")["id"],
            made["id"],
            "{}",
            case["name"]
        );
        let (got, want) = (block(made.clone()), block(case["block"].clone()));
        assert_eq!(got.content, want.content, "{}", case["name"]);
        assert_eq!(got.format, want.format, "{}", case["name"]);
        assert_eq!(got.sidebar, want.sidebar, "{}", case["name"]);
        // One undo step takes it out again.
        let n = blocks(&mut s).len();
        ok(&mut s, &json!({"cmd": "undo"}));
        assert_eq!(
            blocks(&mut s).len(),
            n - r["blocks"].as_array().unwrap().len()
        );
    }
}

#[test]
fn an_agent_names_tables_and_charts_and_places() {
    let (mut s, asset, _) = sample();
    // A chart by its name, at the end of a heading's part.
    let r = ok(
        &mut s,
        &json!({"cmd": "insert", "kind": "chart", "chart": "Loans by branch", "under": "h-loans"}),
    );
    let id = r["blocks"][0]["id"].as_str().unwrap().to_owned();
    let all = blocks(&mut s);
    let at = all.iter().position(|b| b["id"] == id).unwrap();
    // The part of h-loans ends where the next heading of its level starts.
    assert_eq!(all[at + 1]["id"], "h-deposits");
    // The editor's IDs, and a line after it to type in.
    let r = ok(
        &mut s,
        &json!({"cmd": "insert", "kind": "picture", "picture": asset, "after": "h-deposits",
            "ids": ["b-pic", "b-line"], "line_after": true}),
    );
    let ids: Vec<&str> = r["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["b-pic", "b-line"]);
    assert_eq!(after_of(&mut s, "b-pic")["content"]["type"], "paragraph");
    ok(&mut s, &json!({"cmd": "undo"}));
    assert!(
        !blocks(&mut s)
            .iter()
            .any(|b| b["id"] == "b-pic" || b["id"] == "b-line")
    );
}

#[test]
fn wrong_names_and_fields_are_refused_with_the_choices() {
    let (mut s, _, _) = sample();
    let m = refused(
        &mut s,
        &json!({"kind": "table", "table": "Deposits", "after": "p-loans"}),
    );
    assert!(
        m.contains("No table called Deposits") && m.contains("Deposit_Summary"),
        "{m}"
    );
    let m = refused(
        &mut s,
        &json!({"kind": "chart", "chart": "Profit", "after": "p-loans"}),
    );
    assert!(
        m.contains("No chart called Profit") && m.contains("Loans by branch"),
        "{m}"
    );
    let m = refused(
        &mut s,
        &json!({"kind": "picture", "picture": "nope.png", "after": "p-loans"}),
    );
    assert!(m.contains("add_image"), "{m}");
    let m = refused(
        &mut s,
        &json!({"kind": "page_break", "table": "Loans", "after": "p-loans"}),
    );
    assert!(
        m.contains("takes no table") && m.contains("after, under"),
        "{m}"
    );
    let m = refused(&mut s, &json!({"kind": "divider", "after": "p-nowhere"}));
    assert!(
        m.contains("No block called p-nowhere") && m.contains("p-loans"),
        "{m}"
    );
    let m = refused(&mut s, &json!({"kind": "picture", "after": "p-loans"}));
    assert!(m.contains("needs picture"), "{m}");
    let m = refused(&mut s, &json!({"kind": "column_break", "after": "p-loans"}));
    assert!(m.contains("one column"), "{m}");
    let m = refused(
        &mut s,
        &json!({"kind": "equation", "latex": "a}", "after": "p-loans"}),
    );
    assert!(m.contains("can't be read"), "{m}");
    let m = refused(
        &mut s,
        &json!({"kind": "contents", "levels": 5, "after": "p-loans"}),
    );
    assert!(m.contains("1, 2 or 3"), "{m}");
    let m = refused(
        &mut s,
        &json!({"kind": "pull_quote", "color": "blue", "after": "p-loans"}),
    );
    assert!(m.contains("#RRGGBB"), "{m}");
    let m = refused(
        &mut s,
        &json!({"kind": "page_break", "after": "p-loans", "ids": ["p-dhaka"]}),
    );
    assert!(m.contains("taken"), "{m}");
    let r = call(
        &mut s,
        &json!({"cmd": "insert", "kind": "page", "after": "p-loans"}),
    );
    let m = r["message"].as_str().unwrap();
    assert!(m.contains("page_break") && m.contains("divider"), "{m}");
}

#[test]
fn boxes_stand_beside_text_and_breaks_go_below_them() {
    let (mut s, _, _) = sample();
    let quote = ok(
        &mut s,
        &json!({"cmd": "insert", "kind": "pull_quote", "text": "Up 12%", "after": "p-loans"}),
    );
    let q = quote["blocks"][0]["id"].as_str().unwrap().to_owned();
    // A second box goes after the first.
    let note = ok(
        &mut s,
        &json!({"cmd": "insert", "kind": "sidebar", "text": "One\nTwo", "after": "p-loans"}),
    );
    assert_eq!(note["blocks"].as_array().unwrap().len(), 2);
    assert_eq!(after_of(&mut s, &q)["id"], note["blocks"][0]["id"]);
    let m = refused(&mut s, &json!({"kind": "sidebar", "after": q}));
    assert!(m.contains("in a sidebar already"), "{m}");
    // A break after a block of a box goes below the box; a divider is in it.
    let last = note["blocks"][1]["id"].as_str().unwrap().to_owned();
    let first = note["blocks"][0]["id"].as_str().unwrap().to_owned();
    let br = ok(
        &mut s,
        &json!({"cmd": "insert", "kind": "page_break", "after": first}),
    );
    assert_eq!(after_of(&mut s, &last)["id"], br["blocks"][0]["id"]);
    let line = ok(
        &mut s,
        &json!({"cmd": "insert", "kind": "divider", "after": first}),
    );
    assert_eq!(after_of(&mut s, &first)["id"], line["blocks"][0]["id"]);
    assert!(line["blocks"][0]["sidebar"].is_object());
}

#[test]
fn tracked_changes_mark_what_is_put_in() {
    let (mut s, _, _) = sample();
    ok(
        &mut s,
        &json!({"cmd": "edit", "label": "Track", "commands": [{"op": "set_track_changes", "on": true}]}),
    );
    let r = ok(
        &mut s,
        &json!({"cmd": "insert", "kind": "page_break", "after": "p-loans"}),
    );
    assert!(r["blocks"][0]["track"]["inserted"].is_object(), "{r}");
}

#[test]
fn older_data_commands_take_a_views_name() {
    let (mut s, _, _) = sample();
    ok(
        &mut s,
        &json!({"cmd": "data_add_calc_source", "table": "Loans"}),
    );
    // By its SQL name, in any case, where the command asks for its ID.
    let r = ok(
        &mut s,
        &json!({"cmd": "data_steps_text", "pipeline": "CALC_LOANS"}),
    );
    assert_eq!(r["kind"], "steps_text");
    let r = call(
        &mut s,
        &json!({"cmd": "data_steps_text", "pipeline": "Deposits"}),
    );
    let m = r["message"].as_str().unwrap();
    assert!(
        m.contains("No Data view called Deposits") && m.contains("calc_loans"),
        "{m}"
    );
}
