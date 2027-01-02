//! Part 4b-7d: relationships between Data panel tables, and the Related
//! columns step that reads them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use docugrid_pipeline::{DataQueries, Id, Limits, compile};
use serde_json::json;

fn queries(
    relationships: serde_json::Value,
    steps: serde_json::Value,
) -> Result<DataQueries, String> {
    let v = json!({
        "version": 1,
        "sources": [
            {"id": "a", "display_name": "Sales", "kind": {"type": "clipboard"}},
            {"id": "b", "display_name": "Customers", "kind": {"type": "clipboard"}}
        ],
        "pipelines": [
            {"id": "pa", "input": {"source": "a"}},
            {"id": "pb", "input": {"source": "b"}},
            {"id": "v", "input": {"pipeline": "pa"}, "name": "View", "steps": steps}
        ],
        "relationships": relationships
    });
    DataQueries::from_json(v.to_string().as_bytes(), &Limits::default()).map_err(|e| e.to_string())
}

fn link(id: &str, kind: &str) -> serde_json::Value {
    json!({"id": id, "many": "pa", "many_column": "Cust", "one": "pb", "one_column": "Id", "kind": kind})
}

#[test]
fn a_related_step_compiles_to_one_row_per_key() {
    let q = queries(
        json!([link("link1", "one_to_many")]),
        json!([{"op": "related", "relationship": "link1",
                "columns": [{"column": "Region", "as": "Customer region"}]}]),
    )
    .unwrap();
    let sql = compile(&q, &Id::new("v").unwrap(), &Limits::default())
        .unwrap()
        .sql;
    assert!(sql.contains("any_value(\"Region\") AS c0"), "{sql}");
    assert!(sql.contains("GROUP BY \"Id\""), "{sql}");
    assert!(sql.contains("LEFT JOIN"), "{sql}");
    assert!(sql.contains("r.c0 AS \"Customer region\""), "{sql}");
    assert!(sql.contains("l.\"Cust\" = r.k"), "{sql}");
    // Old files without links still load, and links are not written when empty.
    let plain = queries(json!([]), json!([])).unwrap();
    assert!(
        !String::from_utf8(plain.to_json().unwrap())
            .unwrap()
            .contains("relationships")
    );
}

#[test]
fn bad_relationships_are_refused() {
    let cases = [
        // Unknown table.
        json!([{"id": "link1", "many": "pa", "many_column": "Cust", "one": "zz", "one_column": "Id"}]),
        // A table linked to itself.
        json!([{"id": "link1", "many": "pa", "many_column": "Cust", "one": "pa", "one_column": "Id"}]),
        // The same ID twice.
        json!([link("link1", "one_to_many"), {"id": "link1", "many": "pb", "many_column": "X", "one": "pa", "one_column": "Y"}]),
        // The same columns linked twice, even the other way round.
        json!([link("link1", "one_to_many"), {"id": "link2", "many": "pb", "many_column": "id", "one": "pa", "one_column": "CUST"}]),
        // Unknown kind and fields.
        json!([link("link1", "many_to_many")]),
        json!([{"id": "link1", "many": "pa", "many_column": "Cust", "one": "pb", "one_column": "Id", "sql": "x"}]),
    ];
    for r in cases {
        assert!(queries(r.clone(), json!([])).is_err(), "{r}");
    }
    let too_many: Vec<serde_json::Value> = (0..65)
        .map(|i| json!({"id": format!("link{i}"), "many": "pa", "many_column": format!("C{i}"), "one": "pb", "one_column": "Id"}))
        .collect();
    assert!(queries(json!(too_many), json!([])).is_err());

    let step = |rel: &str, reverse: bool, columns: serde_json::Value| json!([{"op": "related", "relationship": rel, "reverse": reverse, "columns": columns}]);
    let cols = json!([{"column": "Region", "as": "Region"}]);
    // A step needs an existing link, at least one column and unique names.
    assert!(
        queries(
            json!([link("link1", "one_to_many")]),
            step("link2", false, cols.clone())
        )
        .is_err()
    );
    assert!(
        queries(
            json!([link("link1", "one_to_many")]),
            step("link1", false, json!([]))
        )
        .is_err()
    );
    assert!(
        queries(
            json!([link("link1", "one_to_many")]),
            step(
                "link1",
                false,
                json!([{"column": "A", "as": "X"}, {"column": "B", "as": "x"}])
            )
        )
        .is_err()
    );
    // Reading the "many" side from the "one" side needs a one-to-one link.
    assert!(
        queries(
            json!([link("link1", "one_to_many")]),
            step("link1", true, cols.clone())
        )
        .is_err()
    );
    assert!(
        queries(
            json!([link("link1", "one_to_one")]),
            step("link1", true, cols)
        )
        .is_ok()
    );
}

/// Sales -> Customers -> Regions, with a Related step on `input`.
fn three_tables(input: &str, step: serde_json::Value) -> Result<String, String> {
    let source = |id: &str| json!({"id": id, "display_name": id, "kind": {"type": "clipboard"}});
    let v = json!({
        "version": 1,
        "sources": [source("s"), source("c"), source("r")],
        "pipelines": [
            {"id": "sales", "input": {"source": "s"}},
            {"id": "customers", "input": {"source": "c"}},
            {"id": "regions", "input": {"source": "r"}},
            {"id": "v", "input": {"pipeline": input}, "name": "View", "steps": [step]}
        ],
        "relationships": [
            {"id": "link1", "many": "sales", "many_column": "Cust", "one": "customers", "one_column": "Id"},
            {"id": "link2", "many": "customers", "many_column": "RegionId", "one": "regions", "one_column": "Code"},
        ]
    });
    let q = DataQueries::from_json(v.to_string().as_bytes(), &Limits::default())
        .map_err(|e| e.to_string())?;
    compile(&q, &Id::new("v").unwrap(), &Limits::default())
        .map(|c| c.sql)
        .map_err(|e| e.to_string())
}

#[test]
fn a_related_step_goes_through_more_links() {
    let sql = three_tables(
        "sales",
        json!({"op": "related", "relationship": "link1", "then": [{"relationship": "link2"}],
               "columns": [{"column": "Name", "as": "Region"}]}),
    )
    .unwrap();
    for part in [
        "any_value(\"Name\") AS c0",
        "GROUP BY \"Code\"",
        "ON t.\"RegionId\" = r.k",
        "any_value(r.c0) AS c0",
        "GROUP BY t.\"Id\"",
        "ON l.\"Cust\" = r.k",
        "r.c0 AS \"Region\"",
    ] {
        assert!(sql.contains(part), "{part}: {sql}");
    }
}

#[test]
fn the_many_side_is_summed_up_first() {
    let many = |columns: serde_json::Value| {
        json!({"op": "related", "relationship": "link2", "reverse": true,
               "then": [{"relationship": "link1", "reverse": true}], "columns": columns})
    };
    let sql = three_tables(
        "regions",
        many(json!([
            {"column": "Amount", "as": "Amount", "summary": "sum"},
            {"column": "Amount", "as": "Deals", "summary": "count"},
            {"column": "Amount", "as": "Largest", "summary": "max"}
        ])),
    )
    .unwrap();
    for part in [
        "sum(\"Amount\") AS c0, count(\"Amount\") AS c1, max(\"Amount\") AS c2",
        "sum(r.c0) AS c0, sum(r.c1) AS c1, max(r.c2) AS c2",
        "coalesce(r.c1, 0) AS \"Deals\"",
        "ON l.\"Code\" = r.k",
    ] {
        assert!(sql.contains(part), "{part}: {sql}");
    }
    // Without a summary, or with one that doesn't add up.
    let e = three_tables("regions", many(json!([{"column": "Amount", "as": "A"}]))).unwrap_err();
    assert!(e.contains("give its sum, count, min or max"), "{e}");
    let average = json!([{"column": "Amount", "as": "A", "summary": "average"}]);
    let e = three_tables("regions", many(average)).unwrap_err();
    assert!(e.contains("as a sum, count, min or max only"), "{e}");
    // One row for each row here takes none.
    let e = three_tables(
        "sales",
        json!({"op": "related", "relationship": "link1",
               "columns": [{"column": "Limit", "as": "Limit", "summary": "sum"}]}),
    )
    .unwrap_err();
    assert!(e.contains("takes no summary"), "{e}");
    // To one side and back to many.
    let e = three_tables(
        "sales",
        json!({"op": "related", "relationship": "link1", "then": [{"relationship": "link2", "reverse": true}],
               "columns": [{"column": "X", "as": "X", "summary": "sum"}]}),
    )
    .unwrap_err();
    assert!(e.contains("count more than once"), "{e}");
}

#[test]
fn a_link_that_makes_a_loop_is_refused() {
    // pb reads v through the link, while v is built on pa ... and pb reads v.
    let v = json!({
        "version": 1,
        "sources": [{"id": "a", "display_name": "A", "kind": {"type": "clipboard"}}],
        "pipelines": [
            {"id": "pa", "input": {"source": "a"}, "steps": [
                {"op": "related", "relationship": "link1", "columns": [{"column": "X", "as": "X"}]}
            ]},
            {"id": "pb", "input": {"pipeline": "pa"}}
        ],
        "relationships": [{"id": "link1", "many": "pa", "many_column": "K", "one": "pb", "one_column": "K"}]
    });
    let err = DataQueries::from_json(v.to_string().as_bytes(), &Limits::default()).unwrap_err();
    assert!(
        err.to_string().to_lowercase().contains("loop")
            || err.to_string().to_lowercase().contains("cycle"),
        "{err}"
    );
}
