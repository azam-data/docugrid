//! The locked DuckDB engine, in-process, against the real pinned library.
//!
//! These prove the DuckDB half of the sandbox: what the configuration lock
//! refuses even if a statement somehow reached it, the SELECT-only gate, the
//! hash check, and that pipelines compile to correct, parameterised SQL.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use dgd_dataworker::duck::{Cell, DuckError, DuckLib};
use dgd_dataworker::engine::{Engine, MAX_MATERIALIZE_ROWS};
use dgd_dataworker::fixtures::fixture_lib;
use dgd_dataworker::protocol::EngineSettings;
use docugrid_pipeline::{DataQueries, Delimiter, ExternalPath, Id, Limits, Source};
use serde_json::json;

fn lib() -> DuckLib {
    fixture_lib().expect("DuckDB library (run scripts/fetch-duckdb)")
}

fn path_text(p: &Path) -> String {
    p.to_str().unwrap().to_owned()
}

fn engine(allowed: &[&Path]) -> Engine {
    let settings = EngineSettings {
        allowed_paths: allowed
            .iter()
            .map(|p| ExternalPath::new(&path_text(p)).unwrap())
            .collect(),
        ..EngineSettings::default()
    };
    Engine::open(&lib(), settings).expect("engine opens")
}

fn queries(v: serde_json::Value) -> DataQueries {
    DataQueries::from_json(v.to_string().as_bytes(), &Limits::default()).unwrap()
}

fn id(s: &str) -> Id {
    Id::new(s).unwrap()
}

#[test]
fn library_hash_is_checked() {
    let l = lib();
    assert_eq!(l.version(), "v1.5.4");
    assert_eq!(Some(l.sha256()), dgd_dataworker::duck::expected_sha256());

    // Same file, wrong expected hash.
    let wrong = "0".repeat(64);
    match DuckLib::load_verified(l.path(), &wrong) {
        Err(DuckError::HashMismatch { .. }) => {}
        other => panic!("expected a hash mismatch, got {other:?}"),
    }

    // A tampered copy (one byte appended) is refused before it is loaded.
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join(dgd_dataworker::duck::LIBRARY_FILE_NAME);
    let mut bytes = std::fs::read(l.path()).unwrap();
    bytes.push(0);
    std::fs::write(&copy, bytes).unwrap();
    match DuckLib::load_verified(&copy, dgd_dataworker::duck::expected_sha256().unwrap()) {
        Err(DuckError::HashMismatch { found, .. }) => assert_ne!(found, l.sha256()),
        other => panic!("expected a hash mismatch, got {other:?}"),
    }

    // Relative paths are refused outright.
    assert!(matches!(
        DuckLib::load_verified(Path::new("duckdb.dll"), &wrong),
        Err(DuckError::Load(_))
    ));
}

#[test]
fn configuration_is_locked_down() {
    let dir = tempfile::tempdir().unwrap();
    let allowed = dir.path().join("allowed.csv");
    let other = dir.path().join("other.csv");
    std::fs::write(&allowed, "a,b\n1,2\n").unwrap();
    std::fs::write(&other, "a,b\n3,4\n").unwrap();
    let e = engine(&[&allowed]);
    e.verify_locked().unwrap();

    // The allowed file is readable; nothing else is.
    let ok = e
        .raw_for_tests(&format!(
            "SELECT * FROM read_csv('{}')",
            path_text(&allowed)
        ))
        .unwrap();
    assert_eq!(ok.rows, vec![vec![Cell::Int(1), Cell::Int(2)]]);

    let refused = [
        format!("SELECT * FROM read_csv('{}')", path_text(&other)),
        format!("SELECT * FROM read_text('{}')", path_text(&other)),
        format!("SELECT * FROM glob('{}')", path_text(dir.path())),
        format!(
            "COPY (SELECT 1) TO '{}'",
            path_text(&dir.path().join("out.csv"))
        ),
        format!("COPY (SELECT 1) TO '{}'", path_text(&allowed)),
        format!("ATTACH '{}' AS x", path_text(&dir.path().join("x.duckdb"))),
        "INSTALL httpfs".to_owned(),
        "LOAD httpfs".to_owned(),
        "SELECT * FROM read_csv('https://example.com/a.csv')".to_owned(),
        "SET enable_external_access = true".to_owned(),
        "SET lock_configuration = false".to_owned(),
        "SET allowed_paths = ['/']".to_owned(),
        "SET autoload_known_extensions = true".to_owned(),
        "RESET enable_external_access".to_owned(),
        "PRAGMA enable_external_access".to_owned(),
    ];
    for sql in &refused {
        assert!(e.raw_for_tests(sql).is_err(), "should be refused: {sql}");
    }
    // The CSV that COPY tried to overwrite is untouched.
    assert_eq!(std::fs::read_to_string(&allowed).unwrap(), "a,b\n1,2\n");
}

#[test]
fn only_single_select_statements_pass_the_gate() {
    let e = engine(&[]);
    assert!(e.select_gate_for_tests("SELECT 42 AS answer").is_ok());
    for sql in [
        "CREATE TABLE t (x INTEGER)",
        "SELECT 1; SELECT 2",
        "SELECT 1; DROP TABLE x",
        "PRAGMA database_list",
        "CALL pragma_version()",
        "SET threads = 4",
        "INSERT INTO t VALUES (1)",
        "EXPLAIN SELECT 1",
        "COPY (SELECT 1) TO 'x.csv'",
        "",
    ] {
        assert!(
            e.select_gate_for_tests(sql).is_err(),
            "should be refused: {sql:?}"
        );
    }
}

#[test]
fn untrusted_linked_files_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let csv = dir.path().join("loans.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let mut e = engine(&[]);
    let src: Source = serde_json::from_value(json!({
        "id": "loans", "display_name": "loans.csv",
        "kind": {"type": "csv", "path": path_text(&csv)}
    }))
    .unwrap();
    let err = e.register_sources(&[src]).unwrap_err();
    assert!(err.0.contains("not trusted"), "{err}");
}

fn loans_csv(dir: &Path) -> std::path::PathBuf {
    let csv = dir.join("loans.csv");
    std::fs::write(
        &csv,
        "branch,product,balance,npl\n\
         Gulshan,SME,100.5,false\n\
         Gulshan,Retail,50,true\n\
         Motijheel,SME,200,false\n\
         Motijheel,SME,25,true\n\
         Uttara,Retail,10,false\n",
    )
    .unwrap();
    csv
}

#[test]
fn pipelines_run_against_duckdb() {
    let dir = tempfile::tempdir().unwrap();
    let csv = loans_csv(dir.path());
    let mut e = engine(&[&csv]);
    let q = queries(json!({
        "version": 1,
        "sources": [{"id": "loans", "display_name": "loans.csv",
                     "kind": {"type": "csv", "path": path_text(&csv)}}],
        "pipelines": [
            {"id": "by_branch", "input": {"source": "loans"}, "steps": [
                {"op": "filter", "condition": {"kind": "compare",
                    "left": {"kind": "column", "name": "balance"}, "op": "gt",
                    "right": {"kind": "literal", "value": 20}}},
                {"op": "group", "by": ["branch"], "aggregates": [
                    {"name": "Total", "function": "sum", "column": "balance"},
                    {"name": "Loans", "function": "count"}]},
                {"op": "sort", "by": [{"column": "Total", "descending": true}]}
            ]},
            {"id": "sme_npl", "input": {"pipeline": "by_branch"}, "steps": [
                {"op": "limit", "count": 1}
            ]}
        ]
    }));
    e.register_sources(&q.sources).unwrap();
    let rows = e.preview(&q, &id("by_branch"), 0, 100).unwrap();
    assert_eq!(rows.columns, ["branch", "Total", "Loans"]);
    assert_eq!(
        rows.rows,
        vec![
            vec![
                Cell::Text("Motijheel".into()),
                Cell::Number(225.0),
                Cell::Int(2)
            ],
            vec![
                Cell::Text("Gulshan".into()),
                Cell::Number(150.5),
                Cell::Int(2)
            ],
        ]
    );
    assert_eq!(e.count(&q, &id("by_branch")).unwrap(), 2);
    // Paging keeps the sort order.
    let page = e.preview(&q, &id("by_branch"), 1, 1).unwrap();
    assert_eq!(page.rows[0][0], Cell::Text("Gulshan".into()));
    // Pipelines can read pipelines.
    let top = e.preview(&q, &id("sme_npl"), 0, 10).unwrap();
    assert_eq!(top.rows.len(), 1);
    // Materialize returns everything under the guardrail.
    assert_eq!(
        e.materialize(&q, &id("by_branch"), 50_000)
            .unwrap()
            .unwrap()
            .rows
            .len(),
        2
    );
}

#[test]
fn hostile_text_stays_data() {
    let dir = tempfile::tempdir().unwrap();
    let csv = loans_csv(dir.path());
    let mut e = engine(&[&csv]);
    let payload = "x'); COPY (SELECT 1) TO '/tmp/pwned.csv'; --";
    let q = queries(json!({
        "version": 1,
        "sources": [{"id": "loans", "display_name": "loans.csv",
                     "kind": {"type": "csv", "path": path_text(&csv)}}],
        "pipelines": [{"id": "p", "input": {"source": "loans"}, "steps": [
            {"op": "calculated_column", "name": "x\" FROM t; DROP TABLE y; --",
             "expr": {"kind": "literal", "value": payload}},
            {"op": "filter", "condition": {"kind": "text",
                "expr": {"kind": "column", "name": "branch"}, "op": "contains",
                "text": payload}}
        ]}]
    }));
    e.register_sources(&q.sources).unwrap();
    // The filter matches nothing, and nothing else happened.
    assert_eq!(e.count(&q, &id("p")).unwrap(), 0);
    let q2 = queries(json!({
        "version": 1,
        "sources": [{"id": "loans", "display_name": "loans.csv",
                     "kind": {"type": "csv", "path": path_text(&csv)}}],
        "pipelines": [{"id": "p", "input": {"source": "loans"}, "steps": [
            {"op": "calculated_column", "name": "x\" FROM t; DROP TABLE y; --",
             "expr": {"kind": "literal", "value": payload}},
            {"op": "limit", "count": 1}
        ]}]
    }));
    let rows = e.preview(&q2, &id("p"), 0, 10).unwrap();
    assert_eq!(rows.columns.last().unwrap(), "x\" FROM t; DROP TABLE y; --");
    assert_eq!(rows.rows[0].last().unwrap(), &Cell::Text(payload.into()));
    assert!(!Path::new("/tmp/pwned.csv").exists());
}

#[test]
fn pasted_data_and_the_row_guardrail() {
    let mut e = engine(&[]);
    let s = e
        .import_text(
            &id("paste"),
            "Branch\tLoans\tDate\nGulshan\t1,250.50\t2026-03-31\nMotijheel\t(300.00)\t2026-03-31\n",
            Delimiter::Auto,
            None,
        )
        .unwrap();
    assert_eq!(s.rows, 2);
    assert_eq!(
        s.columns,
        vec![
            ("Branch".into(), "VARCHAR".into()),
            ("Loans".into(), "DOUBLE".into()),
            ("Date".into(), "DATE".into())
        ]
    );
    let q = queries(json!({
        "version": 1,
        "sources": [{"id": "paste", "display_name": "Pasted", "kind": {"type": "clipboard"}}],
        "pipelines": [{"id": "p", "input": {"source": "paste"}, "steps": [
            {"op": "filter", "condition": {"kind": "compare",
                "left": {"kind": "column", "name": "Date"}, "op": "eq",
                "right": {"kind": "literal", "value": {"date": "2026-03-31"}}}},
            {"op": "group", "by": [], "aggregates": [
                {"name": "Net", "function": "sum", "column": "Loans"}]}
        ]}]
    }));
    let rows = e.preview(&q, &id("p"), 0, 10).unwrap();
    assert_eq!(rows.rows, vec![vec![Cell::Number(950.5)]]);

    // 60,000 pasted rows: preview works, materialize is refused.
    let mut big = String::from("n\n");
    for i in 0..60_000 {
        big.push_str(&i.to_string());
        big.push('\n');
    }
    e.import_text(&id("big"), &big, Delimiter::Auto, Some(true))
        .unwrap();
    let q = queries(json!({
        "version": 1,
        "sources": [{"id": "big", "display_name": "Pasted", "kind": {"type": "clipboard"}}],
        "pipelines": [{"id": "all", "input": {"source": "big"}}]
    }));
    assert_eq!(e.count(&q, &id("all")).unwrap(), 60_000);
    match e.materialize(&q, &id("all"), u64::MAX).unwrap() {
        Err((rows, limit)) => {
            assert_eq!(rows, 60_000);
            assert_eq!(limit, MAX_MATERIALIZE_ROWS);
        }
        Ok(_) => panic!("60,000 rows must hit the 50,000-row guardrail"),
    }
    assert_eq!(
        e.preview(&q, &id("all"), 59_990, 1000).unwrap().rows.len(),
        10
    );
}

/// Runs one pipeline over two pasted tables and returns its rows as text.
fn run_steps(e: &mut Engine, steps: serde_json::Value) -> (Vec<String>, Vec<Vec<String>>) {
    let q = queries(json!({
        "version": 1,
        "sources": [
            {"id": "deals", "display_name": "Deals", "kind": {"type": "clipboard"}},
            {"id": "rates", "display_name": "Rates", "kind": {"type": "clipboard"}},
            {"id": "more", "display_name": "More", "kind": {"type": "clipboard"}}
        ],
        "pipelines": [
            {"id": "p", "input": {"source": "deals"}, "steps": steps},
            {"id": "r", "input": {"source": "rates"}}
        ]
    }));
    let rows = e.preview(&q, &id("p"), 0, 100).unwrap();
    let text = |c: &Cell| match c {
        Cell::Null(()) => String::new(),
        Cell::Bool(b) => b.to_string(),
        Cell::Int(i) => i.to_string(),
        Cell::Number(n) => n.to_string(),
        Cell::Text(t) => t.clone(),
    };
    (
        rows.columns,
        rows.rows
            .iter()
            .map(|r| r.iter().map(text).collect())
            .collect(),
    )
}

#[test]
fn part_3_steps_run_against_duckdb() {
    let mut e = engine(&[]);
    e.import_text(
        &id("deals"),
        "Branch\tDate\tAmount\tCode\nGulshan\t2026-01-05\t100\tA-1\n\t2026-01-20\t50\tB-22\nMotijheel\t2026-02-03\t30\tA-3\n",
        Delimiter::Auto,
        None,
    )
    .unwrap();
    e.import_text(
        &id("rates"),
        "Date\tRate\n2026-01-01\t110\n2026-01-15\t111\n2026-02-01\t112\n",
        Delimiter::Auto,
        None,
    )
    .unwrap();
    e.import_text(
        &id("more"),
        "Branch\tAmount\nUttara\t7\n",
        Delimiter::Auto,
        None,
    )
    .unwrap();

    // Nearest earlier match: each deal gets the rate on or before its date.
    let (cols, rows) = run_steps(
        &mut e,
        json!([{"op": "join", "right": {"pipeline": "r"}, "how": "asof",
                "on": [{"left": "Date", "right": "Date"}],
                "columns": [{"column": "Rate", "as": "Rate"}]},
               {"op": "sort", "by": [{"column": "Date"}]}]),
    );
    assert_eq!(cols.last().unwrap(), "Rate");
    let rates: Vec<&str> = rows.iter().map(|r| r[4].as_str()).collect();
    assert_eq!(rates, ["110", "111", "112"]);

    // Fill down, then a running total and rank.
    let (_, rows) = run_steps(
        &mut e,
        json!([{"op": "fill_down", "columns": ["Branch"]},
               {"op": "window", "name": "Running", "function": "running_total",
                "column": "Amount", "order_by": [{"column": "Date"}]},
               {"op": "window", "name": "Share", "function": "percent_of_total", "column": "Amount"},
               {"op": "window", "name": "Rank", "function": "rank",
                "order_by": [{"column": "Amount", "descending": true}]},
               {"op": "sort", "by": [{"column": "Date"}]}]),
    );
    assert_eq!(rows[1][0], "Gulshan", "{rows:?}");
    let running: Vec<&str> = rows.iter().map(|r| r[4].as_str()).collect();
    assert_eq!(running, ["100", "150", "180"]);
    assert!(rows[0][5].starts_with("0.55"), "{rows:?}");
    assert_eq!(rows[2][6], "3");

    // Split, replace, change type and pattern steps.
    let (cols, rows) = run_steps(
        &mut e,
        json!([{"op": "split_column", "column": "Code", "separator": "-", "into": ["Kind", "No"]},
               {"op": "change_type", "columns": ["No"], "to": "whole"},
               {"op": "replace_values", "columns": ["Kind"], "find": "A", "replace": "Asset"},
               {"op": "filter", "condition": {"kind": "text", "expr": {"kind": "column", "name": "Code"},
                "op": "matches_pattern", "text": "^a-\\d$"}},
               {"op": "calculated_column", "name": "Digits", "expr": {"kind": "call",
                "function": "extract_pattern", "args": [{"kind": "column", "name": "Code"},
                {"kind": "literal", "value": "[0-9]+"}]}},
               {"op": "calculated_column", "name": "Q", "expr": {"kind": "call",
                "function": "quarter", "args": [{"kind": "column", "name": "Date"}]}},
               {"op": "calculated_column", "name": "End", "expr": {"kind": "call",
                "function": "month_end", "args": [{"kind": "column", "name": "Date"}]}},
               {"op": "sort", "by": [{"column": "Date"}]}]),
    );
    assert_eq!(&cols[4..], ["Kind", "No", "Digits", "Q", "End"]);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[0][4..], ["Asset", "1", "1", "1", "2026-01-31"]);
    assert_eq!(rows[1][8], "2026-02-28");

    // Unpivot, then a group with subtotals and a grand total.
    let (cols, rows) = run_steps(
        &mut e,
        json!([{"op": "fill_down", "columns": ["Branch"]},
               {"op": "change_type", "columns": ["Amount"], "to": "text"},
               {"op": "unpivot", "columns": ["Amount", "Code"], "name": "Field", "value": "Value"},
               {"op": "group", "by": ["Branch", "Field"], "totals": "subtotals",
                "aggregates": [{"name": "Rows", "function": "count"}]}]),
    );
    assert_eq!(cols, ["Branch", "Field", "Rows"]);
    let last = rows.last().unwrap();
    assert_eq!(last[..], ["Total", "Total", "6"], "{rows:?}");
    assert!(
        rows.iter().any(|r| r[..] == ["Gulshan", "Total", "4"]),
        "{rows:?}"
    );

    // A pivot on two fields joined into one key, with two summaries.
    let (cols, rows) = run_steps(
        &mut e,
        json!([{"op": "fill_down", "columns": ["Branch"]},
               {"op": "calculated_column", "name": "Key", "expr": {"kind": "call",
                "function": "concat", "args": [{"kind": "column", "name": "Branch"},
                {"kind": "literal", "value": " · "}, {"kind": "call", "function": "extract_pattern",
                "args": [{"kind": "column", "name": "Code"}, {"kind": "literal", "value": "^[A-Z]"}]}]}},
               {"op": "pivot", "rows": [], "pivot_column": "Key",
                "values": [{"value": "Gulshan · A", "as": "Gulshan · A"},
                           {"value": "Gulshan · B", "as": "Gulshan · B"}],
                "function": "sum", "column": "Amount",
                "measures": [{"function": "count", "names": ["n GA", "n GB"]}]}]),
    );
    assert_eq!(cols, ["Gulshan · A", "Gulshan · B", "n GA", "n GB"]);
    assert_eq!(rows, [["100", "50", "1", "1"]], "{rows:?}");

    // Total rows and Total columns of a pivot (Phase 18).
    e.import_text(
        &id("deals"),
        "Region\tBranch\tMonth\tAmount\nEast\t9\tJan\t10\nEast\t9\tJan\t30\nEast\t10\tFeb\t5\n\
         West\t2\tJan\t7\nWest\t2\tMar\t100\n",
        Delimiter::Auto,
        None,
    )
    .unwrap();
    let pivot = |more: serde_json::Value| {
        let mut step = json!({"op": "pivot", "rows": ["Region", "Branch"], "pivot_column": "Month",
            "values": [{"value": "Jan", "as": "Jan"}, {"value": "Feb", "as": "Feb"}],
            "function": "average", "column": "Amount", "total_names": ["Total"]});
        let more = more.as_object().unwrap().clone();
        step.as_object_mut().unwrap().extend(more);
        json!([step])
    };
    let (cols, rows) = run_steps(&mut e, pivot(json!({"totals": "subtotals"})));
    assert_eq!(cols, ["Region", "Branch", "Jan", "Feb", "Total"]);
    // Averages of the rows, not of the cells; March is not among the columns.
    // Branch 9 stands before 10.
    let (a, b, east) = (
        ["East", "9", "20", "", "20"],
        ["East", "10", "", "5", "5"],
        ["East", "Total", "20", "5", "15"],
    );
    let (c, west, all) = (
        ["West", "2", "7", "", "7"],
        ["West", "Total", "7", "", "7"],
        ["Total", "Total", "15.666666666666666", "5", "13"],
    );
    assert_eq!(rows, [a, b, east, c, west, all], "{rows:?}");
    let on_top = json!({"totals": "subtotals", "subtotals_on_top": true});
    let (_, rows) = run_steps(&mut e, pivot(on_top));
    assert_eq!(rows, [east, a, b, west, c, all], "{rows:?}");
    let (_, rows) = run_steps(&mut e, pivot(json!({"totals": "grand"})));
    assert_eq!(rows, [a, b, c, all], "{rows:?}");

    // The order of the rows and which are kept: a subtotal stays with its
    // group, and totals still count what is left out.
    let by_total = json!({"totals": "subtotals", "arrange": {
        "order": [{"field": "Region", "by": {"summary": 1}},
            {"field": "Branch", "by": {"summary": 1}}],
        "keep": [{"field": "Branch", "summary": 1, "test": {"bottom": 1}}]}});
    let (_, rows) = run_steps(&mut e, pivot(by_total));
    assert_eq!(rows, [c, west, b, east, all], "{rows:?}");
    let few = json!({"totals": "subtotals", "arrange": {
        "keep": [{"field": "Branch", "summary": 1, "test": {"is": {"op": "gt", "value": 10.0}}}]}});
    let (_, rows) = run_steps(&mut e, pivot(few));
    assert_eq!(rows, [a, east, all], "{rows:?}");
    let call = |function: &str, more: &[serde_json::Value]| {
        let mut args = vec![json!({"kind": "column", "name": "Amount"})];
        args.extend_from_slice(more);
        json!({"op": "calculated_column", "name": "New",
            "expr": {"kind": "call", "function": function, "args": args}})
    };
    let in_order = |by: &str, field: &str| {
        json!({"op": "group", "by": [field], "totals": "grand",
            "aggregates": [{"name": "N", "function": "count"}],
            "arrange": {"order": [{"field": field, "by": by}]}})
    };
    let (_, rows) = run_steps(&mut e, json!([in_order("calendar", "Month")]));
    assert_eq!(
        rows,
        [["Jan", "3"], ["Feb", "1"], ["Mar", "1"], ["Total", "5"]]
    );
    let (_, rows) = run_steps(&mut e, json!([in_order("label", "Branch")]));
    assert_eq!(rows, [["2", "2"], ["9", "2"], ["10", "1"], ["Total", "5"]]);
    for (size, labels) in [
        (json!(5), ["5 to 10", "10 to 15", "30 to 35", "100 to 105"]),
        (
            json!(0.5),
            ["5.0 to 5.5", "7.0 to 7.5", "10.0 to 10.5", "30.0 to 30.5"],
        ),
    ] {
        let range = call("number_range", &[json!({"kind": "literal", "value": size})]);
        let (_, rows) = run_steps(&mut e, json!([range, in_order("ranges", "New")]));
        let shown: Vec<&str> = rows.iter().map(|r| r[0].as_str()).take(4).collect();
        assert_eq!(shown, labels, "{rows:?}");
    }
    let day = |d: &str| json!({"kind": "literal", "value": {"date": d}});
    let week = json!({"op": "calculated_column", "name": "New",
        "expr": {"kind": "call", "function": "week_start", "args": [day("2026-02-07")]}});
    let (_, rows) = run_steps(&mut e, json!([week, {"op": "limit", "count": 1}]));
    assert_eq!(rows[0].last().unwrap(), "2026-02-01", "the Sunday before");

    // The summaries that go by the spread or by the order of the rows.
    let by_region = |before: serde_json::Value, functions: &[&str], column: &str| {
        let each = functions
            .iter()
            .map(|f| json!({"name": f, "function": f, "column": column}));
        let mut steps = before.as_array().unwrap().clone();
        steps.push(json!({"op": "group", "by": ["Region"], "totals": "grand",
            "aggregates": each.collect::<Vec<_>>()}));
        serde_json::Value::Array(steps)
    };
    let all = ["first", "last", "product", "variance", "standard_deviation"];
    let (_, rows) = run_steps(&mut e, by_region(json!([]), &all, "Amount"));
    assert_eq!(rows[0][..5], ["East", "10", "5", "1500", "175"], "{rows:?}");
    assert!(rows[0][5].starts_with("13.2287"), "{rows:?}");
    assert_eq!(
        rows[1][..5],
        ["West", "7", "100", "700", "4324.5"],
        "{rows:?}"
    );
    assert_eq!(rows[2][..4], ["Total", "10", "100", "1050000"], "{rows:?}");
    // A single number has no spread.
    let (_, rows) = run_steps(
        &mut e,
        json!([{"op": "group", "by": ["Month"], "aggregates": [
                    {"name": "V", "function": "variance", "column": "Amount"}]},
               {"op": "sort", "by": [{"column": "Month"}]}]),
    );
    assert_eq!(rows[0], ["Feb", ""], "{rows:?}");
    // The order is certain after every kind of step: East's first and last,
    // and West's.
    let other = json!([{"column": "Amount", "as": "Other"}]);
    for (before, column, want) in [
        (
            json!([{"op": "select", "columns": ["Region", "Amount"]},
                   {"op": "sort", "by": [{"column": "Amount", "descending": true}]}]),
            "Amount",
            ["30", "5", "100", "7"],
        ),
        (
            json!([{"op": "append", "right": {"source": "deals"}}, {"op": "limit", "count": 6}]),
            "Amount",
            ["10", "10", "7", "100"],
        ),
        (
            json!([{"op": "fill_down", "columns": ["Region"]}, {"op": "distinct"}]),
            "Amount",
            ["10", "5", "7", "100"],
        ),
        (
            json!([{"op": "unpivot", "columns": ["Amount", "Branch"], "name": "F", "value": "V"}]),
            "V",
            ["10", "10", "7", "2"],
        ),
        (
            json!([{"op": "join", "right": {"source": "deals"}, "how": "left",
                    "on": [{"left": "Region", "right": "Region"}], "columns": other}]),
            "Other",
            ["5", "30", "7", "100"],
        ),
    ] {
        let (_, rows) = run_steps(
            &mut e,
            by_region(before.clone(), &["first", "last"], column),
        );
        let got = [&rows[0][1], &rows[0][2], &rows[1][1], &rows[1][2]];
        assert_eq!(got, want, "{before}");
    }
    // In a pivot, each cell's own first; the Total column's is of the row.
    let first = json!({"function": "first", "totals": "grand"});
    let (_, rows) = run_steps(&mut e, pivot(first));
    assert_eq!(rows[0], ["East", "9", "10", "", "10"], "{rows:?}");
    assert_eq!(rows[3], ["Total", "Total", "10", "5", "10"], "{rows:?}");

    // Running totals along a row field, in the order of the rows, and along
    // the columns.
    let along = |field: &str| {
        json!({"function": "sum", "totals": "subtotals",
            "show": {"kind": "running_total", "field": field}})
    };
    let (_, rows) = run_steps(&mut e, pivot(along("Branch")));
    assert_eq!(rows[0], ["East", "9", "40", "", "40"], "{rows:?}");
    assert_eq!(rows[1], ["East", "10", "40", "5", "45"], "{rows:?}");
    assert_eq!(rows[2], ["East", "Total", "", "", ""], "{rows:?}");
    let (_, rows) = run_steps(&mut e, pivot(along("Region")));
    assert_eq!(rows[2], ["East", "Total", "40", "5", "45"], "{rows:?}");
    assert_eq!(rows[4], ["West", "Total", "47", "5", "52"], "{rows:?}");
    let (_, rows) = run_steps(&mut e, pivot(along("Month")));
    assert_eq!(rows[0], ["East", "9", "40", "40", ""], "{rows:?}");
    assert_eq!(rows[2], ["East", "Total", "40", "45", ""], "{rows:?}");

    // Append matches columns by name; a switched-off step is skipped.
    let q = queries(json!({
        "version": 1,
        "sources": [
            {"id": "deals", "display_name": "Deals", "kind": {"type": "clipboard"}},
            {"id": "more", "display_name": "More", "kind": {"type": "clipboard"}}
        ],
        "pipelines": [{"id": "p", "input": {"source": "deals"}, "off": [1], "steps": [
            {"op": "append", "right": {"source": "more"}},
            {"op": "limit", "count": 1}
        ]}]
    }));
    let rows = e.preview(&q, &id("p"), 0, 100).unwrap();
    // The five deals of the pivots above, and the one row of "more".
    assert_eq!(rows.rows.len(), 6);
}

/// Part 4b-7d: a Related columns step reads the linked table through the
/// relationship, keeps every row once, and follows a changed link.
#[test]
fn related_columns_follow_the_relationship() {
    let mut e = engine(&[]);
    e.import_text(
        &id("sales"),
        "Cust\tAmount\nc1\t10\nc2\t20\nc1\t5\nc9\t1\n\t2\n",
        Delimiter::Auto,
        None,
    )
    .unwrap();
    // c2 appears twice: the step still brings one row per sale.
    e.import_text(
        &id("custs"),
        "Id\tRegion\tCode\nc1\tNorth\tc2\nc2\tSouth\tc1\nc2\tSouth\tc1\n",
        Delimiter::Auto,
        None,
    )
    .unwrap();
    let q = |column: &str, steps: serde_json::Value| {
        queries(json!({
            "version": 1,
            "sources": [
                {"id": "sales", "display_name": "Sales", "kind": {"type": "clipboard"}},
                {"id": "custs", "display_name": "Customers", "kind": {"type": "clipboard"}}
            ],
            "pipelines": [
                {"id": "s", "input": {"source": "sales"}},
                {"id": "c", "input": {"source": "custs"}},
                {"id": "v", "input": {"pipeline": "s"}, "name": "By region", "steps": steps}
            ],
            "relationships": [
                {"id": "link1", "many": "s", "many_column": "Cust", "one": "c", "one_column": column}
            ]
        }))
    };
    let steps = json!([
        {"op": "related", "relationship": "link1", "columns": [{"column": "Region", "as": "Region"}]},
        {"op": "group", "by": ["Region"], "aggregates": [{"name": "Total", "function": "sum", "column": "Amount"}]},
        {"op": "sort", "by": [{"column": "Region"}]}
    ]);
    let text = |c: &Cell| match c {
        Cell::Null(()) => String::new(),
        Cell::Int(i) => i.to_string(),
        Cell::Number(n) => n.to_string(),
        Cell::Text(t) => t.clone(),
        Cell::Bool(b) => b.to_string(),
    };
    let run = |e: &mut Engine, q: &DataQueries| -> Vec<Vec<String>> {
        let rows = e.preview(q, &id("v"), 0, 100).unwrap();
        rows.rows
            .iter()
            .map(|r| r.iter().map(text).collect())
            .collect()
    };
    let rows = run(&mut e, &q("Id", steps.clone()));
    assert_eq!(
        rows,
        [
            vec!["North".to_owned(), "15".to_owned()],
            vec!["South".to_owned(), "20".to_owned()],
            vec![String::new(), "3".to_owned()],
        ],
        "{rows:?}"
    );
    // The same view follows the link when it is changed to another column.
    let rows = run(&mut e, &q("Code", steps));
    assert_eq!(rows[0], ["North", "20"], "{rows:?}");
    assert_eq!(rows[1], ["South", "15"], "{rows:?}");
}
