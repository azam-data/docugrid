//! Pivot tables of a template (Phase 12): the same steps the pivot table
//! builder makes (`pivotBuilder` in `data.js`), so **Edit pivot** and a
//! refresh work on them, and their first result, worked out here so that
//! making a report starts no data engine.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use docugrid_ast::{Setting, setting};
use docugrid_calc::{CalcValue, CellInput};
use docugrid_pipeline::{
    Aggregate, ColumnName, GroupTotals, PivotFilter, PivotForm, PivotLayout, PivotSummary, ShowAs,
    Step, Value, is_iso_date,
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
            let mut meta = Vec::new();
            Groups::new(&row_places, &cells, totals).rows(
                &mut Vec::new(),
                &kept,
                &mut rows,
                &mut meta,
            );
            let specs: Vec<Spec> = (0..summaries.len())
                .map(|summary| Spec {
                    summary,
                    item: None,
                })
                .collect();
            let value = |sp: Spec, m: &[&Vec<CalcValue>]| number(&summaries[sp.summary].of(m));
            let total = |s: usize, m: &[&Vec<CalcValue>]| number(&summaries[s].of(m));
            let shows: Vec<Option<&ShowAs>> = values.iter().map(|v| v.show.as_ref()).collect();
            self.check_items(&shows, &kept, source, &[])?;
            Shows {
                specs: &specs,
                shows: &shows,
                by: &row_places,
                items: &[],
                across: None,
                rows_named: &self.rows,
                all: &kept,
                value: &value,
                total: &total,
            }
            .apply(&mut rows, &meta);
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
            let mut meta = Vec::new();
            Groups::new(&row_places, &cells, totals).rows(
                &mut Vec::new(),
                &kept,
                &mut rows,
                &mut meta,
            );
            let mut specs = Vec::new();
            for summary in 0..summaries.len() {
                specs.extend((0..found.len()).map(|i| Spec {
                    summary,
                    item: Some(i),
                }));
                if totals.column {
                    specs.push(Spec {
                        summary,
                        item: None,
                    });
                }
            }
            let value = |sp: Spec, m: &[&Vec<CalcValue>]| {
                let rows = match sp.item {
                    Some(i) => pick(m, |r| label(r) == found[i].0),
                    None => pick(m, |r| !label(r).is_empty()),
                };
                number(&summaries[sp.summary].of(&rows))
            };
            let total = |s: usize, m: &[&Vec<CalcValue>]| {
                number(&summaries[s].of(&pick(m, |r| !label(r).is_empty())))
            };
            let items: Vec<String> = found.iter().map(|(n, _)| n.clone()).collect();
            let shows: Vec<Option<&ShowAs>> = values.iter().map(|v| v.show.as_ref()).collect();
            self.check_items(&shows, &kept, source, &items)?;
            Shows {
                specs: &specs,
                shows: &shows,
                by: &row_places,
                items: &items,
                across: (self.columns.len() == 1).then(|| &self.columns[0]),
                rows_named: &self.rows,
                all: &kept,
                value: &value,
                total: &total,
            }
            .apply(&mut rows, &meta);
        }
        Ok(Made {
            steps,
            columns,
            rows,
        })
    }
}

impl TemplatePivot {
    /// A difference compares with an item that is there, of a field in
    /// `rows` or of the one column in `columns` (whose values are `items`).
    fn check_items(
        &self,
        shows: &[Option<&ShowAs>],
        kept: &[&Vec<CalcValue>],
        source: &Source,
        items: &[String],
    ) -> Result<(), String> {
        for show in shows.iter().flatten() {
            let Some(field) = show.field() else {
                continue;
            };
            let there: Vec<String> = if self.rows.contains(field) {
                let at = source.column(field)?;
                let mut t: Vec<String> = kept.iter().map(|r| text(&r[at])).collect();
                t.sort();
                t.dedup();
                t
            } else if self.columns.len() == 1 && self.columns[0] == *field {
                items.to_vec()
            } else {
                return Err(format!(
                    "has a \"show\" along \"{}\", which is no column in \"rows\" (nor the one in \
                     \"columns\")",
                    field.as_str()
                ));
            };
            let Some((_, item)) = show.compared() else {
                continue;
            };
            if !there.iter().any(|t| t == item) {
                return Err(format!(
                    "compares with \"{item}\", which isn't a value of \"{}\"; values there: {}",
                    field.as_str(),
                    there.join(", ")
                ));
            }
        }
        Ok(())
    }
}

/// The rows of `m` that `keep` keeps.
fn pick<'x>(
    m: &[&'x Vec<CalcValue>],
    keep: impl Fn(&Vec<CalcValue>) -> bool,
) -> Vec<&'x Vec<CalcValue>> {
    m.iter().copied().filter(|r| keep(r)).collect()
}

/// A summed up cell as a number, if it is one.
fn number(c: &CellInput) -> Option<f64> {
    match c {
        CellInput::Number(n) => Some(*n),
        _ => None,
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
        // These take text and dates too.
        let any = matches!(
            v.function,
            Aggregate::Count | Aggregate::CountDistinct | Aggregate::First | Aggregate::Last
        );
        if matches!(v.show, Some(ShowAs::RunningTotal { .. })) && !v.function.adds_up() {
            return Err(format!(
                "can't show the {} of \"{}\" as a running total, because it doesn't add up; use \
                 \"sum\" or \"count\"",
                words(v.function).to_lowercase(),
                name.as_str()
            ));
        }
        let number = |v: &CalcValue| matches!(v, CalcValue::Number(_)) || is_empty(v);
        if !any && !source.rows.iter().all(|r| number(&r[column])) {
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
        let mut filled = rows.iter().map(|r| &r[column]).filter(|v| !is_empty(v));
        match self.function {
            Aggregate::Count => return count(filled.count()),
            Aggregate::CountDistinct => {
                return count(filled.map(text).collect::<BTreeSet<_>>().len());
            }
            // The rows are in the order of the table.
            Aggregate::First => return filled.next().map_or(CellInput::Empty, input),
            Aggregate::Last => return filled.next_back().map_or(CellInput::Empty, input),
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
        // Of a sample: a single number has none.
        let variance = || {
            let mean = sum / n as f64;
            let squares: f64 = numbers.iter().map(|x| (x - mean).powi(2)).sum();
            (n > 1).then(|| squares / (n - 1) as f64)
        };
        let number = |x: Option<f64>| x.map_or(CellInput::Empty, CellInput::Number);
        CellInput::Number(match self.function {
            Aggregate::StandardDeviation => return number(variance().map(f64::sqrt)),
            Aggregate::Variance => return number(variance()),
            Aggregate::Product => numbers.iter().product(),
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
    fn rows<'r>(
        &self,
        keys: &mut Vec<CalcValue>,
        members: &[&'r Vec<CalcValue>],
        out: &mut Vec<Vec<CellInput>>,
        meta: &mut Vec<Placed<'r>>,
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
            meta.push((keys.clone(), members.to_vec()));
        }
        if inner {
            for (key, inside) in grouped(&self.by[depth..=depth], members) {
                keys.extend(key.into_iter().cloned());
                self.rows(keys, &inside, out, meta);
                keys.truncate(depth);
            }
            if !total || above {
                return;
            }
        }
        out.push(self.row(keys, members));
        meta.push((keys.clone(), members.to_vec()));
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

/// A row made: its labels (fewer for a total) and the rows it sums up.
type Placed<'a> = (Vec<CalcValue>, Vec<&'a Vec<CalcValue>>);

/// A column's summary of some rows.
type ValueOf<'f> = dyn Fn(Spec, &[&Vec<CalcValue>]) -> Option<f64> + 'f;
/// A summary of all the columns of one summary, for some rows.
type TotalOf<'f> = dyn Fn(usize, &[&Vec<CalcValue>]) -> Option<f64> + 'f;

/// One column of summed up values: its summary, and which of the values that
/// became columns it is for (none for a Total column or a Group step's).
#[derive(Clone, Copy)]
struct Spec {
    summary: usize,
    item: Option<usize>,
}

/// Values shown as shares, differences and ranks, as the data engine works
/// them out (`Compiler::shown` in `docugrid-pipeline`), for a template's
/// first result. `value(spec, rows)` is a column's summary of some rows, and
/// `total(summary, rows)` that of all the columns of one summary.
struct Shows<'a, 'r> {
    specs: &'a [Spec],
    shows: &'a [Option<&'a ShowAs>],
    by: &'a [usize],
    /// The names of the values that became columns.
    items: &'a [String],
    /// The column whose values became columns, when it is a single one.
    across: Option<&'a ColumnName>,
    rows_named: &'a [ColumnName],
    all: &'a [&'r Vec<CalcValue>],
    value: &'a ValueOf<'a>,
    total: &'a TotalOf<'a>,
}

impl Shows<'_, '_> {
    /// Changes the value cells of `rows`, which stand after the labels.
    fn apply(&self, rows: &mut [Vec<CellInput>], meta: &[Placed<'_>]) {
        let n = self.by.len();
        let raw: Vec<Vec<Option<f64>>> = meta
            .iter()
            .map(|(_, m)| self.specs.iter().map(|&sp| (self.value)(sp, m)).collect())
            .collect();
        for (i, (keys, members)) in meta.iter().enumerate() {
            for (k, spec) in self.specs.iter().enumerate() {
                let Some(show) = self.shows.get(spec.summary).copied().flatten() else {
                    continue;
                };
                let x = raw[i][k];
                let cell = self.one(show, *spec, k, x, keys, members, &raw, meta);
                rows[i][n + k] = cell.map_or(CellInput::Empty, CellInput::Number);
            }
        }
    }

    #[allow(clippy::too_many_arguments, clippy::cast_precision_loss)]
    fn one(
        &self,
        show: &ShowAs,
        spec: Spec,
        k: usize,
        x: Option<f64>,
        keys: &[CalcValue],
        members: &[&Vec<CalcValue>],
        raw: &[Vec<Option<f64>>],
        meta: &[Placed<'_>],
    ) -> Option<f64> {
        let share = |of: Option<f64>| match (x, of) {
            (Some(x), Some(d)) if d != 0.0 => Some(x / d),
            _ => None,
        };
        let level = keys.len();
        let under = |len: usize| -> Vec<&Vec<CalcValue>> {
            let same =
                |r: &&Vec<CalcValue>| (0..len).all(|i| compare(&r[self.by[i]], &keys[i]).is_eq());
            self.all.iter().copied().filter(same).collect()
        };
        match show {
            ShowAs::ShareOfGrandTotal => share((self.total)(spec.summary, self.all)),
            ShowAs::ShareOfColumnTotal => share((self.value)(spec, self.all)),
            ShowAs::ShareOfRowTotal => share((self.total)(spec.summary, members)),
            ShowAs::ShareOfParentTotal if level == 0 => share(x),
            ShowAs::ShareOfParentTotal => share((self.value)(spec, &under(level - 1))),
            ShowAs::Rank { smallest_first } => {
                let x = x?;
                if level == 0 {
                    return None;
                }
                let parent = &keys[..level - 1];
                let siblings = meta.iter().zip(raw).filter(|((ks, _), _)| {
                    ks.len() == level
                        && ks[..level - 1]
                            .iter()
                            .zip(parent)
                            .all(|(a, b)| compare(a, b).is_eq())
                });
                let before = siblings
                    .filter_map(|(_, r)| r[k])
                    .filter(|&y| if *smallest_first { y < x } else { y > x })
                    .count();
                Some(before as f64 + 1.0)
            }
            ShowAs::RunningTotal { field } => {
                let sum = |parts: Vec<f64>| (!parts.is_empty()).then(|| parts.iter().sum());
                if let Some(j) = self.rows_named.iter().position(|r| r == field) {
                    if level <= j {
                        return None;
                    }
                    // The rows before it, the other fields the same.
                    let before = meta.iter().zip(raw).filter(|((ks, _), _)| {
                        ks.len() == level
                            && ks.iter().zip(keys).enumerate().all(|(i, (a, b))| {
                                let o = compare(a, b);
                                if i == j { o.is_le() } else { o.is_eq() }
                            })
                    });
                    return sum(before.filter_map(|(_, r)| r[k]).collect());
                }
                // The columns up to this one; a Total column has none.
                let at = spec.item?;
                let upto = (0..=at).map(|i| Spec {
                    summary: spec.summary,
                    item: Some(i),
                });
                sum(upto.filter_map(|s| (self.value)(s, members)).collect())
            }
            ShowAs::DifferenceFrom { field, item }
            | ShowAs::PercentDifferenceFrom { field, item } => {
                let percent = matches!(show, ShowAs::PercentDifferenceFrom { .. });
                let base = if let Some(j) = self.rows_named.iter().position(|r| r == field) {
                    if level <= j || text(&keys[j]) == *item {
                        return None;
                    }
                    let same = |r: &&Vec<CalcValue>| {
                        (0..level).all(|i| {
                            if i == j {
                                text(&r[self.by[i]]) == *item
                            } else {
                                compare(&r[self.by[i]], &keys[i]).is_eq()
                            }
                        })
                    };
                    let rows: Vec<&Vec<CalcValue>> =
                        self.all.iter().copied().filter(same).collect();
                    if rows.is_empty() {
                        return None;
                    }
                    (self.value)(spec, &rows)
                } else if self.across == Some(field) {
                    let at = self.items.iter().position(|i| i == item)?;
                    if spec.item.is_none_or(|i| i == at) {
                        return None;
                    }
                    let base = Spec {
                        summary: spec.summary,
                        item: Some(at),
                    };
                    (self.value)(base, members)
                } else {
                    return None;
                };
                match (x, base) {
                    (Some(x), Some(b)) if percent => (b != 0.0).then(|| (x - b) / b),
                    (Some(x), Some(b)) => Some(x - b),
                    _ => None,
                }
            }
        }
    }
}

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
