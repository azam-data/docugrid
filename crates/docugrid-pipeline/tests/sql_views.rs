//! Part 4b-6b-2: saved SQL views are inlined into the compiled query, checked
//! on every compile, and refused when they loop.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use docugrid_pipeline::{DataQueries, Id, Limits, TrustGate, compile};
use serde_json::json;

fn queries(views: &[(&str, &str, &str)]) -> DataQueries {
    try_queries(views).expect("valid")
}

fn try_queries(views: &[(&str, &str, &str)]) -> Result<DataQueries, String> {
    let mut sources =
        vec![json!({"id": "a", "display_name": "Sales", "kind": {"type": "clipboard"}})];
    let mut pipelines = vec![json!({"id": "pa", "input": {"source": "a"}})];
    for (id, name, sql) in views {
        sources.push(
            json!({"id": id, "display_name": name, "kind": {"type": "sql_view", "sql": sql}}),
        );
        pipelines.push(json!({"id": format!("p{id}"), "input": {"source": id}, "name": name}));
    }
    let v = json!({"version": 1, "sources": sources, "pipelines": pipelines});
    DataQueries::from_json(v.to_string().as_bytes(), &Limits::default()).map_err(|e| e.to_string())
}

#[test]
fn a_view_is_inlined_with_its_tables() {
    let q = queries(&[
        ("v1", "Big", "SELECT * FROM sales WHERE amount > 10"),
        ("v2", "Bigger", "SELECT count(*) AS n FROM big; "),
    ]);
    let c = compile(&q, &Id::new("pv2").unwrap(), &Limits::default()).unwrap();
    assert!(
        c.sql.contains("\"sales\" AS (SELECT * FROM q0)"),
        "{}",
        c.sql
    );
    assert!(c.sql.contains("SELECT count(*) AS n FROM big"), "{}", c.sql);
    assert!(c.sql.contains("\"big\" AS (SELECT * FROM q"), "{}", c.sql);
    assert!(!c.sql.contains(';'), "{}", c.sql);
    assert_eq!(c.views.len(), 2);
    assert_eq!(c.sources.len(), 1);
}

#[test]
fn a_view_that_loops_is_refused() {
    let e = try_queries(&[
        ("v1", "One", "SELECT * FROM two"),
        ("v2", "Two", "SELECT * FROM one"),
    ])
    .unwrap_err();
    assert!(
        e.to_lowercase().contains("cycle") || e.contains("loop"),
        "{e}"
    );
}

#[test]
fn a_view_must_stay_a_checked_read() {
    for sql in [
        "SELECT * FROM read_csv('c:/x.csv')",
        "DELETE FROM sales",
        "SELECT * FROM nowhere",
        "SELECT * FROM q0",
        "DESCRIBE sales",
        "SELECT $1",
    ] {
        let e = try_queries(&[("v1", "Bad", sql)]).unwrap_err();
        assert!(e.contains("can't run"), "{sql}: {e}");
    }
}

#[test]
fn views_wait_in_the_trust_gate_until_approved() {
    let mut q = queries(&[("v1", "Big", "SELECT * FROM sales WHERE amount > 10")]);
    let mut gate = TrustGate::for_document(&q);
    let id = Id::new("v1").unwrap();
    assert!(!gate.is_allowed(&id));
    assert!(gate.is_allowed(&Id::new("a").unwrap()));
    let pending = gate.pending();
    assert_eq!(pending.len(), 1);
    assert_eq!(
        pending[0].sql.as_deref(),
        Some("SELECT * FROM sales WHERE amount > 10")
    );
    assert_eq!(pending[0].file_name, None);
    assert!(!gate.views_all_approved());
    gate.approve(&id).unwrap();
    assert!(gate.is_allowed(&id) && gate.views_all_approved());
    assert!(gate.allowed_paths().is_empty());
    // New SQL drops the approval.
    q = queries(&[("v1", "Big", "SELECT * FROM sales")]);
    gate.sync(&q);
    assert!(!gate.is_allowed(&id));
    gate.approve_views();
    assert!(gate.is_allowed(&id));
}

#[test]
fn the_mark_covers_each_view() {
    let a = queries(&[("v1", "Big", "SELECT 1")])
        .view_mark_message()
        .unwrap();
    let b = queries(&[("v1", "Big", "SELECT 2")])
        .view_mark_message()
        .unwrap();
    let c = queries(&[("v1", "Bog", "SELECT 1")])
        .view_mark_message()
        .unwrap();
    assert!(a != b && a != c && b != c);
    assert!(queries(&[]).view_mark_message().is_none());
}
