//! What a command says it would do (rule 6), through `dgd`'s own way in, on
//! the sample report of `docs/samples/gaps-4-9-outline.jsonl`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use docugrid_cli::{Agent, Grants, Level, Policy, command_schemas};
use docugrid_core::SessionConfig;
use serde_json::{Value, json};

const SAMPLE: &str = include_str!("../../../docs/samples/gaps-4-9-outline.jsonl");

fn answer(a: &mut Agent, req: &Value) -> Value {
    serde_json::from_str(&a.run_line(&req.to_string())).unwrap()
}

fn run(a: &mut Agent, req: &Value) -> Value {
    let answer = answer(a, req);
    assert_ne!(answer["kind"], "error", "{req}: {answer}");
    answer
}

/// The sample report, by an agent that may write in `grants`.
fn sample(grants: Grants) -> Agent {
    let config = SessionConfig {
        layout_in_app: Some(docugrid_core::layout_in_app()),
        crash_guard: false,
        ..SessionConfig::default()
    };
    let mut a = Agent::new(grants, config).unwrap();
    for line in SAMPLE.lines() {
        let req: Value = serde_json::from_str(line).unwrap();
        if req["cmd"] != "save_as" && req["cmd"] != "outline" {
            run(&mut a, &req);
        }
    }
    a
}

/// All of the file that can be asked for.
fn all(a: &mut Agent) -> Vec<Value> {
    let asks = [
        json!({"cmd": "document"}),
        json!({"cmd": "documents"}),
        json!({"cmd": "calc_overview"}),
        json!({"cmd": "calc_cells", "sheet": "Data", "top": 1, "left": 1, "rows": 12, "cols": 12}),
        json!({"cmd": "chart_list"}),
        json!({"cmd": "data_state"}),
        json!({"cmd": "agent_log"}),
        json!({"cmd": "signback_state"}),
    ];
    // Some have nothing to say yet, and say so.
    asks.iter().map(|ask| answer(a, ask)).collect()
}

fn dry(req: &Value) -> Value {
    let mut req = req.clone();
    req["dry_run"] = json!(true);
    req
}

/// What `req` says it would do. Checks that nothing changed, and that the
/// command then does something.
fn would(a: &mut Agent, req: &Value) -> String {
    let before = all(a);
    let said = run(a, &dry(req));
    assert_eq!(said["kind"], "dry_run", "{req}: {said}");
    assert_eq!(all(a), before, "{req}");
    let lines = said["would"].as_array().unwrap();
    let lines: Vec<&str> = lines.iter().map(|l| l.as_str().unwrap()).collect();
    lines.join("\n")
}

#[test]
fn text_and_figures_are_told_with_their_place() {
    let mut a = sample(Grants::default());
    let loans =
        "the paragraph \"The first loan was {FirstLoan} taka, and all of them were op…\" (p-loans)";
    for (req, said) in [
        (
            json!({"cmd": "add_text", "after": "h-dhaka", "text": "Up to {FirstLoan} taka."}),
            "Add a paragraph \"Up to {FirstLoan} taka.\" after the heading 2 \"Dhaka\" (h-dhaka).".to_owned(),
        ),
        (
            json!({"cmd": "insert", "kind": "table", "table": "Loans", "after": "p-loans", "caption": "Again"}),
            format!("Add a table of Loans \"Again\" after {loans}."),
        ),
        (
            json!({"cmd": "insert", "kind": "page_break", "after": "p-loans"}),
            format!("Add a page break after {loans}."),
        ),
        (
            json!({"cmd": "insert", "kind": "pull_quote", "after": "p-loans", "text": "Two branches"}),
            format!("Add a paragraph in a pull quote \"Two branches\" after {loans}."),
        ),
        (
            json!({"cmd": "set_text_kind", "blocks": ["p-loans"], "kind": "heading_2"}),
            format!("Change {loans}: make it a heading 2."),
        ),
        (
            json!({"cmd": "format_text", "blocks": ["p-loans"], "words": "first loan", "bold": true}),
            format!("Change {loans}: \"first loan\" bold: off → on."),
        ),
        (
            json!({"cmd": "format_paragraphs", "blocks": ["p-loans"], "align": "justify"}),
            format!("Change {loans}: align: not set → \"justify\"."),
        ),
        (
            json!({"cmd": "replace", "text": "two loans", "with": "a branch"}),
            "Change the paragraph \"Dhaka has two loans.\" (p-dhaka): \"two loans\" becomes \"a branch\".".to_owned(),
        ),
        (
            json!({"cmd": "edit", "label": "Change", "commands": [{"op": "remove_block", "block": "t-loans"}]}),
            "Take out the table of Loans \"Loans by branch\" (t-loans).".to_owned(),
        ),
        // Nothing to do is said too.
        (
            json!({"cmd": "format_paragraphs", "blocks": ["p-loans"], "align": "start"}),
            "Nothing in the report would change.".to_owned(),
        ),
    ] {
        assert_eq!(would(&mut a, &req), said, "{req}");
    }
}

#[test]
fn calc_look_and_documents_are_told() {
    let mut a = sample(Grants::default());
    let edit = |c: Value| json!({"cmd": "edit", "label": "Change", "commands": [c]});
    for (req, said) in [
        (
            json!({"cmd": "calc_set_cell", "sheet": "Data", "row": 2, "col": 3, "input": "2000"}),
            "Put 2000 in Data!C2, in place of 1250.5.\n\
             2 cells with a formula would then show another value: Data!J3 4731.5 → 6980; Data!C4 2501 → 4000.",
        ),
        (
            json!({"cmd": "calc_insert_rows", "sheet": "Data", "at": 3, "count": 1}),
            "Insert 1 row in Data, at row 3.\nChange the table Deposit_Summary: 2 → 3 rows.\nChange the table Loans: 3 → 4 rows.",
        ),
        (
            json!({"cmd": "calc_delete_rows", "sheet": "Data", "at": 2, "count": 1}),
            "Delete what is in 7 filled cells there.",
        ),
        (
            json!({"cmd": "calc_rename_table", "table": "Deposit_Summary", "name": "Deposits"}),
            "Rename the table Deposit_Summary to Deposits.",
        ),
        (
            json!({"cmd": "calc_rename_sheet", "sheet": "Data", "name": "Numbers"}),
            "Rename the sheet Data to Numbers.",
        ),
        (
            json!({"cmd": "calc_delete_sheet", "sheet": "Data"}),
            "Delete the sheet Data, with all that is on it: the tables Deposit_Summary and Loans.",
        ),
        (
            json!({"cmd": "calc_set_size", "sheet": "Data", "columns": true, "from": 1, "to": 1, "size": 90.0}),
            "In Calc: Column width.",
        ),
        (
            json!({"cmd": "calc_define_name", "name": "Second", "refers_to": "Data!C3"}),
            "Give Data!C3 the name Second.",
        ),
        (
            json!({"cmd": "chart_save", "spec": {"kind": "bar", "title": "Two", "categories": ["A"],
                "series": [{"name": "Amount", "values": [980]}]}}),
            "Make a bar chart, \"Two\".",
        ),
        (
            json!({"cmd": "set_report_look", "look": {"body_size_pt": 12}}),
            "Change the look of the report: typography body size pt: 10.5 → 12.0.",
        ),
        (
            json!({"cmd": "add_document", "title": "Quarterly", "group": "Quarters"}),
            "Add the document \"Quarterly\" to the group \"Quarters\".",
        ),
        (
            json!({"cmd": "add_group", "name": "Yearly"}),
            "then Yearly (empty).",
        ),
        (
            edit(json!({"op": "set_title", "title": "New title"})),
            "Change the report's own settings: title: \"Loan report\" → \"New title\".",
        ),
        (
            json!({"cmd": "undo"}),
            "Take back \"Add the results\".\nTake out the section \"Results\" (results).",
        ),
        (
            json!({"cmd": "new_document", "discard_unsaved": true}),
            "\"Loan report\" has changes that aren't saved: they would be lost.",
        ),
    ] {
        let told = would(&mut a, &req);
        assert!(told.contains(said), "{req}:\n{told}");
    }
}

/// The preview is the command itself, so it refuses the same, in the same
/// words, and what it says comes true.
#[test]
fn a_dry_run_refuses_what_the_command_refuses() {
    let mut a = sample(Grants::default());
    for req in [
        json!({"cmd": "insert", "kind": "table", "table": "Deposits"}),
        json!({"cmd": "insert", "kind": "page_break", "table": "Loans"}),
        json!({"cmd": "add_text", "after": "nowhere", "text": "Hello"}),
        json!({"cmd": "add_text", "text": "{Nothing}"}),
        json!({"cmd": "calc_set_cell", "sheet": "Dat", "row": 1, "col": 1, "input": "1"}),
        json!({"cmd": "new_document"}),
        json!({"cmd": "save"}),
        json!({"cmd": "open_document", "discard_unsaved": true, "file": "/no/such/file.dgd"}),
        json!({"cmd": "protect", "passphrase": "x"}),
    ] {
        let before = all(&mut a);
        let said = answer(&mut a, &dry(&req));
        assert_eq!(said["kind"], "error", "{req}: {said}");
        assert_eq!(all(&mut a), before, "{req}");
        assert_eq!(answer(&mut a, &req), said, "{req}");
    }
    let said = answer(&mut a, &json!({"cmd": "outline", "dry_run": true}));
    assert_eq!(
        said["message"],
        "outline only looks, so it doesn't take \"dry_run\""
    );
    let said = answer(&mut a, &json!({"cmd": "undo", "dry_run": "yes"}));
    assert_eq!(
        said["message"],
        "invalid request: \"dry_run\" is true or false"
    );
}

/// Undo and redo are as they were, and still work after a dry run of them.
#[test]
fn the_steps_of_undo_stay() {
    let mut a = sample(Grants::default());
    let start = run(&mut a, &json!({"cmd": "document"}))["document"].clone();
    run(
        &mut a,
        &json!({"cmd": "calc_set_cell", "sheet": "Data", "row": 2, "col": 3, "input": "2000"}),
    );
    run(&mut a, &json!({"cmd": "add_text", "text": "Hello"}));
    let end = run(&mut a, &json!({"cmd": "document"}))["document"].clone();
    assert!(would(&mut a, &json!({"cmd": "undo"})).starts_with("Take back \"Add text\"."));
    run(&mut a, &json!({"cmd": "undo"}));
    let told = would(&mut a, &json!({"cmd": "undo"}));
    assert!(
        told.contains("Put 1250.5 in Data!C2, in place of 2000."),
        "{told}"
    );
    // A dry run of a change doesn't take away what can be redone.
    would(&mut a, &json!({"cmd": "add_text", "text": "Not this"}));
    assert!(would(&mut a, &json!({"cmd": "redo"})).starts_with("Make again \"Add text\"."));
    run(&mut a, &json!({"cmd": "undo"}));
    assert_eq!(run(&mut a, &json!({"cmd": "document"}))["document"], start);
    run(&mut a, &json!({"cmd": "redo"}));
    run(&mut a, &json!({"cmd": "redo"}));
    assert_eq!(run(&mut a, &json!({"cmd": "document"}))["document"], end);
}

#[test]
fn a_typed_figure_is_warned_of_ahead() {
    let mut a = sample(Grants::default());
    let req = json!({"cmd": "add_text", "under": "h-loans", "text": "Loans grew 42%."});
    let ahead = run(&mut a, &dry(&req));
    let said = ahead["warning"].as_str().unwrap();
    assert!(said.contains("42%"), "{said}");
    // The dry run typed nothing, so the command is warned of it as well.
    assert_eq!(run(&mut a, &req)["warning"], ahead["warning"]);
}

/// Nothing is written: not the report, nor an export, nor over a file.
#[test]
fn files_are_named_and_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let mut grants = Grants::default();
    grants.add(dir.path(), Level::Edit).unwrap();
    grants.add(dir.path(), Level::Export).unwrap();
    let mut a = sample(grants);
    let files = || std::fs::read_dir(dir.path()).unwrap().count();
    let path = |name: &str| dir.path().join(name).display().to_string();

    let save = json!({"cmd": "save_as", "file": path("loans.dgd")});
    assert_eq!(
        would(&mut a, &save),
        "Save the report \"Loan report\" to a new file, loans.dgd."
    );
    let pdf = json!({"cmd": "export_pdf", "preset": "digital", "file": path("loans.pdf")});
    assert_eq!(
        would(&mut a, &pdf),
        "Write a PDF of \"Loan report\" to a new file, loans.pdf."
    );
    let branch = json!({"cmd": "set_document_setting", "name": "Branch", "value": {"type": "text", "value": "All"}});
    run(&mut a, &branch);
    let word = json!({"cmd": "export_docx", "file": path("l.docx"), "merge": {"table": "Loans"}});
    assert!(would(&mut a, &word).contains("for each row of Loans"));
    assert_eq!(files(), 0);

    run(&mut a, &save);
    let bytes = std::fs::read(path("loans.dgd")).unwrap();
    run(&mut a, &json!({"cmd": "add_text", "text": "More"}));
    let again = would(&mut a, &json!({"cmd": "save"}));
    assert_eq!(
        again,
        "Save the report \"Loan report\" to loans.dgd, in place of the file that is there."
    );
    assert_eq!(std::fs::read(path("loans.dgd")).unwrap(), bytes);
    // Still unsaved.
    let open = json!({"cmd": "open_document", "file": path("loans.dgd"), "discard_unsaved": true});
    assert_eq!(
        would(&mut a, &open),
        "Open \"Loan report\" (loans.dgd) in place of \"Loan report\".\n\
         \"Loan report\" has changes that aren't saved: they would be lost."
    );
    assert_eq!(files(), 1);
}

/// Rule 6 for all: every command that does something takes `dry_run`, one to
/// come too, and those that only look don't.
#[test]
fn every_command_that_does_something_has_one() {
    for c in command_schemas() {
        let does = !matches!(
            c.policy,
            Policy::Read | Policy::OpenToRead | Policy::PeopleOnly(_)
        );
        let field = &c.input_schema["properties"]["dry_run"];
        assert_eq!(field["type"] == "boolean", does, "{}", c.name);
    }
}

/// Each example of the command reference, first as a dry run: it changes
/// nothing, and is refused only when the command is.
#[test]
fn the_examples_run_dry() {
    for c in command_schemas()
        .iter()
        .filter(|c| c.policy.takes_dry_run())
    {
        let Some(example) = c.example else { continue };
        let mut a = sample(Grants::default());
        let req: Value = serde_json::from_str(example).unwrap();
        let before = all(&mut a);
        let said = answer(&mut a, &dry(&req));
        assert_eq!(all(&mut a), before, "{}", c.name);
        let done = answer(&mut a, &req);
        assert_eq!(
            said["kind"] == "error",
            done["kind"] == "error",
            "{said}\n{done}"
        );
    }
}
