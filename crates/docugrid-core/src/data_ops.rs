//! Phase 4b part 3: Calc tables as data sources, Find values, the Join
//! match summary, previews up to a step, and the loop check that keeps a
//! Calc table from reading itself.

use std::collections::BTreeSet;

use docugrid_calc::CalcValue;
use docugrid_pipeline::{
    Aggregate, AggregateColumn, ColumnName, Condition, DataQueries, Expr, Id,
    Input as PipelineInput, JoinColumn, Pipeline, PivotLayout, SortKey, SourceKind, Step,
    Value as PipelineValue,
};

use super::{
    Cell, ColumnSummary, Host, Response, Result, Session, WorkerRequest, WorkerResponse,
    worker_error,
};
use crate::ipc::SqlTableView;
use dgd_dataworker::client::ClientError;
use docugrid_pipeline::sql::{
    Checked, DEFAULT_SQL_TIMEOUT_SECS, SQL_TIMEOUT_RANGE, check_sql, owned, sql_names,
};

/// Most columns Summarise columns covers.
pub(super) const MAX_SUMMARY_COLUMNS: usize = 100;

/// Most distinct values Find values lists.
pub(super) const MAX_DISTINCT: u64 = 50;

/// Hidden column the join summary adds; DocuGrid never shows it.
const MATCH_COLUMN: &str = "__dg_match";

impl<H: Host> Session<H> {
    /// A copy of the queries where pipeline `id` runs only its first `upto`
    /// steps (all of them when `None`).
    pub(super) fn queries_upto(&self, id: &Id, upto: Option<usize>) -> Result<DataQueries> {
        let mut q = self.doc.queries.clone();
        let p = q
            .pipelines
            .iter_mut()
            .find(|p| &p.id == id)
            .ok_or("there is no such pipeline")?;
        if let Some(n) = upto {
            p.steps.truncate(n);
            p.off.retain(|&i| i < n);
        }
        Ok(q)
    }

    pub(super) fn data_add_calc_source(&mut self, table: &str) -> Result<Response> {
        let name = self
            .doc
            .calc
            .table(table)
            .map(|t| t.name.clone())
            .ok_or_else(|| format!("there is no Calc table named {table}"))?;
        let taken = self.doc.queries.sources.iter().any(|s| {
            matches!(&s.kind, SourceKind::CalcTable { table } if table.eq_ignore_ascii_case(&name))
        });
        if taken {
            return Err(format!("{name} is already a data source"));
        }
        self.add_source(
            format!("Calc: {name}"),
            SourceKind::CalcTable { table: name },
        )?;
        Ok(Response::Data(self.data_view()))
    }

    /// A Calc table's values as tab-separated text with a header row, the
    /// way pasted data travels to the data engine.
    pub(super) fn calc_table_text(&self, table: &str) -> Option<String> {
        let t = self.doc.calc.table(table)?;
        let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
        let mut out = t
            .columns
            .iter()
            .map(|c| clean(c))
            .collect::<Vec<_>>()
            .join("\t");
        out.push('\n');
        for r in 0..t.rows {
            let row = t.header_row + 1 + r;
            let cells: Vec<String> = (0..t.columns.len())
                .map(|c| {
                    let col = t.left_col + i32::try_from(c).unwrap_or(0);
                    match self.doc.calc.value(&t.sheet, row, col) {
                        Ok(CalcValue::Number(n)) => n.to_string(),
                        Ok(CalcValue::Text(s)) => clean(&s),
                        Ok(CalcValue::Bool(b)) => if b { "TRUE" } else { "FALSE" }.to_owned(),
                        _ => String::new(),
                    }
                })
                .collect();
            out.push_str(&cells.join("\t"));
            out.push('\n');
        }
        Some(out)
    }

    /// Every Calc-table source's text now, to compare with what the data
    /// engine was given.
    pub(super) fn calc_source_texts(&self) -> Vec<(Id, String)> {
        self.doc
            .queries
            .sources
            .iter()
            .filter_map(|s| match &s.kind {
                SourceKind::CalcTable { table } => Some((
                    s.id.clone(),
                    self.calc_table_text(table).unwrap_or_default(),
                )),
                _ => None,
            })
            .collect()
    }

    /// Calc tables pipeline `id` reads, directly or through other
    /// pipelines and through the pipelines that fill the tables it reads.
    pub(super) fn tables_read_by(&self, id: &Id) -> BTreeSet<String> {
        let mut tables = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut todo = vec![id.clone()];
        while let Some(p) = todo.pop() {
            if !seen.insert(p.clone()) {
                continue;
            }
            let Some(pl) = self.doc.queries.pipeline(&p) else {
                continue;
            };
            for input in pl.inputs() {
                match input {
                    PipelineInput::Pipeline(q) => todo.push(q.clone()),
                    PipelineInput::Source(s) => {
                        let Some(src) = self.doc.queries.source(s) else {
                            continue;
                        };
                        if let SourceKind::CalcTable { table } = &src.kind {
                            let key = table.to_lowercase();
                            if tables.insert(key) {
                                let fed = self
                                    .doc
                                    .calc
                                    .table(table)
                                    .and_then(|t| t.source.clone())
                                    .and_then(|f| Id::new(&f).ok());
                                if let Some(f) = fed {
                                    todo.push(f);
                                }
                            }
                        }
                    }
                }
            }
        }
        tables
    }

    /// Refuses a Send to Calc that would make a table read itself.
    pub(super) fn check_no_loop(&self, pipeline: &Id, table: &str) -> Result<()> {
        if self
            .tables_read_by(pipeline)
            .contains(&table.to_lowercase())
        {
            return Err(format!(
                "{table} cannot be filled from these steps: they read {table} itself, \
                 so each refresh would feed on its own output"
            ));
        }
        Ok(())
    }

    /// The Data views SQL can read, by their SQL names.
    pub(super) fn data_sql_tables(&self) -> Response {
        let q = &self.doc.queries;
        let owned = owned(q);
        let tables = sql_names(q)
            .into_iter()
            .map(|(name, id)| {
                let p = q.pipelines.iter().find(|p| p.id == id);
                let shown = p
                    .and_then(|p| p.name.clone())
                    .or_else(|| match p.map(|p| &p.input) {
                        Some(PipelineInput::Source(s)) => q
                            .sources
                            .iter()
                            .find(|x| &x.id == s)
                            .map(|x| x.display_name.clone()),
                        _ => None,
                    })
                    .unwrap_or_else(|| id.to_string());
                SqlTableView {
                    owned: owned.tables.contains_key(&name),
                    view: owned.views.contains_key(&name),
                    name,
                    pipeline: id.to_string(),
                    shown,
                }
            })
            .collect();
        Response::SqlTables {
            tables,
            timeout_secs: DEFAULT_SQL_TIMEOUT_SECS,
            can_undo: !self.doc.sql_undo.is_empty(),
            log_entries: q.change_log.len(),
        }
    }

    /// Checks one statement here (layer 1), then has the worker check it
    /// again with both parsers and run it under its time limit. Changes to
    /// SQL tables go on to [`Self::data_sql_change`].
    pub(super) fn data_sql_run(
        &mut self,
        sql: &str,
        limit: u32,
        timeout_secs: Option<u32>,
    ) -> Result<Response> {
        let names: std::collections::BTreeMap<String, Id> =
            sql_names(&self.doc.queries).into_iter().collect();
        let owned = owned(&self.doc.queries);
        let timeout = timeout_secs
            .unwrap_or(DEFAULT_SQL_TIMEOUT_SECS)
            .clamp(SQL_TIMEOUT_RANGE.0, SQL_TIMEOUT_RANGE.1);
        let checked = match check_sql(sql, &names, &owned).map_err(|e| e.0)? {
            Checked::Read(r) => r,
            Checked::Change(c) => return self.data_sql_change(sql, &c, &names, timeout),
        };
        for t in &checked.tables {
            self.check_trust(&names[t])?;
        }
        let limit = limit.clamp(1, super::MAX_PREVIEW_ROWS);
        let queries = self.doc.queries.clone();
        let r = self.engine()?.request_within(
            &WorkerRequest::Sql {
                queries,
                sql: sql.to_owned(),
                limit,
                timeout_secs: timeout,
                new_source: None,
            },
            std::time::Duration::from_secs(u64::from(timeout) + 5),
        );
        match r {
            Ok(WorkerResponse::SqlRows {
                rows,
                total,
                millis,
            }) => Ok(Response::SqlResult {
                columns: rows.columns,
                types: rows.types,
                rows: rows
                    .rows
                    .into_iter()
                    .map(|r| r.into_iter().map(super::cell_text).collect())
                    .collect(),
                total,
                millis,
            }),
            Err(ClientError::Timeout(_) | ClientError::Crashed { .. }) => {
                // The worker was killed (or died): start a fresh one next time.
                self.stop_engine();
                Err(format!(
                    "The query was still running 5 seconds after its {timeout}-second limit, so DocuGrid stopped the data engine. It starts again on the next run."
                ))
            }
            other => Err(worker_error(other)),
        }
    }

    /// Summarise columns: one Group step over the whole result, four
    /// counts per column. At most [`MAX_SUMMARY_COLUMNS`] columns.
    pub(super) fn data_summary(&mut self, pipeline: &str, upto: Option<usize>) -> Result<Response> {
        let id = Id::new(pipeline).map_err(|e| e.to_string())?;
        self.check_trust(&id)?;
        let q = self.queries_upto(&id, upto)?;
        let head = match self.engine()?.request(&WorkerRequest::Preview {
            queries: q.clone(),
            pipeline: id.clone(),
            offset: 0,
            limit: 1,
        }) {
            Ok(WorkerResponse::Rows(r)) => r,
            other => return Err(worker_error(other)),
        };
        let names: Vec<ColumnName> = head
            .columns
            .iter()
            .take(MAX_SUMMARY_COLUMNS)
            .map(|c| ColumnName::new(c).map_err(|e| e.to_string()))
            .collect::<Result<_>>()?;
        let alias = |tag: &str, i: usize| {
            ColumnName::new(&format!("__dg_{tag}{i}")).map_err(|e| e.to_string())
        };
        let mut aggregates = vec![AggregateColumn {
            name: alias("rows", 0)?,
            function: Aggregate::Count,
            column: None,
        }];
        for (i, c) in names.iter().enumerate() {
            for (tag, function) in [
                ("n", Aggregate::Count),
                ("d", Aggregate::CountDistinct),
                ("lo", Aggregate::Min),
                ("hi", Aggregate::Max),
            ] {
                aggregates.push(AggregateColumn {
                    name: alias(tag, i)?,
                    function,
                    column: Some(c.clone()),
                });
            }
        }
        let mut q = q;
        if let Some(p) = q.pipelines.iter_mut().find(|p| p.id == id) {
            p.steps.push(Step::Group {
                by: Vec::new(),
                aggregates,
                totals: docugrid_pipeline::GroupTotals::None,
            });
        }
        let out = match self.engine()?.request(&WorkerRequest::Preview {
            queries: q,
            pipeline: id,
            offset: 0,
            limit: 1,
        }) {
            Ok(WorkerResponse::Rows(r)) => r,
            other => return Err(worker_error(other)),
        };
        let row = out.rows.into_iter().next().unwrap_or_default();
        let count = |c: Option<&Cell>| match c {
            Some(Cell::Int(i)) => u64::try_from(*i).unwrap_or(0),
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            Some(Cell::Number(n)) if n.is_finite() && *n >= 0.0 => *n as u64,
            _ => 0,
        };
        let text = |c: Option<&Cell>| match c {
            Some(Cell::Null(())) | None => None,
            Some(Cell::Bool(b)) => Some(b.to_string()),
            Some(Cell::Int(i)) => Some(i.to_string()),
            Some(Cell::Number(n)) => Some(n.to_string()),
            Some(Cell::Text(t)) => Some(t.chars().take(80).collect()),
        };
        let rows = count(row.first());
        let columns = names
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let at = 1 + i * 4;
                let filled = count(row.get(at));
                ColumnSummary {
                    name: c.as_str().to_owned(),
                    kind: head.types.get(i).cloned().unwrap_or_default(),
                    filled,
                    empty: rows.saturating_sub(filled),
                    distinct: count(row.get(at + 1)),
                    lowest: text(row.get(at + 2)),
                    highest: text(row.get(at + 3)),
                }
            })
            .collect();
        Ok(Response::Summary { rows, columns })
    }

    pub(super) fn data_distinct(
        &mut self,
        pipeline: &str,
        column: &str,
        upto: Option<usize>,
        before: Vec<Step>,
    ) -> Result<Response> {
        let id = Id::new(pipeline).map_err(|e| e.to_string())?;
        let col = ColumnName::new(column).map_err(|e| e.to_string())?;
        if before.len() > 20 {
            return Err("too many steps before listing values".into());
        }
        self.check_trust(&id)?;
        let mut q = self.queries_upto(&id, upto)?;
        if let Some(p) = q.pipelines.iter_mut().find(|p| p.id == id) {
            p.steps.extend(before);
            p.steps.extend([
                Step::Select {
                    columns: vec![col.clone()],
                },
                Step::Filter {
                    condition: Condition::IsNull {
                        expr: Expr::Column { name: col.clone() },
                        null: false,
                    },
                },
                Step::Distinct,
                Step::Sort {
                    by: vec![SortKey {
                        column: col,
                        descending: false,
                    }],
                },
                Step::Limit {
                    count: MAX_DISTINCT + 1,
                },
            ]);
        }
        let w = self.engine()?;
        let rows = match w.request(&WorkerRequest::Preview {
            queries: q,
            pipeline: id,
            offset: 0,
            limit: u32::try_from(MAX_DISTINCT + 1).unwrap_or(51),
        }) {
            Ok(WorkerResponse::Rows(r)) => r,
            other => return Err(worker_error(other)),
        };
        let more = rows.rows.len() as u64 > MAX_DISTINCT;
        let values = rows
            .rows
            .into_iter()
            .take(usize::try_from(MAX_DISTINCT).unwrap_or(50))
            .filter_map(|r| r.into_iter().next())
            .filter_map(|c| match c {
                Cell::Null(()) => None,
                Cell::Bool(b) => Some(PipelineValue::Bool(b)),
                Cell::Int(i) => Some(PipelineValue::Int(i)),
                Cell::Number(n) if n.is_finite() => Some(PipelineValue::Float(n)),
                Cell::Number(_) => None,
                Cell::Text(t) => Some(PipelineValue::Text(t)),
            })
            .collect();
        Ok(Response::Values { values, more })
    }

    fn count_rows(&mut self, q: DataQueries, id: &Id) -> Result<u64> {
        let w = self.engine()?;
        match w.request(&WorkerRequest::Count {
            queries: q,
            pipeline: id.clone(),
        }) {
            Ok(WorkerResponse::Count { rows }) => Ok(rows),
            other => Err(worker_error(other)),
        }
    }

    /// A named view on another pipeline's output; the new view is last in
    /// the list.
    pub(super) fn data_add_view(
        &mut self,
        input: &str,
        name: &str,
        steps: Vec<Step>,
        pivot: Option<PivotLayout>,
    ) -> Result<Response> {
        let input = Id::new(input).map_err(|e| e.to_string())?;
        let name: String = name.trim().chars().filter(|c| !c.is_control()).collect();
        if self.doc.queries.pipeline(&input).is_none() {
            return Err("there is no such source".into());
        }
        let id = self.next_data_id("view")?;
        let mut q = self.doc.queries.clone();
        q.pipelines.push(Pipeline {
            id,
            input: PipelineInput::Pipeline(input),
            steps,
            off: Vec::new(),
            name: Some(name),
            pivot,
        });
        self.set_queries(q)?;
        Ok(Response::Data(self.data_view()))
    }

    /// Edit pivot: a view's new name, steps and layout. Charts reading the
    /// view are refreshed; a chart that no longer fits keeps its last values
    /// and the problem is reported.
    pub(super) fn data_update_view(
        &mut self,
        view: &str,
        name: &str,
        steps: Vec<Step>,
        pivot: Option<PivotLayout>,
    ) -> Result<Response> {
        let id = Id::new(view).map_err(|e| e.to_string())?;
        let name: String = name.trim().chars().filter(|c| !c.is_control()).collect();
        let mut q = self.doc.queries.clone();
        let p = q
            .pipelines
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or("there is no such view")?;
        if !matches!(p.input, PipelineInput::Pipeline(_)) {
            return Err("only a view built on another view can be edited this way".into());
        }
        p.steps = steps;
        p.off.clear();
        p.name = Some(name);
        p.pivot = pivot;
        self.set_queries(q)?;
        let problems = self.refresh_view_charts(Some(view));
        if !problems.is_empty() {
            return Err(format!("The pivot was saved, but {}", problems.join("; ")));
        }
        Ok(Response::Data(self.data_view()))
    }

    pub(super) fn data_join_summary(&mut self, pipeline: &str, step: usize) -> Result<Response> {
        let id = Id::new(pipeline).map_err(|e| e.to_string())?;
        self.check_trust(&id)?;
        let before = self.queries_upto(&id, Some(step))?;
        let left_rows = self.count_rows(before, &id)?;
        let mut q = self.queries_upto(&id, Some(step + 1))?;
        let p = q
            .pipelines
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or("there is no such pipeline")?;
        p.off.retain(|&i| i != step);
        let Some(Step::Join { on, columns, .. }) = p.steps.get_mut(step) else {
            return Err("that step is not a Join".into());
        };
        let key = on.last().ok_or("the Join has no matching columns")?;
        let marker = ColumnName::new(MATCH_COLUMN).map_err(|e| e.to_string())?;
        columns.retain(|c| c.alias != marker);
        columns.push(JoinColumn {
            column: key.right.clone(),
            alias: marker.clone(),
        });
        p.steps.push(Step::Filter {
            condition: Condition::IsNull {
                expr: Expr::Column { name: marker },
                null: false,
            },
        });
        let matched_rows = self.count_rows(q, &id)?;
        Ok(Response::JoinSummary {
            left_rows,
            matched_rows,
        })
    }

    pub(super) fn data_rename_source(&mut self, source: &str, name: &str) -> Result<Response> {
        let id = Id::new(source).map_err(|e| e.to_string())?;
        let name: String = name.trim().chars().filter(|c| !c.is_control()).collect();
        if name.is_empty() || name.chars().count() > 200 {
            return Err("a source name is 1 to 200 characters".into());
        }
        let mut q = self.doc.queries.clone();
        let s = q
            .sources
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or("there is no such source")?;
        s.display_name = name;
        self.set_queries(q)?;
        Ok(Response::Data(self.data_view()))
    }

    /// Bound tables in an order where each comes after the tables it reads.
    pub(super) fn refresh_order(&self) -> std::result::Result<Vec<(String, String)>, String> {
        let mut todo: Vec<(String, String)> = self
            .doc
            .calc
            .tables()
            .filter_map(|t| t.source.clone().map(|s| (t.name.clone(), s)))
            .collect();
        let mut order = Vec::new();
        let mut done: BTreeSet<String> = BTreeSet::new();
        while !todo.is_empty() {
            let pending: BTreeSet<String> = todo.iter().map(|(t, _)| t.to_lowercase()).collect();
            let (ready, wait): (Vec<_>, Vec<_>) = todo.into_iter().partition(|(t, p)| {
                let reads = Id::new(p)
                    .map(|id| self.tables_read_by(&id))
                    .unwrap_or_default();
                reads
                    .iter()
                    .all(|r| done.contains(r) || !pending.contains(r) || r == &t.to_lowercase())
            });
            if ready.is_empty() {
                let names: Vec<String> = wait.iter().map(|(t, _)| t.clone()).collect();
                return Err(format!(
                    "these tables read each other in a loop: {}",
                    names.join(", ")
                ));
            }
            for (t, p) in ready {
                done.insert(t.to_lowercase());
                order.push((t, p));
            }
            todo = wait;
        }
        Ok(order)
    }
}
