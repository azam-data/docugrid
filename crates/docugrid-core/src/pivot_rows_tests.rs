#![allow(clippy::unwrap_used)]

use docugrid_pipeline::{Limits, compile};
use serde_json::{Value as Json, json};

use super::*;

fn queries(steps: &Json) -> DataQueries {
    let names = ["sales", "people", "branches"];
    let source = |n: &&str| json!({"id": format!("s_{n}"), "display_name": n, "kind": {"type": "clipboard"}});
    let table = |n: &&str| json!({"id": n, "input": {"source": format!("s_{n}")}});
    let mut views: Vec<Json> = names.iter().map(table).collect();
    views.push(json!({"id": "pivot", "input": {"pipeline": "branches"}, "steps": steps}));
    let v = json!({
        "version": 1,
        "sources": names.iter().map(source).collect::<Vec<_>>(),
        "pipelines": views,
        "relationships": [
            {"id": "link1", "many": "sales", "many_column": "Buyer", "one": "people", "one_column": "Id"},
            {"id": "link2", "many": "people", "many_column": "Branch", "one": "branches", "one_column": "Code"},
        ],
    });
    DataQueries::from_json(v.to_string().as_bytes(), &Limits::default()).unwrap()
}

fn steps() -> Json {
    json!([
        {"op": "related", "relationship": "link2", "reverse": true,
            "then": [{"relationship": "link1", "reverse": true}],
            "columns": [{"column": "Amount", "as": "Amount", "summary": "sum"}]},
        {"op": "pivot", "rows": ["Region"], "pivot_column": "City",
            "values": [{"value": "Dhaka", "as": "Dhaka"}, {"value": 7, "as": "7"}],
            "function": "sum", "column": "Amount", "total_names": ["Total"]}
    ])
}

#[test]
fn a_column_of_figures_says_what_it_is_for() {
    let q = queries(&steps());
    let p = q.pipeline(&Id::new("pivot").unwrap()).unwrap();
    let s = Summing::of(p).unwrap();
    let only: Vec<usize> = s.columns.iter().map(|c| c.only.len()).collect();
    assert_eq!((s.at, only), (1, vec![1, 1, 2]));
    assert_eq!(s.column("P", Some("total")).unwrap().name.as_str(), "Total");
    assert_eq!(
        s.column("P", Some("Region")).unwrap_err(),
        "P has no column Region. Its columns of figures: Dhaka, 7, Total."
    );
    assert!(s.column("P", None).is_err());
    let mut off = p.clone();
    off.off = vec![1];
    assert!(Summing::of(&off).is_none());
}

#[test]
fn the_links_are_gone_back_to_the_rows_that_were_summed_up() {
    let mut q = queries(&steps());
    let p = q.pipeline(&Id::new("pivot").unwrap()).unwrap().clone();
    let amount = column_name("Amount").unwrap();
    let far = far_tables(&q, &p.steps, &[&amount]);
    assert_eq!((far.len(), far[0].1.as_str(), far[0].2), (1, "sales", 1));
    let behind = add_view(&mut q, p.input.clone(), p.steps[..1].to_vec()).unwrap();
    let rows = rows_far_away(&mut q, &behind, &far[0].0).unwrap();
    q.validate(&Limits::default()).unwrap();
    let sql = compile(&q, &rows, &Limits::default()).unwrap().sql;
    assert!(sql.contains("INNER JOIN"), "{sql}");
    assert!(
        sql.contains("ON l.\"DocuGrid key behind\" = r.\"Code\""),
        "{sql}"
    );
    // One link: no helper column.
    let rows = rows_far_away(&mut q, &behind, &far[0].0[..1]).unwrap();
    let sql = compile(&q, &rows, &Limits::default()).unwrap().sql;
    assert!(sql.contains("ON l.\"Branch\" = r.\"Code\""), "{sql}");
}

fn layout(rows: &[&str]) -> PivotLayout {
    serde_json::from_value(json!({"rows": rows, "totals": "subtotals"})).unwrap()
}

fn names(rows: &[&[&str]]) -> Vec<Vec<String>> {
    let text = |r: &&[&str]| r.iter().map(|l| (*l).to_owned()).collect();
    rows.iter().map(text).collect()
}

#[test]
fn a_row_is_found_by_its_labels_and_a_total_by_fewer() {
    let l = layout(&["Region", "Branch"]);
    let labels = names(&[
        &["East", "Gulshan"],
        &["East", "Total"],
        &["Total", "1"],
        &["Total", "Total"],
        &["", "x"],
        &["", "Total"],
        &["Total", "Total"],
    ]);
    let n = row_names(&l, &labels).unwrap();
    let find = |asked: &[&str]| {
        let asked: Vec<String> = asked.iter().map(|a| (*a).to_owned()).collect();
        find_row("P", &l, &n, &asked).map(|(at, _)| at)
    };
    assert_eq!(find(&["east", "Gulshan"]), Ok(0));
    assert_eq!(find(&["East"]), Ok(1));
    assert_eq!(find(&["East", "Total"]), Ok(1));
    // A region that is called Total comes before the word.
    assert_eq!(find(&["Total"]), Ok(3));
    assert_eq!(find(&["Total", "1.0"]), Ok(2));
    assert_eq!(find(&[]), Ok(6));
    assert_eq!(find(&["(empty)"]), Ok(5));
    assert_eq!(
        find(&["West"]).unwrap_err(),
        "No row label of Region called West. Labels there: East, Total, (empty)."
    );
    assert!(find(&["East", "Gulshan", "x"]).is_err());

    // Without totals, fewer labels name nothing; nor does one label twice.
    let n = names(&[
        &["East", "Gulshan"],
        &["East", "Banani"],
        &["", "x"],
        &["", "x"],
    ]);
    let asked = ["East".to_owned()];
    assert_eq!(
        find_row("P", &l, &n, &asked).unwrap_err(),
        "P shows no total of East. Give a label of Branch too: Gulshan, Banani."
    );
    let twice = [String::new(), "x".to_owned()];
    assert!(
        find_row("P", &l, &n, &twice)
            .unwrap_err()
            .contains("isn't clear")
    );
}

#[test]
fn a_label_is_compared_as_the_table_has_it() {
    let field = column_name("Day").unwrap();
    let kind = |c: Cell| serde_json::to_value(has_label(&field, &c)).unwrap();
    assert_eq!(kind(Cell::Null(()))["kind"], "is_null");
    assert_eq!(kind(Cell::Int(7))["left"]["kind"], "column");
    assert_eq!(
        kind(Cell::Text("2026-01-05".into()))["left"]["function"],
        "to_text"
    );
    assert_eq!(
        kind(Cell::Number(0.1))["conditions"][1]["right"]["value"],
        "0.1"
    );
    let text = |n: f64| figure_text(&Cell::Number(n)).unwrap();
    assert_eq!([text(0.1 + 0.2), text(35.0)], ["0.3", "35"]);
}
