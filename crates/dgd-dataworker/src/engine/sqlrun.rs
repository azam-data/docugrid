//! Data panel SQL (part 4b-6a): the worker's half of the three checks, and
//! running a checked read with a time limit.
//!
//! The parent already checked the text with sqlparser-rs. The worker does
//! not trust that: it repeats the check (layer 1), then asks DuckDB's own
//! parser the same questions without running anything (layer 2):
//!
//! * `duckdb_extract_statements` must find exactly one statement;
//! * `json_serialize_sql` must accept it (it only serializes SELECTs, so
//!   `PRAGMA`, `CALL`, `SHOW` and friends fail here) and its tree is walked
//!   again: every table a Data view or `WITH` name, no schema or catalogue,
//!   no file name, table functions only `range` / `generate_series` /
//!   `unnest`, every function on the allowlist, no placeholders;
//! * the Data views found must be exactly the ones sqlparser found;
//! * `duckdb_get_table_names` must name only those views (it gives no list
//!   for some valid reads, such as a join with `USING`; the walk stands then).
//!
//! A table that only a `WITH` name could shadow can never reach anything
//! else: every object DocuGrid or DuckDB keeps outside the Data views has a
//! reserved name (`src_`, `duckdb_`, `pg_`, `sqlite_`, ...) that `WITH` may
//! not use.
//!
//! If the two parsers disagree the statement is refused with "DocuGrid can't
//! check this syntax." Only then are the views it reads created (as temporary
//! views or tables over the compiled pipelines), and the statement is
//! prepared, must be a `SELECT` with no placeholders, and runs (layer 3: the
//! locked worker) under a watchdog that calls `duckdb_interrupt` at the time
//! limit. The parent kills the worker if it still has not answered 5 seconds
//! later.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use docugrid_pipeline::sql::{
    self, MAX_SQL_BYTES, SQL_TIMEOUT_RANGE, allowed_function, allowed_table_function, reserved_name,
};
use docugrid_pipeline::{DataQueries, Id, quote_ident};
use serde_json::Value;

use super::{Engine, EngineError, err};
use crate::duck::{Cell, Param, Rows};
use crate::protocol::MAX_PREVIEW_ROWS;

const CANT_CHECK: &str = "DocuGrid can't check this syntax";

/// The refusal when the two parsers disagree, with a short reason.
fn cant(why: &str) -> EngineError {
    err(format!("{CANT_CHECK} ({why})."))
}

/// What a Data panel SQL run returns.
#[derive(Debug, Clone, PartialEq)]
pub struct SqlOutcome {
    /// The first rows.
    pub rows: Rows,
    /// All rows the statement produced.
    pub total: u64,
    /// Time taken to run it, in milliseconds.
    pub millis: u64,
}

impl Engine {
    /// Checks and runs one read-only Data panel statement.
    pub fn run_sql(
        &self,
        queries: &DataQueries,
        text: &str,
        limit: u32,
        timeout_secs: u32,
    ) -> Result<SqlOutcome, EngineError> {
        if limit == 0 || limit > MAX_PREVIEW_ROWS {
            return Err(err("page size must be 1 to 1,000 rows"));
        }
        if !(SQL_TIMEOUT_RANGE.0..=SQL_TIMEOUT_RANGE.1).contains(&timeout_secs) {
            return Err(err("the time limit must be 5 to 300 seconds"));
        }
        if text.len() > MAX_SQL_BYTES {
            return Err(err("This SQL is longer than 64 KB."));
        }
        queries.validate(&self.limits)?;
        let names: BTreeMap<String, Id> = sql::sql_names(queries).into_iter().collect();

        // Layer 1 again, in this process.
        let checked = sql::check_read(text, &names).map_err(|e| err(e.0))?;

        // Layer 2: DuckDB's own parser.
        let walked = self.duckdb_check(&names, text)?;
        if walked != checked.tables {
            return Err(cant("the two checks found different tables"));
        }
        // DuckDB 1.5.4 gives no list for some valid reads (a join with USING,
        // unnest in FROM); the tree walk above has already named every table
        // then. Any name it does give must be one of the views found.
        for t in self.conn.table_names(text)?.unwrap_or_default() {
            let bare = t.trim_matches('"').to_ascii_lowercase();
            if bare.contains('.') || !checked.tables.contains(&bare) {
                return Err(cant(&format!("DuckDB also reads {t}")));
            }
        }
        self.run_checked(queries, &names, &checked.tables, text, limit, timeout_secs)
    }

    /// Layer 2 alone (statement count and the tree walk), for tests that
    /// prove it refuses hostile text even if layer 1 were skipped.
    #[doc(hidden)]
    pub fn duckdb_check_for_tests(
        &self,
        queries: &DataQueries,
        text: &str,
    ) -> Result<BTreeSet<String>, EngineError> {
        let names: BTreeMap<String, Id> = sql::sql_names(queries).into_iter().collect();
        self.duckdb_check(&names, text)
    }

    fn duckdb_check(
        &self,
        names: &BTreeMap<String, Id>,
        text: &str,
    ) -> Result<BTreeSet<String>, EngineError> {
        if self.conn.count_statements(text)? != 1 {
            return Err(cant("DuckDB counts a different number of statements"));
        }
        let json = match self
            .conn
            .query_select(
                "SELECT json_serialize_sql(CAST($1 AS VARCHAR)) AS tree",
                &[Param::Text(text.to_owned())],
                1,
            )?
            .rows
            .into_iter()
            .next()
            .and_then(|r| r.into_iter().next())
        {
            Some(Cell::Text(t)) => t,
            _ => return Err(cant("DuckDB gave no statement tree")),
        };
        walk_tree(&json, names)
    }

    fn run_checked(
        &self,
        queries: &DataQueries,
        names: &BTreeMap<String, Id>,
        tables: &BTreeSet<String>,
        text: &str,
        limit: u32,
        timeout_secs: u32,
    ) -> Result<SqlOutcome, EngineError> {
        // The views it reads, under their SQL names, for this run only.
        let mut made = Made {
            engine: self,
            objects: Vec::new(),
        };
        for name in tables {
            let id = &names[name];
            let (sql_text, params) = self.compiled(queries, id)?;
            let q = quote_ident(name);
            if params.is_empty() {
                self.conn
                    .execute_internal(&format!("CREATE TEMP VIEW {q} AS {sql_text}"))?;
                made.objects.push(format!("DROP VIEW IF EXISTS temp.{q}"));
            } else {
                self.conn.execute_internal_with(
                    &format!("CREATE TEMP TABLE {q} AS {sql_text}"),
                    &params,
                )?;
                made.objects.push(format!("DROP TABLE IF EXISTS temp.{q}"));
            }
        }

        // Layer 3: run under the watchdog.
        let (stop, wait) = mpsc::channel::<()>();
        let stopper = self.conn.interrupter();
        let limit_after = Duration::from_secs(u64::from(timeout_secs));
        let dog = std::thread::spawn(move || {
            if wait.recv_timeout(limit_after) == Err(mpsc::RecvTimeoutError::Timeout) {
                stopper.interrupt();
                true
            } else {
                false
            }
        });
        let started = Instant::now();
        let result = self.conn.query_user_select(text, limit as usize);
        let millis = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let _ = stop.send(());
        let fired = dog.join().unwrap_or(true);
        drop(made);
        match result {
            Ok((rows, total)) => Ok(SqlOutcome {
                rows,
                total,
                millis,
            }),
            Err(_) if fired => Err(err(format!(
                "The query took longer than {timeout_secs} seconds and was stopped."
            ))),
            Err(e) => Err(e.into()),
        }
    }
}

/// Drops the temporary views and tables of one run, whatever happens.
struct Made<'a> {
    engine: &'a Engine,
    objects: Vec<String>,
}

impl Drop for Made<'_> {
    fn drop(&mut self) {
        for sql in &self.objects {
            let _ = self.engine.conn.execute_internal(sql);
        }
    }
}

/// Table kinds a FROM clause may hold in DuckDB's serialized tree.
const TABLE_REFS: [&str; 8] = [
    "BASE_TABLE",
    "SUBQUERY",
    "JOIN",
    "TABLE_FUNCTION",
    "EXPRESSION_LIST",
    "EMPTY",
    "PIVOT",
    "SHOW_REF",
];

/// Keys whose value is a table reference.
const TABLE_KEYS: [&str; 4] = ["from_table", "left", "right", "source"];

struct Walk<'a> {
    views: &'a BTreeMap<String, Id>,
    ctes: BTreeSet<String>,
    found: BTreeSet<String>,
}

/// Walks the tree `json_serialize_sql` produced. Returns the Data views read.
pub(crate) fn walk_tree(
    json: &str,
    views: &BTreeMap<String, Id>,
) -> Result<BTreeSet<String>, EngineError> {
    let v: Value = serde_json::from_str(json).map_err(|_| cant("unreadable statement tree"))?;
    if v.get("error") != Some(&Value::Bool(false)) {
        return Err(cant("DuckDB reads this as something other than a query"));
    }
    match v.get("statements").and_then(Value::as_array) {
        Some(s) if s.len() == 1 => {}
        _ => return Err(cant("DuckDB counts a different number of statements")),
    }
    let mut w = Walk {
        views,
        ctes: BTreeSet::new(),
        found: BTreeSet::new(),
    };
    collect_ctes(&v, &mut w.ctes);
    if w.ctes.iter().any(|c| reserved_name(c)) {
        return Err(cant("a WITH name is reserved"));
    }
    w.node(&v, false)?;
    Ok(w.found)
}

fn collect_ctes(v: &Value, out: &mut BTreeSet<String>) {
    match v {
        Value::Array(a) => a.iter().for_each(|x| collect_ctes(x, out)),
        Value::Object(o) => {
            if let Some(map) = o
                .get("cte_map")
                .and_then(|m| m.get("map"))
                .and_then(Value::as_array)
            {
                for e in map {
                    if let Some(k) = e.get("key").and_then(Value::as_str) {
                        out.insert(k.to_ascii_lowercase());
                    }
                }
            }
            o.values().for_each(|x| collect_ctes(x, out));
        }
        _ => {}
    }
}

fn empty(o: &serde_json::Map<String, Value>, key: &str) -> bool {
    match o.get(key) {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => s.is_empty(),
        Some(_) => false,
    }
}

impl Walk<'_> {
    fn node(&mut self, v: &Value, table_function: bool) -> Result<(), EngineError> {
        match v {
            Value::Array(a) => {
                for x in a {
                    self.node(x, false)?;
                }
                Ok(())
            }
            Value::Object(o) => {
                let expr = o.contains_key("class");
                let ty = o.get("type").and_then(Value::as_str);
                if o.get("class").and_then(Value::as_str) == Some("PARAMETER")
                    || ty == Some("VALUE_PARAMETER")
                {
                    return Err(err("Placeholders such as $1 or ? can't be used here."));
                }
                if let Some(name) = o.get("function_name").and_then(Value::as_str) {
                    // DuckDB writes `main` itself for functions it adds (a list
                    // literal becomes main.list_value); built-in functions
                    // only live in system.main, and the name must still be
                    // on the allowlist.
                    let schema = o.get("schema").and_then(Value::as_str).unwrap_or_default();
                    let catalog = o.get("catalog").and_then(Value::as_str).unwrap_or_default();
                    if !matches!(schema, "" | "main") || !matches!(catalog, "" | "system") {
                        return Err(cant(&format!("{name} has a schema in front")));
                    }
                    let ok = if table_function {
                        allowed_table_function(name)
                    } else {
                        allowed_function(name)
                    };
                    if !ok {
                        return Err(cant(&format!("DuckDB calls the function {name}")));
                    }
                }
                if !expr {
                    match ty {
                        Some("BASE_TABLE") => self.table(o)?,
                        Some("SHOW_REF") => {
                            let kind = o.get("show_type").and_then(Value::as_str);
                            if !empty(o, "table_name")
                                || !matches!(kind, Some("DESCRIBE" | "SUMMARY"))
                            {
                                return Err(cant("DuckDB reads this as a SHOW statement"));
                            }
                        }
                        _ => {}
                    }
                }
                for (k, child) in o {
                    if TABLE_KEYS.contains(&k.as_str())
                        && let Value::Object(c) = child
                        && !c.contains_key("class")
                        && let Some(t) = c.get("type").and_then(Value::as_str)
                        && !TABLE_REFS.contains(&t)
                    {
                        return Err(cant(&format!("DuckDB reads a {t} here")));
                    }
                    let tf = !expr && ty == Some("TABLE_FUNCTION") && k == "function";
                    self.node(child, tf)?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn table(&mut self, o: &serde_json::Map<String, Value>) -> Result<(), EngineError> {
        if !empty(o, "schema_name") || !empty(o, "catalog_name") || !empty(o, "at_clause") {
            return Err(cant("a table has a schema or version in front"));
        }
        let name = o
            .get("table_name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_ascii_lowercase();
        if self.views.contains_key(&name) {
            self.found.insert(name);
            Ok(())
        } else if self.ctes.contains(&name) {
            Ok(())
        } else {
            Err(cant(&format!("DuckDB reads a table called {name}")))
        }
    }
}
