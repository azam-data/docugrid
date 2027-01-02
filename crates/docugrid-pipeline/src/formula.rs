//! Calculated fields of a Group or Pivot step: `Profit = Sales - Cost`.
//!
//! As in Excel, a column in such a formula stands for its **sum** over the
//! rows of a cell, and the formula is worked out from those sums. So a margin
//! in a total row is the whole profit by the whole sales, never a sum or an
//! average of the margins above it. The formula is an [`Expr`] of few kinds,
//! made by the same reader as the Steps Editor's: no text in it ever reaches
//! the SQL.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::PipelineError;
use crate::ast::{BinaryOp, CompareOp, Condition, Expr, Function, Limits, Value, step_err};
use crate::names::{ColumnName, quote_ident};
use crate::steptext;

/// Longest formula, in characters.
pub const MAX_FORMULA_CHARS: usize = 1_000;

/// What a formula can hold, for a refusal.
const CAN_HOLD: &str = "A formula here can use + - * / and brackets, numbers, and ABS, ROUND, \
    FLOOR, CEIL, COALESCE and IF.";

/// A calculated field of a step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Calculated {
    /// Its name, which the summaries of the step call it by.
    pub name: ColumnName,
    /// Its formula, where a column stands for its sum.
    pub expr: Expr,
}

impl Calculated {
    /// Checks that the formula works with sums and numbers only.
    ///
    /// # Errors
    /// What it can't hold, in plain words.
    pub fn validate(&self, limits: &Limits) -> Result<(), PipelineError> {
        self.expr.validate(limits)?;
        check(&self.expr).map_err(|e| step_err(format!("{}: {e}", self.name)))?;
        if self.columns().is_empty() {
            return Err(step_err(format!(
                "{}: name at least one column in the formula",
                self.name
            )));
        }
        Ok(())
    }

    /// The columns that it sums up, each once.
    #[must_use]
    pub fn columns(&self) -> Vec<&ColumnName> {
        let mut out = Vec::new();
        each_column(&self.expr, &mut |c| {
            if !out.contains(&c) {
                out.push(c);
            }
        });
        out
    }

    /// Whether its values for the parts add up to that for the whole: true of
    /// Sales - Cost and Sales * 0.15, not of Cost / Sales or Sales + 100.
    #[must_use]
    pub fn adds_up(&self) -> bool {
        adds_up(&self.expr)
    }

    /// Its value for these sums; none where there is nothing to sum up in any
    /// of its columns, or where it divides by 0. The same as the data
    /// engine's (`Compiler::summary`).
    #[must_use]
    pub fn value(&self, sum: impl Fn(&ColumnName) -> Option<f64>) -> Option<f64> {
        let sums: BTreeMap<&ColumnName, Option<f64>> =
            self.columns().into_iter().map(|c| (c, sum(c))).collect();
        if sums.values().all(Option::is_none) {
            return None;
        }
        value(&self.expr, &|c| {
            sums.get(c).copied().flatten().unwrap_or(0.0)
        })
    }

    /// The same field with the fields of `others` that it names replaced by
    /// their formulas: Margin = Profit / Sales by (Sales - Cost) / Sales.
    #[must_use]
    pub fn with(mut self, others: &[Self]) -> Self {
        put_in(&mut self.expr, others);
        self
    }
}

fn each_column<'a>(e: &'a Expr, f: &mut impl FnMut(&'a ColumnName)) {
    match e {
        Expr::Column { name } => f(name),
        Expr::Literal { .. } | Expr::Setting { .. } => {}
        Expr::Binary { left, right, .. } => {
            each_column(left, f);
            each_column(right, f);
        }
        Expr::Negate { expr } => each_column(expr, f),
        Expr::Call { args, .. } => args.iter().for_each(|a| each_column(a, f)),
        Expr::Case { when, otherwise } => {
            for b in when {
                columns_tested(&b.condition, f);
                each_column(&b.then, f);
            }
            if let Some(e) = otherwise {
                each_column(e, f);
            }
        }
    }
}

fn columns_tested<'a>(c: &'a Condition, f: &mut impl FnMut(&'a ColumnName)) {
    match c {
        Condition::All { conditions } | Condition::Any { conditions } => {
            conditions.iter().for_each(|c| columns_tested(c, f));
        }
        Condition::Not { condition } => columns_tested(condition, f),
        Condition::Compare { left, right, .. } => {
            each_column(left, f);
            each_column(right, f);
        }
        Condition::IsNull { expr, .. }
        | Condition::In { expr, .. }
        | Condition::Text { expr, .. } => each_column(expr, f),
    }
}

fn put_in(e: &mut Expr, others: &[Calculated]) {
    e.each_expr(&mut |e| {
        if let Expr::Column { name } = e
            && let Some(other) = others.iter().find(|o| o.name == *name)
        {
            *e = other.expr.clone();
        }
    });
}

fn is_number(v: &Value) -> bool {
    matches!(v, Value::Int(_) | Value::Float(_) | Value::Null(()))
}

fn check(e: &Expr) -> Result<(), String> {
    match e {
        Expr::Column { .. } => Ok(()),
        Expr::Literal { value } if is_number(value) => Ok(()),
        Expr::Literal { .. } => Err(format!("it works with numbers only. {CAN_HOLD}")),
        Expr::Setting { .. } => Err(format!("it can't read a setting. {CAN_HOLD}")),
        Expr::Binary { left, right, .. } => check(left).and_then(|()| check(right)),
        Expr::Negate { expr } => check(expr),
        Expr::Call { function, args } => {
            let known = matches!(
                function,
                Function::Abs
                    | Function::Round
                    | Function::Floor
                    | Function::Ceil
                    | Function::Coalesce
            );
            if !known {
                return Err(CAN_HOLD.to_owned());
            }
            args.iter().try_for_each(check)
        }
        Expr::Case { when, otherwise } => {
            for b in when {
                check_test(&b.condition)?;
                check(&b.then)?;
            }
            otherwise.as_deref().map_or(Ok(()), check)
        }
    }
}

fn check_test(c: &Condition) -> Result<(), String> {
    match c {
        Condition::All { conditions } | Condition::Any { conditions } => {
            conditions.iter().try_for_each(check_test)
        }
        Condition::Not { condition } => check_test(condition),
        Condition::Compare { left, right, .. } => check(left).and_then(|()| check(right)),
        Condition::IsNull { expr, .. } => check(expr),
        Condition::In { .. } | Condition::Text { .. } => {
            Err("a test in IF compares numbers, as in Sales > 0".to_owned())
        }
    }
}

fn is_constant(e: &Expr) -> bool {
    let mut any = false;
    each_column(e, &mut |_| any = true);
    !any
}

fn adds_up(e: &Expr) -> bool {
    match e {
        Expr::Column { .. } => true,
        Expr::Negate { expr } => adds_up(expr),
        Expr::Binary { op, left, right } => match op {
            BinaryOp::Add | BinaryOp::Sub => adds_up(left) && adds_up(right),
            BinaryOp::Mul => {
                adds_up(left) && is_constant(right) || is_constant(left) && adds_up(right)
            }
            BinaryOp::Div => adds_up(left) && is_constant(right),
        },
        _ => false,
    }
}

type Sums<'a> = dyn Fn(&ColumnName) -> f64 + 'a;

#[allow(clippy::cast_precision_loss)] // as the engine, which is given DOUBLE
fn value(e: &Expr, sum: &Sums<'_>) -> Option<f64> {
    Some(match e {
        Expr::Column { name } => sum(name),
        Expr::Literal {
            value: Value::Int(n),
        } => *n as f64,
        Expr::Literal {
            value: Value::Float(n),
        } => *n,
        Expr::Literal { .. } | Expr::Setting { .. } => return None,
        Expr::Binary { op, left, right } => {
            let (l, r) = (value(left, sum)?, value(right, sum)?);
            match op {
                BinaryOp::Add => l + r,
                BinaryOp::Sub => l - r,
                BinaryOp::Mul => l * r,
                BinaryOp::Div if r == 0.0 => return None,
                BinaryOp::Div => l / r,
            }
        }
        Expr::Negate { expr } => -value(expr, sum)?,
        Expr::Call { function, args } => match function {
            Function::Coalesce => return args.iter().find_map(|a| value(a, sum)),
            Function::Round => {
                let digits = match args.get(1) {
                    Some(Expr::Literal {
                        value: Value::Int(d @ 0..=12),
                    }) => i32::try_from(*d).ok()?,
                    _ => return None,
                };
                let by = 10f64.powi(digits);
                (value(args.first()?, sum)? * by).round() / by
            }
            f => {
                let x = value(args.first()?, sum)?;
                match f {
                    Function::Abs => x.abs(),
                    Function::Floor => x.floor(),
                    Function::Ceil => x.ceil(),
                    _ => return None,
                }
            }
        },
        Expr::Case { when, otherwise } => {
            let first = when.iter().find(|b| holds(&b.condition, sum) == Some(true));
            let then = first.map(|b| &b.then).or(otherwise.as_deref());
            return then.and_then(|e| value(e, sum));
        }
    })
}

/// Whether a test holds; none where it compares an empty value, as in SQL.
fn holds(c: &Condition, sum: &Sums<'_>) -> Option<bool> {
    // One `stop` settles it; else an unknown makes it unknown.
    let all_or = |conditions: &[Condition], stop: bool| {
        let each: Vec<Option<bool>> = conditions.iter().map(|c| holds(c, sum)).collect();
        if each.contains(&Some(stop)) {
            Some(stop)
        } else if each.contains(&None) {
            None
        } else {
            Some(!stop)
        }
    };
    match c {
        Condition::All { conditions } => all_or(conditions, false),
        Condition::Any { conditions } => all_or(conditions, true),
        Condition::Not { condition } => holds(condition, sum).map(|b| !b),
        Condition::Compare { left, op, right } => {
            let by = value(left, sum)?.partial_cmp(&value(right, sum)?)?;
            Some(match op {
                CompareOp::Eq => by.is_eq(),
                CompareOp::Ne => by.is_ne(),
                CompareOp::Lt => by.is_lt(),
                CompareOp::Le => by.is_le(),
                CompareOp::Gt => by.is_gt(),
                CompareOp::Ge => by.is_ge(),
            })
        }
        Condition::IsNull { expr, null } => Some(value(expr, sum).is_none() == *null),
        Condition::In { .. } | Condition::Text { .. } => None,
    }
}

/// Words of a formula that are no column unless they stand in brackets or
/// quotes.
const WORDS: [&str; 12] = [
    "CASE", "WHEN", "THEN", "ELSE", "END", "AND", "OR", "NOT", "IS", "NULL", "IN", "BETWEEN",
];

/// Summaries that a formula can't hold: it is worked out from sums.
const OTHER_SUMMARIES: [&str; 8] = [
    "AVERAGE", "AVG", "COUNT", "COUNTA", "MIN", "MAX", "MEDIAN", "PRODUCT",
];

/// Reads a calculated field as people write it: "Profit = Sales - Cost". The
/// names in `columns` can stand as they are, spaces and all, or in
/// `[brackets]` or quotes; capitals make no difference. SUM(Sales) is the same
/// as Sales. A name that is no column stays as it is written: the caller
/// knows which there are.
///
/// # Errors
/// What can't be read, in plain words.
pub fn read_calculated(text: &str, columns: &[String]) -> Result<Calculated, String> {
    let example = "as in \u{201c}Profit = Sales - Cost\u{201d}";
    if text.chars().count() > MAX_FORMULA_CHARS {
        return Err(format!(
            "A calculated field has at most {MAX_FORMULA_CHARS} characters."
        ));
    }
    let (name, formula) = split_name(text);
    let Some(formula) = formula.map(str::trim).filter(|f| !f.is_empty()) else {
        return Err(format!(
            "{}: write a name, = and a formula, {example}.",
            text.trim()
        ));
    };
    if name.is_empty() {
        return Err(format!("{formula}: give it a name first, {example}."));
    }
    let name = ColumnName::new(name).map_err(|e| e.to_string())?;
    let refuse = |e: String| format!("{name}: {e}");
    let quoted = quote_columns(formula, columns).map_err(refuse)?;
    let expr = steptext::expr_from_text(&quoted).map_err(|e| {
        let e = if e.contains("functions steps can use") || e.contains("as a whole new column") {
            CAN_HOLD.to_owned()
        } else {
            format!("the formula {formula} can't be read: {e}")
        };
        refuse(e)
    })?;
    check(&expr).map_err(refuse)?;
    Ok(Calculated { name, expr })
}

/// The name before the first `=`, without the brackets or quotes around it,
/// and what comes after.
#[must_use]
pub fn split_name(text: &str) -> (&str, Option<&str>) {
    let (name, formula) = match text.split_once('=') {
        Some((name, formula)) => (name, Some(formula)),
        None => (text, None),
    };
    let name = name.trim();
    let bare = [('[', ']'), ('"', '"'), ('\'', '\'')]
        .iter()
        .find_map(|(a, b)| name.strip_prefix(*a)?.strip_suffix(*b));
    (bare.map_or(name, str::trim), formula)
}

fn same(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase())
}

fn in_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The longest of `columns` that stands at the start of `rest` as a whole
/// name, and how many characters it takes.
fn column_at<'a>(rest: &[char], columns: &'a [String]) -> Option<(&'a str, usize)> {
    let fits = |name: &&String| {
        let chars: Vec<char> = name.chars().collect();
        let n = chars.len();
        let number = name.parse::<f64>().is_ok();
        let word = WORDS.iter().any(|w| w.eq_ignore_ascii_case(name));
        let ends = !(chars.last().copied().is_some_and(in_word)
            && rest.get(n).copied().is_some_and(in_word));
        !number
            && !word
            && ends
            && rest.len() >= n
            && chars.iter().zip(rest).all(|(a, b)| same(*a, *b))
    };
    let found = columns.iter().filter(fits);
    let longest = found.max_by_key(|name| name.chars().count())?;
    Some((longest, longest.chars().count()))
}

/// The formula with each column in double quotes, as the step reader has it.
fn quote_columns(formula: &str, columns: &[String]) -> Result<String, String> {
    let chars: Vec<char> = formula.chars().collect();
    let mut out = String::new();
    let mut at = 0;
    let skip_spaces = |mut at: usize| {
        while chars.get(at).is_some_and(|c| c.is_whitespace()) {
            at += 1;
        }
        at
    };
    while let Some(&c) = chars.get(at) {
        let close = match c {
            '[' => Some(']'),
            '"' | '\'' => Some(c),
            _ => None,
        };
        if let Some(close) = close {
            let Some(len) = chars[at + 1..].iter().position(|x| *x == close) else {
                return Err(format!("{c} has no {close} after it"));
            };
            let name: String = chars[at + 1..at + 1 + len].iter().collect();
            let name = name.trim();
            let known = columns
                .iter()
                .find(|c| c.to_lowercase() == name.to_lowercase());
            out.push_str(&quote_ident(known.map_or(name, String::as_str)));
            at += len + 2;
            continue;
        }
        if let Some((name, len)) = column_at(&chars[at..], columns) {
            // A function called as a column is.
            let called = chars.get(skip_spaces(at + len)) == Some(&'(')
                && name.chars().all(|c| c.is_ascii_alphabetic());
            if !called {
                out.push_str(&quote_ident(name));
                at += len;
                continue;
            }
        }
        // To the reader these start a note, which would drop the rest.
        if matches!((c, chars.get(at + 1)), ('-', Some('-')) | ('/', Some('*'))) {
            let next = chars[at + 1];
            return Err(format!("write one sign between two names, not {c}{next}"));
        }
        if !in_word(c) {
            out.push(c);
            at += 1;
            continue;
        }
        let end = chars[at..]
            .iter()
            .position(|c| !in_word(*c))
            .map_or(chars.len(), |n| at + n);
        let word: String = chars[at..end].iter().collect();
        let upper = word.to_uppercase();
        let open = skip_spaces(end);
        if chars.get(open) == Some(&'(') {
            if upper == "SUM" {
                let (name, next) = summed(&chars, open + 1, columns)?;
                out.push_str(&quote_ident(&name));
                at = next;
                continue;
            }
            if OTHER_SUMMARIES.contains(&upper.as_str()) {
                return Err(format!(
                    "it is worked out from the sums of its columns, so {upper} can't be in it. \
                     {CAN_HOLD}"
                ));
            }
        }
        // `__` and letters of any language: a name of no column here.
        let plain = word.is_ascii() || word.starts_with(|c: char| c.is_ascii_digit());
        out.push_str(&if plain { word } else { quote_ident(&word) });
        at = end;
    }
    Ok(out)
}

/// The one column inside SUM( ), and where the text goes on after it.
fn summed(chars: &[char], from: usize, columns: &[String]) -> Result<(String, usize), String> {
    let inside = chars[from..].iter().position(|c| *c == ')');
    let Some(len) = inside else {
        return Err("SUM( has no ) after it".into());
    };
    let text: String = chars[from..from + len].iter().collect();
    let bare = split_name(text.trim()).0.to_lowercase();
    let found = columns.iter().find(|c| c.to_lowercase() == bare);
    if let Some(name) = found {
        return Ok((name.clone(), from + len + 1));
    }
    if !bare.is_empty() && bare.chars().all(|c| in_word(c) || c == ' ') {
        return Ok((text.trim().to_owned(), from + len + 1));
    }
    Err(format!(
        "SUM({text}): SUM takes one column here, because the formula is worked out from the sums. \
         Work out {text} for each row with a calculated column in the table's steps"
    ))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn columns() -> Vec<String> {
        [
            "Sales",
            "Cost",
            "Net Sales",
            "Rate (%)",
            "2024",
            "বিক্রয়",
            "Round",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn read(text: &str) -> Result<Calculated, String> {
        read_calculated(text, &columns())
    }

    /// Its value for Sales 200, Cost 50, Net Sales 150 and nothing else.
    fn of(text: &str) -> Option<f64> {
        let sums = |c: &ColumnName| match c.as_str() {
            "Sales" => Some(200.0),
            "Cost" => Some(50.0),
            "Net Sales" => Some(150.0),
            _ => None,
        };
        read(text).unwrap().value(sums)
    }

    #[test]
    fn a_formula_is_read_as_people_write_it() {
        for (text, value) in [
            ("Profit = Sales - Cost", Some(150.0)),
            ("Profit = sales - COST", Some(150.0)),
            ("Margin = (Sales - Cost) / Sales", Some(0.75)),
            ("P = Net Sales - Cost", Some(100.0)),
            ("P = [Net Sales] - 'Cost'", Some(100.0)),
            ("P = \"Net Sales\"*2", Some(300.0)),
            ("P = SUM(Sales) - sum( net sales )", Some(50.0)),
            ("P = Sales * 2024", Some(404_800.0)),
            ("P = Sales / (Cost - 50)", None),
            ("P = ROUND(Cost / Sales, 1)", Some(0.3)),
            ("P = IF(Sales > 100, 1, 0)", Some(1.0)),
            ("P = IF(Sales > 100 AND Cost > 100, 1)", None),
            ("P = CASE WHEN NOT Sales > 100 THEN 1 ELSE 2 END", Some(2.0)),
            ("P = -Cost + ABS(-3) + FLOOR(1.5) + CEIL(1.5)", Some(-44.0)),
            ("P = COALESCE(Sales / 0, 7)", Some(7.0)),
            ("P = Sales + বিক্রয়", Some(200.0)),
            ("P = Rate (%) * 2", None),
            ("P = Round(Sales / 3, 0) + [Round]", Some(67.0)),
        ] {
            assert_eq!(of(text), value, "{text}");
        }
        assert_eq!(
            read("[Gross margin] = Sales").unwrap().name.as_str(),
            "Gross margin"
        );
    }

    #[test]
    fn what_is_no_formula_of_sums_is_refused() {
        for (text, said) in [
            ("Sales - Cost", "write a name, = and a formula"),
            ("= Sales - Cost", "give it a name first"),
            ("P =", "write a name, = and a formula"),
            ("P = Sales -", "can't be read"),
            ("P = Sales Cost", "can't be read"),
            ("P = Sales ^ 2", "can't be read"),
            ("P = AVERAGE(Sales)", "AVERAGE can't be in it"),
            ("P = SUM(Sales * Cost)", "SUM takes one column"),
            ("P = UPPER(Sales)", "ABS, ROUND"),
            ("P = read_csv('x')", "ABS, ROUND"),
            ("P = (SELECT 1)", "can't be read"),
            ("P = Sales; DROP TABLE x", "can't be read"),
            ("P = Sales -- Cost", "write one sign"),
            ("P = SETTING('Rate') * Sales", "can't be read"),
            ("P = TRUE", "numbers only"),
            ("P = [Sales", "has no ]"),
            ("P = IF(Sales IN (1, 2), 1)", "compares numbers"),
        ] {
            match read(text) {
                Err(e) => assert!(e.contains(said), "{text}: {e}"),
                Ok(c) => panic!("{text} was read as {c:?}"),
            }
        }
        // A constant is read, and refused as a field of a step.
        let constant = read("P = 1 + 1").unwrap();
        assert!(constant.validate(&Limits::default()).is_err());
    }

    #[test]
    fn what_adds_up_is_known() {
        for (text, adds) in [
            ("P = Sales - Cost", true),
            ("P = -(Sales - Cost) * 0.15 / 2", true),
            ("P = 2 * Sales", true),
            ("P = Cost / Sales", false),
            ("P = Sales * Cost", false),
            ("P = Sales + 100", false),
            ("P = ABS(Sales)", false),
        ] {
            assert_eq!(read(text).unwrap().adds_up(), adds, "{text}");
        }
    }

    #[test]
    fn a_field_can_name_another() {
        let profit = read("Profit = Sales - Cost").unwrap();
        let margin = read("Margin = Profit / Sales").unwrap().with(&[profit]);
        let names: Vec<&str> = margin.columns().iter().map(|c| c.as_str()).collect();
        assert_eq!(names, ["Sales", "Cost"]);
        assert!(margin.validate(&Limits::default()).is_ok());
    }
}
