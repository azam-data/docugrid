//! The steps of a pivot table, made from its layout: Filter, Group or Pivot,
//! Sort. The pivot commands (`pivot_ops.rs`) and the pivot tables of a
//! template (`template/pivot.rs`) make them here, so that Edit pivot and a
//! refresh work on all of them.

use std::collections::BTreeSet;

use docugrid_pipeline::{
    Aggregate, AggregateColumn, ColumnName, CompareOp, Condition, Expr, Function, GroupTotals,
    PivotFilter, PivotMeasure, PivotSummary, PivotValue, SortKey, Step, Value,
};

/// Between the parts of a column name made of several values.
pub(crate) const JOINT: &str = " · ";

/// Each summary and its name in words.
pub(crate) const SUMMARIES: [(Aggregate, &str); 7] = [
    (Aggregate::Sum, "Sum"),
    (Aggregate::Average, "Average"),
    (Aggregate::Count, "Count"),
    (Aggregate::CountDistinct, "Distinct count"),
    (Aggregate::Min, "Min"),
    (Aggregate::Max, "Max"),
    (Aggregate::Median, "Median"),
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

/// A summary's name in words.
pub(crate) fn words(function: Aggregate) -> &'static str {
    let found = SUMMARIES.iter().find(|(f, _)| *f == function);
    found.map_or("", |(_, words)| words)
}

/// "Sum of Amount", or "Count".
pub(crate) fn label(v: &PivotSummary) -> String {
    let words = words(v.function);
    match &v.column {
        Some(column) => format!("{words} of {}", column.as_str()),
        None => words.to_owned(),
    }
}

/// What is summed up: a count of the rows when nothing is asked for.
pub(crate) fn values_or_count(values: &[PivotSummary]) -> Vec<PivotSummary> {
    if values.is_empty() {
        return vec![PivotSummary {
            column: None,
            function: Aggregate::Count,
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

/// The steps that sum up `values` for each of `rows`, and the names of all
/// columns that they give. With `across` (the column whose values become
/// columns, and those values with their names), a column for each of them.
pub(crate) fn summing_steps(
    rows: &[ColumnName],
    across: Option<(ColumnName, &[(String, Value)])>,
    values: &[PivotSummary],
    totals: GroupTotals,
) -> Result<(Vec<Step>, Vec<String>), String> {
    let mut taken: Taken = rows.iter().map(|c| c.as_str().to_lowercase()).collect();
    let mut columns: Vec<String> = rows.iter().map(|c| c.as_str().to_owned()).collect();
    let mut new = |name: &str| {
        let name = free_name(name, &mut taken);
        columns.push(name.clone());
        column_name(&name)
    };
    let mut sorted = totals == GroupTotals::None;
    let mut steps = Vec::new();
    if let Some((pivot_column, found)) = across {
        sorted = true;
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
                })
                .collect(),
        });
    } else {
        let aggregates = values.iter().map(|v| {
            Ok(AggregateColumn {
                name: new(&label(v))?,
                function: v.function,
                column: v.column.clone(),
            })
        });
        steps.push(Step::Group {
            by: rows.to_vec(),
            aggregates: aggregates.collect::<Result<_, String>>()?,
            totals: if rows.is_empty() {
                GroupTotals::None
            } else {
                totals
            },
        });
    }
    if !rows.is_empty() && sorted {
        let by = rows.iter().map(|c| SortKey {
            column: c.clone(),
            descending: false,
        });
        steps.push(Step::Sort { by: by.collect() });
    }
    Ok((steps, columns))
}
