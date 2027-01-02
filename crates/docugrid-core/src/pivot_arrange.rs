//! Grouping, order and conditions of a pivot table, in words (Phase 18):
//! "Date by month", "Amount by 100000", "Branch by Sum of Amount", "Branch
//! top 10 by Sum of Amount", "Branch contains Dhaka". The pivot commands and
//! a template's pivot tables read them here; a layout keeps them as they are
//! written back, so what is read once reads the same again.

use docugrid_calc::CalcValue;
use docugrid_pipeline::{
    BELOW, CaseBranch, ColumnName, CompareOp, Condition, DateValue, Expr, Function, KeepTest,
    MAX_TOP, OrderBy, PivotSummary, Step, TextOp, Value, is_iso_date, month_place, range_label,
    range_number, range_start,
};

use crate::pivot::{column_expr, column_name, label};

/// What a column holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Holds {
    Numbers,
    Dates,
    Text,
}

impl Holds {
    /// From the data engine's name of a column's type.
    pub(crate) fn of(kind: &str) -> Self {
        let kind = kind.to_uppercase();
        let has = |names: &[&str]| names.iter().any(|k| kind.contains(k));
        if has(&[
            "INT", "DOUBLE", "DECIMAL", "FLOAT", "NUMERIC", "REAL", "NUMBER",
        ]) && !kind.contains("INTERVAL")
        {
            Self::Numbers
        } else if has(&["DATE", "TIMESTAMP"]) {
            Self::Dates
        } else {
            Self::Text
        }
    }
}

/// A column that can be named, and what it holds.
pub(crate) type Column = (ColumnName, Holds);

/// How a column's values are put together.
#[derive(Debug, Clone, PartialEq)]
enum GroupBy {
    Year,
    Quarter,
    Month,
    MonthName,
    Week,
    Day,
    /// Ranges of this size.
    Size(f64),
    /// Ranges between these numbers, and those below and above them.
    Limits(Vec<f64>),
}

/// The parts of a date that it can be grouped by, in words.
const PARTS: [(&str, GroupBy); 6] = [
    ("year", GroupBy::Year),
    ("quarter", GroupBy::Quarter),
    ("month", GroupBy::Month),
    ("month name", GroupBy::MonthName),
    ("week", GroupBy::Week),
    ("day", GroupBy::Day),
];

/// A column whose values are put together: dates by month, numbers in ranges.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Grouping {
    pub column: ColumnName,
    by: GroupBy,
}

/// Most limits between ranges.
const MAX_RANGES: usize = 50;

/// A number as people write it: 100000, 100,000, 1,00,000, 1 lakh, 2.5 crore.
fn read_number(text: &str) -> Option<f64> {
    let text = text.trim().to_lowercase();
    let units = [
        ("thousand", 1e3),
        ("lakhs", 1e5),
        ("lakh", 1e5),
        ("lac", 1e5),
        ("million", 1e6),
        ("crores", 1e7),
        ("crore", 1e7),
        ("billion", 1e9),
    ];
    let unit = units
        .iter()
        .find_map(|(w, n)| Some((text.strip_suffix(w)?.trim_end(), *n)));
    let (digits, times) = unit.unwrap_or((&text, 1.0));
    let (sign, digits) = digits
        .strip_prefix('-')
        .map_or((1.0, digits), |d| (-1.0, d));
    let whole = digits.split('.').next().unwrap_or("");
    if whole.contains(',') {
        let parts: Vec<&str> = whole.split(',').collect();
        let last = parts.len() - 1;
        let fits = |(i, p): (usize, &&str)| match i {
            0 => (1..=3).contains(&p.len()) && !p.starts_with('0'),
            i if i == last => p.len() == 3,
            _ => p.len() == 2 || p.len() == 3,
        };
        if !parts.iter().enumerate().all(fits) {
            return None;
        }
    }
    let plain = digits.replace(',', "");
    if !plain.starts_with(|c: char| c.is_ascii_digit() || c == '.')
        || !plain.bytes().all(|b| b.is_ascii_digit() || b == b'.')
    {
        return None;
    }
    let n: f64 = plain.parse().ok()?;
    let n = sign * n * times;
    n.is_finite().then_some(n)
}

/// Numbers after one another: "0, 100000, 500000", also with "and" or ";".
fn read_numbers(text: &str) -> Option<Vec<f64>> {
    if let Some(n) = read_number(text) {
        return Some(vec![n]);
    }
    let text = text.replace(" and ", "; ").replace(", ", "; ");
    let split = |by: char| -> Option<Vec<f64>> { text.split(by).map(read_number).collect() };
    if text.contains(';') {
        split(';')
    } else {
        split(',')
    }
}

/// The columns that `text` can start with, before `then`, the longest first;
/// each with what follows.
fn starts<'t>(text: &'t str, columns: &[Column], then: &str) -> Vec<(Column, &'t str)> {
    let lower = text.to_lowercase();
    let mut out: Vec<(Column, &str)> = Vec::new();
    for c in columns {
        let start = format!("{}{then}", c.0.as_str().to_lowercase());
        // The same place in `text`, where small letters can be longer.
        if lower.starts_with(&start)
            && let Some((head, rest)) = text.split_at_checked(start.len())
            && head.to_lowercase() == start
        {
            out.push((c.clone(), rest.trim()));
        }
    }
    out.sort_by_key(|(c, _)| std::cmp::Reverse(c.0.as_str().len()));
    out
}

impl Grouping {
    /// Reads "Date by month" or "Amount by 100000"; `None` when it starts
    /// with no column and "by".
    ///
    /// # Errors
    /// The column can't be grouped so; the text lists the ways.
    pub(crate) fn read(text: &str, columns: &[Column]) -> Result<Option<Self>, String> {
        let text = text.trim();
        let Some(((column, holds), by)) = starts(text, columns, " by ").into_iter().next() else {
            return Ok(None);
        };
        let lower = by.to_lowercase();
        if let Some((_, part)) = PARTS.iter().find(|(w, _)| *w == lower) {
            if holds == Holds::Numbers {
                return Err(format!(
                    "{column} holds numbers, so it has no {lower}. Group it in ranges, as in \
                     \u{201c}{column} by 1000\u{201d} or \u{201c}{column} by 0, 1000, 5000\u{201d}."
                ));
            }
            return Ok(Some(Self {
                column,
                by: part.clone(),
            }));
        }
        let parts = || {
            let words: Vec<&str> = PARTS.iter().map(|(w, _)| *w).collect();
            words.join(", ")
        };
        let Some(limits) = read_numbers(&lower) else {
            return Err(match holds {
                Holds::Numbers => format!(
                    "{column} can't be grouped by {by}. Give the size of its ranges, as in \
                     \u{201c}{column} by 1000\u{201d}, or the numbers between them, as in \
                     \u{201c}{column} by 0, 1000, 5000\u{201d}."
                ),
                _ => format!("{column} can't be grouped by {by}. Ways: {}.", parts()),
            });
        };
        if holds != Holds::Numbers {
            return Err(format!(
                "{column} doesn't hold numbers, so it has no ranges. Ways for dates: {}.",
                parts()
            ));
        }
        let by = match limits[..] {
            [size] if size > 0.0 => GroupBy::Size(size),
            [_] => {
                return Err(format!(
                    "The size of the ranges of {column} is a number above 0."
                ));
            }
            _ => {
                if limits.len() > MAX_RANGES || limits.windows(2).any(|w| w[0] >= w[1]) {
                    return Err(format!(
                        "The numbers between the ranges of {column} go from small to large, {MAX_RANGES} \
                         at most."
                    ));
                }
                GroupBy::Limits(limits)
            }
        };
        Ok(Some(Self { column, by }))
    }

    /// Its name, which is that of its column in the pivot table.
    pub(crate) fn name(&self) -> Result<ColumnName, String> {
        let by = match &self.by {
            GroupBy::Size(n) => n.to_string(),
            GroupBy::Limits(all) => {
                let all: Vec<String> = all.iter().map(f64::to_string).collect();
                all.join(", ")
            }
            part => {
                let found = PARTS.iter().find(|(_, p)| p == part);
                found.map_or("", |(w, _)| w).to_owned()
            }
        };
        column_name(&format!("{} by {by}", self.column))
    }

    /// Whether it takes dates.
    pub(crate) fn of_dates(&self) -> bool {
        !matches!(self.by, GroupBy::Size(_) | GroupBy::Limits(_))
    }

    /// The type of its values, as the data engine calls it.
    pub(crate) fn kind(&self) -> &'static str {
        match self.by {
            GroupBy::Year => "BIGINT",
            GroupBy::Week | GroupBy::Day => "DATE",
            _ => "VARCHAR",
        }
    }

    /// What its labels are put in order by, when not by themselves.
    pub(crate) fn order(&self) -> OrderBy {
        match self.by {
            GroupBy::Month | GroupBy::MonthName => OrderBy::Calendar,
            GroupBy::Size(_) | GroupBy::Limits(_) => OrderBy::Ranges,
            _ => OrderBy::Label,
        }
    }

    /// The step that adds it as a column.
    pub(crate) fn step(&self) -> Result<Step, String> {
        let x = || column_expr(&self.column);
        let call = |function, args| Expr::Call { function, args };
        let text = |t: &str| Expr::Literal {
            value: Value::Text(t.to_owned()),
        };
        let as_text = |e| call(Function::ToText, vec![e]);
        // Empty where there is no date.
        let dated = |parts: Vec<Expr>| Expr::Case {
            when: vec![CaseBranch {
                condition: Condition::IsNull {
                    expr: call(Function::ToDate, vec![x()]),
                    null: false,
                },
                then: call(Function::Concat, parts),
            }],
            otherwise: None,
        };
        let month = || {
            let name = call(Function::MonthName, vec![x()]);
            call(Function::ExtractPattern, vec![name, text("^...")])
        };
        let year = || call(Function::Year, vec![x()]);
        let expr = match &self.by {
            GroupBy::Year => year(),
            GroupBy::Quarter => dated(vec![
                as_text(year()),
                text(" Q"),
                as_text(call(Function::Quarter, vec![x()])),
            ]),
            GroupBy::Month => dated(vec![month(), text(" "), as_text(year())]),
            GroupBy::MonthName => month(),
            GroupBy::Week => call(Function::WeekStart, vec![x()]),
            GroupBy::Day => call(Function::ToDate, vec![x()]),
            GroupBy::Size(n) => {
                let size = Expr::Literal { value: number(*n) };
                call(Function::NumberRange, vec![x(), size])
            }
            GroupBy::Limits(all) => {
                let mut when = vec![CaseBranch {
                    condition: Condition::IsNull {
                        expr: x(),
                        null: true,
                    },
                    then: Expr::Literal {
                        value: Value::Null(()),
                    },
                }];
                when.extend(all.iter().enumerate().map(|(i, limit)| CaseBranch {
                    condition: Condition::Compare {
                        left: x(),
                        op: CompareOp::Lt,
                        right: Expr::Literal {
                            value: number(*limit),
                        },
                    },
                    then: text(&range_of(all, i)),
                }));
                Expr::Case {
                    when,
                    otherwise: Some(Box::new(text(&range_of(all, all.len())))),
                }
            }
        };
        Ok(Step::CalculatedColumn {
            name: self.name()?,
            expr,
        })
    }

    /// The group that a cell is in: what the step gives for it.
    pub(crate) fn of(&self, v: &CalcValue) -> CalcValue {
        let n = match v {
            CalcValue::Number(n) => Some(*n),
            _ => None,
        };
        match &self.by {
            GroupBy::Size(size) => {
                return n.map_or(CalcValue::Empty, |n| CalcValue::Text(range_label(n, *size)));
            }
            GroupBy::Limits(all) => {
                let at = |n: f64| all.iter().position(|l| n < *l).unwrap_or(all.len());
                return n.map_or(CalcValue::Empty, |n| CalcValue::Text(range_of(all, at(n))));
            }
            _ => {}
        }
        let CalcValue::Text(t) = v else {
            return CalcValue::Empty;
        };
        let Some(day) = t.get(..10).filter(|d| is_iso_date(d)) else {
            return CalcValue::Empty;
        };
        let part = |r: std::ops::Range<usize>| day[r].parse::<i64>().unwrap_or(1);
        let (year, month) = (part(0..4), part(5..7));
        let name = MONTH_NAMES[usize::try_from(month - 1).unwrap_or(0).min(11)];
        CalcValue::Text(match self.by {
            #[allow(clippy::cast_precision_loss)]
            GroupBy::Year => return CalcValue::Number(year as f64),
            GroupBy::Quarter => format!("{year} Q{}", (month + 2) / 3),
            GroupBy::Month => format!("{name} {year}"),
            GroupBy::MonthName => name.to_owned(),
            GroupBy::Week => week_start(year, month, part(8..10)),
            _ => day.to_owned(),
        })
    }
}

const MONTH_NAMES: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// The Sunday on or before a day.
fn week_start(year: i64, month: i64, day: i64) -> String {
    // Days since 1970-01-01 (a Thursday) and back, by the civil calendar.
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let of_era = y.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let days = era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468;
    let sunday = days - (days + 4).rem_euclid(7);
    let z = sunday + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z.rem_euclid(146_097);
    let years = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * years + years / 4 - years / 100);
    let m = (5 * of_year + 2) / 153;
    let day = of_year - (153 * m + 2) / 5 + 1;
    let month = if m < 10 { m + 3 } else { m - 9 };
    let year = years + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// The name of the range before limit `i`, or after the last.
fn range_of(all: &[f64], i: usize) -> String {
    match (i.checked_sub(1).and_then(|b| all.get(b)), all.get(i)) {
        (Some(from), Some(to)) => format!("{} to {}", range_number(*from), range_number(*to)),
        (None, Some(to)) => format!("{BELOW}{}", range_number(*to)),
        (from, None) => format!("{} and above", range_number(*from.unwrap_or(&0.0))),
    }
}

/// A number as a literal: whole ones as such.
#[allow(clippy::cast_possible_truncation)] // whole and small, by the test
fn number(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        Value::Int(n as i64)
    } else {
        Value::Float(n)
    }
}

/// The names of the summaries without how they are shown: what rows are put
/// in order and kept by.
fn summaries(values: &[PivotSummary]) -> Vec<String> {
    let plain = values.iter().map(|v| {
        label(&PivotSummary {
            show: None,
            ..v.clone()
        })
    });
    plain.collect()
}

/// The summary called `name`: its number, 1 for the first, and its name.
fn summary(name: &str, values: &[PivotSummary]) -> Result<(usize, String), String> {
    let names = summaries(values);
    let lower = name.trim().to_lowercase();
    let at = names.iter().position(|n| n.to_lowercase() == lower);
    if let Some(i) = at {
        return Ok((i + 1, names[i].clone()));
    }
    let mut once: Vec<String> = Vec::new();
    for n in names {
        if !once.contains(&n) {
            once.push(n);
        }
    }
    let here = once.join(", ");
    Err(format!(
        "No value called {}. Values here: {here}.",
        name.trim()
    ))
}

/// The order of a field's labels.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Order {
    pub field: ColumnName,
    /// The summary that they go by: 1 for the first; none for the labels.
    pub summary: Option<usize>,
    pub descending: bool,
    /// Written back.
    pub text: String,
}

/// Reads "Branch by Sum of Amount", "Branch by Sum of Amount, smallest
/// first" or "Month descending", for the fields in `rows` and `columns`.
pub(crate) fn read_order(
    text: &str,
    rows: &[ColumnName],
    columns: &[ColumnName],
    values: &[PivotSummary],
) -> Result<Order, String> {
    let whole = text.trim();
    let mut rest = whole;
    let mut last = None;
    for (words, descending) in [
        ("largest first", true),
        ("descending", true),
        ("smallest first", false),
        ("ascending", false),
    ] {
        let cut = rest.len().checked_sub(words.len());
        if let Some((head, tail)) = cut.and_then(|at| rest.split_at_checked(at))
            && tail.eq_ignore_ascii_case(words)
            && head.ends_with([' ', ','])
        {
            rest = head.trim_end().trim_end_matches(',').trim_end();
            last = Some(descending);
            break;
        }
    }
    let fields: Vec<Column> = rows
        .iter()
        .chain(columns)
        .map(|c| (c.clone(), Holds::Text))
        .collect();
    let named = fields
        .iter()
        .find(|(c, _)| c.as_str().to_lowercase() == rest.to_lowercase());
    if let Some((field, _)) = named {
        let descending = last.unwrap_or(false);
        let way = if descending {
            "descending"
        } else {
            "ascending"
        };
        return Ok(Order {
            field: field.clone(),
            summary: None,
            descending,
            text: format!("{field} {way}"),
        });
    }
    let Some(((field, _), by)) = starts(rest, &fields, " by ").into_iter().next() else {
        let names: Vec<&str> = fields.iter().map(|(c, _)| c.as_str()).collect();
        return Err(format!(
            "{whole} names no field of the pivot table to put in order. Write a field, \u{201c}by\u{201d} \
             and a value, as in \u{201c}{0} by {1}\u{201d}, or \u{201c}{0} descending\u{201d}. Fields here: {2}.",
            names.first().unwrap_or(&"Branch"),
            summaries(values).first().map_or("Count", String::as_str),
            names.join(", ")
        ));
    };
    let (n, name) = summary(by, values)?;
    if !rows.contains(&field) {
        return Err(format!(
            "{field} is in columns. Only a field in rows goes by a value; one in columns can be \
             \u{201c}{field} descending\u{201d}."
        ));
    }
    let descending = last.unwrap_or(true);
    let way = if descending { "" } else { ", smallest first" };
    Ok(Order {
        text: format!("{field} by {name}{way}"),
        field,
        summary: Some(n),
        descending,
    })
}

/// What a condition of a pivot table keeps.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Kept {
    pub what: KeptBy,
    /// Written back.
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum KeptBy {
    /// Labels of a row field, by one of the summaries (1 for the first).
    Summary {
        field: ColumnName,
        summary: usize,
        test: KeepTest,
    },
    /// Rows of the source, by what a column holds.
    Rows { column: ColumnName, test: RowTest },
}

/// A test of a column's value.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum RowTest {
    Is { op: CompareOp, value: Value },
    Between { from: Value, to: Value },
    Text { op: TextOp, not: bool, text: String },
}

/// The ways to write a condition, for a refusal.
const CONDITION_WAYS: &str = "\u{201c}Branch top 10 by Sum of Amount\u{201d}, \u{201c}Branch bottom \
    5 by Count\u{201d}, \u{201c}Branch where Sum of Amount > 1000\u{201d}, \u{201c}Branch contains \
    Dhaka\u{201d}, and with begins with, ends with, does not contain, =, <>, >, >=, <, <= or between \
    1 and 5";

const SIGNS: [(&str, CompareOp); 8] = [
    (">=", CompareOp::Ge),
    ("<=", CompareOp::Le),
    ("<>", CompareOp::Ne),
    ("!=", CompareOp::Ne),
    ("=", CompareOp::Eq),
    (">", CompareOp::Gt),
    ("<", CompareOp::Lt),
    ("is not ", CompareOp::Ne),
];

fn sign_of(op: CompareOp) -> &'static str {
    let found = SIGNS.iter().find(|(_, o)| *o == op);
    found.map_or("=", |(s, _)| s)
}

/// A sign and what follows it.
fn read_sign(text: &str) -> Option<(CompareOp, &str)> {
    let lower = text.to_lowercase();
    SIGNS
        .iter()
        .find(|(s, _)| lower.starts_with(s))
        .map(|(s, op)| (*op, text[s.len()..].trim()))
}

/// "between 1 and 5": the two parts.
fn read_between(text: &str) -> Option<(&str, &str)> {
    let rest = text
        .get(..8)
        .filter(|w| w.eq_ignore_ascii_case("between "))?;
    let rest = &text[rest.len()..];
    let at = rest.to_ascii_lowercase().find(" and ")?;
    Some((rest[..at].trim(), rest[at + 5..].trim()))
}

fn unquoted(text: &str) -> &str {
    let text = text.trim();
    for q in ['\'', '"'] {
        if let Some(t) = text.strip_prefix(q).and_then(|t| t.strip_suffix(q))
            && !t.is_empty()
        {
            return t;
        }
    }
    text
}

const TEXT_TESTS: [(&str, TextOp, bool); 8] = [
    ("does not contain ", TextOp::Contains, true),
    ("does not begin with ", TextOp::StartsWith, true),
    ("does not start with ", TextOp::StartsWith, true),
    ("does not end with ", TextOp::EndsWith, true),
    ("contains ", TextOp::Contains, false),
    ("begins with ", TextOp::StartsWith, false),
    ("starts with ", TextOp::StartsWith, false),
    ("ends with ", TextOp::EndsWith, false),
];

/// The grouping that a condition names but the pivot table may not have:
/// "Date by year" of "Date by year >= 2024".
pub(crate) fn grouping_in(text: &str, columns: &[Column]) -> Result<Option<Grouping>, String> {
    let text = text.trim();
    let lower = text.to_lowercase();
    let signs = SIGNS.iter().map(|(s, _)| *s);
    let words = TEXT_TESTS.iter().map(|(w, ..)| *w);
    let ends = signs
        .chain(words)
        .chain(["top ", "bottom ", "where ", "between "])
        .filter_map(|w| lower.find(&format!(" {w}")))
        .min();
    match ends {
        Some(at) if text.is_char_boundary(at) => Grouping::read(&text[..at], columns),
        _ => Ok(None),
    }
}

/// Reads a condition; `columns` are all those that can be named, `rows` the
/// fields in rows.
pub(crate) fn read_condition(
    text: &str,
    columns: &[Column],
    rows: &[ColumnName],
    values: &[PivotSummary],
) -> Result<Kept, String> {
    let text = text.trim();
    let refuse = || format!("{text} is no condition here. Ways: {CONDITION_WAYS}.");
    let found = starts(text, columns, " ");
    if found.is_empty() {
        let names: Vec<&str> = columns.iter().map(|(c, _)| c.as_str()).collect();
        return Err(format!(
            "{text} starts with no column. Columns here: {}. Ways: {CONDITION_WAYS}.",
            names.join(", ")
        ));
    }
    // A column can be called "Branch" and another "Branch where": the first
    // that reads on is meant.
    let mut said = None;
    for ((column, holds), rest) in found {
        match read_test(&column, holds, rest, rows, values) {
            Ok(Some(kept)) => return Ok(kept),
            Ok(None) => {}
            Err(e) => said = said.or(Some(e)),
        }
    }
    Err(said.unwrap_or_else(refuse))
}

/// What follows the column of a condition; `None` when it is no test.
fn read_test(
    column: &ColumnName,
    holds: Holds,
    rest: &str,
    rows: &[ColumnName],
    values: &[PivotSummary],
) -> Result<Option<Kept>, String> {
    let lower = rest.to_lowercase();
    let in_rows = || {
        if rows.contains(column) {
            return Ok(());
        }
        let names: Vec<&str> = rows.iter().map(ColumnName::as_str).collect();
        Err(format!(
            "Only the labels of a field in rows are kept by a value, and {column} isn't in rows. \
             In rows: {}.",
            if names.is_empty() {
                "none".to_owned()
            } else {
                names.join(", ")
            }
        ))
    };
    for (word, few) in [
        ("top ", KeepTest::Top as fn(u32) -> KeepTest),
        ("bottom ", KeepTest::Bottom),
    ] {
        if !lower.starts_with(word) {
            continue;
        }
        let after = &rest[word.len()..];
        let (count, by) = match after.to_ascii_lowercase().find(" by ") {
            Some(at) => (&after[..at], Some(&after[at + 4..])),
            None => (after, None),
        };
        let count = count.trim().parse::<u32>().ok();
        let Some(count) = count.filter(|n| (1..=MAX_TOP).contains(n)) else {
            return Err(format!(
                "{column} {rest}: give how many to keep, from 1 to {MAX_TOP}, as in \u{201c}{column} \
                 {word}10\u{201d}."
            ));
        };
        in_rows()?;
        let names = summaries(values);
        let (n, name) = match by {
            Some(by) => summary(by, values)?,
            None if names.len() == 1 => (1, names[0].clone()),
            None => {
                return Err(format!(
                    "{column} {rest}: by which value? Values here: {}.",
                    names.join(", ")
                ));
            }
        };
        return Ok(Some(Kept {
            text: format!("{column} {word}{count} by {name}"),
            what: KeptBy::Summary {
                field: column.clone(),
                summary: n,
                test: few(count),
            },
        }));
    }
    if lower.starts_with("where ") {
        return where_test(column, rest[6..].trim(), values, in_rows).map(Some);
    }
    for (words, op, not) in TEXT_TESTS {
        if lower.starts_with(words) {
            let t = unquoted(&rest[words.len()..]);
            let words = match op {
                TextOp::StartsWith if not => "does not begin with ",
                TextOp::StartsWith => "begins with ",
                _ => words,
            };
            return Ok(Some(Kept {
                text: format!("{column} {words}{t}"),
                what: KeptBy::Rows {
                    column: column.clone(),
                    test: RowTest::Text {
                        op,
                        not,
                        text: t.to_owned(),
                    },
                },
            }));
        }
    }
    let value = |t: &str| -> Result<Value, String> {
        let t = unquoted(t);
        if t.is_empty() {
            return Err(format!("{column} {rest}: give a value to compare with."));
        }
        match holds {
            Holds::Numbers => read_number(t).map(number).ok_or_else(|| {
                format!("{column} holds numbers, and {t} is none. Write it as 1000 or 1,000.")
            }),
            Holds::Dates if is_iso_date(t) => Ok(Value::Date(DateValue { date: t.to_owned() })),
            Holds::Dates => Err(format!(
                "{column} holds dates, and {t} is none. Write it as 2026-01-31."
            )),
            Holds::Text => Ok(Value::Text(t.to_owned())),
        }
    };
    // By the alphabet, Feb would come before Jan.
    let by_size = |v: &Value| match v {
        Value::Text(t)
            if month_place(t).is_some() || range_start(t).is_some_and(|_| t.contains(" to ")) =>
        {
            Err(format!(
                "{column} holds text, which only goes by the alphabet, so {rest} would keep the wrong \
                 ones. Put {column} in filters with the labels to keep, or compare the column that it \
                 is made from."
            ))
        }
        _ => Ok(()),
    };
    if let Some((from, to)) = read_between(rest) {
        let (from, to) = (value(from)?, value(to)?);
        by_size(&from)?;
        by_size(&to)?;
        return Ok(Some(Kept {
            text: format!("{column} between {} and {}", shown(&from), shown(&to)),
            what: KeptBy::Rows {
                column: column.clone(),
                test: RowTest::Between { from, to },
            },
        }));
    }
    let Some((op, t)) = read_sign(rest) else {
        return Ok(None);
    };
    let v = value(t)?;
    if !matches!(op, CompareOp::Eq | CompareOp::Ne) {
        by_size(&v)?;
    }
    Ok(Some(Kept {
        text: format!("{column} {} {}", sign_of(op), shown(&v)),
        what: KeptBy::Rows {
            column: column.clone(),
            test: RowTest::Is { op, value: v },
        },
    }))
}

/// "Sum of Amount > 1000", after "where".
fn where_test(
    column: &ColumnName,
    rest: &str,
    values: &[PivotSummary],
    in_rows: impl Fn() -> Result<(), String>,
) -> Result<Kept, String> {
    let lower = rest.to_lowercase();
    let names = summaries(values);
    let mut fits: Vec<(usize, &String)> = names
        .iter()
        .enumerate()
        .filter(|(_, n)| lower.starts_with(&n.to_lowercase()))
        .collect();
    fits.sort_by_key(|(_, n)| std::cmp::Reverse(n.len()));
    let Some((i, name)) = fits.first() else {
        // The name ends where the test begins.
        let signs = SIGNS.iter().map(|(s, _)| *s).chain(["between "]);
        let end = signs.filter_map(|s| lower.find(s)).min();
        let asked = end.and_then(|e| rest.get(..e)).unwrap_or(rest);
        let said = summary(asked, values).err();
        return Err(said.unwrap_or_else(|| format!("{column} where {rest}: give a test.")));
    };
    in_rows()?;
    let test = rest.get(name.len()..).unwrap_or("").trim();
    let number = |t: &str| {
        read_number(unquoted(t)).ok_or_else(|| {
            format!("{column} where {rest}: {t} is no number. Write it as 1000 or 1,000.")
        })
    };
    let (test, words) = if let Some((from, to)) = read_between(test) {
        let (from, to) = (number(from)?, number(to)?);
        if from > to {
            return Err(format!(
                "{column} where {rest}: between goes from the smaller number to the larger."
            ));
        }
        (
            KeepTest::Between { from, to },
            format!("between {from} and {to}"),
        )
    } else if let Some((op, t)) = read_sign(test) {
        let value = number(t)?;
        (
            KeepTest::Is { op, value },
            format!("{} {value}", sign_of(op)),
        )
    } else {
        return Err(format!(
            "{column} where {rest}: compare it with a number, as in \u{201c}{column} where {name} > \
             1000\u{201d} or \u{201c}between 1000 and 5000\u{201d}."
        ));
    };
    Ok(Kept {
        text: format!("{column} where {name} {words}"),
        what: KeptBy::Summary {
            field: column.clone(),
            summary: i + 1,
            test,
        },
    })
}

fn shown(v: &Value) -> String {
    docugrid_pipeline::value_text(v)
}

/// The step that keeps the rows of a test.
pub(crate) fn row_step(column: &ColumnName, holds: Holds, test: &RowTest) -> Step {
    let left = || match holds {
        // A date with a time is of its day.
        Holds::Dates => Expr::Call {
            function: Function::ToDate,
            args: vec![column_expr(column)],
        },
        _ => column_expr(column),
    };
    let compare = |op, value: &Value| Condition::Compare {
        left: left(),
        op,
        right: Expr::Literal {
            value: value.clone(),
        },
    };
    let empty = |null| Condition::IsNull {
        expr: column_expr(column),
        null,
    };
    let condition = match test {
        // An empty cell isn't the value either.
        RowTest::Is {
            op: CompareOp::Ne,
            value,
        } => Condition::Any {
            conditions: vec![compare(CompareOp::Ne, value), empty(true)],
        },
        RowTest::Is { op, value } => compare(*op, value),
        RowTest::Between { from, to } => Condition::All {
            conditions: vec![compare(CompareOp::Ge, from), compare(CompareOp::Le, to)],
        },
        RowTest::Text { op, not, text } => {
            let has = Condition::Text {
                expr: column_expr(column),
                op: *op,
                text: text.clone(),
                case_sensitive: false,
            };
            if *not {
                Condition::Not {
                    condition: Box::new(Condition::All {
                        conditions: vec![empty(false), has],
                    }),
                }
            } else {
                has
            }
        }
    };
    Step::Filter { condition }
}

/// Whether a cell passes a test: what [`row_step`] keeps.
#[allow(clippy::cast_precision_loss)]
pub(crate) fn passes(cell: &CalcValue, test: &RowTest) -> bool {
    let text = match cell {
        CalcValue::Number(n) => n.to_string(),
        CalcValue::Text(t) => t.clone(),
        CalcValue::Bool(b) => b.to_string(),
        CalcValue::Empty | CalcValue::Error(_) => String::new(),
    };
    let order = |v: &Value| match (v, cell) {
        _ if text.is_empty() => None,
        (Value::Int(n), CalcValue::Number(x)) => x.partial_cmp(&(*n as f64)),
        (Value::Float(n), CalcValue::Number(x)) => x.partial_cmp(n),
        (Value::Date(d), _) => Some(text.get(..10).unwrap_or(&text).cmp(&d.date)),
        (v, _) => Some(text.cmp(&shown(v))),
    };
    match test {
        RowTest::Is { op, value } => {
            let o = order(value);
            match op {
                CompareOp::Ne => o.is_none_or(std::cmp::Ordering::is_ne),
                CompareOp::Eq => o.is_some_and(std::cmp::Ordering::is_eq),
                CompareOp::Lt => o.is_some_and(std::cmp::Ordering::is_lt),
                CompareOp::Le => o.is_some_and(std::cmp::Ordering::is_le),
                CompareOp::Gt => o.is_some_and(std::cmp::Ordering::is_gt),
                CompareOp::Ge => o.is_some_and(std::cmp::Ordering::is_ge),
            }
        }
        RowTest::Between { from, to } => {
            order(from).is_some_and(std::cmp::Ordering::is_ge)
                && order(to).is_some_and(std::cmp::Ordering::is_le)
        }
        RowTest::Text { op, not, text: t } => {
            let (text, t) = (text.to_lowercase(), t.to_lowercase());
            let has = !text.is_empty()
                && match op {
                    TextOp::StartsWith => text.starts_with(&t),
                    TextOp::EndsWith => text.ends_with(&t),
                    _ => text.contains(&t),
                };
            has != *not
        }
    }
}

/// Whether a label's summary passes a test that compares it with a number.
pub(crate) fn summary_passes(x: Option<f64>, test: &KeepTest) -> bool {
    let Some(x) = x else { return false };
    match test {
        KeepTest::Is { op, value } => {
            let o = x.total_cmp(value);
            match op {
                CompareOp::Eq => o.is_eq(),
                CompareOp::Ne => o.is_ne(),
                CompareOp::Lt => o.is_lt(),
                CompareOp::Le => o.is_le(),
                CompareOp::Gt => o.is_gt(),
                CompareOp::Ge => o.is_ge(),
            }
        }
        KeepTest::Between { from, to } => x >= *from && x <= *to,
        KeepTest::Top(_) | KeepTest::Bottom(_) => false,
    }
}

/// Whether all labels (there is one at least) are names of months.
pub(crate) fn are_months<'a>(labels: impl IntoIterator<Item = &'a str>) -> bool {
    let mut any = false;
    labels.into_iter().filter(|l| !l.is_empty()).all(|l| {
        any = true;
        month_place(l).is_some()
    }) && any
}

/// Compares two labels as `by` has it; those that it doesn't know come last.
pub(crate) fn compare_labels(
    a: &str,
    b: &str,
    by: OrderBy,
    descending: bool,
) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let turned = |o: Ordering| if descending { o.reverse() } else { o };
    let placed = |a: Option<f64>, b: Option<f64>| match (a, b) {
        (Some(a), Some(b)) => turned(a.total_cmp(&b)),
        (a, b) => b.is_some().cmp(&a.is_some()),
    };
    #[allow(clippy::cast_precision_loss)]
    let month = |l: &str| month_place(l).map(|n| n as f64);
    let first = match by {
        OrderBy::Calendar => placed(month(a), month(b)),
        OrderBy::Ranges => placed(range_start(a), range_start(b)),
        OrderBy::Label | OrderBy::Summary(_) => match (a.parse::<f64>(), b.parse::<f64>()) {
            (Ok(a), Ok(b)) => turned(a.total_cmp(&b)),
            _ => Ordering::Equal,
        },
    };
    first.then_with(|| turned(a.cmp(b)))
}

#[cfg(test)]
#[path = "pivot_arrange_tests.rs"]
mod tests;
