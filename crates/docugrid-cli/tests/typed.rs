//! The warning when an agent types a figure itself (rule 5), through `dgd`'s
//! own way in, on the sample report of `docs/samples/gaps-4-9-outline.jsonl`:
//! a table Loans (1,250.5, 980 and 2,501), the total 4,731.5, the named cell
//! FirstLoan, and a chart of 1,250.5 and 980.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use docugrid_cli::{Agent, Grants};
use docugrid_core::SessionConfig;
use serde_json::{Value, json};

const SAMPLE: &str = include_str!("../../../docs/samples/gaps-4-9-outline.jsonl");

fn run(a: &mut Agent, req: &Value) -> Value {
    let answer: Value = serde_json::from_str(&a.run_line(&req.to_string())).unwrap();
    assert_ne!(answer["kind"], "error", "{req}: {answer}");
    answer
}

/// The sample report; making it warns of nothing.
fn sample() -> Agent {
    let config = SessionConfig {
        layout_in_app: Some(docugrid_core::layout_in_app()),
        crash_guard: false,
        ..SessionConfig::default()
    };
    let mut a = Agent::new(Grants::default(), config).unwrap();
    for line in SAMPLE.lines() {
        let req: Value = serde_json::from_str(line).unwrap();
        if req["cmd"] != "save_as" && req["cmd"] != "outline" {
            assert_eq!(warning(&mut a, &req), "", "{req}");
        }
    }
    a
}

fn warning(a: &mut Agent, req: &Value) -> String {
    let answer = run(a, req);
    answer["warning"].as_str().unwrap_or_default().to_owned()
}

fn paragraph(id: &str, text: &str) -> Value {
    json!({"id": id, "content": {"type": "paragraph", "inlines": [{"type": "text", "text": text}]}})
}

/// `edit` with one command.
fn edit(command: &Value) -> Value {
    json!({"cmd": "edit", "label": "Change", "commands": [command]})
}

#[test]
fn a_typed_figure_is_warned_of_and_stays() {
    let mut a = sample();
    let req =
        json!({"cmd": "add_text", "under": "h-loans", "text": "Loans grew 42% to Tk 9,900 crore."});
    let answer = run(&mut a, &req);
    assert_eq!(answer["kind"], "text_changed");
    let said = answer["warning"].as_str().unwrap();
    assert!(said.contains("42%, Tk 9,900 crore."), "{said}");
    // The way to do it, with a name that is there.
    assert!(said.contains("{FirstLoan}"), "{said}");
    assert!(
        run(&mut a, &json!({"cmd": "document"}))
            .to_string()
            .contains("grew 42%")
    );
    // Once is enough: the same figure again is no news.
    let req = json!({"cmd": "add_text", "text": "That is 42 percent."});
    assert_eq!(warning(&mut a, &req), "");
}

#[test]
fn every_way_to_put_words_in_is_covered() {
    for req in [
        json!({"cmd": "insert", "kind": "table", "table": "Loans", "caption": "Up 42%"}),
        json!({"cmd": "insert", "kind": "key_figure", "text": "42%\nGrowth"}),
        json!({"cmd": "paste", "html": "<p>Up <b>42</b>%</p>"}),
        json!({"cmd": "paste", "text": "Up 42%"}),
        json!({"cmd": "replace", "text": "first loan", "with": "42% loan"}),
        json!({"cmd": "add_sidebar", "after": "p-loans", "blocks": [paragraph("s-1", "Up 42%")]}),
        json!({"cmd": "set_running", "master_page": "report-body", "part": "header",
            "running": {"start": [{"type": "text", "text": "Up 42%"}], "center": [], "end": []}}),
        json!({"cmd": "add_document", "title": "Up 42%", "group": "Monthly"}),
        edit(&json!({"op": "replace_block", "block": paragraph("p-loans", "Up 42%")})),
        edit(&json!({"op": "set_title", "title": "Up 42%"})),
        edit(
            &json!({"op": "save_text", "text": {"name": "Growth", "blocks": [paragraph("x-1", "Up 42%")]}}),
        ),
        json!({"cmd": "chart_save", "spec": {"kind": "bar", "title": "Up 42%", "categories": ["Dhaka"],
            "series": [{"name": "Amount", "values": [980]}]}}),
    ] {
        let mut a = sample();
        let line = req.to_string();
        let answer: Value = serde_json::from_str(&a.run_line(&line)).unwrap();
        assert_ne!(answer["kind"], "error", "{req}: {answer}");
        let said = answer["warning"].as_str().unwrap_or_default();
        assert!(said.contains("42%"), "{req}: {said}");
    }
}

#[test]
fn what_the_data_has_and_what_was_there_is_no_typed_figure() {
    let mut a = sample();
    for req in [
        // Live values, and figures as the tables have them.
        json!({"cmd": "add_text", "text": "The first loan is {FirstLoan} taka."}),
        json!({"cmd": "add_text", "text": "Dhaka has 1,250.5, Khulna 980 and all 4,731.5 or 4,732."}),
        // Ordinary numbers.
        json!({"cmd": "add_text", "kind": "heading_2", "text": "3.2 Results of 31 December 2026"}),
        json!({"cmd": "add_text", "text": "Table 12 has the 2 branches over 90 days."}),
        // A table that comes in with its figures: they are data now.
        json!({"cmd": "paste", "html": "<p>Rent was 777.</p><table><tr><th>Cost<th>Sum<tr><td>Rent<td>777</table>"}),
        json!({"cmd": "calc_set_cell", "sheet": "Data", "row": 20, "col": 1, "input": "613"}),
        json!({"cmd": "add_text", "text": "We counted 613."}),
        // Formatting and moving type nothing.
        json!({"cmd": "format_text", "blocks": ["p-loans"], "words": "first loan", "bold": true}),
        json!({"cmd": "chart_save", "spec": {"kind": "bar", "categories": ["Dhaka"],
            "series": [{"name": "Amount", "values": [1250.5]}]}}),
    ] {
        assert_eq!(warning(&mut a, &req), "", "{req}");
    }
    // A setting's number counts as data too.
    let set = json!({"cmd": "set_document_setting", "name": "Target", "value": {"type": "number", "value": 555}});
    assert_eq!(warning(&mut a, &set), "");
    let req = json!({"cmd": "add_text", "text": "The target is 555."});
    assert_eq!(warning(&mut a, &req), "");
}

#[test]
fn undo_and_redo_say_nothing() {
    let mut a = sample();
    let req = json!({"cmd": "add_text", "text": "Up 42%"});
    assert_ne!(warning(&mut a, &req), "");
    assert_eq!(warning(&mut a, &json!({"cmd": "undo"})), "");
    assert_eq!(warning(&mut a, &json!({"cmd": "redo"})), "");
}

#[test]
fn made_up_chart_values_are_warned_of() {
    let mut a = sample();
    let spec = json!({"kind": "bar", "name": "Growth", "categories": ["A", "B", "C"],
        "series": [{"name": "Up", "values": [3, 980, 61.5]}]});
    let said = warning(&mut a, &json!({"cmd": "chart_save", "spec": spec}));
    assert!(said.contains("the chart Growth"), "{said}");
    assert!(said.contains(": 3, 61.5."), "{said}");
    assert!(said.contains("chart_from_table"), "{said}");
    // From the table, with its binding, it follows the data.
    let made = json!({"cmd": "chart_from_table", "table": "Loans", "kind": "bar",
        "category_column": "Branch", "series_columns": [{"column": "Amount"}]});
    let made = run(&mut a, &made);
    let save = json!({"cmd": "chart_save", "spec": made["spec"], "binding": {"table": "Loans",
        "category_column": "Branch", "series_columns": ["Amount"]}});
    assert_eq!(warning(&mut a, &save), "");
}

#[test]
fn a_number_typed_over_a_formula_is_warned_of() {
    let mut a = sample();
    let set = |input: &str| json!({"cmd": "calc_set_cell", "sheet": "Data", "row": 4, "col": 3, "input": input});
    assert_eq!(warning(&mut a, &set("=C2*3")), "");
    let said = warning(&mut a, &set("3751.5"));
    assert!(said.contains("Data!C4"), "{said}");
    assert_eq!(warning(&mut a, &set("3752")), "");
    let rows = json!({"cmd": "calc_set_cells", "sheet": "Data", "top": 2, "left": 9, "rows": [["Current", "400"], ["Term", "9"]]});
    let said = warning(&mut a, &rows);
    assert!(said.contains("Data!J3"), "{said}");
}

#[test]
fn the_agent_log_says_how_many_and_the_app_s_own_way_in_says_nothing() {
    let mut a = sample();
    run(
        &mut a,
        &json!({"cmd": "add_text", "text": "Up 42% and 1,300"}),
    );
    run(
        &mut a,
        &edit(&json!({"op": "set_title", "title": "Up 43%"})),
    );
    let log = run(&mut a, &json!({"cmd": "agent_log"})).to_string();
    assert!(log.contains("2 figures typed by hand"), "{log}");
    assert!(log.contains("1 figure typed by hand: Change"), "{log}");
    assert!(!log.contains("42%") && !log.contains("1,300"), "{log}");
    // What the window sends goes to the session itself.
    let line = json!({"cmd": "add_text", "text": "Up 77%"}).to_string();
    let answer = a.session_mut().call(&line);
    assert!(!answer.contains("warning"), "{answer}");
}
