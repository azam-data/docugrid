//! Phase 18: the order of a pivot table's rows, and which are kept: by the
//! calendar, by ranges, by a summary; the top or bottom few; a test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use docugrid_pipeline::steptext::{steps_from_text, steps_to_text};
use docugrid_pipeline::{DataQueries, Id, Limits, compile};
use serde_json::{Value, json};

fn queries(steps: &Value) -> Result<DataQueries, String> {
    let v = json!({
        "version": 1,
        "sources": [{"id": "a", "display_name": "A", "kind": {"type": "clipboard"}}],
        "pipelines": [{"id": "p", "input": {"source": "a"}, "steps": steps}]
    });
    DataQueries::from_json(v.to_string().as_bytes(), &Limits::default()).map_err(|e| e.to_string())
}

fn compiled(steps: &Value) -> String {
    let q = queries(steps).expect("valid");
    let c = compile(&q, &Id::new("p").unwrap(), &Limits::default()).unwrap();
    // DG_SHOW_SQL=dir writes each query out, to be tried in a database.
    if let Ok(dir) = std::env::var("DG_SHOW_SQL") {
        let n = std::fs::read_dir(&dir).map_or(0, Iterator::count);
        let params = serde_json::to_string(&c.params).unwrap();
        std::fs::write(
            format!("{dir}/q{n}.sql"),
            format!("-- {steps}\n{}\n{params}\n", c.sql),
        )
        .unwrap();
    }
    c.sql
}

/// A Group step and a Pivot step on the same rows, arranged so.
fn both(rows: &[&str], totals: &str, arrange: &Value) -> [Value; 2] {
    let running = json!({"kind": "running_total", "field": rows[0]});
    [
        json!([{"op": "group", "by": rows, "totals": totals, "arrange": arrange, "aggregates": [
            {"name": "Sum", "function": "sum", "column": "Amount"},
            {"name": "Share", "function": "sum", "column": "Amount",
                "show": {"kind": "share_of_grand_total"}},
            {"name": "So far", "function": "sum", "column": "Amount", "show": running}]}]),
        json!([{"op": "pivot", "rows": rows, "pivot_column": "Kind",
            "values": [{"value": "a", "as": "a"}, {"value": "b", "as": "b"}],
            "function": "sum", "column": "Amount", "totals": totals, "arrange": arrange,
            "total_names": ["Total"]}]),
    ]
}

#[test]
fn every_order_and_test_compiles_and_reads_back() {
    let ways = [
        json!({"order": [{"field": "Month", "by": "calendar"}]}),
        json!({"order": [{"field": "Month", "by": "calendar", "descending": true}]}),
        json!({"order": [{"field": "Month", "by": "label"}]}),
        json!({"order": [{"field": "Month", "by": "ranges"}]}),
        json!({"order": [{"field": "Month", "by": {"summary": 1}, "descending": true},
            {"field": "Region", "by": {"summary": 1}}]}),
        json!({"keep": [{"field": "Month", "summary": 1, "test": {"top": 1}}]}),
        json!({"keep": [{"field": "Region", "summary": 1, "test": {"bottom": 1}}]}),
        json!({"keep": [{"field": "Month", "summary": 1, "test": {"is": {"op": "gt", "value": 25.0}}}]}),
        json!({"order": [{"field": "Month", "by": "calendar"}],
            "keep": [{"field": "Month", "summary": 1, "test": {"between": {"from": 10.0, "to": 20.5}}},
                {"field": "Region", "summary": 1, "test": {"top": 3}}]}),
    ];
    for way in &ways {
        for totals in ["none", "grand", "subtotals"] {
            for steps in both(&["Region", "Month"], totals, way) {
                let sql = compiled(&steps);
                assert!(sql.contains("ORDER BY"), "{sql}");
                let q = queries(&steps).unwrap();
                let steps = &q.pipeline(&Id::new("p").unwrap()).unwrap().steps;
                let text = steps_to_text(steps, &[], &[]).unwrap();
                let back = steps_from_text(&text, &[], &Limits::default());
                assert_eq!(&back.expect(&text).steps, steps, "{text}");
            }
        }
    }
    let months = both(&["Month"], "grand", &ways[0]);
    compiled(&months[0]);
    compiled(&months[1]);
}

#[test]
fn a_field_or_summary_that_is_not_there_is_refused() {
    for (arrange, said) in [
        (json!({"order": [{"field": "Kind"}]}), "only row fields"),
        (
            json!({"order": [{"field": "Month", "by": {"summary": 9}}]}),
            "there is no summary 9",
        ),
        (
            json!({"order": [{"field": "Month"}, {"field": "month"}]}),
            "appears twice",
        ),
        (
            json!({"keep": [{"field": "Month", "summary": 1, "test": {"top": 0}}]}),
            "keep 1 to",
        ),
        (
            json!({"keep": [{"field": "Month", "summary": 1, "test": {"between": {"from": 2.0, "to": 1.0}}}]}),
            "from the smaller",
        ),
    ] {
        for steps in both(&["Month"], "none", &arrange) {
            let e = queries(&steps).unwrap_err();
            assert!(e.contains(said), "{arrange}: {e}");
        }
    }
}

#[test]
fn dates_and_numbers_are_put_in_weeks_and_ranges() {
    let call = |f: &str, more: &[Value]| {
        let mut args = vec![json!({"kind": "column", "name": "Amount"})];
        args.extend_from_slice(more);
        json!([{"op": "calculated_column", "name": "New",
            "expr": {"kind": "call", "function": f, "args": args}}])
    };
    let literal = |v: Value| json!({"kind": "literal", "value": v});
    assert!(compiled(&call("week_start", &[])).contains("dayofweek("));
    let sql = compiled(&call("number_range", &[literal(json!(100))]));
    assert!(sql.contains("format('{:,}'"), "{sql}");
    let sql = compiled(&call("number_range", &[literal(json!(0.25))]));
    assert!(sql.contains("DECIMAL(18, 2)"), "{sql}");
    for size in [json!(0), json!(-5), json!("a")] {
        let e = queries(&call("number_range", &[literal(size)])).unwrap_err();
        assert!(e.contains("above 0"), "{e}");
    }
}
