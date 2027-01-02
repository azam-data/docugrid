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
use crate::arrange::{
    Arrange, KeepTest, OrderBy, month_place_sql, range_decimals, range_label_sql, range_start_sql,
};
use crate::ast::{
    Aggregate, BinaryOp, CompareOp, Condition, DataQueries, Expr, Function, GroupTotals, Hop,
    Input, JoinKind, Limits, RelatedColumn, ShowAs, SortKey, Step, TextOp, Value, ValueType,
    WindowFunction, range_size, value_text,
};
use crate::formula::Calculated;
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
    /// files approved, before it runs). Saved SQL views are not in here:
    /// their own sources are.
    pub sources: BTreeSet<Id>,
    /// The saved SQL views the query runs, by source ID, with their SQL.
    /// The worker asks DuckDB's own parser about each before it runs.
    pub views: BTreeMap<Id, String>,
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
        names: None,
        views: BTreeMap::new(),
        view_ctes: BTreeMap::new(),
        sums: None,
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
        views: c.views,
    })
}

/// The order of the rows, where First or Last needs it.
const ROW: &str = "\"__dg_row\"";
/// Which of two tables a row comes from, while their rows are put in order.
const PART: &str = "\"__dg_part\"";

/// Whether a step's result depends on the order of its rows.
fn needs_order(step: &Step) -> bool {
    match step {
        Step::Group { aggregates, .. } => aggregates.iter().any(|a| a.function.needs_order()),
        Step::Pivot {
            function, measures, ..
        } => function.needs_order() || measures.iter().any(|m| m.function.needs_order()),
        _ => false,
    }
}

/// `"a" DESC NULLS LAST, "b" ASC NULLS LAST`
fn sort_keys(by: &[SortKey]) -> String {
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
    keys.join(", ")
}

struct Compiler<'a> {
    queries: &'a DataQueries,
    limits: &'a Limits,
    ctes: Vec<(String, String)>,
    params: Vec<Value>,
    sources: BTreeSet<Id>,
    /// Pipeline ID, and whether its rows are numbered -> name of its last CTE
    /// (each is compiled once).
    done: BTreeMap<(Id, bool), String>,
    visiting: BTreeSet<Id>,
    total_steps: usize,
    /// SQL name -> pipeline, worked out on the first saved SQL view.
    names: Option<BTreeMap<String, Id>>,
    views: BTreeMap<Id, String>,
    /// Saved SQL view source -> its CTE.
    view_ctes: BTreeMap<Id, String>,
    /// Set while a calculated field is written: a column then stands for the
    /// sum of it, over the rows that the text inside keeps (empty: all).
    sums: Option<String>,
}

impl Compiler<'_> {
    fn pipeline(&mut self, id: &Id, depth: usize) -> Result<String, PipelineError> {
        self.pipeline_rows(id, depth, false)
    }

    /// The CTE of a pipeline's rows; `numbered`, with their order in the
    /// column [`ROW`], which First and Last read: the data engine promises no
    /// order of its own after a join or a group.
    fn pipeline_rows(
        &mut self,
        id: &Id,
        depth: usize,
        numbered: bool,
    ) -> Result<String, PipelineError> {
        let key = (id.clone(), numbered);
        if let Some(name) = self.done.get(&key) {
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
        // The last step that reads the order of the rows, if any: up to it
        // they are numbered.
        let reads = p
            .steps
            .iter()
            .enumerate()
            .filter(|(i, s)| !p.off.contains(i) && needs_order(s))
            .map(|(i, _)| i)
            .next_back();
        let mut prev = if numbered || reads.is_some() {
            match &p.input {
                Input::Pipeline(id) => {
                    let base = self.pipeline_rows(id, depth + 1, true)?;
                    self.push(format!("SELECT * FROM {base}"))
                }
                Input::Source(_) => {
                    let base = self.input(&p.input, depth)?;
                    self.push(format!(
                        "SELECT *, row_number() OVER () AS {ROW} FROM {base}"
                    ))
                }
            }
        } else {
            let base = self.input(&p.input, depth)?;
            self.push(format!("SELECT * FROM {base}"))
        };
        for (i, step) in p.steps.iter().enumerate() {
            if p.off.contains(&i) {
                continue;
            }
            let keep = numbered || reads.is_some_and(|last| i < last);
            let body = if keep {
                self.numbered_step(step, &prev, depth)
            } else {
                self.step(step, &prev, depth)
            };
            let body = body.map_err(|e| match e {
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
        self.done.insert(key, prev.clone());
        Ok(prev)
    }

    /// A step that reads rows numbered in [`ROW`] and gives its own numbered,
    /// each number once, so that their order is certain.
    fn numbered_step(
        &mut self,
        step: &Step,
        prev: &str,
        depth: usize,
    ) -> Result<String, PipelineError> {
        Ok(match step {
            Step::Select { columns } => format!("SELECT {}, {ROW} FROM {prev}", list(columns)),
            Step::Limit { count } => {
                format!("SELECT * FROM {prev} ORDER BY {ROW} LIMIT {count}")
            }
            // Rows that are alike in the sort keep their order.
            Step::Sort { by } => format!(
                "SELECT * REPLACE (row_number() OVER (ORDER BY {}, {ROW}) AS {ROW}) FROM {prev}",
                sort_keys(by)
            ),
            Step::FillDown { columns } => {
                let r: Vec<String> = columns
                    .iter()
                    .map(|c| {
                        let q = c.quoted();
                        format!(
                            "last_value({q} IGNORE NULLS) OVER (ORDER BY {ROW} \
                             ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) AS {q}"
                        )
                    })
                    .collect();
                format!("SELECT * REPLACE ({}) FROM {prev}", r.join(", "))
            }
            // The left row's order, then what the right one brought in (rows
            // alike in both are the same).
            Step::Join { columns, .. } => {
                let body = self.step(step, prev, depth)?;
                let mut keys = vec![format!("{ROW} NULLS LAST")];
                keys.extend(
                    columns
                        .iter()
                        .map(|c| format!("{} NULLS LAST", c.alias.quoted())),
                );
                format!(
                    "SELECT * REPLACE (row_number() OVER (ORDER BY {}) AS {ROW}) FROM ({body})",
                    keys.join(", ")
                )
            }
            Step::Append { right } => {
                let right = match right {
                    Input::Pipeline(id) => self.pipeline_rows(id, depth + 1, true)?,
                    Input::Source(_) => {
                        let right = self.input(right, depth)?;
                        self.push(format!(
                            "SELECT *, row_number() OVER () AS {ROW} FROM {right}"
                        ))
                    }
                };
                format!(
                    "SELECT * EXCLUDE ({PART}) REPLACE (row_number() OVER (ORDER BY {PART}, {ROW}) \
                     AS {ROW}) FROM (SELECT *, 0 AS {PART} FROM {prev} UNION ALL BY NAME \
                     SELECT *, 1 AS {PART} FROM {right})"
                )
            }
            // Each column's rows after those of the one before it.
            Step::Unpivot { columns, name, .. } => {
                let body = self.step(step, prev, depth)?;
                let mut case = format!("CASE {}", name.quoted());
                for (i, c) in columns.iter().enumerate() {
                    let p = self.param(&Value::Text(c.as_str().to_owned()))?;
                    let _ = write!(case, " WHEN {p} THEN {i}");
                }
                format!(
                    "SELECT * REPLACE (row_number() OVER (ORDER BY {case} END, {ROW}) AS {ROW}) \
                     FROM ({body})"
                )
            }
            // These make rows of their own: in the order of their columns,
            // from left to right.
            Step::Distinct | Step::Group { .. } | Step::Pivot { .. } => {
                let body = if matches!(step, Step::Distinct) {
                    format!("SELECT DISTINCT * EXCLUDE ({ROW}) FROM {prev}")
                } else {
                    self.step(step, prev, depth)?
                };
                format!(
                    "SELECT *, row_number() OVER () AS {ROW} FROM (SELECT * FROM ({body}) \
                     ORDER BY ALL)"
                )
            }
            // They change or add columns, or leave rows out.
            _ => self.step(step, prev, depth)?,
        })
    }

    /// The rows that a Related columns step joins on: the key `k` of the
    /// table that the first of `hops` leads to, once each, with the values
    /// `c0`, `c1`, ... of `columns`, which are in the last table. Gives the
    /// column here that matches `k` too.
    fn related(
        &mut self,
        hops: &[Hop],
        columns: &[RelatedColumn],
        depth: usize,
    ) -> Result<(String, String), PipelineError> {
        let Some((hop, rest)) = hops.split_first() else {
            return Err(PipelineError::Value("a link is missing".into()));
        };
        let unknown = || PipelineError::UnknownReference(hop.relationship.to_string());
        let r = self.queries.relationship(&hop.relationship);
        let r = r.ok_or_else(unknown)?;
        let (here, there, key) = if hop.reverse {
            (&r.one_column, &r.many, &r.many_column)
        } else {
            (&r.many_column, &r.one, &r.one_column)
        };
        let there = self.input(&Input::Pipeline(there.clone()), depth)?;
        // With more links, this table takes the values from the next one.
        let (table, from) = if rest.is_empty() {
            ("", there)
        } else {
            let (next, inner) = self.related(rest, columns, depth)?;
            let from = format!("{there} AS t LEFT JOIN ({inner}) AS r ON t.{next} = r.k");
            ("t.", from)
        };
        let key = format!("{table}{}", key.quoted());
        let mut sel = format!("{key} AS k");
        for (i, c) in columns.iter().enumerate() {
            let value = if rest.is_empty() {
                c.column.quoted()
            } else {
                format!("r.c{i}")
            };
            // One row per key, so rows never repeat even if a key the link
            // expects once appears twice.
            let value = match c.summary {
                None => format!("any_value({value})"),
                // Counts of counts add up.
                Some(Aggregate::Count) if !rest.is_empty() => format!("sum({value})"),
                Some(f) => agg_sql(f, Some(value)),
            };
            let _ = write!(sel, ", {value} AS c{i}");
        }
        let inner = format!("SELECT {sel} FROM {from} WHERE {key} IS NOT NULL GROUP BY {key}");
        Ok((here.quoted(), inner))
    }

    fn input(&mut self, input: &Input, depth: usize) -> Result<String, PipelineError> {
        match input {
            Input::Source(id) => {
                let Some(src) = self.queries.source(id) else {
                    return Err(PipelineError::UnknownReference(id.to_string()));
                };
                if let Some(sql) = src.view_sql() {
                    return self.view(id, &src.display_name, sql, depth);
                }
                self.sources.insert(id.clone());
                Ok(quote_ident(&id.source_table()))
            }
            Input::Pipeline(id) => self.pipeline(id, depth + 1),
        }
    }

    /// A saved SQL view: checked again here (layer 1), then its query runs
    /// in a CTE where each Data view it reads is named as in SQL.
    fn view(
        &mut self,
        id: &Id,
        shown: &str,
        sql: &str,
        depth: usize,
    ) -> Result<String, PipelineError> {
        if let Some(name) = self.view_ctes.get(id) {
            return Ok(name.clone());
        }
        if depth > self.limits.max_pipeline_depth {
            return Err(PipelineError::Limit("pipelines nested too deeply".into()));
        }
        if self.views.contains_key(id) {
            return Err(PipelineError::Cycle(id.to_string()));
        }
        self.views.insert(id.clone(), sql.to_owned());
        let names = self
            .names
            .get_or_insert_with(|| crate::sql::sql_names(self.queries).into_iter().collect())
            .clone();
        let bad = |e: &dyn std::fmt::Display| {
            PipelineError::Value(format!("the SQL view {shown} can't run: {e}"))
        };
        let read = crate::sql::check_read(sql, &names).map_err(|e| bad(&e))?;
        if read.kind != crate::sql::ReadKind::Select {
            return Err(bad(&"a saved view must be a SELECT, WITH or VALUES query"));
        }
        let mut with = Vec::new();
        for name in &read.tables {
            let pid = names
                .get(name)
                .ok_or_else(|| bad(&format!("there's no Data view called {name}")))?;
            let cte = self.pipeline(pid, depth + 1)?;
            with.push(format!("{} AS (SELECT * FROM {cte})", quote_ident(name)));
        }
        let mut body = String::new();
        if !with.is_empty() {
            let _ = writeln!(body, "WITH {}", with.join(", "));
        }
        // New lines around the query keep a trailing comment off the `)`;
        // a closing `;` (allowed after the one statement) can't stay inside.
        let query = sql
            .trim_end()
            .trim_end_matches(|c: char| c == ';' || c.is_whitespace());
        let _ = write!(body, "SELECT * FROM (\n{query}\n) AS v");
        let name = self.push(body);
        self.view_ctes.insert(id.clone(), name.clone());
        Ok(name)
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
                subtotals_on_top,
                arrange,
                calculated,
            } => {
                let sqls = aggregates
                    .iter()
                    .map(|a| self.summary(a.function, a.column.as_ref(), calculated, ""))
                    .collect::<Result<Vec<_>, _>>()?;
                let arrange = arrange.as_ref().filter(|a| !a.is_empty());
                if arrange.is_some() || aggregates.iter().any(|a| a.show.is_some()) {
                    let cells = aggregates.iter().zip(sqls).enumerate();
                    let cells = cells.map(|(k, (a, sql))| Cell {
                        sql,
                        name: &a.name,
                        total: None,
                        show: a.show.as_ref(),
                        item: None,
                        summary: k,
                    });
                    let shown = Shown {
                        by,
                        cells: cells.collect(),
                        items: Vec::new(),
                        pivot_column: None,
                        totals: *totals,
                        on_top: *subtotals_on_top,
                        raw_order: false,
                        arrange,
                    };
                    return self.shown(&shown, prev);
                }
                let mut cols = labels(by, *totals);
                for (a, sql) in aggregates.iter().zip(sqls) {
                    cols.push(format!("{sql} AS {}", a.name.quoted()));
                }
                format!(
                    "SELECT {} FROM {prev}{}",
                    cols.join(", "),
                    grouping(by, *totals, *subtotals_on_top, |q| q.to_owned())
                )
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
            Step::Related { columns, .. } => {
                let hops = step.hops();
                let (here, inner) = self.related(&hops, columns, depth)?;
                let to_many = self.queries.leads_to_many(&hops);
                let mut sel = String::from("l.*");
                for (i, c) in columns.iter().enumerate() {
                    // No row there: a count of 0, and nothing for the others.
                    let value = if to_many && c.summary == Some(Aggregate::Count) {
                        format!("coalesce(r.c{i}, 0)")
                    } else {
                        format!("r.c{i}")
                    };
                    let _ = write!(sel, ", {value} AS {}", c.alias.quoted());
                }
                format!("SELECT {sel} FROM {prev} AS l LEFT JOIN ({inner}) AS r ON l.{here} = r.k")
            }
            Step::Pivot {
                rows,
                pivot_column,
                values,
                function,
                column,
                measures,
                totals,
                subtotals_on_top,
                total_names,
                show,
                arrange,
                calculated,
            } => {
                let shows =
                    std::iter::once(show.as_ref()).chain(measures.iter().map(|m| m.show.as_ref()));
                if arrange.as_ref().is_some_and(|a| !a.is_empty())
                    || shows.clone().any(|s| s.is_some())
                {
                    return self.shown_pivot(step, prev, &shows.collect::<Vec<_>>());
                }
                let mut cols = labels(rows, *totals);
                let first: Vec<&ColumnName> = values.iter().map(|v| &v.alias).collect();
                let summaries = std::iter::once((*function, column.as_ref(), first)).chain(
                    measures
                        .iter()
                        .map(|m| (m.function, m.column.as_ref(), m.names.iter().collect())),
                );
                let key = pivot_column.quoted();
                for (i, (function, column, names)) in summaries.enumerate() {
                    let mut all = Vec::new();
                    for (v, name) in values.iter().zip(names) {
                        let p = self.param(&v.value)?;
                        let when = format!("{key} = {p}");
                        let cell = self.summary(function, column, calculated, &when)?;
                        cols.push(format!("{cell} AS {}", name.quoted()));
                        all.push(p);
                    }
                    // Worked out from the rows, not from the columns beside
                    // it: an average or a count of different values doesn't add up.
                    if let Some(name) = total_names.get(i) {
                        let when = format!("{key} IN ({})", all.join(", "));
                        let cell = self.summary(function, column, calculated, &when)?;
                        cols.push(format!("{cell} AS {}", name.quoted()));
                    }
                }
                format!(
                    "SELECT {} FROM {prev}{}",
                    cols.join(", "),
                    grouping(rows, *totals, *subtotals_on_top, |q| format!("min({q})"))
                )
            }
            Step::Distinct => format!("SELECT DISTINCT * FROM {prev}"),
            Step::Sort { by } => format!("SELECT * FROM {prev} ORDER BY {}", sort_keys(by)),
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
                let order = sort_keys(order_by);
                let ordered = |over: &str, frame: &str| {
                    let sp = if over.is_empty() { "" } else { " " };
                    format!("{over}{sp}ORDER BY {order}{frame}")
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

    /// A Pivot step with values shown as shares, differences or ranks.
    fn shown_pivot(
        &mut self,
        step: &Step,
        prev: &str,
        shows: &[Option<&ShowAs>],
    ) -> Result<String, PipelineError> {
        let Step::Pivot {
            rows,
            pivot_column,
            values,
            function,
            column,
            measures,
            totals,
            subtotals_on_top,
            total_names,
            arrange,
            calculated,
            ..
        } = step
        else {
            return Err(PipelineError::Value("not a pivot".into()));
        };
        let first: Vec<&ColumnName> = values.iter().map(|v| &v.alias).collect();
        let summaries = std::iter::once((*function, column.as_ref(), first)).chain(
            measures
                .iter()
                .map(|m| (m.function, m.column.as_ref(), m.names.iter().collect())),
        );
        let key = pivot_column.quoted();
        let mut items = Vec::new();
        let mut params = Vec::new();
        for v in values {
            params.push(self.param(&v.value)?);
            items.push(value_text(&v.value));
        }
        let mut cells = Vec::new();
        let mut totals_sql = Vec::new();
        for (i, (function, column, names)) in summaries.enumerate() {
            let show = shows.get(i).copied().flatten();
            for (j, (p, name)) in params.iter().zip(names).enumerate() {
                cells.push(Cell {
                    sql: self.summary(function, column, calculated, &format!("{key} = {p}"))?,
                    name,
                    total: Some(i),
                    show,
                    item: Some(j),
                    summary: i,
                });
            }
            let any = format!("{key} IN ({})", params.join(", "));
            totals_sql.push(self.summary(function, column, calculated, &any)?);
            if let Some(name) = total_names.get(i) {
                cells.push(Cell {
                    sql: format!("\"__dg_t{i}\""),
                    name,
                    total: Some(i),
                    show,
                    item: None,
                    summary: i,
                });
            }
        }
        let shown = Shown {
            by: rows,
            cells,
            items,
            pivot_column: Some((pivot_column, totals_sql)),
            totals: *totals,
            on_top: *subtotals_on_top,
            raw_order: true,
            arrange: arrange.as_ref().filter(|a| !a.is_empty()),
        };
        self.shown(&shown, prev)
    }

    /// Summaries with values shown as shares, differences or ranks. Every
    /// level of the row fields is summed up from the rows (so a share of an
    /// average is of the average of all the rows, not of the averages), the
    /// values are worked out over those sums, and then only the rows asked
    /// for are kept, in the order of [`grouping`].
    #[allow(clippy::too_many_lines)]
    fn shown(&mut self, s: &Shown<'_>, prev: &str) -> Result<String, PipelineError> {
        let n = s.by.len();
        let g = |i: usize| format!("\"__dg_g{i}\"");
        let up = "\"__dg_up\"";
        let v = |k: usize| format!("\"__dg_v{k}\"");
        let t = |i: usize| format!("\"__dg_t{i}\"");
        // The grouped rows, with every level.
        let mut inner: Vec<String> = s.by.iter().map(ColumnName::quoted).collect();
        for (i, c) in s.by.iter().enumerate() {
            inner.push(format!("GROUPING({}) AS {}", c.quoted(), g(i)));
        }
        let rolled: Vec<String> = (0..n).map(g).collect();
        let up_sql = if n == 0 {
            "0".to_owned()
        } else {
            let sums: Vec<String> = (0..n)
                .map(|i| format!("GROUPING({})", s.by[i].quoted()))
                .collect();
            sums.join(" + ")
        };
        inner.push(format!("{up_sql} AS {up}"));
        for (k, c) in s.cells.iter().enumerate() {
            if c.item.is_some() || c.total.is_none() {
                inner.push(format!("{} AS {}", c.sql, v(k)));
            }
        }
        if let Some((_, totals)) = &s.pivot_column {
            for (i, sql) in totals.iter().enumerate() {
                inner.push(format!("{sql} AS {}", t(i)));
            }
        }
        let mut body = format!("SELECT {} FROM {prev}", inner.join(", "));
        if n > 0 {
            let sets: Vec<String> = (0..=n).map(|l| format!("({})", list(&s.by[..l]))).collect();
            let _ = write!(body, " GROUP BY GROUPING SETS ({})", sets.join(", "));
        }
        // A row's level: how many of the row fields it has (n for a row of
        // data, 0 for the grand total); `up` is how many are summed up.
        let level = |l: usize| n - l;
        // The value of column `x` in the row of level `l` that the row
        // belongs to (its group at that level).
        // (`only`: the rows it is read from).
        let within = |only: &str, x: &str, l: usize| {
            let mut part = Vec::new();
            for i in 0..l {
                part.push(s.by[i].quoted());
                part.push(g(i));
            }
            let over = if part.is_empty() {
                String::new()
            } else {
                format!("PARTITION BY {}", part.join(", "))
            };
            format!("max(CASE WHEN {only} THEN {x} END) OVER ({over})")
        };
        let at_level = |x: &str, l: usize| within(&format!("{up} = {}", level(l)), x, l);
        let share = |x: &str, of: &str| format!("CAST({x} AS DOUBLE) / NULLIF({of}, 0)");
        // Summary `k` (1 for the first) of all the columns of a row.
        let summary = |k: usize| match &s.pivot_column {
            Some(_) => t(k - 1),
            None => v(k - 1),
        };
        let place = |c: &ColumnName| s.by.iter().position(|b| b == c);
        let keep = s.arrange.map_or(&[][..], |a| &a.keep);
        // For each label kept by its place among those of its group: that
        // place, in the row of its own, then in all the rows inside it.
        let mut ranks = Vec::new();
        let mut spread = Vec::new();
        for (m, k) in keep.iter().enumerate() {
            let Some(i) = place(&k.field) else { continue };
            let x = summary(k.summary);
            let value = match k.test {
                KeepTest::Top(_) | KeepTest::Bottom(_) => {
                    let dir = if matches!(k.test, KeepTest::Top(_)) {
                        "DESC"
                    } else {
                        "ASC"
                    };
                    let mut part = rolled.clone();
                    part.extend(s.by[..i].iter().map(ColumnName::quoted));
                    ranks.push(format!(
                        "CASE WHEN {up} = {} AND {x} IS NOT NULL THEN rank() OVER (PARTITION BY {} \
                         ORDER BY {x} {dir} NULLS LAST) END AS \"__dg_q{m}\"",
                        level(i + 1),
                        part.join(", ")
                    ));
                    format!("\"__dg_q{m}\"")
                }
                _ => x,
            };
            spread.push(format!("{} AS \"__dg_w{m}\"", at_level(&value, i + 1)));
        }
        for (i, c) in s.by.iter().enumerate() {
            if let Some(OrderBy::Summary(k)) = s.arrange.and_then(|a| a.order_of(c)).map(|o| o.by) {
                spread.push(format!("{} AS \"__dg_o{i}\"", at_level(&summary(k), i + 1)));
            }
        }
        for more in [ranks, spread] {
            if !more.is_empty() {
                body = format!("SELECT *, {} FROM ({body}) AS \"__dg_l\"", more.join(", "));
            }
        }
        // What the labels of field `i` are put in order by; `raw` is the label.
        let keys_of = |i: usize, raw: &str| -> Vec<String> {
            let Some(o) = s.arrange.and_then(|a| a.order_of(&s.by[i])) else {
                return vec![if s.totals == GroupTotals::None || s.raw_order {
                    raw.to_owned()
                } else {
                    format!("CAST({raw} AS VARCHAR)")
                }];
            };
            let dir = if o.descending { "DESC" } else { "ASC" };
            let first = match o.by {
                OrderBy::Label => None,
                OrderBy::Calendar => Some(month_place_sql(raw)),
                OrderBy::Ranges => Some(range_start_sql(raw)),
                OrderBy::Summary(_) => Some(format!("\"__dg_o{i}\"")),
            };
            // Labels alike in a summary go by name.
            let last = if matches!(o.by, OrderBy::Summary(_)) {
                "ASC"
            } else {
                dir
            };
            let first = first.map(|k| format!("{k} {dir} NULLS LAST"));
            first
                .into_iter()
                .chain([format!("{raw} {last} NULLS LAST")])
                .collect()
        };
        let mut mid: Vec<String> = vec!["*".to_owned()];
        // The labels as they are, to sort by (a label of the same name is text).
        for (i, c) in s.by.iter().enumerate() {
            mid.push(format!("{} AS \"__dg_r{i}\"", c.quoted()));
        }
        for (k, c) in s.cells.iter().enumerate() {
            // The value itself, and the total of its row (for a Group step,
            // the value: it has one column).
            let x = match (c.item, c.total) {
                (None, Some(i)) => t(i),
                _ => v(k),
            };
            let row_total = c.total.map_or_else(|| x.clone(), t);
            let out = match c.show {
                None => x.clone(),
                Some(ShowAs::ShareOfGrandTotal) => share(&x, &at_level(&row_total, 0)),
                Some(ShowAs::ShareOfColumnTotal) => share(&x, &at_level(&x, 0)),
                Some(ShowAs::ShareOfRowTotal) => share(&x, &row_total),
                Some(ShowAs::ShareOfParentTotal) => {
                    let mut case = format!("CASE {up}");
                    for l in 1..=n {
                        let _ = write!(case, " WHEN {} THEN {}", level(l), at_level(&x, l - 1));
                    }
                    let _ = write!(case, " WHEN {n} THEN {x} END");
                    share(&x, &case)
                }
                Some(ShowAs::Rank { smallest_first }) => {
                    let dir = if *smallest_first { "ASC" } else { "DESC" };
                    let mut case = format!("CASE WHEN {x} IS NULL THEN NULL");
                    for l in 1..=n {
                        let mut part: Vec<String> = rolled.clone();
                        part.extend(s.by[..l - 1].iter().map(ColumnName::quoted));
                        let _ = write!(
                            case,
                            " WHEN {up} = {} THEN rank() OVER (PARTITION BY {} ORDER BY {x} {dir} NULLS LAST)",
                            level(l),
                            part.join(", ")
                        );
                    }
                    case.push_str(" END");
                    case
                }
                Some(ShowAs::RunningTotal { field }) => {
                    if let Some(j) = s.by.iter().position(|b| b == field) {
                        // A row field: the rows before it, the others alike, in
                        // the order that the rows are put in below.
                        let key = keys_of(j, &field.quoted()).join(", ");
                        let end = if key.ends_with("NULLS LAST") {
                            ""
                        } else {
                            " NULLS LAST"
                        };
                        let others = s.by.iter().enumerate().filter(|(i, _)| *i != j);
                        let mut part: Vec<String> = others.map(|(_, b)| b.quoted()).collect();
                        part.extend(rolled.iter().cloned());
                        format!(
                            "CASE WHEN {} = 0 THEN sum({x}) OVER (PARTITION BY {} ORDER BY {key}\
                             {end} ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) END",
                            g(j),
                            part.join(", ")
                        )
                    } else if let Some(at) = c.item {
                        // The pivot column: the columns up to this one. A row
                        // without one of them keeps the total so far.
                        let before = s.cells.iter().enumerate().filter(|(_, o)| {
                            o.summary == c.summary && o.item.is_some_and(|i| i <= at)
                        });
                        let before: Vec<String> = before.map(|(b, _)| v(b)).collect();
                        let sum: Vec<String> =
                            before.iter().map(|b| format!("coalesce({b}, 0)")).collect();
                        format!(
                            "CASE WHEN coalesce({}) IS NOT NULL THEN {} END",
                            before.join(", "),
                            sum.join(" + ")
                        )
                    } else {
                        "NULL".to_owned()
                    }
                }
                Some(ShowAs::DifferenceFrom { field, item })
                | Some(ShowAs::PercentDifferenceFrom { field, item }) => {
                    let percent = matches!(c.show, Some(ShowAs::PercentDifferenceFrom { .. }));
                    let (is_base, base, keep) = if let Some(j) =
                        s.by.iter().position(|b| b == field)
                    {
                        // A row field: the row with the item, the others alike.
                        // The item is bound only here: the engine refuses a
                        // parameter that the statement doesn't use.
                        let p = self.param(&Value::Text(item.clone()))?;
                        let label = format!("CAST({} AS VARCHAR)", field.quoted());
                        let mut part: Vec<String> =
                            s.by.iter()
                                .enumerate()
                                .filter(|(i, _)| *i != j)
                                .map(|(_, b)| b.quoted())
                                .collect();
                        part.extend(rolled.iter().cloned());
                        let base = format!(
                            "max(CASE WHEN {} = 0 AND {label} = {p} THEN {x} END) OVER (PARTITION BY {})",
                            g(j),
                            part.join(", ")
                        );
                        let keep = format!("{} = 0 AND {label} IS DISTINCT FROM {p}", g(j));
                        (false, base, keep)
                    } else {
                        // The pivot column: the column of the item, the same
                        // summary. The Total column sums the item up.
                        let at = s.items.iter().position(|i| i == item);
                        let base = s.cells.iter().position(|o| {
                            o.summary == c.summary && o.item.is_some() && o.item == at
                        });
                        match (base, c.item) {
                            (Some(b), Some(i)) if Some(i) != at => (false, v(b), "TRUE".to_owned()),
                            _ => (true, String::new(), String::new()),
                        }
                    };
                    if is_base {
                        "NULL".to_owned()
                    } else if percent {
                        format!(
                            "CASE WHEN {keep} THEN CAST({x} - {base} AS DOUBLE) / NULLIF({base}, 0) END"
                        )
                    } else {
                        format!("CASE WHEN {keep} THEN {x} - {base} END")
                    }
                }
            };
            mid.push(format!("{out} AS \"__dg_s{k}\""));
        }
        let mut mid = format!("SELECT {} FROM ({body}) AS \"__dg_a\"", mid.join(", "));
        // Left out only now, when every total and share is worked out.
        let mut kept = Vec::new();
        for (m, k) in keep.iter().enumerate() {
            let Some(i) = place(&k.field) else { continue };
            let w = format!("\"__dg_w{m}\"");
            let passes = match k.test {
                KeepTest::Top(n) | KeepTest::Bottom(n) => format!("{w} <= {n}"),
                KeepTest::Is { op, value } => {
                    format!("{w} {} {}", sign(op), self.param(&Value::Float(value))?)
                }
                KeepTest::Between { from, to } => format!(
                    "{w} BETWEEN {} AND {}",
                    self.param(&Value::Float(from))?,
                    self.param(&Value::Float(to))?
                ),
            };
            kept.push(format!("({} = 1 OR coalesce({passes}, FALSE))", g(i)));
        }
        if !kept.is_empty() {
            mid = format!(
                "SELECT *, ({}) AS \"__dg_k\" FROM ({mid}) AS \"__dg_c\"",
                kept.join(" AND ")
            );
            // A group with none of its rows left goes too.
            let mut case = format!("CASE {up}");
            for l in 1..n {
                let inside = within(&format!("{up} = 0 AND \"__dg_k\""), "1", l);
                let _ = write!(case, " WHEN {} THEN {inside}", level(l));
            }
            case.push_str(" ELSE 1 END");
            if n > 1 {
                mid = format!("SELECT *, {case} AS \"__dg_h\" FROM ({mid}) AS \"__dg_d\"");
            }
        }
        // The rows asked for, with their labels, in order.
        let mut cols: Vec<String> =
            s.by.iter()
                .enumerate()
                .map(|(i, c)| {
                    let q = c.quoted();
                    if s.totals == GroupTotals::None {
                        q
                    } else {
                        format!(
                            "CASE WHEN {} = 1 THEN 'Total' ELSE CAST({q} AS VARCHAR) END AS {q}",
                            g(i)
                        )
                    }
                })
                .collect();
        for (k, c) in s.cells.iter().enumerate() {
            cols.push(format!("\"__dg_s{k}\" AS {}", c.name.quoted()));
        }
        let mut out = format!("SELECT {} FROM ({mid}) AS \"__dg_b\"", cols.join(", "));
        if n > 0 {
            match s.totals {
                GroupTotals::None => {
                    let _ = write!(out, " WHERE {up} = 0");
                }
                GroupTotals::Grand => {
                    let _ = write!(out, " WHERE {up} IN (0, {n})");
                }
                GroupTotals::Subtotals => out.push_str(" WHERE TRUE"),
            }
            if !kept.is_empty() {
                out.push_str(" AND \"__dg_k\"");
                if n > 1 {
                    out.push_str(" AND \"__dg_h\" = 1");
                }
            }
            if s.totals != GroupTotals::None || s.arrange.is_some() {
                let keys: Vec<String> =
                    s.by.iter()
                        .enumerate()
                        .map(|(i, _)| {
                            let first = if s.on_top && i > 0 { " DESC" } else { "" };
                            let raw = format!("\"__dg_r{i}\"");
                            let key = keys_of(i, &raw).join(", ");
                            format!("{}{first}, {key}", g(i))
                        })
                        .collect();
                let _ = write!(out, " ORDER BY {}", keys.join(", "));
            }
        }
        Ok(out)
    }

    /// A summary of the rows that `when` keeps (empty: all of the group).
    fn summary(
        &mut self,
        function: Aggregate,
        column: Option<&ColumnName>,
        calculated: &[Calculated],
        when: &str,
    ) -> Result<String, PipelineError> {
        if function == Aggregate::Formula {
            let field = calculated.iter().find(|c| Some(&c.name) == column);
            let field = field.ok_or_else(|| PipelineError::Value("no such formula".into()))?;
            let sums: Vec<String> = field.columns().iter().map(|c| sum_of(c, when)).collect();
            self.sums = Some(when.to_owned());
            let value = self.expr(&field.expr);
            self.sums = None;
            // Nothing to sum up in any column: an empty cell, as for a sum.
            return Ok(format!(
                "CASE WHEN coalesce({}) IS NOT NULL THEN {} END",
                sums.join(", "),
                value?
            ));
        }
        if when.is_empty() {
            return Ok(agg_sql(function, column.map(ColumnName::quoted)));
        }
        let inner = column.map_or_else(|| "1".to_owned(), ColumnName::quoted);
        let case = format!("CASE WHEN {when} THEN {inner} END");
        Ok(agg_sql(function, Some(case)))
    }

    fn expr(&mut self, e: &Expr) -> Result<String, PipelineError> {
        Ok(match e {
            Expr::Column { name } => match &self.sums {
                // Decimals of any size multiply as numbers with a point do.
                Some(when) => format!("coalesce(CAST({} AS DOUBLE), 0)", sum_of(name, when)),
                None => name.quoted(),
            },
            Expr::Literal { value } if self.sums.is_some() => {
                format!("CAST({} AS DOUBLE)", self.param(value)?)
            }
            Expr::Literal { value } => self.param(value)?,
            // `with_settings` left it: the document hasn't got it.
            Expr::Setting { name } => {
                return Err(PipelineError::Setting(name.as_str().to_owned()));
            }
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
        if f == Function::NumberRange {
            let size = range_size(args)
                .ok_or_else(|| PipelineError::Value("Number range needs a size above 0".into()))?;
            let x = self.expr(&args[0])?;
            let p = self.expr(&args[1])?;
            return Ok(range_label_sql(&x, &p, range_decimals(size)));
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
            // `dayofweek` is 0 on a Sunday.
            Function::WeekStart => format!(
                "CAST(TRY_CAST({one} AS DATE) - CAST(dayofweek(TRY_CAST({one} AS DATE)) AS INTEGER) AS DATE)"
            ),
            Function::Round | Function::ExtractPattern | Function::NumberRange => {
                unreachable_round()
            }
        })
    }

    fn cond(&mut self, c: &Condition) -> Result<String, PipelineError> {
        Ok(match c {
            Condition::All { conditions } => self.join_conds(conditions, " AND ", "TRUE")?,
            Condition::Any { conditions } => self.join_conds(conditions, " OR ", "FALSE")?,
            Condition::Not { condition } => format!("(NOT {})", self.cond(condition)?),
            Condition::Compare { left, op, right } => {
                let (l, r) = (self.expr(left)?, self.expr(right)?);
                format!("({l} {} {r})", sign(*op))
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

/// A column of summed up values, as [`Compiler::shown`] takes it.
struct Cell<'a> {
    /// Its aggregate.
    sql: String,
    name: &'a ColumnName,
    /// The summary whose row total it is measured against, for a Pivot step.
    total: Option<usize>,
    show: Option<&'a ShowAs>,
    /// Which of the values that became columns it is for; none for a Total
    /// column (and a Group step's summaries).
    item: Option<usize>,
    /// Which summary it is.
    summary: usize,
}

/// The summaries of a Group or Pivot step whose values are shown otherwise.
struct Shown<'a> {
    by: &'a [ColumnName],
    cells: Vec<Cell<'a>>,
    /// The values that became columns, as text.
    items: Vec<String>,
    /// The column whose values became columns, and each summary's total of
    /// all of them in a row.
    pivot_column: Option<(&'a ColumnName, Vec<String>)>,
    totals: GroupTotals,
    on_top: bool,
    /// Order the labels by the column itself (as a Pivot step does), not as text.
    raw_order: bool,
    /// The order asked for, and which rows are kept.
    arrange: Option<&'a Arrange>,
}

fn sign(op: CompareOp) -> &'static str {
    match op {
        CompareOp::Eq => "=",
        CompareOp::Ne => "<>",
        CompareOp::Lt => "<",
        CompareOp::Le => "<=",
        CompareOp::Gt => ">",
        CompareOp::Ge => ">=",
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

/// The label columns of grouped rows; a total row says "Total" in those that
/// it sums up.
fn labels(by: &[ColumnName], totals: GroupTotals) -> Vec<String> {
    let label = |c: &ColumnName| {
        let q = c.quoted();
        if totals == GroupTotals::None {
            return q;
        }
        format!("CASE WHEN GROUPING({q}) = 1 THEN 'Total' ELSE CAST({q} AS VARCHAR) END AS {q}")
    };
    by.iter().map(label).collect()
}

/// `GROUP BY` with the totals asked for and, with totals, the order: each
/// group's rows, then its subtotal (or the subtotal first); the grand total
/// last. `key` is what a label is sorted by: with totals the plain name means
/// the label made text, so 10 comes before 9; inside a function it means the
/// column itself. A Group step keeps the first, as in the reports there are.
fn grouping(
    by: &[ColumnName],
    totals: GroupTotals,
    on_top: bool,
    key: impl Fn(&str) -> String,
) -> String {
    if by.is_empty() {
        return String::new();
    }
    let all = list(by);
    let sets = match totals {
        GroupTotals::None => return format!(" GROUP BY {all}"),
        GroupTotals::Grand => format!("GROUPING SETS (({all}), ())"),
        GroupTotals::Subtotals => format!("ROLLUP ({all})"),
    };
    let keys: Vec<String> = by
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let q = c.quoted();
            // Only the grand total sums up the first label.
            let first = if on_top && i > 0 { " DESC" } else { "" };
            format!("GROUPING({q}){first}, {}", key(&q))
        })
        .collect();
    format!(" GROUP BY {sets} ORDER BY {}", keys.join(", "))
}

/// The sum of a column over the rows that `when` keeps.
fn sum_of(column: &ColumnName, when: &str) -> String {
    let c = column.quoted();
    if when.is_empty() {
        format!("sum({c})")
    } else {
        format!("sum(CASE WHEN {when} THEN {c} END)")
    }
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
        // Of a sample, as Excel's own: none for a single number.
        (Aggregate::StandardDeviation, Some(c)) => format!("stddev_samp({c})"),
        (Aggregate::Variance, Some(c)) => format!("var_samp({c})"),
        (Aggregate::Product, Some(c)) => format!("product({c})"),
        // `first` takes whichever row a thread reads first; these go by the
        // rows' numbers, and pass over empty values.
        (Aggregate::First, Some(c)) => format!("arg_min({c}, {ROW})"),
        (Aggregate::Last, Some(c)) => format!("arg_max({c}, {ROW})"),
        // Rejected by validation, and written by `Compiler::summary`; keep
        // total.
        (Aggregate::Formula, Some(_)) => "NULL".into(),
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
        | SourceKind::Snapshot { .. }
        | SourceKind::SqlView { .. } => None,
    }
}
