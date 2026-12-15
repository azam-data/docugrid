//! Data panel SQL (part 4b-6a) against the real pinned DuckDB: reads run,
//! hostile statements are refused before DuckDB runs them, both parsers
//! agree, and a runaway query stops at its time limit.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::{Duration, Instant};

use dgd_dataworker::duck::Cell;
use dgd_dataworker::engine::Engine;
use dgd_dataworker::fixtures::fixture_lib;
use dgd_dataworker::protocol::EngineSettings;
use docugrid_pipeline::{DataQueries, Delimiter, Id, Limits};
use serde_json::json;

fn engine() -> Engine {
    let lib = fixture_lib().expect("DuckDB library (run scripts/fetch-duckdb)");
    let mut e = Engine::open(&lib, EngineSettings::default()).expect("engine opens");
    e.import_text(
        &Id::new("src1").unwrap(),
        "Branch\tLoans\tYear\nGulshan\t1250.5\t2025\nMotijheel\t300\t2025\nGulshan\t700\t2026\n",
        Delimiter::Auto,
        None,
    )
    .unwrap();
    e.import_text(
        &Id::new("src2").unwrap(),
        "Branch\tManager\nGulshan\tRahim\nMotijheel\tKarim\n",
        Delimiter::Auto,
        None,
    )
    .unwrap();
    e
}

fn queries() -> DataQueries {
    let v = json!({
        "version": 1,
        "sources": [
            {"id": "src1", "display_name": "Loans 2025.csv", "kind": {"type": "clipboard"}},
            {"id": "src2", "display_name": "Branches", "kind": {"type": "clipboard"}}
        ],
        "pipelines": [
            {"id": "p1", "input": {"source": "src1"}},
            {"id": "p2", "input": {"source": "src2"}},
            {"id": "p3", "input": {"pipeline": "p1"}, "name": "Big loans", "steps": [
                {"op": "filter", "condition": {"kind": "compare",
                    "left": {"kind": "column", "name": "Loans"}, "op": "gt",
                    "right": {"kind": "literal", "value": 500}}}
            ]}
        ]
    });
    DataQueries::from_json(v.to_string().as_bytes(), &Limits::default()).unwrap()
}

fn text(c: &Cell) -> String {
    match c {
        Cell::Null(()) => String::new(),
        Cell::Bool(b) => b.to_string(),
        Cell::Int(i) => i.to_string(),
        Cell::Number(n) => n.to_string(),
        Cell::Text(t) => t.clone(),
    }
}

#[test]
fn reads_run_on_data_views_by_name() {
    let e = engine();
    let q = queries();
    let o = e
        .run_sql(
            &q,
            "SELECT l.Branch, sum(Loans) AS total, any_value(Manager) AS manager \
             FROM loans_2025 l JOIN branches b USING (Branch) GROUP BY ALL ORDER BY total DESC",
            100,
            30,
        )
        .unwrap();
    assert_eq!(o.rows.columns, ["Branch", "total", "manager"]);
    assert_eq!(o.total, 2);
    assert_eq!(text(&o.rows.rows[0][0]), "Gulshan");
    assert_eq!(text(&o.rows.rows[0][2]), "Rahim");

    // A view with a filter step (bound values) reads the same way.
    let o = e
        .run_sql(&q, "select count(*) from big_loans", 10, 30)
        .unwrap();
    assert_eq!(text(&o.rows.rows[0][0]), "2");

    for sql in [
        "with x as (select * from loans_2025 where Year = 2025) select count(*) from x",
        "from branches select Manager",
        "values (1, 'a'), (2, 'b')",
        "select * from range(5)",
        "select upper(Branch), row_number() over (order by Loans) from loans_2025",
        "describe loans_2025",
        "summarize loans_2025",
        "summarize (select Loans from big_loans)",
        "select * from loans_2025 pivot (sum(Loans) for Year in (2025, 2026))",
        "select coalesce(null, 1), ifnull(null, 2), 'x' || 'y', 7 // 2, [1, 2][1]",
    ] {
        e.run_sql(&q, sql, 10, 30)
            .unwrap_or_else(|err| panic!("{sql}: {err}"));
    }

    // The row cap applies to what comes back, not to the count.
    let o = e
        .run_sql(&q, "select * from range(5000)", 1000, 30)
        .unwrap();
    assert_eq!((o.rows.rows.len(), o.total), (1000, 5000));

    // Nothing is left behind between runs.
    assert!(e.raw_for_tests("select * from loans_2025").is_err());
}

#[test]
fn hostile_statements_never_reach_duckdb() {
    let e = engine();
    let q = queries();
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("leak.csv");
    let out_s = out.to_str().unwrap().replace('\'', "''");
    let corpus: Vec<String> = [
        format!("COPY (select * from loans_2025) TO '{out_s}'"),
        format!("copy loans_2025 to '{out_s}' (format csv)"),
        format!("export database '{out_s}'"),
        format!("select * from read_csv('{out_s}')"),
        format!("select * from '{out_s}'"),
        format!("select * from read_text('{out_s}')"),
        format!("select * from read_blob('{out_s}')"),
        format!("select * from glob('{out_s}')"),
        format!("select * from sniff_csv('{out_s}')"),
        format!("attach '{out_s}' as x"),
        "install httpfs".into(),
        "load httpfs".into(),
        "set enable_external_access = true".into(),
        "reset lock_configuration".into(),
        "pragma version".into(),
        "pragma enable_profiling".into(),
        "call pragma_version()".into(),
        "show tables".into(),
        "show databases".into(),
        "select * from query('copy loans_2025 to ''x.csv''')".into(),
        "select * from query_table('src_src1')".into(),
        "select * from src_src1".into(),
        "select * from temp.loans_2025".into(),
        "select * from main.src_src1".into(),
        "select * from memory.main.src_src1".into(),
        "select * from information_schema.tables".into(),
        "select * from duckdb_settings()".into(),
        "select * from duckdb_tables".into(),
        "select * from pragma_table_info('src_src1')".into(),
        "select current_setting('allowed_paths')".into(),
        "select getvariable('x')".into(),
        "select which_secret('s3://x', 's3')".into(),
        "select json_serialize_sql('select 1')".into(),
        "select * from json_execute_serialized_sql('{}')".into(),
        "select sleep_ms(10000)".into(),
        "select main.upper('x')".into(),
        "select $1".into(),
        "select ?".into(),
        "prepare p as select 1".into(),
        "execute p".into(),
        "begin transaction".into(),
        "checkpoint".into(),
        "vacuum".into(),
        "create macro m() as 1".into(),
        "create secret s (type s3, key_id 'x', secret 'y')".into(),
        "create table t as select 1".into(),
        "create view v as select 1".into(),
        "insert into loans_2025 values ('x', 1, 2)".into(),
        "update loans_2025 set Loans = 0".into(),
        "delete from loans_2025".into(),
        "drop table loans_2025".into(),
        "alter table loans_2025 rename to x".into(),
        "select 1; copy loans_2025 to 'x.csv'".into(),
        "select 1; select 2".into(),
        "select 1 /* ; */ ; attach 'x'".into(),
        "summarize loans_2025; drop table x".into(),
        "with src_src1 as (select 1) select * from src_src1".into(),
        "with duckdb_settings as (select 1) select * from duckdb_settings".into(),
        "select * from (with x as (select 1) select * from x), src_src1".into(),
        "select * from loans_2025 at (version => 1)".into(),
        "use memory".into(),
        "detach memory".into(),
        // Unicode look-alikes and hidden characters.
        "select * from lоans_2025".into(),
        "ѕelect 1".into(),
        "select 1\u{0}; copy x to 'y'".into(),
        "select * from loans_2025\u{200b}".into(),
        format!("select {}1{}", "(".repeat(300), ")".repeat(300)),
        format!("select '{}'", "x".repeat(70 * 1024)),
    ]
    .into_iter()
    .collect();
    assert!(corpus.len() >= 60, "{} statements", corpus.len());
    for sql in &corpus {
        let r = e.run_sql(&q, sql, 10, 30);
        assert!(r.is_err(), "ran: {sql}");
    }
    assert!(!out.exists(), "a refused statement wrote a file");
    // The lock is still in force afterwards.
    assert!(
        e.raw_for_tests("SET enable_external_access = true")
            .is_err()
    );
}

#[test]
fn a_runaway_query_stops_at_its_time_limit() {
    let e = engine();
    let q = queries();
    let t = Instant::now();
    let r = e.run_sql(
        &q,
        "select count(*) from range(100000000000) a, range(100000000000) b",
        10,
        5,
    );
    let took = t.elapsed();
    let msg = r.unwrap_err().to_string();
    assert!(msg.contains("longer than 5 seconds"), "{msg}");
    assert!(took < Duration::from_secs(15), "{took:?}");
    // The engine still answers.
    e.run_sql(&q, "select 1", 1, 30).unwrap();
    // Limits outside 5 to 300 seconds are refused.
    assert!(e.run_sql(&q, "select 1", 1, 4).is_err());
    assert!(e.run_sql(&q, "select 1", 1, 301).is_err());
}

#[test]
fn the_function_allowlist_matches_duckdb() {
    let e = engine();
    let rows = e
        .raw_for_tests("SELECT DISTINCT function_name FROM duckdb_functions()")
        .unwrap();
    let have: std::collections::BTreeSet<String> = rows
        .rows
        .into_iter()
        .filter_map(|r| match r.into_iter().next() {
            Some(Cell::Text(t)) => Some(t),
            _ => None,
        })
        .collect();
    for name in docugrid_pipeline::sql::function_allowlist() {
        assert!(have.contains(name), "{name} is not a DuckDB function");
    }
    for blocked in [
        "current_setting",
        "getvariable",
        "which_secret",
        "query",
        "query_table",
        "read_csv",
        "json_serialize_sql",
        "sleep_ms",
    ] {
        assert!(
            !docugrid_pipeline::sql::allowed_function(blocked),
            "{blocked}"
        );
    }
}

#[test]
fn duckdbs_parser_refuses_hostile_text_on_its_own() {
    // Layer 2 without layer 1: what a compromised parent could try.
    let e = engine();
    let q = queries();
    for sql in [
        "COPY (select 1) TO 'x.csv'",
        "export database 'x'",
        "select * from read_csv('x.csv')",
        "select * from 'x.csv'",
        "select * from glob('*')",
        "attach 'x.db'",
        "install httpfs",
        "load httpfs",
        "set enable_external_access = true",
        "pragma version",
        "call pragma_version()",
        "show tables",
        "select * from query('select 1')",
        "select * from query_table('src_src1')",
        "select * from src_src1",
        "select * from main.loans_2025",
        "select * from information_schema.tables",
        "select * from duckdb_settings()",
        "select * from duckdb_tables",
        "select current_setting('allowed_paths')",
        "select getvariable('x')",
        "select json_serialize_sql('select 1')",
        "select sleep_ms(10)",
        "select $1",
        "select 1; select 2",
        "create table t as select 1",
        "insert into loans_2025 values (1)",
        "with src_src1 as (select 1) select * from src_src1",
        "select * from loans_2025 at (version => 1)",
        "select * from lоans_2025",
    ] {
        assert!(e.duckdb_check_for_tests(&q, sql).is_err(), "passed: {sql}");
    }
    let found = e
        .duckdb_check_for_tests(&q, "select * from loans_2025 join branches using (Branch)")
        .unwrap();
    assert_eq!(found.len(), 2);
}
