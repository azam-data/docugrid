//! Phase 4b part 3 steps: every user value is a bound parameter, never SQL
//! text, whatever it holds.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use docugrid_pipeline::{DataQueries, Id, Limits, compile};
use proptest::prelude::*;
use serde_json::json;

fn queries(steps: serde_json::Value) -> Result<DataQueries, String> {
    let v = json!({
        "version": 1,
        "sources": [
            {"id": "a", "display_name": "A", "kind": {"type": "clipboard"}},
            {"id": "t", "display_name": "Calc: Sales", "kind": {"type": "calc_table", "table": "Sales"}}
        ],
        "pipelines": [{"id": "p", "input": {"source": "a"}, "steps": steps}]
    });
    DataQueries::from_json(v.to_string().as_bytes(), &Limits::default()).map_err(|e| e.to_string())
}

fn sql(steps: serde_json::Value) -> String {
    let q = queries(steps).expect("valid");
    compile(&q, &Id::new("p").unwrap(), &Limits::default())
        .unwrap()
        .sql
}

proptest! {
    #[test]
    fn values_never_reach_the_sql(text in "[^\u{0}]{0,40}") {
        let v = format!("ZQX{text}");
        let sep: String = format!("ZQX{}", text.chars().take(10).collect::<String>());
        let s = sql(json!([
            {"op": "split_column", "column": "c", "separator": sep, "into": ["x", "y"]},
            {"op": "replace_values", "columns": ["c"], "find": v, "replace": v},
            {"op": "filter", "condition": {"kind": "text", "expr": {"kind": "column", "name": "c"},
                "op": "matches_pattern", "text": v}},
            {"op": "calculated_column", "name": "e", "expr": {"kind": "call", "function": "extract_pattern",
                "args": [{"kind": "column", "name": "c"}, {"kind": "literal", "value": v}]}},
            {"op": "append", "right": {"source": "t"}},
            {"op": "unpivot", "columns": ["x", "y"], "name": "n", "value": "v"},
            {"op": "change_type", "columns": ["v"], "to": "number"},
            {"op": "fill_down", "columns": ["v"]},
            {"op": "window", "name": "w", "function": "running_total", "column": "v",
                "partition_by": ["n"], "order_by": [{"column": "v"}]},
            {"op": "group", "by": ["n"], "totals": "subtotals",
                "aggregates": [{"name": "s", "function": "sum", "column": "v"}]}
        ]));
        prop_assert!(!s.contains("ZQX"), "{s}");
        prop_assert!(s.starts_with("WITH "));
        prop_assert_eq!(s.matches(';').count(), 0);
    }

    #[test]
    fn hostile_column_names_stay_quoted(name in "[^\u{0}]{1,30}") {
        if let Ok(q) = queries(json!([
            {"op": "unpivot", "columns": [name], "name": "n", "value": "v"},
            {"op": "window", "name": "r", "function": "rank", "order_by": [{"column": "v", "descending": true}]}
        ])) {
            let s = compile(&q, &Id::new("p").unwrap(), &Limits::default()).unwrap().sql;
            let quoted = format!("\"{}\"", name.replace('"', "\"\""));
            prop_assert!(s.contains(&quoted), "{s}");
        }
    }
}

#[test]
fn bad_new_steps_are_refused() {
    for steps in [
        json!([{"op": "split_column", "column": "c", "separator": "", "into": ["x", "y"]}]),
        json!([{"op": "split_column", "column": "c", "separator": ",", "into": ["x"]}]),
        json!([{"op": "window", "name": "w", "function": "running_total", "column": "v"}]),
        json!([{"op": "window", "name": "w", "function": "percent_of_total"}]),
        json!([{"op": "unpivot", "columns": [], "name": "n", "value": "v"}]),
        json!([{"op": "unpivot", "columns": ["a"], "name": "n", "value": "N"}]),
        json!([{"op": "calculated_column", "name": "e", "expr": {"kind": "call", "function": "extract_pattern",
            "args": [{"kind": "column", "name": "c"}, {"kind": "column", "name": "d"}]}}]),
        json!([{"op": "change_type", "columns": ["a"], "to": "sql"}]),
        // A pivot summary needs one name per value, and names stay unique.
        json!([{"op": "pivot", "rows": [], "pivot_column": "k", "values": [{"value": "x", "as": "x"}],
            "function": "count", "measures": [{"function": "sum", "column": "v", "names": []}]}]),
        json!([{"op": "pivot", "rows": [], "pivot_column": "k", "values": [{"value": "x", "as": "x"}],
            "function": "count", "measures": [{"function": "sum", "column": "v", "names": ["X"]}]}]),
        json!([{"op": "pivot", "rows": [], "pivot_column": "k", "values": [{"value": "x", "as": "x"}],
            "function": "count", "measures": [{"function": "sum", "names": ["y"]}]}]),
        // One Total name for each summary, unlike the other columns.
        json!([{"op": "pivot", "rows": [], "pivot_column": "k", "values": [{"value": "x", "as": "x"}],
            "function": "count", "total_names": ["a", "b"]}]),
        json!([{"op": "pivot", "rows": [], "pivot_column": "k", "values": [{"value": "x", "as": "x"}],
            "function": "count", "total_names": ["X"]}]),
    ] {
        assert!(queries(steps.clone()).is_err(), "{steps}");
    }
    // A switched-off step that does not exist, and a bad Calc table name.
    let bad_off = json!({"version": 1,
        "sources": [{"id": "a", "display_name": "A", "kind": {"type": "clipboard"}}],
        "pipelines": [{"id": "p", "input": {"source": "a"}, "off": [3], "steps": [{"op": "distinct"}]}]});
    assert!(DataQueries::from_json(bad_off.to_string().as_bytes(), &Limits::default()).is_err());
    let bad_table = json!({"version": 1,
        "sources": [{"id": "a", "display_name": "A", "kind": {"type": "calc_table", "table": "x'; DROP"}}]});
    assert!(DataQueries::from_json(bad_table.to_string().as_bytes(), &Limits::default()).is_err());
}

#[test]
fn pivot_summaries_bind_every_value_and_pipelines_take_names() {
    let s = sql(json!([{"op": "pivot", "rows": ["r"], "pivot_column": "k",
        "values": [{"value": "ZQXa", "as": "a"}, {"value": "ZQXb", "as": "b"}],
        "function": "sum", "column": "v",
        "measures": [{"function": "average", "column": "w", "names": ["a avg", "b avg"]}]}]));
    assert!(!s.contains("ZQX"), "{s}");
    assert!(s.contains("AS \"b avg\""), "{s}");
    let named = |name: &str| {
        let v = json!({"version": 1,
            "sources": [{"id": "a", "display_name": "A", "kind": {"type": "clipboard"}}],
            "pipelines": [{"id": "p", "input": {"source": "a"}},
                          {"id": "v", "input": {"pipeline": "p"}, "name": name}]});
        DataQueries::from_json(v.to_string().as_bytes(), &Limits::default())
    };
    assert!(named("Pivot of A").is_ok());
    assert!(named("").is_err());
    assert!(named("bad\nname").is_err());
}

#[test]
fn switched_off_steps_are_skipped() {
    let v = json!({"version": 1,
        "sources": [{"id": "a", "display_name": "A", "kind": {"type": "clipboard"}}],
        "pipelines": [{"id": "p", "input": {"source": "a"}, "off": [0],
            "steps": [{"op": "limit", "count": 5}, {"op": "distinct"}]}]});
    let q = DataQueries::from_json(v.to_string().as_bytes(), &Limits::default()).unwrap();
    let s = compile(&q, &Id::new("p").unwrap(), &Limits::default())
        .unwrap()
        .sql;
    assert!(!s.contains("LIMIT"), "{s}");
    assert!(s.contains("DISTINCT"), "{s}");
}

/// A pivot with every total: what each part of the SQL is for.
#[test]
fn a_pivot_has_total_rows_and_total_columns() {
    let pivot = |more: serde_json::Value| {
        let mut step = json!({"op": "pivot", "rows": ["r", "b"], "pivot_column": "k",
            "values": [{"value": "ZQXa", "as": "a"}, {"value": "ZQXb", "as": "b2"}],
            "function": "average", "column": "v",
            "measures": [{"function": "count", "names": ["a n", "b n"]}]});
        let more = more.as_object().unwrap().clone();
        step.as_object_mut().unwrap().extend(more);
        sql(json!([step]))
    };
    // Without them the SQL is what it was before they were there.
    let plain = pivot(json!({}));
    assert!(plain.contains("GROUP BY \"r\", \"b\""), "{plain}");
    assert!(
        !plain.contains("Total") && !plain.contains(" IN ("),
        "{plain}"
    );

    let s = pivot(json!({"totals": "grand", "total_names": ["Total", "All"]}));
    assert!(s.contains("GROUPING SETS ((\"r\", \"b\"), ())"), "{s}");
    // Worked out again from the rows, with the values bound once.
    assert!(
        s.contains("avg(CASE WHEN \"k\" IN ($1, $2) THEN \"v\" END) AS \"Total\""),
        "{s}"
    );
    assert!(
        s.contains("count(CASE WHEN \"k\" IN ($3, $4) THEN 1 END) AS \"All\""),
        "{s}"
    );
    assert!(!s.contains("ZQX") && !s.contains("$5"), "{s}");

    let below = pivot(json!({"totals": "subtotals"}));
    assert!(
        below.contains("ROLLUP (\"r\", \"b\") ORDER BY GROUPING(\"r\"), min(\"r\"), GROUPING(\"b\"), min(\"b\")"),
        "{below}"
    );
    let above = pivot(json!({"totals": "subtotals", "subtotals_on_top": true}));
    assert!(
        above.contains("ORDER BY GROUPING(\"r\"), min(\"r\"), GROUPING(\"b\") DESC, min(\"b\")"),
        "{above}"
    );
}

/// A file that uses none of the new settings is written as before, so older
/// versions of the app still open it.
#[test]
fn totals_are_only_written_when_there_are_some() {
    let q = queries(json!([
        {"op": "pivot", "rows": ["r"], "pivot_column": "k",
         "values": [{"value": "x", "as": "x"}], "function": "count"},
        {"op": "group", "by": ["r"], "totals": "subtotals",
         "aggregates": [{"name": "n", "function": "count"}]}
    ]))
    .unwrap();
    let text = serde_json::to_string(&q).unwrap();
    for new in ["subtotals_on_top", "total_names", "total_column", "format"] {
        assert!(!text.contains(new), "{new}: {text}");
    }
    assert_eq!(text.matches("\"totals\"").count(), 1, "{text}");
}
