//! The rows behind a figure of a pivot table (Phase 19): what a double-click
//! on it shows, and the command `pivot_rows` for scripts and agents. Nothing
//! is changed: the queries are made on a copy of the Data panel's.
//!
//! The steps before the one that sums up give the rows, the pivot table's
//! filters among them; of those, the figure's are the ones with its labels.
//! What **Keep only** leaves out is left out after the sums, so it is in the
//! rows of a total, as it is in the total. The value is then worked out again
//! from these very rows, by the same summary, so the two agree.

use docugrid_calc::{CalcValue, TableGeometry};
use docugrid_pipeline::{
    Aggregate, AggregateColumn, Calculated, ColumnName, CompareOp, Condition, DataQueries, Expr,
    Function, GroupTotals, Hop, Id, Input as PipelineInput, JoinKey, JoinKind, Pipeline,
    PivotLayout, PivotSummary, RelatedColumn, SourceKind, Step, Value,
};

use super::calc_ops::{no_column, no_such};
use super::pivot_ops::filled_by;
use super::{
    Cell, Result, Rows, SEND_TO_CALC_MAX_ROWS, Session, WorkerRequest, WorkerResponse, cell_text,
    table_label, worker_error,
};
use crate::host::Host;
use crate::ipc::{MAX_PREVIEW_ROWS, PivotFigureName, PivotRowsView, Response, RowsView};
use crate::pivot::{
    Taken, as_shown, column_expr, column_name, free_name, label, same_name, show_words,
    values_or_count,
};
use crate::pivot_look::{pivot_of, row_names, row_names_in};

/// How many rows are given when nothing is said.
const ROWS_GIVEN: u32 = 100;

/// What an empty label is called.
const EMPTY: &str = "(empty)";

/// What `pivot_rows` is asked.
#[derive(Default)]
pub(super) struct RowsAsk {
    pub pivot: String,
    pub row: Vec<String>,
    pub column: Option<String>,
    pub table: Option<String>,
    pub offset: u64,
    pub limit: Option<u32>,
}

/// A column of figures of a pivot table.
#[derive(Debug, PartialEq)]
struct FigureColumn {
    name: ColumnName,
    /// Which of the summaries it shows, from 0.
    summary: usize,
    /// The values of the field in columns that it is for: one, or all of
    /// them for a Total column. Empty when there is no such field.
    only: Vec<Value>,
}

/// The step that sums up a pivot table, as its figures need it.
struct Summing<'a> {
    /// Where it stands among the steps.
    at: usize,
    columns: Vec<FigureColumn>,
    /// The column whose values became columns.
    key: Option<&'a ColumnName>,
    summaries: Vec<(Aggregate, Option<&'a ColumnName>)>,
    calculated: &'a [Calculated],
    /// Labels are left out by what they come to.
    leaves_out: bool,
}

impl<'a> Summing<'a> {
    /// `None` when the steps have no such step that counts.
    fn of(p: &'a Pipeline) -> Option<Self> {
        let made = |s: &Step| matches!(s, Step::Pivot { .. } | Step::Group { .. });
        let at = p.steps.iter().rposition(made)?;
        if p.off.contains(&at) {
            return None;
        }
        Some(match &p.steps[at] {
            Step::Group {
                aggregates,
                arrange,
                calculated,
                ..
            } => Self {
                at,
                columns: aggregates
                    .iter()
                    .enumerate()
                    .map(|(summary, a)| FigureColumn {
                        name: a.name.clone(),
                        summary,
                        only: Vec::new(),
                    })
                    .collect(),
                key: None,
                summaries: aggregates
                    .iter()
                    .map(|a| (a.function, a.column.as_ref()))
                    .collect(),
                calculated,
                leaves_out: arrange.as_ref().is_some_and(|a| !a.keep.is_empty()),
            },
            Step::Pivot {
                pivot_column,
                values,
                function,
                column,
                measures,
                total_names,
                arrange,
                calculated,
                ..
            } => {
                let first: Vec<&ColumnName> = values.iter().map(|v| &v.alias).collect();
                let names = std::iter::once(first)
                    .chain(measures.iter().map(|m| m.names.iter().collect::<Vec<_>>()));
                let all: Vec<Value> = values.iter().map(|v| v.value.clone()).collect();
                let mut columns = Vec::new();
                for (summary, names) in names.enumerate() {
                    let own = names.into_iter().zip(&all);
                    columns.extend(own.map(|(name, value)| FigureColumn {
                        name: name.clone(),
                        summary,
                        only: vec![value.clone()],
                    }));
                    columns.extend(total_names.get(summary).map(|name| FigureColumn {
                        name: name.clone(),
                        summary,
                        only: all.clone(),
                    }));
                }
                Self {
                    at,
                    columns,
                    key: Some(pivot_column),
                    summaries: std::iter::once((*function, column.as_ref()))
                        .chain(measures.iter().map(|m| (m.function, m.column.as_ref())))
                        .collect(),
                    calculated,
                    leaves_out: arrange.as_ref().is_some_and(|a| !a.keep.is_empty()),
                }
            }
            _ => return None,
        })
    }

    /// The column of figures called `asked`; the only one when it is left out.
    fn column(&self, pivot: &str, asked: Option<&str>) -> Result<&FigureColumn> {
        let names: Vec<String> = self.columns.iter().map(|c| c.name.to_string()).collect();
        let Some(asked) = asked.map(str::trim) else {
            return match &self.columns[..] {
                [only] => Ok(only),
                _ => Err(format!(
                    "{pivot} has several columns of figures. Give column: {}.",
                    names.join(", ")
                )),
            };
        };
        let found = pick(asked, &names);
        found.map(|i| &self.columns[i]).ok_or_else(|| {
            let said = no_column(pivot, asked, &names);
            said.replace("Its columns:", "Its columns of figures:")
        })
    }

    /// The columns that the figures of summary `i` are worked out from.
    fn reads(&self, i: usize) -> Vec<&'a ColumnName> {
        let (function, column) = self.summaries[i];
        let formula = |c: &&Calculated| Some(&c.name) == column;
        match self.calculated.iter().find(formula) {
            Some(c) if function == Aggregate::Formula => c.columns(),
            _ => column.into_iter().collect(),
        }
    }
}

/// Which of `names` is `asked`: that very name, else the same but for
/// capitals, else the same number.
fn pick(asked: &str, names: &[String]) -> Option<usize> {
    let number = |t: &str| t.trim().parse::<f64>().ok().filter(|n| n.is_finite());
    let at = |is: &dyn Fn(&String) -> bool| names.iter().position(is);
    at(&|n| n == asked)
        .or_else(|| at(&|n| n.is_empty() && asked == EMPTY))
        .or_else(|| at(&|n| same_name(n, asked)))
        .or_else(|| {
            let asked = number(asked)?;
            at(&|n| number(n) == Some(asked))
        })
}

/// The row of a pivot table that the labels `asked` name, and its labels as
/// the table has them. `names` are what names each of its rows.
fn find_row(
    pivot: &str,
    layout: &PivotLayout,
    names: &[Vec<String>],
    asked: &[String],
) -> Result<(usize, Vec<String>)> {
    let fields: Vec<&str> = layout.rows.iter().map(ColumnName::as_str).collect();
    if asked.len() > fields.len() {
        return Err(if fields.is_empty() {
            format!("{pivot} has one row, without labels. Leave row out.")
        } else {
            format!("Give one label at most for each of: {}.", fields.join(", "))
        });
    }
    // The labels there, each once, under those picked so far.
    let under = |path: &[String]| -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for n in names {
            if n.len() > path.len() && n.starts_with(path) && !out.contains(&n[path.len()]) {
                out.push(n[path.len()].clone());
            }
        }
        out
    };
    let said = |labels: &[String]| -> Vec<String> {
        let text = |l: &String| if l.is_empty() { EMPTY } else { l }.to_owned();
        labels.iter().map(text).collect()
    };
    let mut path: Vec<String> = Vec::new();
    for (i, a) in asked.iter().enumerate() {
        let there = under(&path);
        if let Some(at) = pick(a.trim(), &there).or_else(|| pick(a, &there)) {
            path.push(there[at].clone());
        } else if asked[i..].iter().all(|a| same_name(a.trim(), "Total")) {
            break; // as the table itself writes a total row
        } else {
            let kind = format!("row label of {}", fields[i]);
            return Err(no_such(&kind, a, "Labels there", &said(&there)));
        }
    }
    let mut found = names.iter().enumerate().filter(|(_, n)| **n == path);
    match (found.next(), found.next()) {
        (Some((at, _)), None) => Ok((at, path)),
        (Some(_), Some(_)) => Err(format!(
            "{pivot} has more than one row with the label {}, so which one isn't clear.",
            said(&path).join(", ")
        )),
        (None, _) if names.is_empty() => Err(format!("{pivot} has no rows.")),
        (None, _) => {
            let of = if path.is_empty() {
                "no grand total".to_owned()
            } else {
                format!("no total of {}", said(&path).join(", "))
            };
            let there = said(&under(&path));
            let more = there.len().saturating_sub(20);
            let tail = if more > 0 {
                format!(", and {more} more")
            } else {
                String::new()
            };
            Err(format!(
                "{pivot} shows {of}. Give a label of {} too: {}{tail}.",
                fields[path.len()],
                there[..there.len() - more].join(", ")
            ))
        }
    }
}

/// Keeps the rows whose column `field` has the label in `cell`. A label that
/// is text can be one of a number or a date (with totals, labels are made
/// text), so the column is read as text too.
fn has_label(field: &ColumnName, cell: &Cell) -> Condition {
    let is = |left: Expr, value: Value| Condition::Compare {
        left,
        op: CompareOp::Eq,
        right: Expr::Literal { value },
    };
    let own = || column_expr(field);
    let text = |t: String| {
        let text = Expr::Call {
            function: Function::ToText,
            args: vec![own()],
        };
        is(text, Value::Text(t))
    };
    match cell {
        Cell::Null(()) => Condition::IsNull {
            expr: own(),
            null: true,
        },
        Cell::Bool(b) => is(own(), Value::Bool(*b)),
        Cell::Int(i) => is(own(), Value::Int(*i)),
        // A number of few digits is not the same once it has more.
        Cell::Number(n) if n.is_finite() => Condition::Any {
            conditions: vec![is(own(), Value::Float(*n)), text(n.to_string())],
        },
        Cell::Number(n) => text(n.to_string()),
        Cell::Text(t) => text(t.clone()),
    }
}

/// A figure as text, with the 15 digits that a number has for certain.
fn figure_text(c: &Cell) -> Option<String> {
    match c {
        Cell::Number(n) if n.is_finite() => {
            let n: f64 = format!("{n:.14e}").parse().unwrap_or(*n);
            Some(n.to_string())
        }
        c => cell_text(c.clone()),
    }
}

/// Whether Calc still has the figure that the data gives now.
fn is_same(was: &CalcValue, now: &Cell) -> bool {
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-9 * a.abs().max(b.abs());
    match (was, now) {
        (CalcValue::Empty, Cell::Null(())) => true,
        (CalcValue::Bool(a), Cell::Bool(b)) => a == b,
        #[allow(clippy::cast_precision_loss)]
        (CalcValue::Number(a), Cell::Int(b)) => near(*a, *b as f64),
        (CalcValue::Number(a), Cell::Number(b)) => near(*a, *b),
        (CalcValue::Text(a), Cell::Text(b)) => a == b,
        _ => false,
    }
}

/// Puts a view of `steps` on `input` in `q`, which is a copy that isn't kept.
fn add_view(q: &mut DataQueries, input: PipelineInput, steps: Vec<Step>) -> Result<Id> {
    let id = q.next_id("behind")?;
    q.pipelines.push(Pipeline {
        id: id.clone(),
        input,
        steps,
        off: Vec::new(),
        name: None,
        pivot: None,
    });
    Ok(id)
}

/// The view in `q` with the rows of the table that `hops` lead to, a "many"
/// side, which belong to the rows of `behind`. The links are gone back: each
/// row there finds one row of each table on the way.
fn rows_far_away(q: &mut DataQueries, behind: &Id, hops: &[Hop]) -> Result<Id> {
    let gone = || "A link that this figure uses isn't there any more.".to_owned();
    // The table and column that a link leads to, and the column it starts at.
    let ends = |h: &Hop| {
        let r = q.relationship(&h.relationship)?;
        let (many, one) = ((&r.many, &r.many_column), (&r.one, &r.one_column));
        let (from, to) = if h.reverse { (one, many) } else { (many, one) };
        Some((from.1.clone(), to.0.clone(), to.1.clone()))
    };
    let (here, _, next) = hops.first().and_then(ends).ok_or_else(gone)?;
    let (_, far, _) = hops.last().and_then(ends).ok_or_else(gone)?;
    let mut back = hops[1..].iter().rev().map(|h| Hop {
        relationship: h.relationship.clone(),
        reverse: !h.reverse,
    });
    let mut steps = Vec::new();
    let mut key = next.clone();
    if let Some(first) = back.next() {
        key = column_name("DocuGrid key behind")?;
        steps.push(Step::Related {
            relationship: first.relationship,
            reverse: first.reverse,
            then: back.collect(),
            columns: vec![RelatedColumn {
                column: next,
                alias: key.clone(),
                summary: None,
            }],
        });
    }
    let helper = !steps.is_empty();
    steps.push(Step::Join {
        right: PipelineInput::Pipeline(behind.clone()),
        how: JoinKind::Inner,
        on: vec![JoinKey {
            left: key.clone(),
            right: here,
        }],
        columns: Vec::new(),
    });
    if helper {
        steps.push(Step::Drop { columns: vec![key] });
    }
    add_view(q, PipelineInput::Pipeline(far), steps)
}

/// The step that sums up all the rows it gets, as `summaries` say.
fn sum_up(
    summaries: &[(Aggregate, Option<&ColumnName>)],
    calculated: Vec<Calculated>,
) -> Result<Step> {
    let mut taken = Taken::new();
    let aggregates = summaries.iter().map(|(function, column)| {
        Ok(AggregateColumn {
            name: column_name(&free_name("Value", &mut taken))?,
            function: *function,
            column: column.cloned(),
            show: None,
        })
    });
    Ok(Step::Group {
        by: Vec::new(),
        aggregates: aggregates.collect::<Result<_>>()?,
        totals: GroupTotals::None,
        subtotals_on_top: false,
        arrange: None,
        calculated,
    })
}

/// What a figure is, in words: "Sum of Amount for Region = East, Month = Jan".
fn figure_words(
    summary: &PivotSummary,
    layout: &PivotLayout,
    path: &[String],
    column: &FigureColumn,
) -> String {
    let mut parts: Vec<String> = layout
        .rows
        .iter()
        .zip(path)
        .map(|(f, l)| format!("{f} = {}", if l.is_empty() { EMPTY } else { l }))
        .collect();
    if let [only] = &column.only[..] {
        let fields: Vec<&str> = layout.columns.iter().map(ColumnName::as_str).collect();
        parts.push(format!(
            "{} = {}",
            fields.join(", "),
            docugrid_pipeline::value_text(only)
        ));
    }
    let plain = label(&PivotSummary {
        show: None,
        ..summary.clone()
    });
    if parts.is_empty() {
        format!("{plain}, grand total")
    } else {
        format!("{plain} for {}", parts.join(", "))
    }
}

impl<H: Host> Session<H> {
    /// Rows of the view `id` of `q`, which can have views that the document
    /// doesn't have.
    fn rows_from(&mut self, q: &DataQueries, id: &Id, (offset, limit): (u64, u32)) -> Result<Rows> {
        #[cfg(test)]
        if let Some(answer) = &self.test_engine {
            let _ = (offset, limit);
            return answer(q, id);
        }
        let ask = WorkerRequest::Preview {
            queries: q.clone(),
            pipeline: id.clone(),
            offset,
            limit,
        };
        match self.engine()?.request(&ask) {
            Ok(WorkerResponse::Rows(rows)) => Ok(rows),
            other => Err(worker_error(other)),
        }
    }

    /// The only row of a view of [`sum_up`].
    fn only_row(&mut self, q: &DataQueries, id: &Id) -> Result<Vec<Cell>> {
        let rows = self.rows_from(q, id, (0, 1))?.rows;
        rows.into_iter()
            .next()
            .ok_or_else(|| "The data engine gave no answer.".into())
    }

    /// The rows behind a figure of a pivot table.
    pub(super) fn pivot_rows(&mut self, ask: &RowsAsk) -> Result<Response> {
        let id = self.pivot_called(&ask.pivot)?.id;
        let mut q = self.doc.queries_with_settings();
        let p = q.pipeline(&id).cloned().unwrap_or_else(|| Pipeline {
            id: id.clone(),
            input: PipelineInput::Pipeline(id.clone()),
            steps: Vec::new(),
            off: Vec::new(),
            name: None,
            pivot: None,
        });
        let pivot = table_label(&q, &id);
        let layout = as_shown(&p.pivot.clone().unwrap_or_default(), &p.steps);
        let values = values_or_count(&layout.values);
        let summing = Summing::of(&p).filter(|s| s.summaries.len() == values.len());
        let summing = summing.ok_or_else(|| {
            format!("The steps of {pivot} no longer sum up as its fields say. Use change_pivot.")
        })?;
        let column = summing.column(&pivot, ask.column.as_deref())?;
        let summary = &values[column.summary];

        // The pivot table as it is now says which rows it has.
        let made = match self.view_rows(&id, SEND_TO_CALC_MAX_ROWS)? {
            Ok(rows) => rows,
            Err((rows, limit)) => {
                return Err(format!(
                    "{pivot} has {rows} rows, more than the {limit} that can be looked through."
                ));
            }
        };
        let deep = layout.rows.len();
        let labels: Vec<Vec<String>> = made
            .rows
            .iter()
            .map(|r| {
                let texts = r.iter().take(deep).cloned();
                texts.map(|c| cell_text(c).unwrap_or_default()).collect()
            })
            .collect();
        let names = row_names(&layout, &labels)
            .ok_or_else(|| format!("The rows of {pivot} are not as its fields say."))?;
        let (at, path) = find_row(&pivot, &layout, &names, &ask.row).map_err(|e| {
            let is = |n: &Vec<String>| *n == ask.row;
            let old = self.in_calc(&id, &layout, is).is_some();
            let why = " The table in the report is older than its data: refresh it.";
            format!("{e}{}", if old { why } else { "" })
        })?;
        let figure = made
            .columns
            .iter()
            .position(|c| *c == column.name.as_str())
            .and_then(|c| made.rows[at].get(c))
            .cloned()
            .unwrap_or(Cell::Null(()));

        // Its rows: those before they are summed up, with its labels.
        let reads = summing.reads(column.summary);
        let steps = p.steps[..summing.at].iter().enumerate();
        let steps = steps.filter(|(i, _)| !p.off.contains(i));
        let mut steps: Vec<Step> = steps
            .filter_map(|(_, s)| without_others(&q, s, &reads))
            .collect();
        let far = far_tables(&q, &steps, &reads);
        let labelled = layout.rows.iter().zip(&made.rows[at]).take(path.len());
        let mut conditions: Vec<Condition> = labelled
            .map(|(field, cell)| has_label(field, cell))
            .collect();
        if let Some(key) = summing.key {
            conditions.push(Condition::In {
                expr: column_expr(key),
                values: column.only.clone(),
            });
        }
        if !conditions.is_empty() {
            steps.push(Step::Filter {
                condition: Condition::All { conditions },
            });
        }
        let behind = add_view(&mut q, p.input.clone(), steps)?;

        // The figure again, from these rows, and how many they are.
        let formula = summing.summaries[column.summary].0 == Aggregate::Formula;
        let mut wanted = vec![summing.summaries[column.summary], (Aggregate::Count, None)];
        if formula {
            wanted.extend(reads.iter().map(|c| (Aggregate::Sum, Some(*c))));
        }
        let own = summing.calculated.iter();
        let own = own.filter(|c| formula && Some(&c.name) == wanted[0].1);
        let own: Vec<Calculated> = own.cloned().collect();
        let step = sum_up(&wanted, own)?;
        let total = add_view(&mut q, PipelineInput::Pipeline(behind.clone()), vec![step])?;
        let sums = self.only_row(&q, &total)?;
        let value = sums.first().and_then(figure_text);

        // Which table they are shown from.
        let source = match &p.input {
            PipelineInput::Pipeline(source) => table_name(&q, source),
            PipelineInput::Source(_) => pivot.clone(),
        };
        let all_far = !reads.is_empty() && far.len() == 1 && far[0].2 == reads.len();
        let mut tables: Vec<String> = far.iter().map(|(_, name, _)| name.clone()).collect();
        tables.insert(if all_far { 1 } else { 0 }, source.clone());
        let table = match ask.table.as_deref().map(str::trim) {
            None => 0,
            Some(asked) => pick(asked, &tables)
                .ok_or_else(|| no_such("table behind this figure", asked, "Tables", &tables))?,
        };
        let table = tables[table].clone();
        let hops = far
            .iter()
            .find(|(_, name, _)| *name == table && *name != source);
        let (shown, count) = if let Some((hops, ..)) = hops {
            let rows = rows_far_away(&mut q, &behind, hops)?;
            let step = sum_up(&[(Aggregate::Count, None)], Vec::new())?;
            let counted = add_view(&mut q, PipelineInput::Pipeline(rows.clone()), vec![step])?;
            (rows, self.only_row(&q, &counted)?.first().cloned())
        } else {
            let rows = match summing.key.filter(|_| layout.columns.len() > 1) {
                // The column that joins the fields in columns is a helper.
                Some(key) => {
                    let drop = Step::Drop {
                        columns: vec![key.clone()],
                    };
                    add_view(&mut q, PipelineInput::Pipeline(behind), vec![drop])?
                }
                None => behind,
            };
            (rows, sums.get(1).cloned())
        };
        let count = match count {
            Some(Cell::Int(n)) => u64::try_from(n).unwrap_or(0),
            _ => 0,
        };
        let limit = ask.limit.unwrap_or(ROWS_GIVEN).clamp(1, MAX_PREVIEW_ROWS);
        let rows = self.rows_from(&q, &shown, (ask.offset, limit))?;

        // The figure as the report has it, when that is still so.
        let in_calc = self.in_calc(&id, &layout, |n| *n == path);
        let in_calc = in_calc.and_then(|(t, row)| {
            let of = t.columns.iter().position(|c| c == column.name.as_str())?;
            let col = t.left_col + i32::try_from(of).ok()?;
            let calc = &self.doc.calc;
            let now = is_same(&calc.value(&t.sheet, row, col).ok()?, &figure);
            Some((calc.formatted(&t.sheet, row, col).ok()?, now))
        });
        let told = match &in_calc {
            Some((text, true)) => Some(text.clone()),
            _ => figure_text(&figure),
        };
        let mut notes = Vec::new();
        let says = |v: &Option<String>| {
            let v = v.as_deref().filter(|v| !v.is_empty());
            v.unwrap_or("nothing").to_owned()
        };
        if let Some(show) = &summary.show {
            notes.push(format!(
                "{pivot} shows this as {}: {}. The rows here make up the value behind that, {}.",
                show_words(show),
                says(&told),
                says(&value)
            ));
        }
        if formula {
            let sums = reads.iter().zip(&sums[2..]);
            let sums = sums.map(|(c, sum)| format!("{c} {}", says(&figure_text(sum))));
            notes.push(format!(
                "{} is worked out from these sums: {}.",
                summary.column.as_ref().map_or("It", ColumnName::as_str),
                sums.collect::<Vec<_>>().join(", ")
            ));
        }
        if table == source {
            for (_, name, _) in &far {
                notes.push(format!("Each row here has the sum of its rows of {name}."));
            }
        }
        if summing.leaves_out && path.len() < deep {
            notes.push(
                "A total counts everything, so these rows have what Keep only leaves out too."
                    .into(),
            );
        }
        if let Some((text, false)) = in_calc {
            notes.push(format!(
                "The report still shows {}, from before the data changed. Refresh it to show {}.",
                says(&Some(text)),
                says(&told)
            ));
        }
        let given = rows.rows.len() as u64;
        if given < count {
            notes.push(format!(
                "These are {given} of {count} rows. The value counts all of them."
            ));
        }
        Ok(Response::PivotRows(PivotRowsView {
            figure: figure_words(summary, &layout, &path, column),
            pivot,
            value,
            shown: told,
            table,
            tables,
            rows: RowsView {
                columns: rows.columns,
                types: rows.types,
                rows: rows
                    .rows
                    .into_iter()
                    .map(|r| r.into_iter().map(cell_text).collect())
                    .collect(),
                offset: ask.offset,
                total: count,
            },
            notes,
        }))
    }

    /// The Calc table that the pivot table `id` fills, and the sheet row of
    /// its row whose name passes `is`.
    fn in_calc(
        &self,
        id: &Id,
        layout: &PivotLayout,
        is: impl Fn(&Vec<String>) -> bool,
    ) -> Option<(&TableGeometry, i32)> {
        let calc = &self.doc.calc;
        calc.tables().filter(|t| filled_by(t, id)).find_map(|t| {
            let at = row_names_in(calc, t, layout)?.iter().position(&is)?;
            Some((t, t.header_row + 1 + i32::try_from(at).ok()?))
        })
    }

    /// The figure of a pivot table in a Calc cell; `None` for a label, a
    /// column name or a cell of anything else.
    pub(super) fn pivot_figure(&self, sheet: &str, row: i32, col: i32) -> Option<PivotFigureName> {
        let calc = &self.doc.calc;
        let in_rows = |t: &&TableGeometry| {
            t.sheet == sheet && (t.header_row + 1..=t.header_row + t.rows).contains(&row)
        };
        let of = |t: &TableGeometry| usize::try_from(col - t.left_col).ok();
        let here = |t: &TableGeometry| of(t).is_some_and(|c| c < t.columns.len());
        let t = calc.tables().filter(in_rows).find(|t| here(t))?;
        let (view, layout) = pivot_of(&self.doc.queries, t)?;
        let column = &t.columns[of(t)?];
        let summing = Summing::of(self.doc.queries.pipeline(view)?)?;
        if !summing.columns.iter().any(|c| c.name.as_str() == column) {
            return None;
        }
        let names = row_names_in(calc, t, &layout)?;
        Some(PivotFigureName {
            pivot: table_label(&self.doc.queries, view),
            row: names
                .get(usize::try_from(row - t.header_row - 1).ok()?)?
                .clone(),
            column: column.clone(),
        })
    }
}

/// What people call the table that the view `id` is: a Calc table's own name.
fn table_name(q: &DataQueries, id: &Id) -> String {
    let source = q.pipeline(id).and_then(|p| match &p.input {
        PipelineInput::Source(s) if p.name.is_none() => q.source(s),
        _ => None,
    });
    match source.map(|s| &s.kind) {
        Some(SourceKind::CalcTable { table }) => table.clone(),
        _ => table_label(q, id),
    }
}

/// A step that comes before the sums, without the columns of a "many" side
/// that other figures need and this one, which reads `reads`, doesn't.
fn without_others(q: &DataQueries, step: &Step, reads: &[&ColumnName]) -> Option<Step> {
    let mut step = step.clone();
    if q.leads_to_many(&step.hops())
        && let Step::Related { columns, .. } = &mut step
    {
        columns.retain(|c| reads.contains(&&c.alias));
        if columns.is_empty() {
            return None;
        }
    }
    Some(step)
}

/// The tables whose rows are summed up first for the columns `reads`, by the
/// Related steps of `steps`: the way there, its name, and how many of the
/// columns come from it.
fn far_tables(
    q: &DataQueries,
    steps: &[Step],
    reads: &[&ColumnName],
) -> Vec<(Vec<Hop>, String, usize)> {
    let mut out = Vec::new();
    for step in steps {
        let Step::Related { columns, .. } = step else {
            continue;
        };
        let hops = step.hops();
        let of_it = |c: &&&ColumnName| columns.iter().any(|r| r.alias == ***c);
        let count = reads.iter().filter(of_it).count();
        if count == 0 || !q.leads_to_many(&hops) {
            continue;
        }
        let last = hops.last().and_then(|h| {
            let r = q.relationship(&h.relationship)?;
            Some(if h.reverse { &r.many } else { &r.one })
        });
        if let Some(id) = last {
            out.push((hops, table_name(q, id), count));
        }
    }
    out
}

#[cfg(test)]
#[path = "pivot_rows_tests.rs"]
mod tests;
