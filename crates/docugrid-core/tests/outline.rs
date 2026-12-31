//! The `outline` command on a sample report, without the window: the report
//! that `docs/samples/gaps-4-9-outline.jsonl` makes, and a very long one.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use docugrid_core::{FileKind, Host, Session, SessionConfig};
use serde_json::{Value, json};

const SAMPLE: &str = include_str!("../../../docs/samples/gaps-4-9-outline.jsonl");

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

fn app() -> App {
    let config = SessionConfig {
        layout_in_app: Some(docugrid_core::layout_in_app()),
        crash_guard: false,
        ..SessionConfig::default()
    };
    Session::new(NoDialogs, config).unwrap()
}

fn call(s: &mut App, req: &Value) -> Value {
    serde_json::from_str(&s.call(&req.to_string())).unwrap()
}

fn ok(s: &mut App, req: &Value) -> Value {
    let r = call(s, req);
    assert_ne!(r["kind"], "error", "{req}: {r}");
    r
}

/// Asks with these fields and gets no answer but this reason.
fn refused(s: &mut App, fields: &Value) -> String {
    let mut req = fields.clone();
    req["cmd"] = "outline".into();
    let r = call(s, &req);
    assert_eq!(r["kind"], "error", "{req}: {r}");
    r["message"].as_str().unwrap().to_owned()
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

fn ids(list: &Value) -> Vec<&str> {
    let list = list.as_array().unwrap();
    list.iter().map(|b| b["id"].as_str().unwrap()).collect()
}

#[test]
fn the_outline_names_what_the_file_holds() {
    let mut s = sample();
    let o = ok(&mut s, &json!({"cmd":"outline"}));
    assert_eq!(o["kind"], "outline");
    assert_eq!(o["document"]["name"], "Loan report");
    assert_eq!(o["document"]["group"], "Monthly");
    assert_eq!(o["document"]["open"], true);
    assert_eq!(o["other_documents"].as_array().unwrap().len(), 1, "{o}");

    let sections = o["sections"].as_array().unwrap();
    assert_eq!(sections.last().unwrap()["id"], "results");
    assert_eq!(sections.last().unwrap()["title"], "Results");
    let last = json!({"id":"h-deposits","type":"heading","level":1,"text":"Deposits",
                      "section":"results"});
    assert_eq!(o["headings"].as_array().unwrap().last(), Some(&last));
    assert_eq!(
        o["figures"],
        json!([
            {"id":"t-loans","type":"table","text":"Loans by branch","table":"Loans","section":"results"}
        ])
    );

    let loans = o["tables"].as_array().unwrap();
    let loans = loans.iter().find(|t| t["name"] == "Loans").unwrap();
    assert_eq!(
        (&loans["sheet"], &loans["rows"]),
        (&json!("Data"), &json!(3))
    );
    let columns = loans["columns"].as_array().unwrap();
    let types: Vec<(&str, &str)> = columns
        .iter()
        .map(|c| (c["name"].as_str().unwrap(), c["type"].as_str().unwrap()))
        .collect();
    assert_eq!(
        types,
        [
            ("Branch", "text"),
            ("Opened", "date"),
            ("Amount", "number"),
            ("Active", "true_false"),
            ("Code", "mixed"),
            ("Note", "empty"),
        ]
    );
    // Each value once, and a formula's as the app works it out.
    assert_eq!(columns[0]["samples"], json!(["Dhaka", "Khulna"]));
    assert_eq!(columns[2]["samples"], json!(["1250.5", "980", "2501"]));
    assert!(columns[5].get("samples").is_none());

    let name = &o["named_cells"][0];
    assert_eq!(
        (&name["name"], &name["value"]),
        (&json!("FirstLoan"), &json!("1250.5"))
    );
    assert_eq!(o["charts"][0]["name"], "Loans by branch");
    assert!(o.get("left_out").is_none(), "{o}");
}

#[test]
fn a_part_lists_its_blocks_and_a_table_its_columns() {
    let mut s = sample();
    // A heading: up to the next one of its level.
    let o = ok(&mut s, &json!({"cmd":"outline","part":"h-loans"}));
    assert_eq!(
        ids(&o["blocks"]),
        ["h-loans", "p-loans", "t-loans", "h-dhaka", "p-dhaka"]
    );
    // A live value is named, not given as a number.
    let text = o["blocks"][1]["text"].as_str().unwrap();
    assert!(
        text.starts_with("The first loan was {FirstLoan} taka"),
        "{text}"
    );
    assert!(text.ends_with('…'));
    let o = ok(&mut s, &json!({"cmd":"outline","part":"results"}));
    assert_eq!(o["blocks"].as_array().unwrap().len(), 7);
    assert_eq!(o["blocks"][6]["text"], "Current accounts; Term deposits");
    let o = ok(
        &mut s,
        &json!({"cmd":"outline","part":"results","after":"h-deposits"}),
    );
    assert_eq!(ids(&o["blocks"]), ["l-deposits"]);

    // A name in other letters, as elsewhere.
    let o = ok(&mut s, &json!({"cmd":"outline","table":"deposit_summary"}));
    assert_eq!(o["tables"].as_array().unwrap().len(), 1);
    assert_eq!(
        o["tables"][0]["columns"][1]["samples"],
        json!(["400", "4731.5"])
    );
    assert!(o.get("headings").is_none() && o.get("document").is_none());
    let o = ok(
        &mut s,
        &json!({"cmd":"outline","table":"Loans","after":"Active"}),
    );
    assert_eq!(o["tables"][0]["columns"].as_array().unwrap().len(), 2);
}

#[test]
fn another_document_is_looked_at_without_opening_it() {
    let mut s = sample();
    let o = ok(&mut s, &json!({"cmd":"outline"}));
    let loan = o["document"]["id"].clone();
    let other = o["other_documents"][0]["id"].clone();
    // The IDs are those of switch_document.
    ok(&mut s, &json!({"cmd":"switch_document","id":other}));
    let o = ok(&mut s, &json!({"cmd":"outline","document":loan}));
    assert_eq!(o["document"]["open"], false);
    assert_eq!(
        o["headings"].as_array().unwrap().last().unwrap()["id"],
        "h-deposits"
    );
    let o = ok(
        &mut s,
        &json!({"cmd":"outline","document":loan,"part":"h-dhaka"}),
    );
    assert_eq!(ids(&o["blocks"]), ["h-dhaka", "p-dhaka"]);
    let o = ok(&mut s, &json!({"cmd":"outline"}));
    assert_eq!(o["document"]["id"], other);
    // The tables are the file's, whichever is open.
    assert_eq!(o["tables"].as_array().unwrap().len(), 2);
}

#[test]
fn what_is_not_there_is_refused_with_the_choices() {
    let mut s = sample();
    let before = ok(&mut s, &json!({"cmd":"document"}));
    let m = refused(&mut s, &json!({"table":"Deposits"}));
    assert_eq!(
        m,
        "No table called Deposits. Tables here: Deposit_Summary, Loans."
    );
    let m = refused(&mut s, &json!({"table":"Loans","after":"Total"}));
    assert_eq!(
        m,
        "No column called Total. Columns of Loans: Branch, Opened, Amount, Active, Code, Note."
    );
    // A paragraph has nothing under it.
    for part in ["p-loans", "nowhere"] {
        let m = refused(&mut s, &json!({"part":part}));
        assert!(
            m.starts_with(&format!("No section or heading called {part}. ")),
            "{m}"
        );
        assert!(
            m.contains("results, h-loans (Loans), h-dhaka (Dhaka)"),
            "{m}"
        );
    }
    let m = refused(&mut s, &json!({"part":"h-dhaka","after":"p-loans"}));
    assert!(m.ends_with("Blocks in that part: h-dhaka, p-dhaka."), "{m}");
    let m = refused(&mut s, &json!({"document":"Loan report"}));
    assert!(
        m.contains("Documents here: ") && m.contains("(Loan report)"),
        "{m}"
    );
    let open = ok(&mut s, &json!({"cmd":"outline"}))["document"]["id"].clone();
    for (fields, why) in [
        (json!({"part":"results","table":"Loans"}), "not for both"),
        (
            json!({"document":open,"table":"Loans"}),
            "leave out document",
        ),
        (json!({"after":"h-loans"}), "after goes with part or table"),
    ] {
        let m = refused(&mut s, &fields);
        assert!(m.contains(why), "{m}");
    }
    refused(&mut s, &json!({"tabel":"Loans"}));
    // Nothing changed, the undo steps neither.
    assert_eq!(ok(&mut s, &json!({"cmd":"document"})), before);
}

#[test]
fn text_taken_out_by_tracked_changes_is_left_out() {
    let mut s = sample();
    let gone = json!({"deleted":{"author":"Rina","at":"2026-12-30T00:00:00Z"}});
    ok(
        &mut s,
        &json!({"cmd":"edit","label":"Take out","commands":[{"op":"replace_block","block":{
            "id":"h-dhaka","track":gone,"content":{"type":"heading","level":2,"inlines":[
                {"type":"text","text":"Dhaka","marks":{"track":gone}}]}}}]}),
    );
    let o = ok(&mut s, &json!({"cmd":"outline"}));
    assert!(!ids(&o["headings"]).contains(&"h-dhaka"), "{o}");
    let o = ok(&mut s, &json!({"cmd":"outline","part":"h-loans"}));
    assert!(!ids(&o["blocks"]).contains(&"h-dhaka"), "{o}");
}

/// 100 chapters with 9 parts of 3 paragraphs each and 30 tables: the
/// outline stays short, and what it leaves out can be asked for.
#[test]
fn a_long_report_has_a_short_outline() {
    let mut s = app();
    ok(&mut s, &json!({"cmd":"new_document"}));
    ok(&mut s, &json!({"cmd":"calc_add_sheet","name":"Data"}));
    for t in 0..30 {
        let left = 1 + t * 6;
        ok(
            &mut s,
            &json!({"cmd":"calc_set_cells","sheet":"Data","top":1,"left":left,
                "rows":[["A","B","C","D","E"],["Some words","2","3","4","5"]]}),
        );
        ok(
            &mut s,
            &json!({"cmd":"calc_create_table","sheet":"Data","name":format!("Table_{t:02}"),
                "range":{"top":1,"left":left,"bottom":2,"right":left + 4},"header":true}),
        );
    }
    let mut blocks = Vec::new();
    let text = |words: &str| json!([{"type":"text","text":words}]);
    for c in 0..100 {
        blocks.push(
            json!({"id":format!("c{c}"),"content":{"type":"heading","level":1,
            "inlines":text(&format!("Chapter {c}"))}}),
        );
        for part in 0..9 {
            blocks.push(
                json!({"id":format!("c{c}-{part}"),"content":{"type":"heading","level":2,
                "inlines":text("A part of the chapter")}}),
            );
            for p in 0..3 {
                blocks.push(
                    json!({"id":format!("p{c}-{part}-{p}"),"content":{"type":"paragraph",
                    "inlines":text(&"A sentence of the report. ".repeat(8))}}),
                );
            }
        }
    }
    ok(
        &mut s,
        &json!({"cmd":"edit","label":"Chapters","commands":[{"op":"insert_section","index":1,
            "section":{"id":"body","master_page":"report-body","blocks":blocks}}]}),
    );
    let whole = ok(&mut s, &json!({"cmd":"document"})).to_string().len();
    let o = ok(&mut s, &json!({"cmd":"outline"}));
    let size = o.to_string().len();
    assert!(whole > 800_000, "{whole}");
    assert!(size < 8_000, "{size} bytes: {o}");
    // Chapters only: the deeper level went first.
    let headings = o["headings"].as_array().unwrap();
    assert_eq!(headings.len(), 40);
    assert!(headings.iter().all(|h| h["level"] == 1));
    let known = o["tables"].as_array().unwrap().len() + o["more_tables"].as_array().unwrap().len();
    assert_eq!(known, 30);
    assert_eq!(
        o["left_out"].as_array().unwrap().len(),
        2,
        "{}",
        o["left_out"]
    );

    // All blocks are reached, part after part.
    let (mut seen, mut after) = (0, Value::Null);
    loop {
        let o = ok(
            &mut s,
            &json!({"cmd":"outline","part":"body","after":after}),
        );
        assert!(o.to_string().len() < 12_000);
        let list = o["blocks"].as_array().unwrap();
        seen += list.len();
        after = list.last().unwrap()["id"].clone();
        if o.get("left_out").is_none() {
            break;
        }
        assert!(
            o["left_out"][0]
                .as_str()
                .unwrap()
                .contains(after.as_str().unwrap())
        );
    }
    assert_eq!(seen, blocks.len());
}
