//! Data panel SQL (parts 4b-6a and 4b-6b) against the real pinned DuckDB:
//! reads run, SQL tables can be created and changed and travel as Parquet,
//! hostile statements are refused before DuckDB runs them, both parsers
//! agree, and a runaway query stops at its time limit.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::{Duration, Instant};

use dgd_dataworker::duck::Cell;
use dgd_dataworker::engine::{ChangeOutcome, Engine, EngineError, SqlOutcome, SqlRun};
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

fn read(
    e: &mut Engine,
    q: &DataQueries,
    sql: &str,
    limit: u32,
    timeout: u32,
) -> Result<SqlOutcome, EngineError> {
    match e.run_sql(q, sql, limit, timeout, None)? {
        SqlRun::Rows(o) => Ok(o),
        SqlRun::Changed(c) => panic!("{sql} changed a table: {c:?}"),
    }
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
    let mut e = engine();
    let q = queries();
    let o = read(
        &mut e,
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
    let o = read(&mut e, &q, "select count(*) from big_loans", 10, 30).unwrap();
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
        read(&mut e, &q, sql, 10, 30).unwrap_or_else(|err| panic!("{sql}: {err}"));
    }

    // The row cap applies to what comes back, not to the count.
    let o = read(&mut e, &q, "select * from range(5000)", 1000, 30).unwrap();
    assert_eq!((o.rows.rows.len(), o.total), (1000, 5000));

    // Nothing is left behind between runs.
    assert!(e.raw_for_tests("select * from loans_2025").is_err());
}

#[test]
fn hostile_statements_never_reach_duckdb() {
    let mut e = engine();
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
        let r = read(&mut e, &q, sql, 10, 30);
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
    let mut e = engine();
    let q = queries();
    let t = Instant::now();
    let r = read(
        &mut e,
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
    read(&mut e, &q, "select 1", 1, 30).unwrap();
    // Limits outside 5 to 300 seconds are refused.
    assert!(read(&mut e, &q, "select 1", 1, 4).is_err());
    assert!(read(&mut e, &q, "select 1", 1, 301).is_err());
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

/// An engine with its own folder, as the real worker has (SQL tables move
/// through it as Parquet).
fn engine_with_folder(dir: &std::path::Path) -> Engine {
    let lib = fixture_lib().expect("DuckDB library (run scripts/fetch-duckdb)");
    let settings = EngineSettings {
        temp_directory: Some(dir.to_str().unwrap().to_owned()),
        ..EngineSettings::default()
    };
    let mut e = Engine::open(&lib, settings).expect("engine opens");
    e.import_text(
        &Id::new("src1").unwrap(),
        "Branch\tLoans\tYear\nGulshan\t1250.5\t2025\nMotijheel\t300\t2025\nGulshan\t700\t2026\n",
        Delimiter::Auto,
        None,
    )
    .unwrap();
    e
}

/// The queries after SQL made table `targets` as source `src9`.
fn with_table() -> DataQueries {
    let mut q = queries();
    q.sources.push(
        serde_json::from_value(
            json!({"id": "src9", "display_name": "Targets", "kind": {"type": "snapshot", "name": "src9"}}),
        )
        .unwrap(),
    );
    q.pipelines
        .push(serde_json::from_value(json!({"id": "p9", "input": {"source": "src9"}})).unwrap());
    q.pipelines
        .retain(|p| p.id.as_str() != "p2" && p.id.as_str() != "p3");
    q.sources.retain(|s| s.id.as_str() != "src2");
    q
}

fn change(e: &mut Engine, q: &DataQueries, sql: &str) -> Result<ChangeOutcome, EngineError> {
    match e.run_sql(q, sql, 10, 30, Some(&Id::new("src9").unwrap()))? {
        SqlRun::Changed(c) => Ok(c),
        SqlRun::Rows(_) => panic!("{sql} only read"),
    }
}

fn all(e: &mut Engine, q: &DataQueries, sql: &str) -> Vec<Vec<String>> {
    read(e, q, sql, 100, 30)
        .unwrap()
        .rows
        .rows
        .iter()
        .map(|r| r.iter().map(text).collect())
        .collect()
}

#[test]
fn sql_tables_are_made_changed_and_saved_as_parquet() {
    let dir = tempfile::tempdir().unwrap();
    let mut e = engine_with_folder(dir.path());
    let mut q = queries();
    q.pipelines
        .retain(|p| p.id.as_str() != "p2" && p.id.as_str() != "p3");
    q.sources.retain(|s| s.id.as_str() != "src2");

    let c = change(
        &mut e,
        &q,
        "CREATE TABLE Targets AS SELECT Branch, sum(Loans) AS total FROM loans_2025 GROUP BY ALL ORDER BY Branch",
    )
    .unwrap();
    assert_eq!((c.table.as_str(), c.rows), ("src9", 2));
    let bytes = c.parquet.unwrap();
    assert!(bytes.starts_with(b"PAR1") && bytes.ends_with(b"PAR1"));

    let q = with_table();
    assert_eq!(
        change(&mut e, &q, "insert into targets values ('Banani', 50)")
            .unwrap()
            .rows,
        1
    );
    assert_eq!(
        change(
            &mut e,
            &q,
            "update targets set total = total * 2 where Branch <> 'Banani'"
        )
        .unwrap()
        .rows,
        2
    );
    assert_eq!(
        change(&mut e, &q, "delete from targets where total > 3000")
            .unwrap()
            .rows,
        1
    );
    change(&mut e, &q, "alter table targets add column note varchar").unwrap();
    change(
        &mut e,
        &q,
        "alter table targets rename column total to goal",
    )
    .unwrap();
    change(
        &mut e,
        &q,
        "update targets as t set note = l.Branch from loans_2025 l where l.Branch = t.Branch and l.Year = 2025",
    )
    .unwrap();
    let last = change(
        &mut e,
        &q,
        "alter table targets alter column goal type bigint",
    )
    .unwrap();
    assert_eq!(
        all(&mut e, &q, "select * from targets order by Branch"),
        [["Banani", "50", ""], ["Motijheel", "600", "Motijheel"]]
    );
    // Nothing is left behind: no working copies, no files.
    assert!(e.raw_for_tests("select * from temp.targets").is_err());
    assert!(
        e.raw_for_tests("select * from memory.main.targets")
            .is_err()
    );
    assert_eq!(
        std::fs::read_dir(dir.path().join("exchange"))
            .unwrap()
            .count(),
        0
    );

    // The Parquet bytes load into a fresh engine as the same table.
    let dir2 = tempfile::tempdir().unwrap();
    let mut fresh = engine_with_folder(dir2.path());
    fresh
        .import_snapshot(&Id::new("src9").unwrap(), &last.parquet.unwrap())
        .unwrap();
    assert_eq!(
        all(
            &mut fresh,
            &q,
            "select Branch, goal from targets order by Branch"
        ),
        [["Banani", "50"], ["Motijheel", "600"]]
    );

    // A replace, then a drop.
    let c = change(
        &mut e,
        &q,
        "create or replace table targets as select * from targets where goal > 100",
    )
    .unwrap();
    assert_eq!((c.table.as_str(), c.rows), ("src9", 1));
    let c = change(&mut e, &q, "drop table targets").unwrap();
    assert!(c.parquet.is_none());
    assert!(e.raw_for_tests("select * from src_src9").is_err());
}

#[test]
fn changes_outside_sql_tables_never_reach_duckdb() {
    let dir = tempfile::tempdir().unwrap();
    let mut e = engine_with_folder(dir.path());
    let q = with_table();
    // targets is not loaded in this engine, but the checks come first.
    let out = dir.path().join("exchange").join("leak.csv");
    let out_s = out.to_str().unwrap().replace('\'', "''");
    for sql in [
        "update loans_2025 set Loans = 0".to_owned(),
        "delete from loans_2025".to_owned(),
        "insert into loans_2025 values ('x', 1, 2)".to_owned(),
        "drop table loans_2025".to_owned(),
        "alter table loans_2025 add column x int".to_owned(),
        "create table src_x as select 1".to_owned(),
        "create table loans_2025 as select 1".to_owned(),
        "create temp table x as select 1".to_owned(),
        format!("create table x as select * from read_csv('{out_s}')"),
        format!("insert into targets select * from '{out_s}'"),
        format!("copy targets to '{out_s}'"),
        "create table x as select current_setting('allowed_directories')".to_owned(),
        "update targets set total = getvariable('x')".to_owned(),
        "insert into targets values (1, 2) returning *".to_owned(),
        format!("create view v as select * from read_csv('{out_s}')"),
        "create temp view v as select 1".to_owned(),
        "drop view loans_2025".to_owned(),
        "create macro m() as 1".to_owned(),
        "insert into targets values (1, 2); drop table loans_2025".to_owned(),
        "with x as (delete from targets returning *) select * from x".to_owned(),
    ] {
        let r = e.run_sql(&q, &sql, 10, 30, Some(&Id::new("src10").unwrap()));
        assert!(r.is_err(), "ran: {sql}");
    }
    assert!(!out.exists());
    assert_eq!(all(&mut e, &q, "select count(*) from loans_2025"), [["3"]]);
    // A new table needs a fresh source ID.
    let r = e.run_sql(
        &q,
        "create table x2 as select 1 as a",
        10,
        30,
        Some(&Id::new("src1").unwrap()),
    );
    assert!(r.is_err());
    let r = e.run_sql(&q, "create table x2 as select 1 as a", 10, 30, None);
    assert!(r.is_err());
}

#[test]
fn without_its_own_folder_the_engine_makes_no_sql_tables() {
    let mut e = engine();
    let q = queries();
    let r = e.run_sql(
        &q,
        "create table x as select 1 as a",
        10,
        30,
        Some(&Id::new("src9").unwrap()),
    );
    assert!(r.unwrap_err().to_string().contains("own folder"));
    assert!(e.raw_for_tests("select * from main.x").is_err());
}

/// `queries()` plus saved SQL views (source `vN`, pipeline `pvN`).
fn with_views(views: &[(&str, &str, &str)]) -> DataQueries {
    let mut q = queries();
    for (id, name, sql) in views {
        q.sources.push(
            serde_json::from_value(
                json!({"id": id, "display_name": name, "kind": {"type": "sql_view", "sql": sql}}),
            )
            .unwrap(),
        );
        q.pipelines.push(
            serde_json::from_value(
                json!({"id": format!("p{id}"), "input": {"source": id}, "name": name}),
            )
            .unwrap(),
        );
    }
    q.validate(&Limits::default()).unwrap();
    q
}

#[test]
fn saved_views_are_checked_test_run_and_read_live() {
    let mut e = engine();
    let q = queries();
    let new = Id::new("v1").unwrap();
    let made =
        |e: &mut Engine, q: &DataQueries, sql: &str| match e.run_sql(q, sql, 10, 30, Some(&new)) {
            Ok(SqlRun::Changed(c)) => Ok(c),
            Ok(SqlRun::Rows(_)) => panic!("{sql} only read"),
            Err(e) => Err(e.to_string()),
        };
    let c = made(
        &mut e,
        &q,
        "CREATE VIEW Totals AS SELECT Branch, sum(Loans) AS total FROM loans_2025 GROUP BY ALL",
    )
    .unwrap();
    assert_eq!((c.table.as_str(), c.parquet), ("v1", None));
    // A view whose query fails to run is refused when it is saved.
    let e2 = made(
        &mut e,
        &q,
        "CREATE VIEW Bad AS SELECT nothing FROM loans_2025",
    )
    .unwrap_err();
    assert!(e2.to_lowercase().contains("nothing"), "{e2}");

    // Saved, it reads live, and other views and reads can use it.
    let q = with_views(&[
        (
            "v1",
            "Totals",
            "SELECT Branch, sum(Loans) AS total FROM loans_2025 GROUP BY ALL",
        ),
        (
            "v2",
            "Busy",
            "SELECT t.Branch, b.Manager FROM totals t JOIN branches b USING (Branch) WHERE total > 1000",
        ),
    ]);
    assert_eq!(
        all(&mut e, &q, "SELECT * FROM totals ORDER BY Branch"),
        [["Gulshan", "1950.5"], ["Motijheel", "300"]]
    );
    assert_eq!(
        all(&mut e, &q, "SELECT * FROM busy"),
        [["Gulshan", "Rahim"]]
    );
    let rows = e.preview(&q, &Id::new("pv2").unwrap(), 0, 10).unwrap();
    assert_eq!(rows.rows.len(), 1);

    // Replace and drop name the view's own source.
    let c = made(&mut e, &q, "CREATE OR REPLACE VIEW totals AS SELECT 1 AS x").unwrap();
    assert_eq!(c.table.as_str(), "v1");
    let c = made(&mut e, &q, "DROP VIEW busy").unwrap();
    assert_eq!(c.table.as_str(), "v2");
    let loops = made(
        &mut e,
        &q,
        "CREATE OR REPLACE VIEW totals AS SELECT * FROM totals",
    )
    .unwrap_err();
    assert!(loops.contains("can't read itself"), "{loops}");
    let rows = made(&mut e, &q, "DELETE FROM totals").unwrap_err();
    assert!(rows.contains("CREATE OR REPLACE VIEW"), "{rows}");
}
