//! Checks SQL typed in the Data panel before anything runs it (part 4b-6a).
//!
//! This is the first of three layers (design §3.3). It parses the text with
//! sqlparser-rs in DuckDB mode and walks the whole tree:
//!
//! * exactly one statement, and only a read: `SELECT`, `WITH`, `VALUES`,
//!   `FROM`-first queries, `DESCRIBE name` or `SUMMARIZE name | (query)`;
//! * every table is one of the Data views the app offers by name, or a `WITH`
//!   name defined in the statement; no schema or catalogue prefix, no file
//!   names (`FROM 'x.csv'`);
//! * table functions: only `range`, `generate_series` and `unnest`;
//! * every other function is on [`allowed_function`]'s list, built from
//!   DuckDB's own catalogue minus anything that reads settings, variables,
//!   secrets, files or the catalogue, serializes SQL or sleeps (`query` and
//!   `query_table` would run SQL built from text, which no check can see);
//! * no `$1` / `?` placeholders; limits on size, nesting and name length.
//!
//! The worker repeats this check, then asks DuckDB's own parser the same
//! questions; the two must agree before DuckDB runs anything.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::ControlFlow;
use std::sync::OnceLock;

use sqlparser::ast::{
    DescribeAlias, Expr, FunctionArguments, Ident, ObjectName, ObjectNamePart, Query, SetExpr,
    Statement, TableFactor, Value, ValueWithSpan, Visit, Visitor,
};
use sqlparser::dialect::DuckDbDialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::Token;

use crate::ast::{DataQueries, Input};
use crate::names::Id;

/// Most bytes of SQL in one run.
pub const MAX_SQL_BYTES: usize = 64 * 1024;
/// Deepest nesting the parser accepts.
pub const MAX_SQL_DEPTH: usize = 64;
/// Longest table or `WITH` name, in characters.
pub const MAX_SQL_NAME_CHARS: usize = 128;
/// Default query time limit, in seconds.
pub const DEFAULT_SQL_TIMEOUT_SECS: u32 = 30;
/// Shortest and longest time limit Human can set, in seconds.
pub const SQL_TIMEOUT_RANGE: (u32, u32) = (5, 300);

/// Table functions SQL may use in `FROM`.
pub const TABLE_FUNCTIONS: [&str; 3] = ["range", "generate_series", "unnest"];

/// Name prefixes no Data view or `WITH` name may take, because DocuGrid or
/// DuckDB use them for their own tables and views.
const RESERVED_PREFIXES: [&str; 6] = ["src_", "__", "duckdb_", "pg_", "sqlite_", "pragma_"];
/// Whole names no Data view or `WITH` name may take.
const RESERVED_NAMES: [&str; 4] = ["information_schema", "main", "temp", "system"];

static FUNCTIONS: OnceLock<BTreeSet<String>> = OnceLock::new();

/// Whether user SQL may call function `name` (case-insensitive). Table
/// functions are checked separately against [`TABLE_FUNCTIONS`].
#[must_use]
pub fn allowed_function(name: &str) -> bool {
    let set = FUNCTIONS.get_or_init(|| function_allowlist().map(str::to_owned).collect());
    let lower = name.to_ascii_lowercase();
    set.contains(&lower) || set.contains(name) || SPECIAL_FORMS.contains(&lower.as_str())
}

/// Built into DuckDB's grammar rather than its function catalogue, but
/// written like function calls.
const SPECIAL_FORMS: [&str; 9] = [
    "coalesce",
    "ifnull",
    "if",
    "iif",
    "grouping",
    "grouping_id",
    "try",
    "columns",
    "unnest",
];

/// The names on the function allowlist, as written in DuckDB's catalogue
/// (for the test that checks the list against the pinned DuckDB).
pub fn function_allowlist() -> impl Iterator<Item = &'static str> {
    include_str!("sql_functions.txt")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
}

/// Whether `name` is one of the table functions SQL may use in `FROM`.
#[must_use]
pub fn allowed_table_function(name: &str) -> bool {
    TABLE_FUNCTIONS.contains(&name.to_ascii_lowercase().as_str())
}

/// Whether a `WITH` name or Data view name is reserved.
#[must_use]
pub fn reserved_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    RESERVED_PREFIXES.iter().any(|p| lower.starts_with(p)) || RESERVED_NAMES.contains(&&*lower)
}

/// Why a statement was refused, in words for Human.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlError(pub String);

impl fmt::Display for SqlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SqlError {}

fn refuse<T>(msg: impl Into<String>) -> Result<T, SqlError> {
    Err(SqlError(msg.into()))
}

/// The kind of read statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadKind {
    /// `SELECT`, `WITH`, `VALUES` or a `FROM`-first query.
    Select,
    /// `DESCRIBE name`.
    Describe,
    /// `SUMMARIZE name` or `SUMMARIZE (query)`.
    Summarize,
}

/// A statement that passed the check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedRead {
    /// Its kind.
    pub kind: ReadKind,
    /// The Data view names it reads (lower case).
    pub tables: BTreeSet<String>,
}

/// The name each Data view (pipeline) has in SQL: its shown name in plain
/// letters, digits and `_`, lower case, made unique. Views whose name has no
/// such letters (a Bangla name, say) become `table_<id>`.
#[must_use]
pub fn sql_names(queries: &DataQueries) -> Vec<(String, Id)> {
    let mut taken = BTreeSet::new();
    let mut out = Vec::new();
    for p in &queries.pipelines {
        let shown = p.name.clone().unwrap_or_else(|| match &p.input {
            Input::Source(s) => queries
                .sources
                .iter()
                .find(|x| &x.id == s)
                .map_or_else(|| s.to_string(), |x| x.display_name.clone()),
            Input::Pipeline(i) => i.to_string(),
        });
        let base = sql_base_name(&shown, &p.id);
        let mut name = base.clone();
        let mut n = 2;
        while taken.contains(&name) {
            name = format!("{base}_{n}");
            n += 1;
        }
        taken.insert(name.clone());
        out.push((name, p.id.clone()));
    }
    out
}

fn sql_base_name(shown: &str, id: &Id) -> String {
    // Drop a file extension ("sales.csv" -> "sales").
    let stem = match shown.rsplit_once('.') {
        Some((s, ext))
            if !s.is_empty()
                && (1..=5).contains(&ext.len())
                && ext.chars().all(char::is_alphanumeric) =>
        {
            s
        }
        _ => shown,
    };
    let mut s = String::new();
    for c in stem.chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c.to_ascii_lowercase());
        } else if !s.ends_with('_') {
            s.push('_');
        }
    }
    let s: String = s.trim_matches('_').chars().take(60).collect();
    let s = s.trim_end_matches('_').to_owned();
    if !s.chars().any(|c| c.is_ascii_alphabetic()) {
        return format!("table_{id}");
    }
    if s.starts_with(|c: char| c.is_ascii_digit()) || reserved_name(&s) {
        return format!("t_{s}");
    }
    s
}

/// Checks one read-only statement. `views` maps each allowed Data view name
/// (lower case) to anything; only its keys are used.
pub fn check_read<V>(sql: &str, views: &BTreeMap<String, V>) -> Result<CheckedRead, SqlError> {
    if sql.len() > MAX_SQL_BYTES {
        return refuse("This SQL is longer than 64 KB.");
    }
    if sql.trim().is_empty() {
        return refuse("Type a statement first.");
    }
    if sql.contains('\0') {
        return refuse("This SQL contains a hidden NUL character.");
    }
    let dialect = DuckDbDialect {};
    let mut parser = Parser::new(&dialect)
        .with_recursion_limit(MAX_SQL_DEPTH)
        .try_with_sql(sql)
        .map_err(cant_check)?;

    // SUMMARIZE is DuckDB-only, so it is recognised here and its argument
    // parsed as a table name or a query.
    let summarize = matches!(parser.peek_token().token,
        Token::Word(ref w) if w.quote_style.is_none() && w.value.eq_ignore_ascii_case("summarize"));
    let (kind, statement) = if summarize {
        parser.next_token();
        let st = if parser.peek_token().token == Token::LParen
            || matches!(parser.peek_token().token, Token::Word(ref w)
                if w.quote_style.is_none()
                    && ["select", "with", "from", "values"].iter().any(|k| w.value.eq_ignore_ascii_case(k)))
        {
            Statement::Query(parser.parse_query().map_err(cant_check)?)
        } else {
            let name = parser.parse_object_name(false).map_err(cant_check)?;
            Statement::ExplainTable {
                describe_alias: DescribeAlias::Describe,
                hive_format: None,
                has_table_keyword: false,
                table_name: name,
            }
        };
        (ReadKind::Summarize, st)
    } else {
        let mut sts = parser.parse_statements().map_err(cant_check)?;
        if sts.len() != 1 {
            return refuse(if sts.is_empty() {
                "Type a statement first."
            } else {
                "Run one statement at a time."
            });
        }
        let st = sts.remove(0);
        let kind = match &st {
            Statement::Query(_) => ReadKind::Select,
            Statement::ExplainTable {
                describe_alias: DescribeAlias::Describe | DescribeAlias::Desc,
                hive_format: None,
                ..
            } => ReadKind::Describe,
            other => return refuse(statement_refusal(other)),
        };
        (kind, st)
    };
    if summarize {
        // Nothing may follow apart from semicolons.
        while parser.consume_token(&Token::SemiColon) {}
        if parser.peek_token().token != Token::EOF {
            return refuse("Run one statement at a time.");
        }
    }

    let mut w = Walker {
        views: views.keys().cloned().collect(),
        ctes: BTreeSet::new(),
        tables: BTreeSet::new(),
    };
    // WITH names first, so a reference before its definition still counts.
    let _ = statement.visit(&mut CteCollector(&mut w.ctes));
    for c in &w.ctes {
        if c.chars().count() > MAX_SQL_NAME_CHARS {
            return refuse("A WITH name is longer than 128 characters.");
        }
        if reserved_name(c) {
            return refuse(format!("{c} can't be used as a WITH name."));
        }
    }
    if let Statement::ExplainTable { table_name, .. } = &statement {
        w.table(table_name)?;
    }
    if let ControlFlow::Break(e) = statement.visit(&mut w) {
        return Err(e);
    }
    Ok(CheckedRead {
        kind,
        tables: w.tables,
    })
}

fn cant_check(e: impl fmt::Display) -> SqlError {
    let e = e.to_string();
    let e = e.strip_prefix("sql parser error: ").unwrap_or(&e);
    SqlError(format!("DocuGrid can't check this syntax: {e}"))
}

fn statement_refusal(st: &Statement) -> String {
    let first = st.to_string();
    let word = first
        .split_whitespace()
        .next()
        .unwrap_or("This")
        .to_ascii_uppercase();
    let changes = matches!(
        st,
        Statement::Insert(_)
            | Statement::Update(_)
            | Statement::Delete(_)
            | Statement::CreateTable(_)
            | Statement::CreateView(_)
            | Statement::AlterTable(_)
            | Statement::Drop { .. }
    );
    if changes {
        format!(
            "{word} isn't available yet: this version only reads data. Creating and changing tables comes in the next update."
        )
    } else {
        format!(
            "{word} isn't allowed in the Data panel. You can use SELECT, WITH, VALUES, DESCRIBE and SUMMARIZE."
        )
    }
}

struct CteCollector<'a>(&'a mut BTreeSet<String>);

impl Visitor for CteCollector<'_> {
    type Break = ();
    fn pre_visit_query(&mut self, q: &Query) -> ControlFlow<()> {
        if let Some(with) = &q.with {
            for c in &with.cte_tables {
                self.0.insert(c.alias.name.value.to_ascii_lowercase());
            }
        }
        ControlFlow::Continue(())
    }
}

struct Walker {
    views: BTreeSet<String>,
    ctes: BTreeSet<String>,
    tables: BTreeSet<String>,
}

fn single(name: &ObjectName) -> Option<&Ident> {
    match name.0.as_slice() {
        [ObjectNamePart::Identifier(i)] => Some(i),
        _ => None,
    }
}

impl Walker {
    fn table(&mut self, name: &ObjectName) -> Result<(), SqlError> {
        let Some(id) = single(name) else {
            return refuse(format!(
                "{name} isn't one of your Data views. Use a view's name on its own, with no schema in front."
            ));
        };
        if id.quote_style == Some('\'') || id.value.contains(['/', '\\', '.', ':']) {
            return refuse(
                "SQL here can't read files by name. Add the file as a source in the Data panel instead.",
            );
        }
        if id.value.chars().count() > MAX_SQL_NAME_CHARS {
            return refuse("A table name is longer than 128 characters.");
        }
        let lower = id.value.to_ascii_lowercase();
        if self.views.contains(&lower) {
            self.tables.insert(lower);
            Ok(())
        } else if self.ctes.contains(&lower) {
            Ok(())
        } else {
            refuse(format!(
                "There's no Data view called {}. The SQL names of your views are listed above the editor.",
                id.value
            ))
        }
    }

    fn function_name(name: &ObjectName) -> Result<String, SqlError> {
        match single(name) {
            Some(i) if i.quote_style.is_none() || i.quote_style == Some('"') => Ok(i.value.clone()),
            _ => refuse(format!("The function {name} isn't allowed here.")),
        }
    }
}

impl Visitor for Walker {
    type Break = SqlError;

    fn pre_visit_table_factor(&mut self, t: &TableFactor) -> ControlFlow<SqlError> {
        let r = match t {
            TableFactor::Table {
                name,
                args,
                version,
                partitions,
                json_path,
                with_hints,
                index_directives,
                inheritance,
                ..
            } => {
                if version.is_some()
                    || !partitions.is_empty()
                    || json_path.is_some()
                    || !with_hints.is_empty()
                    || !index_directives.is_empty()
                    || inheritance.is_some()
                {
                    refuse("DocuGrid can't check this table syntax.")
                } else if args.is_some() {
                    match Self::function_name(name) {
                        Ok(f) if allowed_table_function(&f) => Ok(()),
                        Ok(f) => refuse(table_function_refusal(&f)),
                        Err(e) => Err(e),
                    }
                } else {
                    self.table(name)
                }
            }
            TableFactor::Function { name, .. } => match Self::function_name(name) {
                Ok(f) if allowed_table_function(&f) => Ok(()),
                Ok(f) => refuse(table_function_refusal(&f)),
                Err(e) => Err(e),
            },
            TableFactor::Derived { .. }
            | TableFactor::NestedJoin { .. }
            | TableFactor::UNNEST { .. }
            | TableFactor::Pivot { .. }
            | TableFactor::Unpivot { .. } => Ok(()),
            _ => refuse("DocuGrid can't check this table syntax."),
        };
        match r {
            Ok(()) => ControlFlow::Continue(()),
            Err(e) => ControlFlow::Break(e),
        }
    }

    fn pre_visit_expr(&mut self, e: &Expr) -> ControlFlow<SqlError> {
        if let Expr::Function(f) = e {
            let name = match Self::function_name(&f.name) {
                Ok(n) => n,
                Err(e) => return ControlFlow::Break(e),
            };
            if !allowed_function(&name) {
                return ControlFlow::Break(SqlError(format!(
                    "The function {name} isn't allowed in the Data panel."
                )));
            }
            if !matches!(f.parameters, FunctionArguments::None) {
                return ControlFlow::Break(SqlError(
                    "DocuGrid can't check this function syntax.".into(),
                ));
            }
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_value(&mut self, v: &ValueWithSpan) -> ControlFlow<SqlError> {
        if matches!(v.value, Value::Placeholder(_)) {
            return ControlFlow::Break(SqlError(
                "Placeholders such as $1 or ? can't be used here.".into(),
            ));
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_query(&mut self, q: &Query) -> ControlFlow<SqlError> {
        // SELECT ... INTO creates a table; FOR UPDATE etc. lock rows.
        if !q.locks.is_empty() || q.for_clause.is_some() {
            return ControlFlow::Break(SqlError("DocuGrid can't check this syntax.".into()));
        }
        if let SetExpr::Select(s) = q.body.as_ref()
            && s.into.is_some()
        {
            return ControlFlow::Break(SqlError(
                "SELECT INTO isn't available yet: this version only reads data.".into(),
            ));
        }
        if matches!(
            q.body.as_ref(),
            SetExpr::Insert(_) | SetExpr::Update(_) | SetExpr::Delete(_) | SetExpr::Merge(_)
        ) {
            return ControlFlow::Break(SqlError(
                "Changing data isn't available yet: this version only reads data.".into(),
            ));
        }
        ControlFlow::Continue(())
    }
}

fn table_function_refusal(f: &str) -> String {
    let lower = f.to_ascii_lowercase();
    if lower.starts_with("read_")
        || lower.contains("parquet")
        || lower == "glob"
        || lower.contains("csv")
    {
        "SQL here can't read files. Add the file as a source in the Data panel instead.".into()
    } else if lower == "query" || lower == "query_table" {
        format!("{f} runs SQL built from text, which DocuGrid can't check, so it isn't allowed.")
    } else {
        format!(
            "The table function {f} isn't allowed. Only range, generate_series and unnest can be used in FROM."
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn views() -> BTreeMap<String, ()> {
        ["sales", "loans"]
            .iter()
            .map(|s| ((*s).to_owned(), ()))
            .collect()
    }

    fn ok(sql: &str) -> CheckedRead {
        check_read(sql, &views()).unwrap_or_else(|e| panic!("{sql}: {e}"))
    }

    fn no(sql: &str) -> String {
        match check_read(sql, &views()) {
            Ok(r) => panic!("{sql} passed: {r:?}"),
            Err(e) => e.0,
        }
    }

    #[test]
    fn reads_pass() {
        assert_eq!(ok("select * from sales").tables.len(), 1);
        assert_eq!(
            ok("SELECT a, sum(b) FROM Sales GROUP BY a ORDER BY 2 DESC LIMIT 5;").kind,
            ReadKind::Select
        );
        ok("with x as (select * from sales) select * from x join loans using (id)");
        ok("from sales select a");
        ok("values (1, 'a'), (2, 'b')");
        ok("select * from range(10)");
        ok("select * exclude (a) from sales");
        ok("select upper(name), row_number() over (order by a) from \"sales\"");
        ok("select * from sales where a in (select a from loans)");
        assert_eq!(ok("describe sales").kind, ReadKind::Describe);
        assert_eq!(ok("summarize sales").kind, ReadKind::Summarize);
        assert_eq!(
            ok("SUMMARIZE (select a from loans);").kind,
            ReadKind::Summarize
        );
    }

    #[test]
    fn hostile_statements_are_refused() {
        for sql in [
            "copy sales to 'x.csv'",
            "attach 'x.db'",
            "install httpfs",
            "load httpfs",
            "set enable_external_access = true",
            "pragma version",
            "call pragma_version()",
            "export database 'x'",
            "create macro m() as 1",
            "create secret s (type s3)",
            "begin transaction",
            "checkpoint",
            "detach x",
            "insert into sales values (1)",
            "update sales set a = 1",
            "delete from sales",
            "drop table sales",
            "create table t as select 1",
            "select 1; select 2",
            "select 1; copy sales to 'x'",
            "summarize sales; drop table sales",
        ] {
            no(sql);
        }
    }

    #[test]
    fn file_reads_and_unknown_tables_are_refused() {
        for sql in [
            "select * from 'x.csv'",
            "select * from read_csv('x.csv')",
            "select * from read_parquet('x')",
            "select * from read_text('C:/x')",
            "select * from glob('*')",
            "select * from query('select 1')",
            "select * from query_table('sales')",
            "select * from duckdb_settings()",
            "select * from duckdb_settings",
            "select * from src_src1",
            "select * from main.sales",
            "select * from information_schema.tables",
            "select * from memory.main.sales",
            "select * from secret_table",
            "describe src_src1",
            "summarize 'x.csv'",
            "with src_src1 as (select 1) select * from src_src1",
            "with duckdb_settings as (select 1) select 1",
        ] {
            no(sql);
        }
    }

    #[test]
    fn functions_are_checked() {
        for sql in [
            "select current_setting('home_directory')",
            "select getvariable('x')",
            "select which_secret('s3://x', 's3')",
            "select json_serialize_sql('select 1')",
            "select sleep_ms(100000)",
            "select main.upper('x')",
            "select pg_sleep(1)",
            "select $1",
            "select ?",
            "select * from sales where a = $x",
        ] {
            no(sql);
        }
        assert!(allowed_function("UPPER"));
        assert!(allowed_function("~~"));
        assert!(!allowed_function("read_csv"));
        assert!(!allowed_function("current_setting"));
        assert!(!allowed_function("query"));
    }

    #[test]
    fn limits_hold() {
        let long = format!("select '{}'", "x".repeat(MAX_SQL_BYTES));
        assert!(no(&long).contains("64 KB"));
        let deep = format!("select {}1{}", "(".repeat(200), ")".repeat(200));
        no(&deep);
        no("");
        no("   ;  ");
        no("select 1\0");
        let name = "a".repeat(129);
        no(&format!("with {name} as (select 1) select * from {name}"));
    }

    #[test]
    fn unknown_syntax_says_so() {
        assert!(no("select [x*2 for x in [1,2]]").starts_with("DocuGrid can't check this syntax"));
    }

    #[test]
    fn view_names_are_plain_and_unique() {
        let q: DataQueries = serde_json::from_value(serde_json::json!({
            "version": crate::DATA_QUERIES_VERSION,
            "sources": [
                {"id": "src1", "display_name": "Sales 2024.csv", "kind": {"type": "clipboard"}},
                {"id": "src2", "display_name": "sales-2024", "kind": {"type": "clipboard"}},
                {"id": "src3", "display_name": "ঋণ", "kind": {"type": "clipboard"}},
                {"id": "src4", "display_name": "2024", "kind": {"type": "clipboard"}},
                {"id": "src5", "display_name": "src_x", "kind": {"type": "clipboard"}}
            ],
            "pipelines": [
                {"id": "p1", "input": {"source": "src1"}},
                {"id": "p2", "input": {"source": "src2"}},
                {"id": "p3", "input": {"source": "src3"}},
                {"id": "p4", "input": {"source": "src4"}},
                {"id": "p5", "input": {"source": "src5"}},
                {"id": "p6", "input": {"pipeline": "p1"}, "name": "Pivot of sales"}
            ]
        }))
        .expect("fixture parses");
        let names: Vec<String> = sql_names(&q).into_iter().map(|(n, _)| n).collect();
        assert_eq!(
            names,
            [
                "sales_2024",
                "sales_2024_2",
                "table_p3",
                "table_p4",
                "t_src_x",
                "pivot_of_sales"
            ]
        );
    }
}
