#![allow(clippy::unwrap_used)]

use docugrid_pipeline::{Limits, compile};
use serde_json::{Value, json};

use super::*;
use crate::pivot::{Totals, label, summing_steps};

/// What the tables of `queries` hold.
fn columns(id: &Id) -> Option<Vec<String>> {
    let names: &[&str] = match id.as_str() {
        "sales" => &["Buyer", "Seller", "Amount"],
        "people" => &["Id", "Name", "Branch", "Limit"],
        "branches" => &["Code", "Region", "Target"],
        "visits" => &["Branch", "Visitors"],
        "broken" => return None,
        _ => &["Region", "Sum of Amount"],
    };
    Some(names.iter().map(|n| (*n).to_owned()).collect())
}

fn link(id: &str, many: &str, many_column: &str, one: &str, one_column: &str) -> Value {
    json!({"id": id, "many": many, "many_column": many_column, "one": one, "one_column": one_column})
}

/// Sales -> people -> branches <- visits, by way of the links given.
fn queries(links: &[Value]) -> DataQueries {
    let names = ["sales", "people", "branches", "visits", "broken"];
    let source = |n: &&str| json!({"id": format!("s_{n}"), "display_name": n, "kind": {"type": "clipboard"}});
    let table = |n: &&str| json!({"id": n, "input": {"source": format!("s_{n}")}});
    let v = json!({
        "version": 1,
        "sources": names.iter().map(source).collect::<Vec<_>>(),
        "pipelines": names.iter().map(table).collect::<Vec<_>>(),
        "relationships": links,
    });
    DataQueries::from_json(v.to_string().as_bytes(), &Limits::default()).unwrap()
}

fn id(s: &str) -> Id {
    Id::new(s).unwrap()
}

/// Each way from `source` as "table many? name".
fn told(links: &[Value], source: &str) -> Vec<String> {
    let found = ways(&queries(links), &id(source), &mut columns);
    let names = way_names(&found);
    let told = found.iter().zip(names).map(|(w, name)| {
        let many = if w.many == Some(true) { " many" } else { "" };
        let name = name.map(|n| format!(" ({n})")).unwrap_or_default();
        format!("{}{many}{name}", w.to)
    });
    told.collect()
}

fn chain() -> Vec<Value> {
    vec![
        link("link1", "sales", "Buyer", "people", "Id"),
        link("link2", "people", "Branch", "branches", "Code"),
        link("link3", "visits", "Branch", "branches", "Code"),
    ]
}

#[test]
fn a_way_goes_to_one_side_or_to_many_and_never_turns() {
    // Visits would repeat for each sale: no way from sales.
    assert_eq!(told(&chain(), "sales"), ["people", "branches (people)"]);
    assert_eq!(
        told(&chain(), "branches"),
        ["people many", "visits many", "sales many (people)"]
    );
    // Both sides of people: what it belongs to, and what belongs to it.
    assert_eq!(told(&chain(), "people"), ["branches", "sales many"]);
}

#[test]
fn two_ways_to_a_table_have_names_that_tell_them_apart() {
    let mut links = chain();
    links.push(link("link4", "sales", "Seller", "people", "Id"));
    assert_eq!(
        told(&links, "sales"),
        [
            "people (Buyer)",
            "people (Seller)",
            "branches (Buyer and Branch)",
            "branches (Seller and Branch)",
        ]
    );
    // Straight there too.
    let mut links = chain();
    links.push(link("link4", "sales", "Seller", "branches", "Code"));
    assert_eq!(
        told(&links, "sales"),
        ["people", "branches (Seller)", "branches (Buyer and Branch)"]
    );
}

#[test]
fn links_in_a_ring_end_and_a_table_that_cant_be_read_is_passed_over() {
    let links = [
        link("link1", "sales", "Buyer", "people", "Id"),
        link("link2", "people", "Branch", "branches", "Code"),
        link("link3", "branches", "Region", "sales", "Seller"),
        link("link4", "sales", "Amount", "broken", "Id"),
    ];
    // Never back to sales, where it started.
    assert_eq!(
        told(&links, "sales"),
        [
            "people (Buyer)",
            "branches (Buyer and Branch)",
            "branches many (Region)",
            "people many (Region and Branch)",
        ]
    );
}

fn field(name: &str, kind: &str) -> Field {
    Field::plain(column_name(name).unwrap(), kind.into())
}

/// Branches with what its visits and the sales of its people give.
fn fields() -> Vec<Field> {
    let q = queries(&chain());
    let found = ways(&q, &id("branches"), &mut columns);
    let of = |table: &str, name: &str, column: &str| {
        let way = found.iter().find(|w| w.to.as_str() == table).unwrap();
        Field {
            linked: Some(Linked {
                to: way.to.clone(),
                table: table.into(),
                hops: way.hops.clone(),
                column: column_name(column).unwrap(),
                many: true,
                shared: false,
                way: None,
                again: false,
            }),
            ..field(name, "DOUBLE")
        }
    };
    vec![
        field("Code", "VARCHAR"),
        field("Region", "VARCHAR"),
        field("Target", "DOUBLE"),
        of("visits", "Visitors", "Visitors"),
        of("sales", "Amount", "Amount"),
    ]
}

fn summary(function: Aggregate, column: &str) -> PivotSummary {
    PivotSummary {
        column: Some(column_name(column).unwrap()),
        function,
        format: None,
        show: None,
    }
}

#[test]
fn a_many_side_is_summed_up_first_and_then_again() {
    let fields = fields();
    let names = vec!["Target".to_owned(), "Amount".to_owned()];
    let reached = docugrid_pipeline::read_calculated("Reached = Amount / Target", &names).unwrap();
    let values = [
        summary(Aggregate::Sum, "Target"),
        summary(Aggregate::Count, "Amount"),
        summary(Aggregate::Max, "Amount"),
        summary(Aggregate::Formula, "Reached"),
        summary(Aggregate::Sum, "Visitors"),
    ];
    let formulas = [reached];
    let firsts = summed_first(&values, &formulas, &fields).unwrap();
    let mut steps = first_steps(&firsts, &fields);
    assert_eq!(
        serde_json::to_value(&steps).unwrap(),
        json!([
            {"op": "related", "relationship": "link2", "reverse": true,
             "then": [{"relationship": "link1", "reverse": true}],
             "columns": [
                {"column": "Amount", "as": "Amount (count)", "summary": "count"},
                {"column": "Amount", "as": "Amount (max)", "summary": "max"},
                {"column": "Amount", "as": "Amount", "summary": "sum"}]},
            {"op": "related", "relationship": "link3", "reverse": true,
             "columns": [{"column": "Visitors", "as": "Visitors", "summary": "sum"}]}
        ])
    );
    let rows = [column_name("Region").unwrap()];
    let totals = Totals::default();
    let mut summed = summing_steps(&rows, None, &values, totals, None, &formulas).unwrap();
    for step in &mut summed.steps {
        read_summed(step, &firsts);
    }
    // The columns are called what was asked for; counts are added up.
    let Step::Group { aggregates, .. } = &summed.steps[0] else {
        panic!("no group: {summed:?}");
    };
    let read = |i: usize| {
        let a = &aggregates[i];
        (
            a.name.to_string(),
            a.function,
            a.column.as_ref().unwrap().to_string(),
        )
    };
    assert_eq!(read(1).0, label(&values[1]));
    assert_eq!(
        (read(1).1, read(1).2.as_str()),
        (Aggregate::Sum, "Amount (count)")
    );
    assert_eq!(
        (read(2).1, read(2).2.as_str()),
        (Aggregate::Max, "Amount (max)")
    );
    assert_eq!(
        (read(4).1, read(4).2.as_str()),
        (Aggregate::Sum, "Visitors")
    );
    // It stands as the steps of a view.
    steps.extend(summed.steps);
    let mut q = queries(&chain());
    q.pipelines.push(Pipeline {
        id: id("v"),
        input: PipelineInput::Pipeline(id("branches")),
        steps: steps.clone(),
        off: Vec::new(),
        name: None,
        pivot: None,
    });
    let q = DataQueries::from_json(&q.to_json().unwrap(), &Limits::default()).unwrap();
    compile(&q, &id("v"), &Limits::default()).unwrap();
    // The names that it gave are known again.
    let kept = names_kept(&steps);
    assert_eq!(
        kept.values().map(String::as_str).collect::<Vec<_>>(),
        ["Amount", "Visitors"]
    );
}

#[test]
fn an_average_of_a_many_side_is_refused_with_what_can_be() {
    let fields = fields();
    let amount = find(&fields, "Amount").unwrap();
    assert!(check_first("x", amount, Aggregate::Count).is_ok());
    let e = check_first("Average of Amount", amount, Aggregate::Average).unwrap_err();
    assert!(e.contains("Use Sum, Count, Min or Max of Amount"), "{e}");
    assert!(e.contains("make the pivot table on sales"), "{e}");
    // Nor is it a label.
    let Err(e) = find_column(&fields, "Amount") else {
        panic!("a label");
    };
    assert!(e.contains("take sales as the source"), "{e}");
}

#[test]
fn a_column_with_several_ways_is_never_picked_silently() {
    let via = |name: &str, hop: &str| {
        let mut f = field(name, "DOUBLE");
        f.linked = Some(Linked {
            to: id("branches"),
            table: "branches".into(),
            hops: vec![Hop {
                relationship: id(hop),
                reverse: false,
            }],
            column: column_name("Target").unwrap(),
            many: false,
            shared: true,
            way: name.split_once(" via ").map(|(_, w)| w.to_owned()),
            again: false,
        });
        f
    };
    let all = [
        via("Target via Buyer", "link1"),
        via("Target via Seller", "link4"),
    ];
    let Err(e) = find(&all, "target") else {
        panic!("picked");
    };
    assert_eq!(
        e,
        "There are 2 ways to target. Name one of them: Target via Buyer, Target via Seller."
    );
    // Sums of a shared row are said to be too large; the largest isn't.
    let told = |f: Aggregate| linked_notes(&[], &[summary(f, "Target via Buyer")], &[], &all);
    assert!(told(Aggregate::Sum)[0].contains("make the pivot table on branches"));
    assert!(told(Aggregate::Max).is_empty());
    // One with a plain name from before says which way it goes.
    let mut plain = via("Target", "link1");
    plain.linked.as_mut().unwrap().way = Some("Buyer".into());
    let all = [plain, via("Target via Seller", "link4")];
    let name = column_name("Target").unwrap();
    assert_eq!(
        linked_notes(&[&name], &[], &[], &all),
        ["Target is read through Buyer. Other ways to it: Target via Seller."]
    );
}
