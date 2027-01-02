//! Phase 19: calculated fields of a Group or Pivot step are worked out from
//! sums, at every level; steps without them are as before.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use docugrid_pipeline::steptext::{steps_from_text, steps_to_text};
use docugrid_pipeline::{DataQueries, Id, Limits, Value as Param, compile};
use serde_json::{Value, json};

fn queries(steps: &Value) -> Result<DataQueries, String> {
    let v = json!({
        "version": 1,
        "sources": [{"id": "a", "display_name": "A", "kind": {"type": "clipboard"}}],
        "pipelines": [{"id": "p", "input": {"source": "a"}, "steps": steps}]
    });
    DataQueries::from_json(v.to_string().as_bytes(), &Limits::default()).map_err(|e| e.to_string())
}

fn compiled(steps: &Value) -> (String, Vec<Param>) {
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
        assert!(c.sql.contains(&format!("${i}")), "${i}: {}", c.sql);
    }
    (c.sql, c.params)
}

fn column(name: &str) -> Value {
    json!({"kind": "column", "name": name})
}

fn binary(op: &str, left: &Value, right: &Value) -> Value {
    json!({"kind": "binary", "op": op, "left": left, "right": right})
}

/// Profit, and Margin in hundredths, which binds a number.
fn fields() -> Value {
    let profit = binary("sub", &column("Sales"), &column("Cost"));
    let hundred = json!({"kind": "literal", "value": 100});
    let margin = binary("mul", &binary("div", &profit, &column("Sales")), &hundred);
    json!([{"name": "Profit", "expr": profit}, {"name": "Margin", "expr": margin}])
}

fn group(more: &Value) -> Value {
    let mut step = json!({"op": "group", "by": ["Region", "Branch"], "calculated": fields(),
        "aggregates": [
            {"name": "Profit", "function": "formula", "column": "Profit"},
            {"name": "Margin", "function": "formula", "column": "Margin"}]});
    put(&mut step, more);
    json!([step])
}

fn pivot(more: &Value) -> Value {
    let mut step = json!({"op": "pivot", "rows": ["Region", "Branch"], "pivot_column": "Month",
        "values": [{"value": "Jan", "as": "Jan"}, {"value": "Feb", "as": "Feb"}],
        "function": "formula", "column": "Margin", "total_names": ["Total", "Total profit"],
        "measures": [{"function": "formula", "column": "Profit", "names": ["Jan profit", "Feb profit"]}],
        "calculated": fields()});
    put(&mut step, more);
    json!([step])
}

fn put(step: &mut Value, more: &Value) {
    for (k, v) in more.as_object().unwrap() {
        step[k] = v.clone();
    }
}

#[test]
fn a_formula_works_on_the_sums_at_every_level() {
    for totals in ["none", "grand", "subtotals"] {
        let (sql, params) = compiled(&group(&json!({"totals": totals})));
        assert!(
            sql.contains("coalesce(CAST(sum(\"Sales\") AS DOUBLE), 0)"),
            "{sql}"
        );
        assert_eq!(params, [Param::Int(100)]);
        let (sql, _) = compiled(&pivot(&json!({"totals": totals})));
        assert!(
            sql.contains("sum(CASE WHEN \"Month\" = $1 THEN \"Sales\" END)"),
            "{sql}"
        );
        // With an order, shares and a top: the same formula in the levels.
        let more = json!({"totals": totals, "arrange": {
            "order": [{"field": "Region", "by": {"summary": 1}, "descending": true}],
            "keep": [{"field": "Branch", "summary": 2, "test": {"top": 1}}]}});
        compiled(&group(&more));
        compiled(&pivot(&more));
    }
    for show in [
        json!({"kind": "share_of_grand_total"}),
        json!({"kind": "share_of_parent_total"}),
        json!({"kind": "difference_from", "field": "Branch", "item": "Gulshan"}),
        json!({"kind": "rank"}),
        json!({"kind": "running_total", "field": "Branch"}),
    ] {
        compiled(&group(&json!({"totals": "subtotals", "aggregates": [
            {"name": "P", "function": "formula", "column": "Profit", "show": show}]})));
        compiled(&pivot(
            &json!({"totals": "subtotals", "column": "Profit", "show": show}),
        ));
    }
}

#[test]
fn a_step_with_formulas_round_trips_as_text() {
    for steps in [
        group(&json!({"totals": "grand"})),
        pivot(
            &json!({"totals": "subtotals", "arrange": {"order": [{"field": "Region", "by": {"summary": 1}}]}}),
        ),
    ] {
        let q = queries(&steps).unwrap();
        let steps = &q.pipelines[0].steps;
        let text = steps_to_text(steps, &[], &[]).unwrap();
        assert!(
            text.contains("CALCULATE Profit = Sales - Cost, Margin = (Sales - Cost) / Sales * 100"),
            "{text}"
        );
        let read = steps_from_text(&text, &[], &Limits::default()).unwrap();
        assert_eq!(&read.steps, steps, "{text}");
    }
    let read = |t: &str| steps_from_text(t, &[], &Limits::default());
    assert!(read("GROUP: FORMULA(P) AS P CALCULATE P = IF(A > 0, B / A, 0);").is_ok());
    for (bad, said) in [
        ("GROUP: FORMULA(P) AS P;", "no calculated field P"),
        (
            "GROUP: FORMULA(P) AS P CALCULATE P = UPPER(A);",
            "A formula here can use",
        ),
        ("GROUP: FORMULA(P) AS P CALCULATE P = 'x';", "numbers only"),
        (
            "GROUP: FORMULA(P) AS P CALCULATE P = SETTING('A') * B;",
            "can't read a setting",
        ),
        (
            "GROUP: FORMULA(P) AS P CALCULATE P = READ_CSV('x');",
            "READ_CSV",
        ),
        (
            "GROUP: FORMULA(P) AS P CALCULATE P = 1;",
            "at least one column",
        ),
        (
            "GROUP BY C: FORMULA(P) SHOW RUNNING TOTAL IN C AS P CALCULATE P = A / B;",
            "adds up",
        ),
    ] {
        let e = read(bad).unwrap_err().message;
        assert!(e.contains(said), "{bad}: {e}");
    }
}

#[test]
fn a_step_without_formulas_says_nothing_of_them() {
    let steps = json!([{"op": "group", "by": ["Region"],
        "aggregates": [{"name": "S", "function": "sum", "column": "Sales"}]}]);
    let q = queries(&steps).unwrap();
    let text = String::from_utf8(q.to_json().unwrap()).unwrap();
    assert!(!text.contains("calculated"), "{text}");
}
