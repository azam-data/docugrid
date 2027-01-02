//! The steps of a pivot table, made from its layout: Filter, Group or Pivot,
//! Sort. The pivot commands (`pivot_ops.rs`) and the pivot tables of a
//! template (`template/pivot.rs`) make them here, so that Edit pivot and a
//! refresh work on all of them.

use std::collections::BTreeSet;

use docugrid_calc::{CalcError, CalcWorkbook, CellRange, FormatChange};
use docugrid_pipeline::{
    Aggregate, AggregateColumn, Arrange, Calculated, ColumnName, CompareOp, Condition, Expr,
    Function, GroupTotals, MAX_FORMAT_CHARS, PivotFilter, PivotLayout, PivotMeasure, PivotSummary,
    PivotValue, ShowAs, SortKey, Step, Value,
};

/// Between the parts of a column name made of several values.
pub(crate) const JOINT: &str = " · ";

/// Each summary and its name in words.
pub(crate) const SUMMARIES: [(Aggregate, &str); 12] = [
    (Aggregate::Sum, "Sum"),
    (Aggregate::Average, "Average"),
    (Aggregate::Count, "Count"),
    (Aggregate::CountDistinct, "Distinct count"),
    (Aggregate::Min, "Min"),
    (Aggregate::Max, "Max"),
    (Aggregate::Median, "Median"),
    (Aggregate::StandardDeviation, "Standard deviation"),
    (Aggregate::Variance, "Variance"),
    (Aggregate::Product, "Product"),
    (Aggregate::First, "First"),
    (Aggregate::Last, "Last"),
];

/// The names in use, in lower case: the data engine ignores case.
pub(crate) type Taken = BTreeSet<String>;

pub(crate) fn column_name(name: &str) -> Result<ColumnName, String> {
    ColumnName::new(name).map_err(|e| e.to_string())
}

pub(crate) fn column_expr(name: &ColumnName) -> Expr {
    Expr::Column { name: name.clone() }
}

/// `name`, or `name (2)` and so on when it is taken.
pub(crate) fn free_name(name: &str, taken: &mut Taken) -> String {
    let mut out = name.to_owned();
    let mut n = 2;
    while !taken.insert(out.to_lowercase()) {
        out = format!("{name} ({n})");
        n += 1;
    }
    out
}

/// Whether two names are one: capitals make no difference.
pub(crate) fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// A summary's name in words; a calculated field has only its own.
pub(crate) fn words(function: Aggregate) -> &'static str {
    let found = SUMMARIES.iter().find(|(f, _)| *f == function);
    found.map_or("", |(_, words)| words)
}

/// "Sum of Amount", or "Count"; "Sum of Amount as rank" when its values are
/// shown otherwise. It is the summary's name, in commands and as a column.
pub(crate) fn label(v: &PivotSummary) -> String {
    let words = words(v.function);
    let base = match &v.column {
        Some(field) if v.function == Aggregate::Formula => field.to_string(),
        Some(column) => format!("{words} of {}", column.as_str()),
        None => words.to_owned(),
    };
    match &v.show {
        Some(show) => format!("{base} as {}", show_words(show)),
        None => base,
    }
}

/// How values are shown, in words: "share of grand total", "difference from
/// Month = Jan", "rank".
pub(crate) fn show_words(show: &ShowAs) -> String {
    match show {
        ShowAs::ShareOfGrandTotal => "share of grand total".into(),
        ShowAs::ShareOfRowTotal => "share of row total".into(),
        ShowAs::ShareOfColumnTotal => "share of column total".into(),
        ShowAs::ShareOfParentTotal => "share of parent total".into(),
        ShowAs::DifferenceFrom { field, item } => format!("difference from {field} = {item}"),
        ShowAs::PercentDifferenceFrom { field, item } => {
            format!("% difference from {field} = {item}")
        }
        ShowAs::Rank {
            smallest_first: false,
        } => "rank".into(),
        ShowAs::Rank {
            smallest_first: true,
        } => "rank smallest first".into(),
        ShowAs::RunningTotal { field } => format!("running total in {field}"),
    }
}

/// Whether values shown so are fractions, shown as percentages unless a
/// format is asked for.
pub(crate) fn is_fraction(show: Option<&ShowAs>) -> bool {
    !matches!(
        show,
        None | Some(
            ShowAs::Rank { .. } | ShowAs::DifferenceFrom { .. } | ShowAs::RunningTotal { .. }
        )
    )
}

/// What is summed up: a count of the rows when nothing is asked for.
pub(crate) fn values_or_count(values: &[PivotSummary]) -> Vec<PivotSummary> {
    if values.is_empty() {
        return vec![PivotSummary {
            column: None,
            function: Aggregate::Count,
            format: None,
            show: None,
        }];
    }
    values.to_vec()
}

/// The step that keeps what a filter keeps; `None` for one that keeps all.
pub(crate) fn filter_step(f: &PivotFilter) -> Option<Step> {
    let condition = match &f.setting {
        Some(name) => Condition::Compare {
            left: column_expr(&f.column),
            op: CompareOp::Eq,
            right: Expr::Setting { name: name.clone() },
        },
        None if f.keep.is_empty() => return None,
        None => Condition::In {
            expr: column_expr(&f.column),
            values: f.keep.clone(),
        },
    };
    Some(Step::Filter { condition })
}

/// The column whose values become columns: the only one of `columns`, or one
/// that joins them, added by a step. `all` are the names of the source's.
pub(crate) fn key_column(
    columns: &[ColumnName],
    all: &[String],
    steps: &mut Vec<Step>,
) -> Result<ColumnName, String> {
    if let [only] = columns {
        return Ok(only.clone());
    }
    let mut taken = all.iter().map(|c| c.to_lowercase()).collect();
    let name = column_name(&free_name("Pivot key", &mut taken))?;
    let mut args = Vec::new();
    for (i, c) in columns.iter().enumerate() {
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

/// The totals of a pivot table.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Totals {
    /// Total rows.
    pub rows: GroupTotals,
    /// Subtotals stand above their group.
    pub on_top: bool,
    /// A Total column for each summary.
    pub column: bool,
}

impl From<&PivotLayout> for Totals {
    fn from(l: &PivotLayout) -> Self {
        Self {
            rows: l.totals,
            on_top: l.subtotals_on_top,
            column: l.total_column,
        }
    }
}

/// A saved layout as its steps show it. Before Phase 18 `totals` was kept in
/// the layout and did nothing when there were columns; such a pivot table has
/// no totals, and gets none until someone asks for them.
pub(crate) fn as_shown(layout: &PivotLayout, steps: &[Step]) -> PivotLayout {
    let mut layout = layout.clone();
    let has = |s: &Step| matches!(s, Step::Pivot { totals, .. } if *totals != GroupTotals::None);
    if !layout.columns.is_empty() && !layout.rows.is_empty() && !steps.iter().any(has) {
        layout.totals = GroupTotals::None;
    }
    layout
}

/// The number format presets that a pivot table takes, by name.
const FORMATS: [&str; 6] = [
    "general",
    "number",
    "thousands",
    "percent",
    "taka",
    "accounting",
];

/// A number format as it is asked for: a preset or a code as in Excel.
pub(crate) fn read_format(text: &str) -> Result<String, String> {
    let text = text.trim();
    let preset = text.to_lowercase();
    if FORMATS.contains(&preset.as_str()) {
        return Ok(preset);
    }
    let code = text.contains(['0', '#', '?'])
        && text.chars().count() <= MAX_FORMAT_CHARS
        && !text.chars().any(char::is_control);
    if code {
        return Ok(text.to_owned());
    }
    Err(format!(
        "{} is no number format. Formats: {}, or a code as in Excel, such as #,##0.0.",
        if text.is_empty() {
            "An empty text"
        } else {
            text
        },
        FORMATS.join(", ")
    ))
}

/// The columns of a pivot table whose summary has a number format.
pub(crate) fn column_formats<'a>(
    layout: &'a PivotLayout,
    steps: &'a [Step],
) -> Vec<(&'a ColumnName, &'a str)> {
    let made = steps
        .iter()
        .rfind(|s| matches!(s, Step::Pivot { .. } | Step::Group { .. }));
    let mut out = Vec::new();
    for (i, v) in layout.values.iter().enumerate() {
        // A share is a fraction: shown as a percentage unless asked otherwise.
        let fraction = is_fraction(v.show.as_ref()).then_some("percent");
        let Some(format) = v.format.as_deref().or(fraction) else {
            continue;
        };
        let names: Vec<&ColumnName> = match made {
            Some(Step::Group { aggregates, .. }) => {
                aggregates.get(i).map(|a| &a.name).into_iter().collect()
            }
            Some(Step::Pivot {
                values,
                measures,
                total_names,
                ..
            }) => {
                let own: Vec<&ColumnName> = if i == 0 {
                    values.iter().map(|v| &v.alias).collect()
                } else {
                    measures
                        .get(i - 1)
                        .map_or_else(Vec::new, |m| m.names.iter().collect())
                };
                own.into_iter().chain(total_names.get(i)).collect()
            }
            _ => Vec::new(),
        };
        out.extend(names.into_iter().map(|n| (n, format)));
    }
    out
}

/// Gives a Calc table made from a pivot table the number formats of its
/// summaries. Columns without one keep the format that they have.
pub(crate) fn format_columns(
    calc: &mut CalcWorkbook,
    table: &str,
    formats: &[(&ColumnName, &str)],
) -> Result<(), CalcError> {
    let Some(t) = calc.table(table).filter(|t| t.rows > 0).cloned() else {
        return Ok(());
    };
    for (name, format) in formats {
        let Some(col) = (t.left_col..)
            .zip(&t.columns)
            .find_map(|(col, c)| (c == name.as_str()).then_some(col))
        else {
            continue;
        };
        let cells = CellRange {
            top: t.header_row + 1,
            left: col,
            bottom: t.header_row + t.rows,
            right: col,
        };
        calc.format_range(
            &t.sheet,
            cells,
            &FormatChange::NumberFormat((*format).to_owned()),
        )?;
    }
    Ok(())
}

/// What [`summing_steps`] makes.
#[derive(Debug)]
pub(crate) struct Summed {
    pub steps: Vec<Step>,
    /// The names of all the columns that they give.
    pub columns: Vec<String>,
    /// Those of them that are Total columns.
    pub total_columns: Vec<String>,
}

/// The steps that sum up `values` for each of `rows`. With `across` (the
/// column whose values become columns, and those values with their names), a
/// column for each of them. `arrange` is the order of the rows and which are
/// kept, where that isn't all of them by their labels; `calculated` are the
/// calculated fields that there are.
pub(crate) fn summing_steps(
    rows: &[ColumnName],
    across: Option<(ColumnName, &[(String, Value)])>,
    values: &[PivotSummary],
    totals: Totals,
    arrange: Option<Arrange>,
    calculated: &[Calculated],
) -> Result<Summed, String> {
    let named = |c: &&Calculated| {
        let of = |v: &PivotSummary| v.function == Aggregate::Formula;
        values
            .iter()
            .any(|v| of(v) && v.column.as_ref() == Some(&c.name))
    };
    let calculated: Vec<Calculated> = calculated.iter().filter(named).cloned().collect();
    let arrange = arrange.filter(|a| !rows.is_empty() && !a.is_empty());
    let arranged = arrange.is_some();
    let total_rows = if rows.is_empty() {
        GroupTotals::None
    } else {
        totals.rows
    };
    let subtotals_on_top = totals.on_top && total_rows == GroupTotals::Subtotals;
    let mut taken: Taken = rows.iter().map(|c| c.as_str().to_lowercase()).collect();
    let mut columns: Vec<String> = rows.iter().map(|c| c.as_str().to_owned()).collect();
    let mut new = |name: &str| {
        let name = free_name(name, &mut taken);
        columns.push(name.clone());
        column_name(&name)
    };
    let mut steps = Vec::new();
    let mut total_names = Vec::new();
    if let Some((pivot_column, found)) = across {
        let mut names = Vec::new();
        for v in values {
            let of_one = found.iter().map(|(value, _)| {
                if values.len() > 1 {
                    new(&format!("{value}{JOINT}{}", label(v)))
                } else {
                    new(value)
                }
            });
            names.push(of_one.collect::<Result<Vec<_>, _>>()?);
            if totals.column {
                total_names.push(if values.len() > 1 {
                    new(&format!("Total{JOINT}{}", label(v)))?
                } else {
                    new("Total")?
                });
            }
        }
        let measures = values.iter().zip(&names).skip(1);
        steps.push(Step::Pivot {
            rows: rows.to_vec(),
            pivot_column,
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
            measures: measures
                .map(|(v, names)| PivotMeasure {
                    function: v.function,
                    column: v.column.clone(),
                    names: names.clone(),
                    show: v.show.clone(),
                })
                .collect(),
            totals: total_rows,
            subtotals_on_top,
            total_names: total_names.clone(),
            show: values[0].show.clone(),
            arrange,
            calculated,
        });
    } else {
        let aggregates = values.iter().map(|v| {
            Ok(AggregateColumn {
                name: new(&label(v))?,
                function: v.function,
                column: v.column.clone(),
                show: v.show.clone(),
            })
        });
        steps.push(Step::Group {
            by: rows.to_vec(),
            aggregates: aggregates.collect::<Result<_, String>>()?,
            totals: total_rows,
            subtotals_on_top,
            arrange,
            calculated,
        });
    }
    // With total rows, or an order of its own, the step above puts the rows
    // in order itself.
    if !rows.is_empty() && !arranged && total_rows == GroupTotals::None {
        let by = rows.iter().map(|c| SortKey {
            column: c.clone(),
            descending: false,
        });
        steps.push(Step::Sort { by: by.collect() });
    }
    Ok(Summed {
        steps,
        columns,
        total_columns: total_names.iter().map(ColumnName::to_string).collect(),
    })
}
