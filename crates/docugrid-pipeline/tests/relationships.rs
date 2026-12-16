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
