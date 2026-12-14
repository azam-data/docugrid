//! Compiles a pipeline into one parameterized DuckDB `SELECT` with CTEs.
//!
//! Rules the output always follows:
//!
//! * The statement is a single `WITH ... SELECT ...`. The only keywords come
//!   from the templates in this file.
//! * Every literal value is a bound parameter (`$1`, `$2`, ...). User text
//!   never appears in the SQL, except column names, which are validated
//!   ([`ColumnName`]) and always quoted with embedded quotes doubled.
//! * Tables referenced are the CTEs generated here and `src_<id>` source views
//!   whose IDs are validated ([`Id`]).
//! * Functions come from a fixed list ([`Function`], [`Aggregate`]).
//!
//! The worker additionally checks at run time that the text is exactly one
//! statement and that DuckDB classifies it as `SELECT` before executing it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::PipelineError;
use crate::ast::{
    Aggregate, BinaryOp, CompareOp, Condition, DataQueries, Expr, Function, GroupTotals, Input,
    JoinKind, Limits, Step, TextOp, Value, ValueType, WindowFunction,
};
use crate::names::{ColumnName, Id, quote_ident};
use crate::source::{Source, SourceKind};

/// A compiled query: SQL text plus the values for `$1..$n`.
#[derive(Debug, Clone, PartialEq)]
pub struct CompiledQuery {
    /// One `WITH ... SELECT` statement.
    pub sql: String,
    /// Parameter values, in order (`params[0]` is `$1`).
    pub params: Vec<Value>,
    /// Every source the query reads (each must be registered, and linked
    /// files approved, before it runs).
    pub sources: BTreeSet<Id>,
}

/// Compiles pipeline `target` of `queries`.
pub fn compile(
    queries: &DataQueries,
    target: &Id,
    limits: &Limits,
) -> Result<CompiledQuery, PipelineError> {
    let mut c = Compiler {
        queries,
        limits,
        ctes: Vec::new(),
        params: Vec::new(),
        sources: BTreeSet::new(),
        done: BTreeMap::new(),
        visiting: BTreeSet::new(),
        total_steps: 0,
    };
    let last = c.pipeline(target, 0)?;
    let mut sql = String::from("WITH ");
    for (i, (name, body)) in c.ctes.iter().enumerate() {
        if i > 0 {
            sql.push_str(",\n     ");
        }
        let _ = write!(sql, "{name} AS ({body})");
    }
    let _ = write!(sql, "\nSELECT * FROM {last}");
    Ok(CompiledQuery {
        sql,
        params: c.params,
        sources: c.sources,
    })
}

struct Compiler<'a> {
    queries: &'a DataQueries,
    limits: &'a Limits,
    ctes: Vec<(String, String)>,
    params: Vec<Value>,
    sources: BTreeSet<Id>,
    /// Pipeline ID -> name of its last CTE (each pipeline is compiled once).
    done: BTreeMap<Id, String>,
    visiting: BTreeSet<Id>,
    total_steps: usize,
}

impl Compiler<'_> {
    fn pipeline(&mut self, id: &Id, depth: usize) -> Result<String, PipelineError> {
        if let Some(name) = self.done.get(id) {
            return Ok(name.clone());
        }
        if depth > self.limits.max_pipeline_depth {
            return Err(PipelineError::Limit("pipelines nested too deeply".into()));
        }
        if !self.visiting.insert(id.clone()) {
            return Err(PipelineError::Cycle(id.to_string()));
        }
        let p = self
            .queries
            .pipeline(id)
            .ok_or_else(|| PipelineError::UnknownReference(id.to_string()))?;
        self.total_steps += p.steps.len();
        if self.total_steps > self.limits.max_total_steps {
            return Err(PipelineError::Limit("too many steps in this query".into()));
        }
        let base = self.input(&p.input, depth)?;
        let mut prev = self.push(format!("SELECT * FROM {base}"));
        for (i, step) in p.steps.iter().enumerate() {
            if p.off.contains(&i) {
                continue;
            }
            let body = self.step(step, &prev, depth).map_err(|e| match e {
                PipelineError::Step { reason, .. } => PipelineError::Step {
                    pipeline: id.to_string(),
                    step: i,
                    reason,
                },
                other => other,
            })?;
            prev = self.push(body);
        }
        self.visiting.remove(id);
        self.done.insert(id.clone(), prev.clone());
        Ok(prev)
    }

    fn input(&mut self, input: &Input, depth: usize) -> Result<String, PipelineError> {
        match input {
            Input::Source(id) => {
                if self.queries.source(id).is_none() {
                    return Err(PipelineError::UnknownReference(id.to_string()));
                }
                self.sources.insert(id.clone());
                Ok(quote_ident(&id.source_table()))
            }
            Input::Pipeline(id) => self.pipeline(id, depth + 1),
        }
    }

    fn push(&mut self, body: String) -> String {
        let name = format!("q{}", self.ctes.len());
        self.ctes.push((name.clone(), body));
        name
    }

    fn param(&mut self, v: &Value) -> Result<String, PipelineError> {
        v.validate(self.limits)?;
        if matches!(v, Value::Null(())) {
            return Ok("NULL".into());
        }
        if self.params.len() >= self.limits.max_params {
            return Err(PipelineError::Limit("too many values in this query".into()));
        }
        self.params.push(v.clone());
        let n = self.params.len();
        Ok(match v {
            Value::Date(_) => format!("CAST(${n} AS DATE)"),
            _ => format!("${n}"),
        })
    }

    fn step(&mut self, step: &Step, prev: &str, depth: usize) -> Result<String, PipelineError> {
        Ok(match step {
            Step::Filter { condition } => {
                format!("SELECT * FROM {prev} WHERE {}", self.cond(condition)?)
            }
            Step::Select { columns } => format!("SELECT {} FROM {prev}", list(columns)),
            Step::Drop { columns } => format!("SELECT * EXCLUDE ({}) FROM {prev}", list(columns)),
            Step::Rename { renames } => {
                let r: Vec<String> = renames
                    .iter()
                    .map(|r| format!("{} AS {}", r.from.quoted(), r.to.quoted()))
                    .collect();
                format!("SELECT * RENAME ({}) FROM {prev}", r.join(", "))
            }
            Step::CalculatedColumn { name, expr } => {
                format!(
                    "SELECT *, {} AS {} FROM {prev}",
                    self.expr(expr)?,
                    name.quoted()
                )
            }
            Step::Group {
                by,
                aggregates,
                totals,
            } => {
                let label = |c: &ColumnName| {
                    let q = c.quoted();
                    format!(
                        "CASE WHEN GROUPING({q}) = 1 THEN 'Total' ELSE CAST({q} AS VARCHAR) END AS {q}"
                    )
                };
                let mut cols: Vec<String> = if *totals == GroupTotals::None {
                    by.iter().map(ColumnName::quoted).collect()
                } else {
                    by.iter().map(label).collect()
                };
                for a in aggregates {
                    cols.push(format!(
                        "{} AS {}",
                        agg_sql(a.function, a.column.as_ref().map(ColumnName::quoted)),
                        a.name.quoted()
                    ));
                }
                let mut s = format!("SELECT {} FROM {prev}", cols.join(", "));
                match (totals, by.is_empty()) {
                    (_, true) => {}
                    (GroupTotals::None, false) => {
                        let _ = write!(s, " GROUP BY {}", list(by));
                    }
                    (GroupTotals::Grand, false) => {
                        let _ = write!(s, " GROUP BY GROUPING SETS (({}), ())", list(by));
                    }
                    (GroupTotals::Subtotals, false) => {
                        let _ = write!(s, " GROUP BY ROLLUP ({})", list(by));
                    }
                }
                if *totals != GroupTotals::None && !by.is_empty() {
                    // Each group's rows, then its subtotal; the grand total last.
                    let keys: Vec<String> = by
                        .iter()
                        .map(|c| {
                            let q = c.quoted();
                            format!("GROUPING({q}), {q}")
                        })
                        .collect();
                    let _ = write!(s, " ORDER BY {}", keys.join(", "));
                }
                s
            }
            Step::Join {
                right,
                how,
                on,
                columns,
            } => {
                let right = self.input(right, depth)?;
                let kind = match how {
                    JoinKind::Inner => "INNER",
                    JoinKind::Left => "LEFT",
                    JoinKind::Right => "RIGHT",
                    JoinKind::Full => "FULL OUTER",
                    JoinKind::Asof => "ASOF LEFT",
                };
                let mut sel = String::from("l.*");
                for c in columns {
                    let _ = write!(sel, ", r.{} AS {}", c.column.quoted(), c.alias.quoted());
                }
                let last = on.len().saturating_sub(1);
                let keys: Vec<String> = on
                    .iter()
                    .enumerate()
                    .map(|(i, k)| {
                        let op = if *how == JoinKind::Asof && i == last {
                            ">="
                        } else {
                            "="
                        };
                        format!("l.{} {op} r.{}", k.left.quoted(), k.right.quoted())
                    })
                    .collect();
                format!(
                    "SELECT {sel} FROM {prev} AS l {kind} JOIN {right} AS r ON {}",
                    keys.join(" AND ")
                )
            }
            Step::Pivot {
                rows,
                pivot_column,
                values,
                function,
                column,
                measures,
            } => {
                let mut cols: Vec<String> = rows.iter().map(ColumnName::quoted).collect();
                let first: Vec<&ColumnName> = values.iter().map(|v| &v.alias).collect();
                let summaries = std::iter::once((*function, column.as_ref(), first)).chain(
                    measures
                        .iter()
                        .map(|m| (m.function, m.column.as_ref(), m.names.iter().collect())),
                );
                for (function, column, names) in summaries {
                    for (v, name) in values.iter().zip(names) {
                        let p = self.param(&v.value)?;
                        let inner = column.map_or_else(|| "1".to_owned(), ColumnName::quoted);
                        let case =
                            format!("CASE WHEN {} = {p} THEN {inner} END", pivot_column.quoted());
                        let agg = if function == Aggregate::Count {
                            format!("count({case})")
                        } else {
                            agg_sql(function, Some(case))
                        };
                        cols.push(format!("{agg} AS {}", name.quoted()));
                    }
                }
                let mut s = format!("SELECT {} FROM {prev}", cols.join(", "));
                if !rows.is_empty() {
                    let _ = write!(s, " GROUP BY {}", list(rows));
                }
                s
            }
            Step::Distinct => format!("SELECT DISTINCT * FROM {prev}"),
            Step::Sort { by } => {
                let keys: Vec<String> = by
                    .iter()
                    .map(|k| {
                        format!(
                            "{} {} NULLS LAST",
                            k.column.quoted(),
                            if k.descending { "DESC" } else { "ASC" }
                        )
                    })
                    .collect();
                format!("SELECT * FROM {prev} ORDER BY {}", keys.join(", "))
            }
            Step::Limit { count } => format!("SELECT * FROM {prev} LIMIT {count}"),
            Step::Append { right } => {
                let right = self.input(right, depth)?;
                format!("SELECT * FROM {prev} UNION ALL BY NAME SELECT * FROM {right}")
            }
            Step::Unpivot {
                columns,
                name,
                value,
            } => {
                let all = list(columns);
                let mut parts = Vec::new();
                for c in columns {
                    let label = self.param(&Value::Text(c.as_str().to_owned()))?;
                    let q = c.quoted();
                    parts.push(format!(
                        "SELECT * EXCLUDE ({all}), CAST({label} AS VARCHAR) AS {}, {q} AS {} \
                         FROM {prev} WHERE {q} IS NOT NULL",
                        name.quoted(),
                        value.quoted()
                    ));
                }
                parts.join(" UNION ALL ")
            }
            Step::ChangeType { columns, to } => {
                let ty = match to {
                    ValueType::Number => "DOUBLE",
                    ValueType::Whole => "BIGINT",
                    ValueType::Text => "VARCHAR",
                    ValueType::Date => "DATE",
                    ValueType::TrueFalse => "BOOLEAN",
                };
                let r: Vec<String> = columns
                    .iter()
                    .map(|c| {
                        let q = c.quoted();
                        format!("TRY_CAST({q} AS {ty}) AS {q}")
                    })
                    .collect();
                format!("SELECT * REPLACE ({}) FROM {prev}", r.join(", "))
            }
            Step::FillDown { columns } => {
                let r: Vec<String> = columns
                    .iter()
                    .map(|c| {
                        let q = c.quoted();
                        format!(
                            "last_value({q} IGNORE NULLS) OVER (ORDER BY \"__dg_row\" \
                             ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) AS {q}"
                        )
                    })
                    .collect();
                format!(
                    "SELECT * EXCLUDE (\"__dg_row\") REPLACE ({}) FROM \
                     (SELECT *, row_number() OVER () AS \"__dg_row\" FROM {prev}) \
                     ORDER BY \"__dg_row\"",
                    r.join(", ")
                )
            }
            Step::SplitColumn {
                column,
                separator,
                into,
            } => {
                let sep = self.param(&Value::Text(separator.clone()))?;
                let q = column.quoted();
                let parts: Vec<String> = into
                    .iter()
                    .enumerate()
                    .map(|(i, n)| {
                        format!(
                            "nullif(split_part(CAST({q} AS VARCHAR), {sep}, {}), '') AS {}",
                            i + 1,
                            n.quoted()
                        )
                    })
                    .collect();
                format!("SELECT *, {} FROM {prev}", parts.join(", "))
            }
            Step::ReplaceValues {
                columns,
                find,
                replace,
            } => {
                let new = self.param(replace)?;
                let test = if matches!(find, Value::Null(())) {
                    None
                } else {
                    Some(self.param(find)?)
                };
                let r: Vec<String> = columns
                    .iter()
                    .map(|c| {
                        let q = c.quoted();
                        let when = test
                            .as_ref()
                            .map_or_else(|| format!("{q} IS NULL"), |p| format!("{q} = {p}"));
                        format!("CASE WHEN {when} THEN {new} ELSE {q} END AS {q}")
                    })
                    .collect();
                format!("SELECT * REPLACE ({}) FROM {prev}", r.join(", "))
            }
            Step::Window {
                name,
                function,
                column,
                partition_by,
                order_by,
            } => {
                let col = column
                    .as_ref()
                    .map_or_else(|| "NULL".to_owned(), ColumnName::quoted);
                let mut over = String::new();
                if !partition_by.is_empty() {
                    let _ = write!(over, "PARTITION BY {}", list(partition_by));
                }
                let order: Vec<String> = order_by
                    .iter()
                    .map(|k| {
                        format!(
                            "{} {} NULLS LAST",
                            k.column.quoted(),
                            if k.descending { "DESC" } else { "ASC" }
                        )
                    })
                    .collect();
                let ordered = |over: &str, frame: &str| {
                    let sp = if over.is_empty() { "" } else { " " };
                    format!("{over}{sp}ORDER BY {}{frame}", order.join(", "))
                };
                let e = match function {
                    WindowFunction::RunningTotal => format!(
                        "sum({col}) OVER ({})",
                        ordered(&over, " ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW")
                    ),
                    WindowFunction::Rank => format!("rank() OVER ({})", ordered(&over, "")),
                    WindowFunction::RowNumber => {
                        format!("row_number() OVER ({})", ordered(&over, ""))
                    }
                    WindowFunction::PercentOfTotal => {
                        format!("{col} / NULLIF(sum({col}) OVER ({over}), 0)")
                    }
                    WindowFunction::Previous => format!("lag({col}) OVER ({})", ordered(&over, "")),
                    WindowFunction::Next => format!("lead({col}) OVER ({})", ordered(&over, "")),
                };
                format!("SELECT *, {e} AS {} FROM {prev}", name.quoted())
            }
        })
    }

    fn expr(&mut self, e: &Expr) -> Result<String, PipelineError> {
        Ok(match e {
            Expr::Column { name } => name.quoted(),
            Expr::Literal { value } => self.param(value)?,
            Expr::Binary { op, left, right } => {
                let (l, r) = (self.expr(left)?, self.expr(right)?);
                match op {
                    BinaryOp::Add => format!("({l} + {r})"),
                    BinaryOp::Sub => format!("({l} - {r})"),
                    BinaryOp::Mul => format!("({l} * {r})"),
                    BinaryOp::Div => format!("({l} / NULLIF({r}, 0))"),
                }
            }
            Expr::Negate { expr } => format!("(-{})", self.expr(expr)?),
            Expr::Call { function, args } => self.call(*function, args)?,
            Expr::Case { when, otherwise } => {
                let mut s = String::from("(CASE");
                for b in when {
                    let c = self.cond(&b.condition)?;
                    let t = self.expr(&b.then)?;
                    let _ = write!(s, " WHEN {c} THEN {t}");
                }
                if let Some(o) = otherwise {
                    let _ = write!(s, " ELSE {}", self.expr(o)?);
                }
                s.push_str(" END)");
                s
            }
        })
    }

    fn call(&mut self, f: Function, args: &[Expr]) -> Result<String, PipelineError> {
        let (min, max) = f.arity();
        if args.len() < min || args.len() > max {
            return Err(PipelineError::Value(format!(
                "{f:?}: wrong number of arguments"
            )));
        }
        if f == Function::ExtractPattern {
            let pattern = match args.get(1) {
                Some(Expr::Literal {
                    value: v @ Value::Text(p),
                }) if !p.is_empty() => v.clone(),
                _ => return Err(PipelineError::Value("Extract needs a pattern".into())),
            };
            let x = self.expr(&args[0])?;
            let p = self.param(&pattern)?;
            return Ok(format!(
                "nullif(regexp_extract(CAST({x} AS VARCHAR), {p}), '')"
            ));
        }
        if f == Function::Round {
            let digits = match args.get(1) {
                Some(Expr::Literal {
                    value: Value::Int(d @ 0..=12),
                }) => *d,
                _ => return Err(PipelineError::Value("Round needs 0 to 12 digits".into())),
            };
            let x = self.expr(&args[0])?;
            // An integer 0..=12 validated above; inline so DuckDB sees a constant scale.
            return Ok(format!("round({x}, {digits})"));
        }
        let a = args
            .iter()
            .map(|e| self.expr(e))
            .collect::<Result<Vec<_>, _>>()?;
        let one = &a[0];
        Ok(match f {
            Function::Abs => format!("abs({one})"),
            Function::Floor => format!("floor({one})"),
            Function::Ceil => format!("ceil({one})"),
            Function::Upper => format!("upper(CAST({one} AS VARCHAR))"),
            Function::Lower => format!("lower(CAST({one} AS VARCHAR))"),
            Function::Trim => format!("trim(CAST({one} AS VARCHAR))"),
            Function::Length => format!("length(CAST({one} AS VARCHAR))"),
            Function::Concat => {
                let parts: Vec<String> =
                    a.iter().map(|x| format!("CAST({x} AS VARCHAR)")).collect();
                format!("concat({})", parts.join(", "))
            }
            Function::Coalesce => format!("coalesce({})", a.join(", ")),
            Function::Year => format!("year(TRY_CAST({one} AS DATE))"),
            Function::Month => format!("month(TRY_CAST({one} AS DATE))"),
            Function::Day => format!("day(TRY_CAST({one} AS DATE))"),
            Function::ToNumber => format!("TRY_CAST({one} AS DOUBLE)"),
            Function::ToText => format!("CAST({one} AS VARCHAR)"),
            Function::ToDate => format!("TRY_CAST({one} AS DATE)"),
            Function::Quarter => format!("quarter(TRY_CAST({one} AS DATE))"),
            Function::MonthEnd => format!("last_day(TRY_CAST({one} AS DATE))"),
            Function::MonthName => format!("monthname(TRY_CAST({one} AS DATE))"),
            Function::WeekdayName => format!("dayname(TRY_CAST({one} AS DATE))"),
            Function::Round | Function::ExtractPattern => unreachable_round(),
        })
    }

    fn cond(&mut self, c: &Condition) -> Result<String, PipelineError> {
        Ok(match c {
            Condition::All { conditions } => self.join_conds(conditions, " AND ", "TRUE")?,
            Condition::Any { conditions } => self.join_conds(conditions, " OR ", "FALSE")?,
            Condition::Not { condition } => format!("(NOT {})", self.cond(condition)?),
            Condition::Compare { left, op, right } => {
                let (l, r) = (self.expr(left)?, self.expr(right)?);
                let op = match op {
                    CompareOp::Eq => "=",
                    CompareOp::Ne => "<>",
                    CompareOp::Lt => "<",
                    CompareOp::Le => "<=",
                    CompareOp::Gt => ">",
                    CompareOp::Ge => ">=",
                };
                format!("({l} {op} {r})")
            }
            Condition::IsNull { expr, null } => {
                let e = self.expr(expr)?;
                if *null {
                    format!("({e} IS NULL)")
                } else {
                    format!("({e} IS NOT NULL)")
                }
            }
            Condition::In { expr, values } => {
                let e = self.expr(expr)?;
                let has_null = values.iter().any(|v| matches!(v, Value::Null(())));
                let mut ps = Vec::new();
                for v in values.iter().filter(|v| !matches!(v, Value::Null(()))) {
                    ps.push(self.param(v)?);
                }
                match (ps.is_empty(), has_null) {
                    (true, _) => format!("({e} IS NULL)"),
                    (false, false) => format!("({e} IN ({}))", ps.join(", ")),
                    (false, true) => format!("({e} IN ({}) OR {e} IS NULL)", ps.join(", ")),
                }
            }
            Condition::Text {
                expr,
                op,
                text,
                case_sensitive,
            } => {
                let e = self.expr(expr)?;
                let p = self.param(&Value::Text(text.clone()))?;
                if *op == TextOp::MatchesPattern {
                    let flags = if *case_sensitive { "'c'" } else { "'i'" };
                    return Ok(format!(
                        "coalesce(regexp_matches(CAST({e} AS VARCHAR), {p}, {flags}), FALSE)"
                    ));
                }
                let (hay, needle) = if *case_sensitive {
                    (format!("CAST({e} AS VARCHAR)"), p)
                } else {
                    (
                        format!("lower(CAST({e} AS VARCHAR))"),
                        format!("lower({p})"),
                    )
                };
                let f = match op {
                    TextOp::Contains => "contains",
                    TextOp::StartsWith => "starts_with",
                    TextOp::EndsWith | TextOp::MatchesPattern => "ends_with",
                };
                format!("{f}({hay}, {needle})")
            }
        })
    }

    fn join_conds(
        &mut self,
        cs: &[Condition],
        sep: &str,
        empty: &str,
    ) -> Result<String, PipelineError> {
        if cs.is_empty() {
            return Ok(empty.to_owned());
        }
        let parts = cs
            .iter()
            .map(|c| self.cond(c))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(format!("({})", parts.join(sep)))
    }
}

fn unreachable_round() -> String {
    // Round returns early above; kept total so no panic path exists.
    "NULL".to_owned()
}

fn list(cols: &[ColumnName]) -> String {
    cols.iter()
        .map(ColumnName::quoted)
        .collect::<Vec<_>>()
        .join(", ")
}

fn agg_sql(f: Aggregate, col: Option<String>) -> String {
    match (f, col) {
        (Aggregate::Count, None) => "count(*)".into(),
        (Aggregate::Count, Some(c)) => format!("count({c})"),
        (Aggregate::CountDistinct, Some(c)) => format!("count(DISTINCT {c})"),
        (Aggregate::Sum, Some(c)) => format!("sum({c})"),
        (Aggregate::Average, Some(c)) => format!("avg({c})"),
        (Aggregate::Min, Some(c)) => format!("min({c})"),
        (Aggregate::Max, Some(c)) => format!("max({c})"),
        (Aggregate::Median, Some(c)) => format!("median({c})"),
        // Rejected by validation; keep total.
        (_, None) => "count(*)".into(),
    }
}

/// SQL that registers a linked CSV/Parquet file as the view `src_<id>`.
///
/// Returns `None` for sources the worker loads itself (Excel, clipboard,
/// snapshots). The path was validated by [`crate::ExternalPath`] (no quotes,
/// no control characters); quotes are still doubled here.
#[must_use]
pub fn register_view_sql(source: &Source) -> Option<String> {
    let table = quote_ident(&source.id.source_table());
    let lit = |s: &str| format!("'{}'", s.replace('\'', "''"));
    match &source.kind {
        SourceKind::Csv {
            path,
            delimiter,
            header,
        } => {
            let mut opts = String::new();
            if let Some(d) = delimiter.char() {
                let _ = write!(opts, ", delim = {}", lit(&d.to_string()));
            }
            if let Some(h) = header {
                let _ = write!(opts, ", header = {h}");
            }
            Some(format!(
                "CREATE OR REPLACE VIEW {table} AS SELECT * FROM read_csv({}{opts})",
                lit(path.as_str())
            ))
        }
        SourceKind::Parquet { path } => Some(format!(
            "CREATE OR REPLACE VIEW {table} AS SELECT * FROM read_parquet({})",
            lit(path.as_str())
        )),
        SourceKind::Excel { .. }
        | SourceKind::Clipboard
        | SourceKind::CalcTable { .. }
        | SourceKind::Snapshot { .. } => None,
    }
}
