//! Headings, lists and formatting by name, without the window: the cases that
//! the window's own test runs too (`docs/samples/restyle-cases.json`), and how
//! an agent uses the commands on the sample report.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use docugrid_ast::Block;
use docugrid_core::{FileKind, Host, Session, SessionConfig};
use serde_json::{Value, json};

const SAMPLE: &str = include_str!("../../../docs/samples/gaps-4-9-outline.jsonl");
const CASES: &str = include_str!("../../../docs/samples/restyle-cases.json");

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

/// The reason why `req` is refused; the document must stay as it was.
fn refused(s: &mut App, req: &Value) -> String {
    let before = document(s);
    let r = call(s, req);
    assert_eq!(r["kind"], "error", "{req}: {r}");
    assert_eq!(document(s), before, "{req}");
    r["message"].as_str().unwrap().to_owned()
}

fn document(s: &mut App) -> Value {
    ok(s, &json!({"cmd": "document"}))["document"].clone()
}

/// The sample report, made by the sample's own commands.
fn sample() -> App {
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
    for style in [
        json!({"name": "Key", "align": "center", "text": {"bold": true, "color": "#112233"},
            "format": {"space_before_pt": 12, "indent_start_tenths_mm": 100}}),
        json!({"name": "Term", "kind": "character", "text": {"italic": true}}),
    ] {
        ok(&mut s, &json!({"cmd": "save_style", "style": style}));
    }
    s
}

fn edit(s: &mut App, command: &Value) {
    ok(
        s,
        &json!({"cmd": "edit", "label": "Test", "commands": [command]}),
    );
}

/// The sample with a section `case` of these blocks.
fn with_blocks(blocks: &Value) -> App {
    let mut s = sample();
    let section = json!({"id": "case", "master_page": "report-body", "blocks": blocks});
    let command = json!({"op": "insert_section", "index": 1, "section": section});
    edit(&mut s, &command);
    s
}

fn paragraph(id: &str, text: &str) -> Value {
    json!({"id": id, "content": {"type": "paragraph",
        "inlines": [{"type": "text", "text": text}]}})
}

fn case_blocks(s: &mut App) -> Value {
    let doc = document(s);
    let sections = doc["sections"].as_array().unwrap();
    let case = sections.iter().find(|s| s["id"] == "case").unwrap();
    case["blocks"].clone()
}

/// The blocks with every time as `T`.
fn read(blocks: &Value) -> Vec<Block> {
    fn no_times(v: &mut Value) {
        match v {
            Value::Object(o) => {
                if let Some(at) = o.get_mut("at") {
                    *at = "T".into();
                }
                o.values_mut().for_each(no_times);
            }
            Value::Array(a) => a.iter_mut().for_each(no_times),
            _ => {}
        }
    }
    let mut blocks = blocks.clone();
    no_times(&mut blocks);
    serde_json::from_value(blocks).unwrap()
}

/// The words of a block of the document, with a list's items after `;`.
fn text(block: &Value) -> String {
    fn all(v: &Value, out: &mut String) {
        for i in v["inlines"].as_array().into_iter().flatten() {
            out.push_str(i["text"].as_str().or(i["reference"].as_str()).unwrap_or(""));
        }
        for item in ["items", "children"]
            .iter()
            .filter_map(|k| v[k].as_array())
            .flatten()
        {
            all(item, out);
            out.push(';');
        }
    }
    let mut out = String::new();
    all(&block["content"], &mut out);
    out
}

#[test]
fn the_core_makes_what_the_window_shows() {
    let cases: Vec<Value> = serde_json::from_str(CASES).unwrap();
    assert!(cases.len() > 40);
    for case in &cases {
        let name = &case["name"];
        let mut s = with_blocks(&case["blocks"]);
        if case["tracked"] == true {
            edit(&mut s, &json!({"op": "set_track_changes", "on": true}));
        }
        let before = case_blocks(&mut s);
        let r = ok(&mut s, &case["ask"]);
        assert_eq!(r["kind"], "text_changed", "{name}");
        let after = case_blocks(&mut s);
        assert_eq!(read(&after), read(&case["after"]), "{name}");
        // The answer has the blocks as they now are.
        for block in r["blocks"].as_array().unwrap() {
            assert!(after.as_array().unwrap().contains(block), "{name}");
        }
        // One undo step, there and back.
        ok(&mut s, &json!({"cmd": "undo"}));
        assert_eq!(case_blocks(&mut s), before, "{name}");
        ok(&mut s, &json!({"cmd": "redo"}));
        assert_eq!(case_blocks(&mut s), after, "{name}");
    }
}

#[test]
fn text_is_added_by_ids_and_with_live_values() {
    let mut s = with_blocks(&json!([paragraph("one", "One"), paragraph("two", "Two")]));
    let r = ok(
        &mut s,
        &json!({"cmd": "add_text", "after": "one", "kind": "heading_2", "text": "Loans"}),
    );
    let heading = r["blocks"][0]["id"].as_str().unwrap().to_owned();
    assert_eq!(r["blocks"][0]["content"]["level"], 2);
    ok(
        &mut s,
        &json!({"cmd": "add_text", "under": heading, "text": "The first was {FirstLoan} {{taka}.\nMore"}),
    );
    ok(
        &mut s,
        &json!({"cmd": "add_text", "under": "case", "kind": "bullets", "text": "Dhaka\nখুলনা\n"}),
    );
    let blocks = case_blocks(&mut s);
    let texts: Vec<String> = blocks.as_array().unwrap().iter().map(text).collect();
    assert_eq!(
        texts,
        [
            "One",
            "Loans",
            "Two",
            "The first was FirstLoan {taka}.",
            "More",
            "Dhaka;খুলনা;"
        ]
    );
    assert_eq!(
        blocks[3]["content"]["inlines"][1],
        json!({"type": "data_pill", "reference": "FirstLoan"})
    );
    // Without a place: at the end of the document.
    let r = ok(&mut s, &json!({"cmd": "add_text", "text": "The end"}));
    let doc = document(&mut s);
    let last = doc["sections"].as_array().unwrap().last().unwrap();
    let last = last["blocks"].as_array().unwrap().last().unwrap();
    assert_eq!(last["id"], r["blocks"][0]["id"]);

    // Tracked, it is new text.
    edit(&mut s, &json!({"op": "set_track_changes", "on": true}));
    let r = ok(
        &mut s,
        &json!({"cmd": "add_text", "text": "Later", "after": "two"}),
    );
    let new = &r["blocks"][0];
    assert_eq!(new["track"]["inserted"]["author"], "Author");
    assert_eq!(
        new["content"]["inlines"][0]["marks"]["track"]["inserted"]["author"],
        "Author"
    );
}

#[test]
fn unclear_text_to_add_is_refused() {
    let mut s = with_blocks(&json!([paragraph("one", "One")]));
    let mut why = |more: Value| {
        let mut req = json!({"cmd": "add_text", "text": "New"});
        for (k, v) in more.as_object().unwrap() {
            req[k] = v.clone();
        }
        refused(&mut s, &req)
    };
    let no_block = why(json!({"after": "zwei"}));
    assert!(
        no_block.starts_with("No block called zwei. Blocks here: "),
        "{no_block}"
    );
    assert!(no_block.contains("one (paragraph: One)"), "{no_block}");
    let no_part = why(json!({"under": "one"}));
    assert!(no_part.contains("h-loans (Loans)"), "{no_part}");
    assert!(why(json!({"after": "one", "under": "case"})).contains("not both"));
    assert!(why(json!({"text": " \n"})).contains("Give the text"));
    assert!(why(json!({"kind": "heading_1", "text": "a\nb"})).contains("one line"));
    assert!(why(json!({"text": "Set {a"})).contains("{{"));
    let no_value = why(json!({"text": "{Deposits[Total]}"}));
    assert!(
        no_value.contains("No table called Deposits. Tables here: "),
        "{no_value}"
    );
    assert!(why(json!({"kind": "heading_7"})).contains("heading_6"));
}

#[test]
fn paragraphs_become_one_list_and_keep_their_comments() {
    let mut s = with_blocks(&json!([
        paragraph("a", "One"),
        paragraph("b", "Two"),
        paragraph("c", "Three"),
        paragraph("d", "Four"),
        paragraph("e", "Five"),
    ]));
    edit(
        &mut s,
        &json!({"op": "add_comment", "comment": {"id": "note", "block": "b",
            "author": "Rima", "text": "Check", "created": "2026-12-30T10:00:00+06:00"}}),
    );
    let before = document(&mut s);
    // In the order of the document, whatever the order they are named in.
    let r = ok(
        &mut s,
        &json!({"cmd": "set_text_kind", "blocks": ["b", "a", "e", "b"], "kind": "numbers"}),
    );
    assert_eq!(r["blocks"].as_array().unwrap().len(), 2);
    let texts: Vec<String> = case_blocks(&mut s)
        .as_array()
        .unwrap()
        .iter()
        .map(text)
        .collect();
    assert_eq!(texts, ["One;Two;", "Three", "Four", "Five;"]);
    assert_eq!(document(&mut s)["comments"][0]["block"], "a");
    ok(&mut s, &json!({"cmd": "undo"}));
    assert_eq!(document(&mut s), before);

    // Two lists at once become paragraphs, each in its place.
    for ids in [json!(["a", "b"]), json!(["d", "e"])] {
        ok(
            &mut s,
            &json!({"cmd": "set_text_kind", "blocks": ids, "kind": "bullets"}),
        );
    }
    ok(
        &mut s,
        &json!({"cmd": "set_text_kind", "blocks": ["a", "d"], "kind": "quote"}),
    );
    let blocks = case_blocks(&mut s);
    let texts: Vec<String> = blocks.as_array().unwrap().iter().map(text).collect();
    assert_eq!(texts, ["One", "Two", "Three", "Four", "Five"]);
    assert_eq!(blocks[4]["content"]["style"], "quote");
}

#[test]
fn words_are_named_by_what_they_say() {
    let mut s = with_blocks(&json!([
        paragraph("a", "আমাদের ঋণ বেড়েছে, ঋণ ভালো"),
        paragraph("b", "Loans grew. Our loans are sound."),
    ]));
    let bold = |more: &Value| {
        let mut req = json!({"cmd": "format_text", "blocks": ["a"], "bold": true});
        for (k, v) in more.as_object().unwrap() {
            req[k] = v.clone();
        }
        req
    };
    let twice = refused(&mut s, &bold(&json!({"words": "ঋণ"})));
    assert!(twice.contains("2 times"), "{twice}");
    let none = refused(&mut s, &bold(&json!({"words": "loans", "blocks": ["a"]})));
    assert!(none.contains("a reads “আমাদের"), "{none}");
    ok(&mut s, &bold(&json!({"words": "ঋণ", "every": true})));
    ok(&mut s, &bold(&json!({"words": "Loans", "blocks": ["b"]})));
    let blocks = case_blocks(&mut s);
    let bolds = |b: &Value| {
        let runs = b["content"]["inlines"].as_array().unwrap().iter();
        runs.filter(|i| i["marks"]["bold"] == true)
            .map(|i| i["text"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(bolds(&blocks[0]), ["ঋণ", "ঋণ"]);
    assert_eq!(bolds(&blocks[1]), ["Loans"]);

    // As it is already: no step to undo.
    let label = |s: &mut App| ok(s, &json!({"cmd": "state"}))["undo_label"].clone();
    edit(&mut s, &json!({"op": "set_title", "title": "Loans"}));
    ok(&mut s, &bold(&json!({"words": "Loans", "blocks": ["b"]})));
    assert_eq!(label(&mut s), "Test");

    // A style by its name.
    ok(
        &mut s,
        &json!({"cmd": "format_text", "blocks": ["b"], "words": "sound", "style": "term"}),
    );
    assert_eq!(label(&mut s), "Style");
    let why = refused(
        &mut s,
        &json!({"cmd": "format_text", "blocks": ["b"], "style": "Key"}),
    );
    assert!(why.contains("Styles here: Term."), "{why}");
}

#[test]
fn unclear_formatting_is_refused() {
    let list = json!({"id": "l", "content": {"type": "list", "ordered": false, "items": [
        {"inlines": [{"type": "text", "text": "one"}]},
        {"inlines": [{"type": "text", "text": "two one"}]}]}});
    let mut s = with_blocks(&json!([paragraph("a", "One"), list]));
    for (req, part) in [
        (
            json!({"cmd": "format_text", "blocks": ["a"]}),
            "how the words should look",
        ),
        (
            json!({"cmd": "format_text", "bold": true}),
            "Name the blocks",
        ),
        (
            json!({"cmd": "format_text", "blocks": ["t-loans"], "bold": true}),
            "t-loans is a table",
        ),
        (
            json!({"cmd": "format_text", "blocks": ["a"], "color": "red"}),
            "#RRGGBB",
        ),
        (
            json!({"cmd": "format_text", "blocks": ["a"], "font": "No Such Font"}),
            "No Such Font",
        ),
        (
            json!({"cmd": "format_text", "blocks": ["a"], "link": "http://x"}),
            "https://",
        ),
        (
            json!({"cmd": "format_text", "bold": true, "places": [{"block": "a", "start": 0, "end": 9}]}),
            "no words at that place",
        ),
        (
            json!({"cmd": "format_paragraphs", "blocks": ["a"]}),
            "how the paragraphs",
        ),
        (
            json!({"cmd": "format_paragraphs", "blocks": ["l"], "align": "center"}),
            "not for lists",
        ),
        (
            json!({"cmd": "format_paragraphs", "blocks": ["a"], "style": "Keys"}),
            "Styles here: Key.",
        ),
        (
            json!({"cmd": "format_paragraphs", "blocks": ["a"], "line_percent": 9}),
            "70 to 400",
        ),
        (
            json!({"cmd": "format_paragraphs", "blocks": ["a"], "language": "de"}),
            "en, bn, ar or none",
        ),
        (
            json!({"cmd": "set_text_kind", "blocks": ["l"], "kind": "heading_1"}),
            "Make it paragraphs first",
        ),
        (
            json!({"cmd": "set_text_kind", "blocks": ["a", "t-loans"], "kind": "quote"}),
            "t-loans is a table",
        ),
        (
            json!({"cmd": "format_list", "block": "l"}),
            "marker, start or continues",
        ),
        (
            json!({"cmd": "format_list", "block": "l", "marker": "one"}),
            "no marker",
        ),
        (
            json!({"cmd": "format_list", "block": "l", "marker": "1.", "level": 9}),
            "1 to 8",
        ),
        (
            json!({"cmd": "format_list", "block": "l", "marker": "–", "start": 3}),
            "no first number",
        ),
        (
            json!({"cmd": "move_list_item", "block": "a", "words": "One", "inwards": true}),
            "a is no list",
        ),
        (
            json!({"cmd": "move_list_item", "block": "l", "words": "three", "inwards": true}),
            "Items here: one, two one.",
        ),
        (
            json!({"cmd": "move_list_item", "block": "l", "words": "one", "inwards": true}),
            "none above it",
        ),
        (
            json!({"cmd": "move_list_item", "block": "l", "words": "two", "inwards": false}),
            "first level",
        ),
    ] {
        let why = refused(&mut s, &req);
        assert!(why.contains(part), "{req}: {why}");
    }
    ok(
        &mut s,
        &json!({"cmd": "move_list_item", "block": "l", "words": "two", "inwards": true}),
    );
    assert_eq!(text(&case_blocks(&mut s)[1]), "onetwo one;;");
}

#[test]
fn text_on_a_free_layout_page_stays_in_its_frame() {
    let mut s = with_blocks(&json!([paragraph("a", "One"), paragraph("b", "Two")]));
    edit(
        &mut s,
        &json!({"op": "set_canvas", "section": "case", "canvas": {"pages": [{"frames": [
            {"id": "f", "rect": {"x": 200, "y": 200, "w": 1000, "h": 1000},
                "content": {"type": "blocks", "blocks": ["a", "b"]}}]}]}}),
    );
    let shown = |s: &mut App| {
        let doc = document(s);
        let sections = doc["sections"].as_array().unwrap().iter();
        let case = sections
            .filter(|s| s["id"] == "case")
            .next()
            .unwrap()
            .clone();
        let ids: Vec<Value> = case["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b["id"].clone())
            .collect();
        let frame = case["canvas"]["pages"][0]["frames"][0]["content"]["blocks"].clone();
        assert_eq!(frame, Value::from(ids.clone()));
        ids.len()
    };
    ok(
        &mut s,
        &json!({"cmd": "add_text", "after": "a", "text": "More"}),
    );
    assert_eq!(shown(&mut s), 3);
    ok(
        &mut s,
        &json!({"cmd": "set_text_kind", "blocks": ["a", "b"], "kind": "quote"}),
    );
    let all = case_blocks(&mut s);
    let ids: Vec<&Value> = all.as_array().unwrap().iter().map(|b| &b["id"]).collect();
    ok(
        &mut s,
        &json!({"cmd": "set_text_kind", "blocks": ids, "kind": "bullets"}),
    );
    assert_eq!(shown(&mut s), 1);
    ok(
        &mut s,
        &json!({"cmd": "set_text_kind", "blocks": ["a"], "kind": "paragraph"}),
    );
    assert_eq!(shown(&mut s), 3);
}
