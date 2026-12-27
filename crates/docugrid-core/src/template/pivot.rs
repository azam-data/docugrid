//! Pivot tables of a template (Phase 12): the same steps the pivot table
//! builder makes (`pivotBuilder` in `data.js`), so **Edit pivot** and a
//! refresh work on them, and their first result, worked out here so that
//! making a report starts no data engine.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use docugrid_ast::{Setting, setting};
use docugrid_calc::{CalcValue, CellInput};
use docugrid_pipeline::{
    Aggregate, AggregateColumn, ColumnName, CompareOp, Condition, Expr, Function, GroupTotals,
    PivotFilter, PivotLayout, PivotMeasure, PivotSummary, PivotValue, SortKey, Step, Value,
    is_iso_date,
};
use serde::{Deserialize, Serialize};

use crate::docsettings::step_value;

/// Between the parts of a column name made of several values.
const JOINT: &str = " · ";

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
    /// Total rows, when `columns` is empty.
    #[serde(default)]
    pub totals: GroupTotals,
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
        let values = if self.values.is_empty() {
            vec![PivotSummary {
                column: None,
                function: Aggregate::Count,
            }]
        } else {
            self.values.clone()
        };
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
                steps.push(Step::Filter {
                    condition: Condition::Compare {
                        left: column_expr(&f.column),
                        op: CompareOp::Eq,
                        right: Expr::Setting { name: name.clone() },
                    },
                });
                continue;
            }
            if f.keep.is_empty() {
                continue;
            }
            kept.retain(|r| f.keep.iter().any(|v| is_value(v, &r[at])));
            steps.push(Step::Filter {
                condition: Condition::In {
                    expr: column_expr(&f.column),
                    values: f.keep.clone(),
                },
            });
        }
        let mut taken: BTreeSet<String> = self
            .rows
            .iter()
            .map(|c| c.as_str().to_lowercase())
            .collect();
        let mut columns: Vec<String> = self.rows.iter().map(|c| c.as_str().to_owned()).collect();
        let mut rows = Vec::new();
        if self.columns.is_empty() {
            let mut aggregates = Vec::new();
            for (v, s) in values.iter().zip(&summaries) {
                let name = free_name(&s.label, &mut taken);
                columns.push(name.clone());
                aggregates.push(AggregateColumn {
                    name: column_name(&name)?,
                    function: v.function,
                    column: v.column.clone(),
                });
            }
            let totals = if self.rows.is_empty() {
                GroupTotals::None
            } else {
                self.totals
            };
            steps.push(Step::Group {
                by: self.rows.clone(),
                aggregates,
                totals,
            });
            let group = Groups {
                by: &row_places,
                summaries: &summaries,
                totals,
            };
            group.rows(&mut Vec::new(), &kept, &mut rows);
        } else {
            let key = self.key_column(source, &mut steps)?;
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
            let mut names = Vec::new();
            for s in &summaries {
                let mut of_one = Vec::new();
                for (value, _) in &found {
                    let name = if summaries.len() > 1 {
                        format!("{value}{JOINT}{}", s.label)
                    } else {
                        value.clone()
                    };
                    let name = free_name(&name, &mut taken);
                    columns.push(name.clone());
                    of_one.push(column_name(&name)?);
                }
                names.push(of_one);
            }
            let measures = values[1..]
                .iter()
                .zip(&names[1..])
                .map(|(v, names)| PivotMeasure {
                    function: v.function,
                    column: v.column.clone(),
                    names: names.clone(),
                })
                .collect();
            steps.push(Step::Pivot {
                rows: self.rows.clone(),
                pivot_column: key,
                values: found
                    .iter()
                    .zip(&names[0])
                    .map(|((_, value), alias)| PivotValue {
                        value: value.clone(),
                        alias: alias.clone(),
                    })
                    .collect(),
                function: values[0].function,
                column: values[0].column.clone(),
                measures,
            });
            for (keys, members) in grouped(&row_places, &kept) {
                let mut out: Vec<CellInput> = keys.iter().map(|v| input(v)).collect();
                for s in &summaries {
                    for (name, _) in &found {
                        let cell: Vec<_> = members
                            .iter()
                            .copied()
                            .filter(|r| label(r) == *name)
                            .collect();
                        out.push(s.of(&cell));
                    }
                }
                rows.push(out);
            }
        }
        let sorted_by_steps = !self.columns.is_empty() || self.totals == GroupTotals::None;
        if !self.rows.is_empty() && sorted_by_steps {
            steps.push(Step::Sort {
                by: self
                    .rows
                    .iter()
                    .map(|c| SortKey {
                        column: c.clone(),
                        descending: false,
                    })
                    .collect(),
            });
        }
        Ok(Made {
            steps,
            columns,
            rows,
        })
    }

    /// The column whose values become columns: the one asked for, or one
    /// that joins several, added by a step.
    fn key_column(&self, source: &Source, steps: &mut Vec<Step>) -> Result<ColumnName, String> {
        if let [only] = self.columns.as_slice() {
            return Ok(only.clone());
        }
        let mut taken = source.columns.iter().map(|c| c.to_lowercase()).collect();
        let name = column_name(&free_name("Pivot key", &mut taken))?;
        let mut args = Vec::new();
        for (i, c) in self.columns.iter().enumerate() {
            if i > 0 {
                args.push(Expr::Literal {
                    value: Value::Text(JOINT.into()),
                });
            }
            args.push(Expr::Call {
                function: Function::ToText,
                args: vec![column_expr(c)],
            });
        }
        steps.push(Step::CalculatedColumn {
            name: name.clone(),
            expr: Expr::Call {
                function: Function::Concat,
                args,
            },
        });
        Ok(name)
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
    label: String,
}

impl Summary {
    fn new(v: &PivotSummary, source: &Source) -> Result<Self, String> {
        let words = match v.function {
            Aggregate::Count => "Count",
            Aggregate::CountDistinct => "Distinct count",
            Aggregate::Sum => "Sum",
            Aggregate::Average => "Average",
            Aggregate::Min => "Min",
            Aggregate::Max => "Max",
            Aggregate::Median => "Median",
        };
        let Some(name) = &v.column else {
            return if v.function == Aggregate::Count {
                Ok(Self {
                    function: v.function,
                    column: None,
                    label: words.into(),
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
                words.to_lowercase(),
                name.as_str()
            ));
        }
        Ok(Self {
            function: v.function,
            column: Some(column),
            label: format!("{words} of {}", name.as_str()),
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

/// A Group step: its rows, with the totals asked for.
struct Groups<'a> {
    by: &'a [usize],
    summaries: &'a [Summary],
    totals: GroupTotals,
}

impl Groups<'_> {
    /// Adds the rows of the groups inside `keys`, then their total.
    fn rows(
        &self,
        keys: &mut Vec<CalcValue>,
        members: &[&Vec<CalcValue>],
        out: &mut Vec<Vec<CellInput>>,
    ) {
        let depth = keys.len();
        let total = match self.totals {
            GroupTotals::None => false,
            GroupTotals::Grand => depth == 0,
            GroupTotals::Subtotals => true,
        };
        if depth < self.by.len() {
            for (key, inside) in grouped(&self.by[depth..=depth], members) {
                keys.extend(key.into_iter().cloned());
                self.rows(keys, &inside, out);
                keys.truncate(depth);
            }
            if !total {
                return;
            }
        }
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
        row.extend(self.summaries.iter().map(|s| s.of(members)));
        out.push(row);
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

fn column_expr(name: &ColumnName) -> Expr {
    Expr::Column { name: name.clone() }
}

fn column_name(name: &str) -> Result<ColumnName, String> {
    ColumnName::new(name).map_err(|e| e.to_string())
}

/// A name not in `taken`, whatever its capitals.
fn free_name(name: &str, taken: &mut BTreeSet<String>) -> String {
    let mut out = name.to_owned();
    let mut n = 2;
    while !taken.insert(out.to_lowercase()) {
        out = format!("{name} ({n})");
        n += 1;
    }
    out
}
