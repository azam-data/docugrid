//! Phase 18: values shown as shares, differences and ranks are worked out in
//! the same query, from the rows; steps without them give the same SQL as before.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use docugrid_pipeline::steptext::{steps_from_text, steps_to_text};
use docugrid_pipeline::{DataQueries, Id, Limits, Step, compile};
use serde_json::json;

fn queries(steps: &serde_json::Value) -> Result<DataQueries, String> {
    let v = json!({
        "version": 1,
        "sources": [{"id": "a", "display_name": "A", "kind": {"type": "clipboard"}}],
        "pipelines": [{"id": "p", "input": {"source": "a"}, "steps": steps}]
    });
    DataQueries::from_json(v.to_string().as_bytes(), &Limits::default()).map_err(|e| e.to_string())
}

fn compiled(steps: &serde_json::Value) -> (String, Vec<docugrid_pipeline::Value>) {
    let q = queries(steps).expect("valid");
    let c = compile(&q, &Id::new("p").unwrap(), &Limits::default()).unwrap();
    // DG_SHOW_SQL=dir writes each query out, to be tried in a database.
    if let Ok(dir) = std::env::var("DG_SHOW_SQL") {
        let n = std::fs::read_dir(&dir).map_or(0, Iterator::count);
        let params = serde_json::to_string(&c.params).unwrap();
        std::fs::write(format!("{dir}/q{n}.sql"), format!("{}\n{params}\n", c.sql)).unwrap();
    }
    (c.sql, c.params)
}

fn group(show: serde_json::Value, totals: &str) -> serde_json::Value {
    json!([{"op": "group", "by": ["Region", "Branch"], "totals": totals, "aggregates": [
        {"name": "Sum", "function": "sum", "column": "Amount"},
        {"name": "Shown", "function": "sum", "column": "Amount", "show": show}
    ]}])
}

fn pivot(show: serde_json::Value, totals: &str) -> serde_json::Value {
    json!([{"op": "pivot", "rows": ["Region", "Branch"], "pivot_column": "Month",
        "values": [{"value": "Jan", "as": "Jan"}, {"value": "Feb", "as": "Feb"}],
        "function": "sum", "column": "Amount", "totals": totals, "total_names": ["Total"],
        "show": show}])
}

#[test]
fn every_kind_compiles_for_both_steps() {
    let kinds = [
        json!({"kind": "share_of_grand_total"}),
        json!({"kind": "share_of_row_total"}),
        json!({"kind": "share_of_column_total"}),
        json!({"kind": "share_of_parent_total"}),
        json!({"kind": "difference_from", "field": "Region", "item": "East"}),
        json!({"kind": "percent_difference_from", "field": "Branch", "item": "Gulshan"}),
        json!({"kind": "rank"}),
        json!({"kind": "rank", "smallest_first": true}),
    ];
    for kind in &kinds {
        for totals in ["none", "grand", "subtotals"] {
            let (g, _) = compiled(&group(kind.clone(), totals));
            assert!(g.contains("GROUPING SETS"), "{g}");
            let (p, _) = compiled(&pivot(kind.clone(), totals));
            assert!(p.contains("\"__dg_t0\""), "{p}");
        }
    }
    let (p, params) = compiled(&pivot(
        json!({"kind": "difference_from", "field": "Month", "item": "Jan"}),
        "grand",
    ));
    assert!(!p.contains("Jan'"), "items are parameters: {p}");
    assert!(params.len() >= 2);
}

#[test]
fn without_show_the_sql_is_as_before() {
    let (g, _) = compiled(&json!([{"op": "group", "by": ["Region"], "totals": "grand",
        "aggregates": [{"name": "S", "function": "sum", "column": "Amount"}]}]));
    assert!(!g.contains("__dg_"), "{g}");
}

#[test]
fn a_difference_names_a_field_and_an_item_that_are_there() {
    let bad = |steps: serde_json::Value| queries(&steps).unwrap_err();
    let e = bad(group(
        json!({"kind": "difference_from", "field": "Month", "item": "Jan"}),
        "none",
    ));
    assert!(e.contains("row field"), "{e}");
    let e = bad(pivot(
        json!({"kind": "difference_from", "field": "Month", "item": "Mar"}),
        "none",
    ));
    assert!(e.contains("none of the values"), "{e}");
}

#[test]
fn shown_values_are_written_as_text_and_read_back() {
    let steps = pivot(
        json!({"kind": "percent_difference_from", "field": "Month", "item": "Jan"}),
        "subtotals",
    );
    let q = queries(&steps).unwrap();
    let steps = &q.pipeline(&Id::new("p").unwrap()).unwrap().steps;
    let text = steps_to_text(steps, &[], &[]).unwrap();
    assert!(
        text.contains("SHOW PERCENT DIFFERENCE FROM \"Month\" = 'Jan'"),
        "{text}"
    );
    let back = steps_from_text(&text, &[], &Limits::default())
        .unwrap()
        .steps;
    assert_eq!(&back, steps);
    for (show, words) in [
        (
            json!({"kind": "share_of_parent_total"}),
            "SHOW SHARE OF PARENT TOTAL",
        ),
        (
            json!({"kind": "rank", "smallest_first": true}),
            "SHOW RANK SMALLEST FIRST",
        ),
        (
            json!({"kind": "difference_from", "field": "Branch", "item": "9"}),
            "SHOW DIFFERENCE FROM Branch = '9'",
        ),
    ] {
        let q = queries(&group(show, "grand")).unwrap();
        let steps: &Vec<Step> = &q.pipeline(&Id::new("p").unwrap()).unwrap().steps;
        let text = steps_to_text(steps, &[], &[]).unwrap();
        assert!(text.contains(words), "{text}");
        let back = steps_from_text(&text, &[], &Limits::default())
            .unwrap()
            .steps;
        assert_eq!(&back, steps);
    }
}
