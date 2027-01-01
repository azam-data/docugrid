//! Pivot tables of a template (Phase 12): the same steps the pivot table
//! builder makes (`pivotBuilder` in `data.js`), so **Edit pivot** and a
//! refresh work on them, and their first result, worked out here so that
//! making a report starts no data engine.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use docugrid_ast::{Setting, setting};
use docugrid_calc::{CalcValue, CellInput};
use docugrid_pipeline::{
    Aggregate, ColumnName, GroupTotals, PivotFilter, PivotForm, PivotLayout, PivotSummary, Step,
    Value, is_iso_date,
};
use serde::{Deserialize, Serialize};

use crate::docsettings::step_value;
use crate::pivot::{
    JOINT, Totals, filter_step, key_column, read_format, summing_steps, values_or_count, words,
};

/// A pivot table. Its result is a table of its own, by its key.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TemplatePivot {
    /// The table in `tables` it reads.
    pub from: String,
    /// Columns whose values become the rows.
    #[serde(default)]
    pub rows: Vec<ColumnName>,
    /// Columns whose values become columns.
    #[serde(default)]
    pub columns: Vec<ColumnName>,
    /// What is summed, counted and so on; a count of the rows when left out.
    #[serde(default)]
    pub values: Vec<PivotSummary>,
    /// Which rows it reads: a column and the values to keep, or the document
    /// setting whose value to keep.
    #[serde(default)]
    pub filters: Vec<PivotFilter>,
    /// Total rows.
    #[serde(default)]
    pub totals: GroupTotals,
    /// Each subtotal stands above its group.
    #[serde(default)]
    pub subtotals_on_top: bool,
    /// A Total column after the columns of each summary, with `columns`.
    #[serde(default)]
    pub total_column: bool,
    /// The look in the report: a column for each of `rows` (`tabular`), with
    /// a row for each group's name too (`outline`), or one column
    /// (`compact`).
    #[serde(default)]
    pub form: PivotForm,
    /// Whether a group's label stands in each of its rows, or only the first.
    #[serde(default = "yes")]
    pub repeat_labels: bool,
    /// A blank line after each group.
    #[serde(default)]
    pub blank_lines: bool,
}

fn yes() -> bool {
    true
}

/// A pivot table made: its steps, and what they give now.
#[derive(Debug)]
pub(super) struct Made {
    pub steps: Vec<Step>,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<CellInput>>,
}

/// The rows a pivot table reads.
pub(super) struct Source {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<CalcValue>>,
}

impl TemplatePivot {
    /// The layout **Edit pivot** opens.
    pub(super) fn layout(&self) -> PivotLayout {
        PivotLayout {
            filters: self.filters.clone(),
            rows: self.rows.clone(),
            columns: self.columns.clone(),
            values: self.values.clone(),
            totals: self.totals,
            subtotals_on_top: self.subtotals_on_top,
            total_column: self.total_column && !self.columns.is_empty(),
            form: self.form,
            labels_once: !self.repeat_labels,
            blank_lines: self.blank_lines && self.rows.len() > 1,
            closed: Vec::new(),
        }
    }

    /// Its steps, and its result for `source` in a document with these
    /// `settings`.
    ///
    /// # Errors
    /// What can't be done, in plain words.
    pub(super) fn make(&self, source: &Source, settings: &[Setting]) -> Result<Made, String> {
        if self.rows.is_empty() && self.columns.is_empty() && self.values.is_empty() {
            return Err("needs at least one column in \"rows\", \"columns\" or \"values\"".into());
        }
        let places = |names: &[ColumnName]| -> Result<Vec<usize>, String> {
            names.iter().map(|n| source.column(n)).collect()
        };
        let row_places = places(&self.rows)?;
        let column_places = places(&self.columns)?;
        let values = values_or_count(&self.values);
        for v in &values {
            v.format
                .as_deref()
                .map_or(Ok(()), |f| read_format(f).map(drop))?;
        }
        let totals = Totals::from(&self.layout());
        let summaries = values
            .iter()
            .map(|v| Summary::new(v, source))
            .collect::<Result<Vec<_>, _>>()?;
        let mut steps = Vec::new();
        let mut kept: Vec<&Vec<CalcValue>> = source.rows.iter().collect();
        for f in &self.filters {
            let at = source.column(&f.column)?;
            if let Some(name) = &f.setting {
                let set = setting(settings, name.as_str()).ok_or_else(|| {
                    format!(
                        "keeps the setting \"{}\", which isn't in \"document.settings\"",
                        name.as_str()
                    )
                })?;
                let wanted = step_value(&set.value);
                kept.retain(|r| is_value(&wanted, &r[at]));
            } else if !f.keep.is_empty() {
                kept.retain(|r| f.keep.iter().any(|v| is_value(v, &r[at])));
            }
            steps.extend(filter_step(f));
        }
        let mut rows = Vec::new();
        let columns;
        if self.columns.is_empty() {
            let summed = summing_steps(&self.rows, None, &values, totals)?;
            steps.extend(summed.steps);
            columns = summed.columns;
            let cells = |members: &[&Vec<CalcValue>]| {
                summaries.iter().map(|s| s.of(members)).collect::<Vec<_>>()
            };
            Groups::new(&row_places, &cells, totals).rows(&mut Vec::new(), &kept, &mut rows);
        } else {
            let key = key_column(&self.columns, &source.columns, &mut steps)?;
            let label = |r: &[CalcValue]| {
                let parts: Vec<String> = column_places.iter().map(|&c| text(&r[c])).collect();
                parts.join(JOINT)
            };
            // In the order they first stand in the table: months stay in order.
            let mut found: Vec<(String, Value)> = Vec::new();
            let single = (column_places.len() == 1).then(|| column_places[0]);
            let dates = single.is_some_and(|c| {
                let mut filled = kept.iter().map(|r| &r[c]).filter(|v| !is_empty(v));
                filled.all(|v| matches!(v, CalcValue::Text(t) if is_iso_date(t)))
            });
            for r in &kept {
                let name = label(r);
                if name.is_empty() || found.iter().any(|(n, _)| *n == name) {
                    continue;
                }
                let value =
                    single.map_or_else(|| Value::Text(name.clone()), |c| pivot_value(&r[c], dates));
                found.push((name, value));
            }
            if found.is_empty() {
                return Err("has no rows to make columns from".into());
            }
            let across = Some((key, found.as_slice()));
            let summed = summing_steps(&self.rows, across, &values, totals)?;
            steps.extend(summed.steps);
            columns = summed.columns;
            let cells = |members: &[&Vec<CalcValue>]| {
                let of = |keep: &dyn Fn(&str) -> bool| -> Vec<_> {
                    let kept = members.iter().copied();
                    kept.filter(|r| keep(&label(r))).collect()
                };
                let mut out = Vec::new();
                for s in &summaries {
                    out.extend(found.iter().map(|(name, _)| s.of(&of(&|l| l == name))));
                    if totals.column {
                        out.push(s.of(&of(&|l| !l.is_empty())));
                    }
                }
                out
            };
            Groups::new(&row_places, &cells, totals).rows(&mut Vec::new(), &kept, &mut rows);
        }
        Ok(Made {
            steps,
            columns,
            rows,
        })
    }
}

impl Source {
    fn column(&self, name: &ColumnName) -> Result<usize, String> {
        let lower = name.as_str().to_lowercase();
        self.columns
            .iter()
            .position(|c| c.to_lowercase() == lower)
            .ok_or_else(|| {
                format!(
                    "names the column \"{}\", which the table doesn't have. Its columns are: {}",
                    name.as_str(),
                    self.columns.join(", ")
                )
            })
    }
}

/// One summary: "Sum of Amount".
struct Summary {
    function: Aggregate,
    column: Option<usize>,
}

impl Summary {
    fn new(v: &PivotSummary, source: &Source) -> Result<Self, String> {
        let Some(name) = &v.column else {
            return if v.function == Aggregate::Count {
                Ok(Self {
                    function: v.function,
                    column: None,
                })
            } else {
                Err("a summary other than \"count\" needs a \"column\"".into())
            };
        };
        let column = source.column(name)?;
        let counts = matches!(v.function, Aggregate::Count | Aggregate::CountDistinct);
        let number = |v: &CalcValue| matches!(v, CalcValue::Number(_)) || is_empty(v);
        if !counts && !source.rows.iter().all(|r| number(&r[column])) {
            return Err(format!(
                "can't work out the {} of \"{}\", because not all of it is numbers",
                words(v.function).to_lowercase(),
                name.as_str()
            ));
        }
        Ok(Self {
            function: v.function,
            column: Some(column),
        })
    }

    /// The summary of some rows; empty, as the data engine has it, when
    /// there is nothing to work it out from.
    #[allow(clippy::cast_precision_loss)] // a template has far fewer rows
    fn of(&self, rows: &[&Vec<CalcValue>]) -> CellInput {
        let count = |n: usize| CellInput::Number(n as f64);
        let Some(column) = self.column else {
            return count(rows.len());
        };
        let filled = rows.iter().map(|r| &r[column]).filter(|v| !is_empty(v));
        match self.function {
            Aggregate::Count => return count(filled.count()),
            Aggregate::CountDistinct => {
                return count(filled.map(text).collect::<BTreeSet<_>>().len());
            }
            _ => {}
        }
        let mut numbers: Vec<f64> = filled
            .filter_map(|v| match v {
                CalcValue::Number(n) => Some(*n),
                _ => None,
            })
            .collect();
        numbers.sort_by(f64::total_cmp);
        let (Some(first), Some(last)) = (numbers.first(), numbers.last()) else {
            return CellInput::Empty;
        };
        let n = numbers.len();
        let sum: f64 = numbers.iter().sum();
        CellInput::Number(match self.function {
            Aggregate::Min => *first,
            Aggregate::Max => *last,
            Aggregate::Average => sum / n as f64,
            Aggregate::Median => f64::midpoint(numbers[(n - 1) / 2], numbers[n / 2]),
            _ => sum,
        })
    }
}

/// A Group or Pivot step: its rows, with the totals asked for.
struct Groups<'a> {
    by: &'a [usize],
    /// What stands after the labels, for some rows of the source.
    cells: &'a dyn Fn(&[&Vec<CalcValue>]) -> Vec<CellInput>,
    totals: GroupTotals,
    on_top: bool,
}

impl<'a> Groups<'a> {
    fn new(
        by: &'a [usize],
        cells: &'a dyn Fn(&[&Vec<CalcValue>]) -> Vec<CellInput>,
        totals: Totals,
    ) -> Self {
        let rows = if by.is_empty() {
            GroupTotals::None
        } else {
            totals.rows
        };
        Self {
            by,
            cells,
            totals: rows,
            on_top: totals.on_top,
        }
    }

    /// Adds the rows of the groups inside `keys`, and their total below or
    /// above them; the grand total is the last.
    fn rows(
        &self,
        keys: &mut Vec<CalcValue>,
        members: &[&Vec<CalcValue>],
        out: &mut Vec<Vec<CellInput>>,
    ) {
        let depth = keys.len();
        let inner = depth < self.by.len();
        let total = match self.totals {
            GroupTotals::None => false,
            GroupTotals::Grand => depth == 0,
            GroupTotals::Subtotals => true,
        };
        let above = inner && total && self.on_top && depth > 0;
        if above {
            out.push(self.row(keys, members));
        }
        if inner {
            for (key, inside) in grouped(&self.by[depth..=depth], members) {
                keys.extend(key.into_iter().cloned());
                self.rows(keys, &inside, out);
                keys.truncate(depth);
            }
            if !total || above {
                return;
            }
        }
        out.push(self.row(keys, members));
    }

    fn row(&self, keys: &[CalcValue], members: &[&Vec<CalcValue>]) -> Vec<CellInput> {
        let mut row: Vec<CellInput> = keys
            .iter()
            .map(|k| match k {
                // With totals the engine makes the names text.
                CalcValue::Number(_) if self.totals != GroupTotals::None => {
                    CellInput::Text(text(k))
                }
                k => input(k),
            })
            .collect();
        row.resize(self.by.len(), CellInput::Text("Total".into()));
        row.extend((self.cells)(members));
        row
    }
}

type Group<'a> = (Vec<&'a CalcValue>, Vec<&'a Vec<CalcValue>>);

/// The rows by what they have in the columns `by`, in order.
fn grouped<'a>(by: &[usize], rows: &[&'a Vec<CalcValue>]) -> Vec<Group<'a>> {
    let keys =
        |r: &'a Vec<CalcValue>| -> Vec<&'a CalcValue> { by.iter().map(|&c| &r[c]).collect() };
    let order = |a: &[&CalcValue], b: &[&CalcValue]| {
        let mut each = a.iter().zip(b).map(|(x, y)| compare(x, y));
        each.find(|o| o.is_ne()).unwrap_or(Ordering::Equal)
    };
    let mut sorted: Vec<&'a Vec<CalcValue>> = rows.to_vec();
    sorted.sort_by(|a, b| order(&keys(a), &keys(b)));
    let mut out: Vec<Group<'a>> = Vec::new();
    for r in sorted {
        let k = keys(r);
        match out.last_mut() {
            Some((last, members)) if order(last, &k).is_eq() => members.push(r),
            _ => out.push((k, vec![r])),
        }
    }
    out
}

/// Numbers by size, then text; empty cells last.
fn compare(a: &CalcValue, b: &CalcValue) -> Ordering {
    match (a, b) {
        (CalcValue::Number(x), CalcValue::Number(y)) => x.total_cmp(y),
        _ => {
            let rank = |v: &CalcValue| match v {
                CalcValue::Number(_) => 0,
                v if is_empty(v) => 2,
                _ => 1,
            };
            rank(a).cmp(&rank(b)).then_with(|| text(a).cmp(&text(b)))
        }
    }
}

fn is_empty(v: &CalcValue) -> bool {
    match v {
        CalcValue::Empty | CalcValue::Error(_) => true,
        CalcValue::Text(t) => t.is_empty(),
        _ => false,
    }
}

fn text(v: &CalcValue) -> String {
    match v {
        CalcValue::Number(n) => n.to_string(),
        CalcValue::Text(t) => t.clone(),
        CalcValue::Bool(b) => b.to_string(),
        CalcValue::Empty | CalcValue::Error(_) => String::new(),
    }
}

fn input(v: &CalcValue) -> CellInput {
    match v {
        CalcValue::Number(n) => CellInput::Number(*n),
        CalcValue::Text(t) => CellInput::Text(t.clone()),
        CalcValue::Bool(b) => CellInput::Bool(*b),
        CalcValue::Empty | CalcValue::Error(_) => CellInput::Empty,
    }
}

/// A cell as the value a Pivot step looks for.
#[allow(clippy::cast_possible_truncation)] // whole and small, by the test
fn pivot_value(v: &CalcValue, dates: bool) -> Value {
    match v {
        CalcValue::Number(n) if n.fract() == 0.0 && n.abs() < 1e15 => Value::Int(*n as i64),
        CalcValue::Number(n) => Value::Float(*n),
        CalcValue::Bool(b) => Value::Bool(*b),
        CalcValue::Text(t) if dates => {
            Value::Date(docugrid_pipeline::DateValue { date: t.clone() })
        }
        v => Value::Text(text(v)),
    }
}

/// Whether a cell holds the value a filter keeps.
#[allow(clippy::cast_precision_loss)]
fn is_value(wanted: &Value, cell: &CalcValue) -> bool {
    match (wanted, cell) {
        (Value::Null(()), v) => is_empty(v),
        (Value::Bool(a), CalcValue::Bool(b)) => a == b,
        (Value::Int(a), CalcValue::Number(b)) => (*a as f64 - b).abs() < f64::EPSILON,
        (Value::Float(a), CalcValue::Number(b)) => (a - b).abs() < f64::EPSILON,
        (Value::Text(a), CalcValue::Text(b)) => a == b,
        (Value::Date(a), CalcValue::Text(b)) => a.date == *b,
        _ => false,
    }
}
