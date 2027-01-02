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
    // The engine refuses a query that leaves a parameter unused.
    for i in 1..=c.params.len() {
        assert!(
            c.sql.contains(&format!("${i}")),
            "${i} is unused: {}",
            c.sql
        );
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
        json!({"kind": "running_total", "field": "Region"}),
        json!({"kind": "running_total", "field": "Branch"}),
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
    for totals in ["grand", "subtotals"] {
        let (p, _) = compiled(&pivot(
            json!({"kind": "running_total", "field": "Month"}),
            totals,
        ));
        assert!(
            p.contains("coalesce(\"__dg_v0\", 0) + coalesce(\"__dg_v1\", 0)"),
            "{p}"
        );
    }
    assert!(!p.contains("Jan'"), "items are parameters: {p}");
    assert_eq!(params.len(), 2, "Jan and Feb; the item is one of them");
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
            json!({"kind": "running_total", "field": "Branch"}),
            "SHOW RUNNING TOTAL IN Branch",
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

#[test]
fn a_running_total_goes_along_a_field_and_adds_up() {
    let along = |field: &str| json!({"kind": "running_total", "field": field});
    let e = queries(&group(along("Month"), "none")).unwrap_err();
    assert!(e.contains("goes along a row field"), "{e}");
    let mut steps = group(along("Branch"), "none");
    steps[0]["aggregates"][1]["function"] = json!("average");
    let e = queries(&steps).unwrap_err();
    assert!(e.contains("a sum or a count"), "{e}");
}

fn summaries(functions: &[&str]) -> serde_json::Value {
    let each = functions
        .iter()
        .map(|f| json!({"name": f, "function": f, "column": "Amount"}));
    json!({"op": "group", "by": ["Region"], "totals": "grand", "aggregates": each.collect::<Vec<_>>()})
}

#[test]
fn the_new_summaries_compile_and_are_written_as_text() {
    let all = ["standard_deviation", "variance", "product", "first", "last"];
    let steps = json!([summaries(&all)]);
    let (sql, _) = compiled(&steps);
    for part in [
        "stddev_samp(",
        "var_samp(",
        "product(",
        "arg_min(\"Amount\", \"__dg_row\")",
        "arg_max(\"Amount\", \"__dg_row\")",
        "row_number() OVER () AS \"__dg_row\"",
    ] {
        assert!(sql.contains(part), "{part}: {sql}");
    }
    let q = queries(&steps).unwrap();
    let steps = &q.pipeline(&Id::new("p").unwrap()).unwrap().steps;
    let text = steps_to_text(steps, &[], &[]).unwrap();
    for word in ["STDDEV(", "VARIANCE(", "PRODUCT(", "FIRST(", "LAST("] {
        assert!(text.contains(word), "{text}");
    }
    let back = steps_from_text(&text, &[], &Limits::default()).unwrap();
    assert_eq!(&back.steps, steps);
    // Both steps, with totals and with shares.
    for totals in ["none", "grand", "subtotals"] {
        for f in all {
            let share = json!({"kind": "share_of_parent_total"});
            let mut g = group(share.clone(), totals);
            g[0]["aggregates"][0]["function"] = json!(f);
            g[0]["aggregates"][1]["function"] = json!(f);
            compiled(&g);
            let mut p = pivot(share, totals);
            p[0]["function"] = json!(f);
            compiled(&p);
            p[0].as_object_mut().unwrap().remove("show");
            compiled(&p);
        }
    }
}

#[test]
fn first_and_last_go_by_the_order_of_the_rows() {
    // Only they number the rows.
    let (sql, _) = compiled(&json!([summaries(&["sum", "product"])]));
    assert!(!sql.contains("__dg_row"), "{sql}");
    // A sort before them is what counts, rows alike in it as they were.
    let (sql, _) = compiled(&json!([
        {"op": "sort", "by": [{"column": "Amount", "descending": true}]},
        summaries(&["first"]),
        {"op": "sort", "by": [{"column": "Region"}]}
    ]));
    assert!(
        sql.contains("row_number() OVER (ORDER BY \"Amount\" DESC NULLS LAST, \"__dg_row\")"),
        "{sql}"
    );
    assert!(sql.contains("ORDER BY \"Region\" ASC NULLS LAST)"), "{sql}");
    // So is one in the view that the pivot table reads.
    let v = json!({
        "version": 1,
        "sources": [{"id": "a", "display_name": "A", "kind": {"type": "clipboard"}}],
        "pipelines": [
            {"id": "v", "input": {"source": "a"},
             "steps": [{"op": "sort", "by": [{"column": "Month"}]}]},
            {"id": "p", "input": {"pipeline": "v"}, "steps": [summaries(&["last"])]}
        ]
    });
    let q = DataQueries::from_json(v.to_string().as_bytes(), &Limits::default()).unwrap();
    let sql = compile(&q, &Id::new("p").unwrap(), &Limits::default())
        .unwrap()
        .sql;
    assert!(
        sql.contains("row_number() OVER (ORDER BY \"Month\" ASC NULLS LAST, \"__dg_row\")"),
        "{sql}"
    );
    // The view itself is read as before.
    let sql = compile(&q, &Id::new("v").unwrap(), &Limits::default())
        .unwrap()
        .sql;
    assert!(!sql.contains("__dg_row"), "{sql}");
}
