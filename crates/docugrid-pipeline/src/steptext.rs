//! The Steps Editor's text form of Applied Steps (part 4b-7b).
//!
//! Every step ends with `;` and may run over several lines, for example
//!
//! ```text
//! FILTER Amount > 100 AND Branch IN ('Dhaka', 'Khulna');
//! ADD COLUMN Tax = Amount * 0.15;
//! GROUP BY Branch:
//!     SUM(Amount) AS Total,
//!     COUNT(*) AS Rows;
//! -- SORT BY Total DESC;
//! ```
//!
//! A step whose lines all start with `--` is switched off; `--` later in a
//! line starts a note. Blank lines are ignored, and the last step may leave
//! out its `;`. [`steps_to_text`] writes the steps tidily (a long step over
//! several lines) and [`steps_from_text`] reads them back. Reading never
//! produces SQL: each step becomes one typed [`Step`], the same AST the
//! step forms make, and is checked with the same rules and limits. Only the
//! functions in [`Function`] can be called; any other SQL (sub-queries,
//! `LIKE`, casts, other functions) is refused with the line number, and
//! nothing is changed.

use std::fmt::Write as _;

use sqlparser::ast::{
    self as sql, BinaryOperator, CeilFloorKind, DataType, DateTimeField, FunctionArg,
    FunctionArgExpr, FunctionArguments, ObjectNamePart, OrderBySort, UnaryOperator, WindowType,
};
use sqlparser::dialect::DuckDbDialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::Token;

use crate::arrange::{Arrange, FieldOrder, KeepItems, KeepTest, OrderBy};
use crate::ast::{
    Aggregate, AggregateColumn, BinaryOp, CaseBranch, CompareOp, Condition, DateValue, Expr,
    Function, GroupTotals, Hop, Input, JoinColumn, JoinKey, JoinKind, Limits, PivotMeasure,
    PivotValue, RelatedColumn, Rename, ShowAs, SortKey, Step, TextOp, Value, ValueType,
    WindowFunction, is_iso_date, value_text,
};
use crate::formula::Calculated;
use crate::names::{ColumnName, Id};

/// Most lines the Steps Editor reads.
pub const MAX_TEXT_LINES: usize = 2_000;
/// Longest text the Steps Editor reads, in bytes.
pub const MAX_TEXT_BYTES: usize = 256 * 1024;

/// Steps read back from the text.
#[derive(Debug, Clone, PartialEq)]
pub struct StepsText {
    /// The steps, in order.
    pub steps: Vec<Step>,
    /// Positions of the steps that are switched off.
    pub off: Vec<usize>,
}

/// A line that could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineError {
    /// Line number, from 1 (0 when the problem is the whole text).
    pub line: usize,
    /// What is wrong, in plain words.
    pub message: String,
}

impl std::fmt::Display for LineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.line == 0 {
            f.write_str(&self.message)
        } else {
            write!(f, "Line {}: {}", self.line, self.message)
        }
    }
}

/// Words that start a step, and other words of this form; column names that
/// match one are written in quotes.
const STEP_WORDS: &[&str] = &[
    "FILTER", "SELECT", "DROP", "RENAME", "ADD", "COLUMN", "GROUP", "JOIN", "PIVOT", "DISTINCT",
    "SORT", "LIMIT", "APPEND", "UNPIVOT", "CHANGE", "TYPE", "FILL", "DOWN", "SPLIT", "REPLACE",
    "TAKE", "USING", "ROWS", "INTO", "AT", "WITH", "SOURCE", "VIEW", "VALUES", "RELATED",
];

/// SQL words with a meaning in this form; column names that match one are
/// written in quotes.
const SQL_WORDS: &[&str] = &[
    "AND",
    "OR",
    "NOT",
    "AS",
    "ASC",
    "DESC",
    "IN",
    "IS",
    "NULL",
    "TRUE",
    "FALSE",
    "ON",
    "BY",
    "TO",
    "CASE",
    "WHEN",
    "THEN",
    "ELSE",
    "END",
    "DATE",
    "OVER",
    "PARTITION",
    "ORDER",
    "FROM",
    "WHERE",
    "INTERVAL",
    "LIKE",
    "ILIKE",
    "BETWEEN",
    "COLLATE",
    "MATCH_CASE",
    "COUNT",
    "SUM",
    "AVG",
    "AVERAGE",
    "MIN",
    "MAX",
    "MEDIAN",
    "CONTAINS",
    "STARTS_WITH",
    "ENDS_WITH",
    "MATCHES",
    "GRAND",
    "TOTAL",
    "SUBTOTALS",
    "WHOLE",
    "NUMBER",
    "TEXT",
    "INNER",
    "LEFT",
    "RIGHT",
    "KEEP",
    "FULL",
    "ASOF",
    "CAST",
    "EXISTS",
    "ANY",
    "ALL",
    "SOME",
];

/// Whether `s`, written bare, reads back as a column name.
fn reads_as_column(s: &str) -> bool {
    static DIALECT: DuckDbDialect = DuckDbDialect {};
    let Ok(mut p) = Parser::new(&DIALECT).try_with_sql(s) else {
        return false;
    };
    matches!(p.parse_expr(), Ok(sql::Expr::Identifier(i)) if i.value == s && i.quote_style.is_none())
        && p.peek_token().token == Token::EOF
}

// ---------------------------------------------------------------------------
// Writing
// ---------------------------------------------------------------------------

/// The total rows of a Group or Pivot step; they only go on top when there
/// are subtotals.
fn totals_text(totals: GroupTotals, on_top: bool) -> Option<String> {
    let text = match (totals, on_top) {
        (GroupTotals::None, _) => return None,
        (GroupTotals::Grand, _) => "WITH GRAND TOTAL",
        (GroupTotals::Subtotals, false) => "WITH SUBTOTALS",
        (GroupTotals::Subtotals, true) => "WITH SUBTOTALS ON TOP",
    };
    Some(text.to_owned())
}

/// The order of the rows and which are kept: `ORDER Branch BY SUMMARY 1 DESC`,
/// `KEEP Branch TOP 10 BY SUMMARY 1, Branch WHERE SUMMARY 1 > 1000`.
fn arrange_text(arrange: Option<&Arrange>) -> Result<Vec<String>, String> {
    let Some(a) = arrange else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    let order = a.order.iter().map(|o| {
        let by = match o.by {
            OrderBy::Label => "LABEL".to_owned(),
            OrderBy::Calendar => "CALENDAR".to_owned(),
            OrderBy::Ranges => "RANGES".to_owned(),
            OrderBy::Summary(n) => format!("SUMMARY {n}"),
        };
        let last = if o.descending { " DESC" } else { "" };
        format!("{} BY {by}{last}", name(&o.field))
    });
    let order: Vec<String> = order.collect();
    if !order.is_empty() {
        out.push(format!("ORDER {}", order.join(", ")));
    }
    let keep = a.keep.iter().map(|k| {
        let (field, n) = (name(&k.field), k.summary);
        Ok(match &k.test {
            KeepTest::Top(count) => format!("{field} TOP {count} BY SUMMARY {n}"),
            KeepTest::Bottom(count) => format!("{field} BOTTOM {count} BY SUMMARY {n}"),
            KeepTest::Is { op, value: v } => format!(
                "{field} WHERE SUMMARY {n} {} {}",
                compare_sign(*op),
                value(&Value::Float(*v))?
            ),
            KeepTest::Between { from, to } => format!(
                "{field} WHERE SUMMARY {n} BETWEEN {} AND {}",
                value(&Value::Float(*from))?,
                value(&Value::Float(*to))?
            ),
        })
    });
    let keep: Vec<String> = keep.collect::<Result<_, String>>()?;
    if !keep.is_empty() {
        out.push(format!("KEEP {}", keep.join(", ")));
    }
    Ok(out)
}

const COMPARE_SIGNS: [(CompareOp, &str); 6] = [
    (CompareOp::Eq, "="),
    (CompareOp::Ne, "<>"),
    (CompareOp::Lt, "<"),
    (CompareOp::Le, "<="),
    (CompareOp::Gt, ">"),
    (CompareOp::Ge, ">="),
];

fn compare_sign(op: CompareOp) -> &'static str {
    let found = COMPARE_SIGNS.iter().find(|(o, _)| *o == op);
    found.map_or("=", |(_, sign)| sign)
}

/// Longest step kept on one line when written; a longer one puts each
/// clause after the first on its own line.
const ONE_LINE: usize = 80;

/// Writes steps as text, each ending in `;`, tidily laid out: a short step
/// on one line, a long one over several. A switched-off step has `--` in
/// front of each of its lines. `names` are the views' SQL names (see
/// [`crate::sql::sql_names`]), used for Join and Append. Fails only for a
/// text value with a line break, which a line cannot hold.
pub fn steps_to_text(
    steps: &[Step],
    off: &[usize],
    names: &[(String, Id)],
) -> Result<String, LineError> {
    let mut out = String::new();
    let w = Writer { names };
    for (i, step) in steps.iter().enumerate() {
        let clauses = w.clauses(step).map_err(|message| LineError {
            line: out.lines().count() + 1,
            message,
        })?;
        let one = clauses.join(" ");
        let lines = if one.len() <= ONE_LINE || clauses.len() == 1 {
            vec![one]
        } else {
            let mut v = vec![clauses[0].clone()];
            v.extend(clauses[1..].iter().map(|c| format!("    {c}")));
            v
        };
        let last = lines.len() - 1;
        for (k, line) in lines.into_iter().enumerate() {
            if off.contains(&i) {
                out.push_str("-- ");
            }
            out.push_str(&line);
            if k == last {
                out.push(';');
            }
            out.push('\n');
        }
    }
    Ok(out)
}

/// Reads the text and writes it back tidily laid out (the editor's Tidy
/// button). Text that cannot be read is refused as by [`steps_from_text`].
pub fn tidy_steps_text(
    text: &str,
    names: &[(String, Id)],
    limits: &Limits,
) -> Result<String, LineError> {
    let read = steps_from_text(text, names, limits)?;
    steps_to_text(&read.steps, &read.off, names)
}

struct Writer<'a> {
    names: &'a [(String, Id)],
}

type W = Result<String, String>;

fn name(n: &ColumnName) -> String {
    ident(n.as_str())
}

fn ident(s: &str) -> String {
    let plain = s
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let upper = s.to_ascii_uppercase();
    let reserved = !plain
        || STEP_WORDS.contains(&upper.as_str())
        || SQL_WORDS.contains(&upper.as_str())
        || function_by_name(&upper).is_some()
        || upper == SETTING
        || window_by_name(&upper).is_some()
        || !reads_as_column(s);
    if !reserved {
        s.to_owned()
    } else {
        crate::names::quote_ident(s)
    }
}

fn names(list: &[ColumnName]) -> String {
    list.iter().map(name).collect::<Vec<_>>().join(", ")
}

fn value(v: &Value) -> W {
    Ok(match v {
        Value::Null(()) => "NULL".into(),
        Value::Bool(true) => "TRUE".into(),
        Value::Bool(false) => "FALSE".into(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => {
            if !f.is_finite() {
                return Err("a number is not finite".into());
            }
            let s = format!("{f:?}");
            if s.contains(['.', 'e', 'E']) {
                s
            } else {
                format!("{s}.0")
            }
        }
        Value::Text(t) => text(t)?,
        Value::Date(d) => format!("DATE {}", text(&d.date)?),
    })
}

fn text(t: &str) -> W {
    if t.contains(['\n', '\r']) {
        return Err(format!(
            "the text {:?} has a line break, which the Steps Editor cannot show; change it in the step's own form",
            t.chars().take(40).collect::<String>()
        ));
    }
    Ok(format!("'{}'", t.replace('\'', "''")))
}

fn function_name(f: Function) -> &'static str {
    match f {
        Function::Abs => "ABS",
        Function::Round => "ROUND",
        Function::Floor => "FLOOR",
        Function::Ceil => "CEIL",
        Function::Upper => "UPPER",
        Function::Lower => "LOWER",
        Function::Trim => "TRIM",
        Function::Length => "LENGTH",
        Function::Concat => "CONCAT",
        Function::Coalesce => "COALESCE",
        Function::Year => "YEAR",
        Function::Month => "MONTH",
        Function::Day => "DAY",
        Function::ToNumber => "TO_NUMBER",
        Function::ToText => "TO_TEXT",
        Function::ToDate => "TO_DATE",
        Function::Quarter => "QUARTER",
        Function::MonthEnd => "MONTH_END",
        Function::MonthName => "MONTH_NAME",
        Function::WeekdayName => "WEEKDAY_NAME",
        Function::ExtractPattern => "EXTRACT_PATTERN",
        Function::WeekStart => "WEEK_START",
        Function::NumberRange => "NUMBER_RANGE",
    }
}

/// Reads a document setting: `SETTING('Period')`.
const SETTING: &str = "SETTING";

const ALL_FUNCTIONS: &[Function] = &[
    Function::Abs,
    Function::Round,
    Function::Floor,
    Function::Ceil,
    Function::Upper,
    Function::Lower,
    Function::Trim,
    Function::Length,
    Function::Concat,
    Function::Coalesce,
    Function::Year,
    Function::Month,
    Function::Day,
    Function::ToNumber,
    Function::ToText,
    Function::ToDate,
    Function::Quarter,
    Function::MonthEnd,
    Function::MonthName,
    Function::WeekdayName,
    Function::ExtractPattern,
    Function::WeekStart,
    Function::NumberRange,
];

fn function_by_name(upper: &str) -> Option<Function> {
    ALL_FUNCTIONS
        .iter()
        .copied()
        .find(|f| function_name(*f) == upper)
}

fn window_name(f: WindowFunction) -> &'static str {
    match f {
        WindowFunction::RunningTotal => "RUNNING_TOTAL",
        WindowFunction::Rank => "RANK",
        WindowFunction::RowNumber => "ROW_NUMBER",
        WindowFunction::PercentOfTotal => "PERCENT_OF_TOTAL",
        WindowFunction::Previous => "PREVIOUS",
        WindowFunction::Next => "NEXT",
    }
}

fn window_by_name(upper: &str) -> Option<WindowFunction> {
    [
        WindowFunction::RunningTotal,
        WindowFunction::Rank,
        WindowFunction::RowNumber,
        WindowFunction::PercentOfTotal,
        WindowFunction::Previous,
        WindowFunction::Next,
    ]
    .into_iter()
    .find(|f| window_name(*f) == upper)
}

fn aggregate(f: Aggregate, column: Option<&ColumnName>) -> String {
    match (f, column) {
        (Aggregate::Count, None) => "COUNT(*)".into(),
        (Aggregate::CountDistinct, Some(c)) => format!("COUNT(DISTINCT {})", name(c)),
        (f, c) => {
            let word = match f {
                Aggregate::Count => "COUNT",
                // A Count distinct with no column cannot pass the checks;
                // it is written so the check names it.
                Aggregate::CountDistinct => "COUNT_DISTINCT",
                Aggregate::Sum => "SUM",
                Aggregate::Average => "AVG",
                Aggregate::Min => "MIN",
                Aggregate::Max => "MAX",
                Aggregate::Median => "MEDIAN",
                Aggregate::StandardDeviation => "STDDEV",
                Aggregate::Variance => "VARIANCE",
                Aggregate::Product => "PRODUCT",
                Aggregate::First => "FIRST",
                Aggregate::Last => "LAST",
                Aggregate::Formula => "FORMULA",
            };
            format!("{word}({})", c.map(name).unwrap_or_default())
        }
    }
}

/// A summary with how its values are shown: `SUM(Taka) SHOW RANK`.
fn shown(f: Aggregate, column: Option<&ColumnName>, show: Option<&ShowAs>) -> W {
    let mut out = aggregate(f, column);
    let Some(show) = show else {
        return Ok(out);
    };
    let words = match show {
        ShowAs::ShareOfGrandTotal => "SHARE OF GRAND TOTAL".to_owned(),
        ShowAs::ShareOfRowTotal => "SHARE OF ROW TOTAL".to_owned(),
        ShowAs::ShareOfColumnTotal => "SHARE OF COLUMN TOTAL".to_owned(),
        ShowAs::ShareOfParentTotal => "SHARE OF PARENT TOTAL".to_owned(),
        ShowAs::DifferenceFrom { field, item } => format!(
            "DIFFERENCE FROM {} = {}",
            name(field),
            value(&Value::Text(item.clone()))?
        ),
        ShowAs::PercentDifferenceFrom { field, item } => format!(
            "PERCENT DIFFERENCE FROM {} = {}",
            name(field),
            value(&Value::Text(item.clone()))?
        ),
        ShowAs::Rank {
            smallest_first: false,
        } => "RANK".to_owned(),
        ShowAs::Rank {
            smallest_first: true,
        } => "RANK SMALLEST FIRST".to_owned(),
        ShowAs::RunningTotal { field } => format!("RUNNING TOTAL IN {}", name(field)),
    };
    let _ = write!(out, " SHOW {words}");
    Ok(out)
}

fn sort_keys(keys: &[SortKey]) -> String {
    keys.iter()
        .map(|k| {
            if k.descending {
                format!("{} DESC", name(&k.column))
            } else {
                name(&k.column)
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn prec(e: &Expr) -> u8 {
    match e {
        Expr::Binary {
            op: BinaryOp::Add | BinaryOp::Sub,
            ..
        } => 1,
        Expr::Binary { .. } => 2,
        _ => 3,
    }
}

impl Writer<'_> {
    fn input(&self, input: &Input) -> String {
        match input {
            Input::Source(id) => format!("SOURCE {}", id.as_str()),
            Input::Pipeline(id) => match self.names.iter().find(|(_, i)| i == id) {
                Some((n, _)) => ident(n),
                None => format!("VIEW {}", id.as_str()),
            },
        }
    }

    fn expr(&self, e: &Expr) -> W {
        Ok(match e {
            Expr::Column { name: n } => name(n),
            Expr::Literal { value: v } => value(v)?,
            Expr::Setting { name } => {
                format!("{SETTING}({})", value(&Value::Text(name.as_str().into()))?)
            }
            Expr::Binary { op, left, right } => {
                let p = prec(e);
                let l = self.expr(left)?;
                let r = self.expr(right)?;
                let l = if prec(left) < p { format!("({l})") } else { l };
                let r = if prec(right) <= p {
                    format!("({r})")
                } else {
                    r
                };
                let o = match op {
                    BinaryOp::Add => "+",
                    BinaryOp::Sub => "-",
                    BinaryOp::Mul => "*",
                    BinaryOp::Div => "/",
                };
                format!("{l} {o} {r}")
            }
            Expr::Negate { expr } => {
                let inner = self.expr(expr)?;
                match **expr {
                    Expr::Binary { .. } | Expr::Literal { .. } | Expr::Negate { .. } => {
                        format!("-({inner})")
                    }
                    _ => format!("-{inner}"),
                }
            }
            Expr::Call { function, args } => {
                let args = args
                    .iter()
                    .map(|a| self.expr(a))
                    .collect::<Result<Vec<_>, _>>()?;
                format!("{}({})", function_name(*function), args.join(", "))
            }
            Expr::Case { when, otherwise } => {
                let mut s = "CASE".to_owned();
                for b in when {
                    let _ = write!(
                        s,
                        " WHEN {} THEN {}",
                        self.condition(&b.condition)?,
                        self.expr(&b.then)?
                    );
                }
                if let Some(o) = otherwise {
                    let _ = write!(s, " ELSE {}", self.expr(o)?);
                }
                s.push_str(" END");
                s
            }
        })
    }

    fn condition(&self, c: &Condition) -> W {
        Ok(match c {
            Condition::All { conditions } | Condition::Any { conditions } => {
                let joiner = if matches!(c, Condition::All { .. }) {
                    " AND "
                } else {
                    " OR "
                };
                if conditions.is_empty() {
                    return Err("a group of conditions is empty".into());
                }
                let parts = conditions
                    .iter()
                    .map(|x| {
                        let s = self.condition(x)?;
                        Ok(match x {
                            Condition::All { .. } | Condition::Any { .. } => format!("({s})"),
                            _ => s,
                        })
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                parts.join(joiner)
            }
            Condition::Not { condition } => format!("NOT ({})", self.condition(condition)?),
            Condition::Compare { left, op, right } => {
                let o = match op {
                    CompareOp::Eq => "=",
                    CompareOp::Ne => "<>",
                    CompareOp::Lt => "<",
                    CompareOp::Le => "<=",
                    CompareOp::Gt => ">",
                    CompareOp::Ge => ">=",
                };
                format!("{} {o} {}", self.expr(left)?, self.expr(right)?)
            }
            Condition::IsNull { expr, null } => format!(
                "{} IS {}NULL",
                self.expr(expr)?,
                if *null { "" } else { "NOT " }
            ),
            Condition::In { expr, values } => {
                let vs = values.iter().map(value).collect::<Result<Vec<_>, _>>()?;
                format!("{} IN ({})", self.expr(expr)?, vs.join(", "))
            }
            Condition::Text {
                expr,
                op,
                text: t,
                case_sensitive,
            } => {
                let f = match op {
                    TextOp::Contains => "CONTAINS",
                    TextOp::StartsWith => "STARTS_WITH",
                    TextOp::EndsWith => "ENDS_WITH",
                    TextOp::MatchesPattern => "MATCHES",
                };
                let case = if *case_sensitive { ", MATCH_CASE" } else { "" };
                format!("{f}({}, {}{case})", self.expr(expr)?, text(t)?)
            }
        })
    }

    /// The step as clauses: joined with spaces they make the one-line form;
    /// a long step puts each clause after the first on its own line.
    /// The formulas that the summaries name: `CALCULATE Profit = Sales - Cost`.
    fn calculated(&self, all: &[Calculated]) -> Result<Option<String>, String> {
        let each = all
            .iter()
            .map(|c| Ok(format!("{} = {}", name(&c.name), self.expr(&c.expr)?)));
        let each = each.collect::<Result<Vec<_>, String>>()?;
        Ok((!each.is_empty()).then(|| format!("CALCULATE {}", each.join(", "))))
    }

    fn clauses(&self, s: &Step) -> Result<Vec<String>, String> {
        Ok(match s {
            Step::Filter { condition } => {
                let parts = self.top_parts(condition)?;
                let mut out = vec![format!("FILTER {}", parts[0])];
                out.extend(parts.into_iter().skip(1));
                out
            }
            Step::CalculatedColumn {
                name: n,
                expr: Expr::Case { when, otherwise },
            } => {
                let mut out = vec![format!("ADD COLUMN {} =", name(n)), "CASE".to_owned()];
                for b in when {
                    out.push(format!(
                        "WHEN {} THEN {}",
                        self.condition(&b.condition)?,
                        self.expr(&b.then)?
                    ));
                }
                if let Some(o) = otherwise {
                    out.push(format!("ELSE {}", self.expr(o)?));
                }
                out.push("END".to_owned());
                out
            }
            Step::Group {
                by,
                aggregates,
                totals,
                subtotals_on_top,
                arrange,
                calculated,
            } => {
                let head = if by.is_empty() {
                    "GROUP:".to_owned()
                } else {
                    format!("GROUP BY {}:", names(by))
                };
                let mut out = vec![head];
                let n = aggregates.len();
                for (i, a) in aggregates.iter().enumerate() {
                    out.push(format!(
                        "{} AS {}{}",
                        shown(a.function, a.column.as_ref(), a.show.as_ref())?,
                        name(&a.name),
                        if i + 1 < n { "," } else { "" }
                    ));
                }
                out.extend(self.calculated(calculated)?);
                out.extend(totals_text(*totals, *subtotals_on_top));
                out.extend(arrange_text(arrange.as_ref())?);
                out
            }
            Step::Join {
                right,
                how,
                on,
                columns,
            } => {
                let kind = match how {
                    JoinKind::Inner => "INNER",
                    JoinKind::Left => "LEFT",
                    JoinKind::Right => "RIGHT",
                    JoinKind::Full => "FULL",
                    JoinKind::Asof => "ASOF",
                };
                let mut out = vec![format!("JOIN {kind} {}", self.input(right))];
                for (i, k) in on.iter().enumerate() {
                    out.push(format!(
                        "{} {} = {}",
                        if i == 0 { "ON" } else { "AND" },
                        name(&k.left),
                        name(&k.right)
                    ));
                }
                if !columns.is_empty() {
                    let cols = columns
                        .iter()
                        .map(|c| {
                            if c.column == c.alias {
                                name(&c.column)
                            } else {
                                format!("{} AS {}", name(&c.column), name(&c.alias))
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    out.push(format!("TAKE {cols}"));
                }
                out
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
                let vs = values
                    .iter()
                    .map(|v| Ok(format!("{} AS {}", value(&v.value)?, name(&v.alias))))
                    .collect::<Result<Vec<_>, String>>()?;
                let mut using = format!(
                    "USING {}",
                    shown(*function, column.as_ref(), show.as_ref())?
                );
                for m in measures {
                    let _ = write!(
                        using,
                        ", {} AS ({})",
                        shown(m.function, m.column.as_ref(), m.show.as_ref())?,
                        names(&m.names)
                    );
                }
                let mut out = vec![
                    format!("PIVOT {}", name(pivot_column)),
                    format!("VALUES ({})", vs.join(", ")),
                    using,
                ];
                if !total_names.is_empty() {
                    out.push(format!("TOTAL AS ({})", names(total_names)));
                }
                if !rows.is_empty() {
                    out.push(format!("ROWS {}", names(rows)));
                }
                out.extend(self.calculated(calculated)?);
                out.extend(totals_text(*totals, *subtotals_on_top));
                out.extend(arrange_text(arrange.as_ref())?);
                out
            }
            Step::Window {
                name: n,
                function,
                column,
                partition_by,
                order_by,
            } => {
                let mut over = Vec::new();
                if !partition_by.is_empty() {
                    over.push(format!("PARTITION BY {}", names(partition_by)));
                }
                if !order_by.is_empty() {
                    over.push(format!("ORDER BY {}", sort_keys(order_by)));
                }
                vec![
                    format!(
                        "ADD COLUMN {} = {}({})",
                        name(n),
                        window_name(*function),
                        column.as_ref().map(name).unwrap_or_default()
                    ),
                    format!("OVER ({})", over.join(" ")),
                ]
            }
            other => vec![self.simple(other)?],
        })
    }

    /// A Filter's condition split at its top-level AND or OR, the joining
    /// word starting each part after the first.
    fn top_parts(&self, c: &Condition) -> Result<Vec<String>, String> {
        match c {
            Condition::All { conditions } | Condition::Any { conditions }
                if conditions.len() > 1 =>
            {
                let joiner = if matches!(c, Condition::All { .. }) {
                    "AND"
                } else {
                    "OR"
                };
                conditions
                    .iter()
                    .enumerate()
                    .map(|(i, x)| {
                        let s = self.condition(x)?;
                        let s = match x {
                            Condition::All { .. } | Condition::Any { .. } => format!("({s})"),
                            _ => s,
                        };
                        Ok(if i == 0 { s } else { format!("{joiner} {s}") })
                    })
                    .collect()
            }
            _ => Ok(vec![self.condition(c)?]),
        }
    }

    /// The steps that are always one clause.
    fn simple(&self, s: &Step) -> W {
        Ok(match s {
            Step::Filter { condition } => format!("FILTER {}", self.condition(condition)?),
            Step::Related { columns, .. } => {
                let links = s.hops().into_iter().map(|h| {
                    let reverse = if h.reverse { " REVERSE" } else { "" };
                    format!("{}{reverse}", h.relationship.as_str())
                });
                let columns = columns.iter().map(|c| match c.summary {
                    Some(f) => format!("{} AS {}", aggregate(f, Some(&c.column)), name(&c.alias)),
                    None if c.column == c.alias => name(&c.column),
                    None => format!("{} AS {}", name(&c.column), name(&c.alias)),
                });
                format!(
                    "RELATED {} TAKE {}",
                    links.collect::<Vec<_>>().join(" THEN "),
                    columns.collect::<Vec<_>>().join(", ")
                )
            }
            Step::Select { columns } => format!("SELECT {}", names(columns)),
            Step::Drop { columns } => format!("DROP {}", names(columns)),
            Step::Rename { renames } => format!(
                "RENAME {}",
                renames
                    .iter()
                    .map(|r| format!("{} AS {}", name(&r.from), name(&r.to)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Step::CalculatedColumn { name: n, expr } => {
                format!("ADD COLUMN {} = {}", name(n), self.expr(expr)?)
            }
            Step::Distinct => "DISTINCT".into(),
            Step::Sort { by } => format!("SORT BY {}", sort_keys(by)),
            Step::Limit { count } => format!("LIMIT {count}"),
            Step::Append { right } => format!("APPEND {}", self.input(right)),
            Step::Unpivot {
                columns,
                name: n,
                value: v,
            } => format!("UNPIVOT {} INTO {}, {}", names(columns), name(n), name(v)),
            Step::ChangeType { columns, to } => {
                let t = match to {
                    ValueType::Number => "NUMBER",
                    ValueType::Whole => "WHOLE NUMBER",
                    ValueType::Text => "TEXT",
                    ValueType::Date => "DATE",
                    ValueType::TrueFalse => "TRUE OR FALSE",
                };
                format!("CHANGE TYPE {} TO {t}", names(columns))
            }
            Step::FillDown { columns } => format!("FILL DOWN {}", names(columns)),
            Step::SplitColumn {
                column,
                separator,
                into,
            } => format!(
                "SPLIT {} AT {} INTO {}",
                name(column),
                text(separator)?,
                names(into)
            ),
            Step::ReplaceValues {
                columns,
                find,
                replace,
            } => format!(
                "REPLACE {} WITH {} IN {}",
                value(find)?,
                value(replace)?,
                names(columns)
            ),
            Step::Group { .. } | Step::Join { .. } | Step::Pivot { .. } | Step::Window { .. } => {
                self.clauses(s)?.join(" ")
            }
        })
    }
}

// ---------------------------------------------------------------------------
// Reading
// ---------------------------------------------------------------------------

/// One line's share of a step: its line number, its text and whether the
/// line starts with `--` (switched off).
struct Piece {
    line: usize,
    text: String,
    off: bool,
}

/// Words that start a step, used to spot a missing `;`.
const STEP_STARTS: &[&str] = &[
    "FILTER", "SELECT", "DROP", "RENAME", "ADD", "GROUP", "JOIN", "PIVOT", "DISTINCT", "SORT",
    "LIMIT", "APPEND", "UNPIVOT", "CHANGE", "FILL", "SPLIT", "REPLACE", "RELATED",
];

/// Splits the text into steps at each `;` outside quotes. A `--` at the
/// start of a line marks the line as switched off; a `--` later in a line
/// starts a note that is skipped.
fn split_steps(text: &str) -> Result<Vec<Vec<Piece>>, LineError> {
    let mut steps = Vec::new();
    let mut cur: Vec<Piece> = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        if i >= MAX_TEXT_LINES {
            return Err(LineError {
                line: 0,
                message: format!("The text has more than {MAX_TEXT_LINES} lines."),
            });
        }
        let line = i + 1;
        let start = raw.trim_start();
        let (off, body) = match start.strip_prefix("--") {
            Some(rest) => (true, rest),
            None => (false, start),
        };
        let mut piece = String::new();
        let mut quote: Option<char> = None;
        let mut chars = body.chars().peekable();
        while let Some(c) = chars.next() {
            if let Some(q) = quote {
                piece.push(c);
                if c == q {
                    if chars.peek() == Some(&q) {
                        piece.push(q);
                        chars.next();
                    } else {
                        quote = None;
                    }
                }
                continue;
            }
            match c {
                '\'' | '"' => {
                    quote = Some(c);
                    piece.push(c);
                }
                '-' if chars.peek() == Some(&'-') => break,
                ';' => {
                    if !piece.trim().is_empty() {
                        cur.push(Piece {
                            line,
                            text: std::mem::take(&mut piece),
                            off,
                        });
                    }
                    piece.clear();
                    if !cur.is_empty() {
                        steps.push(std::mem::take(&mut cur));
                    }
                }
                _ => piece.push(c),
            }
        }
        if quote.is_some() {
            return Err(LineError {
                line,
                message:
                    "a quote is not closed on this line (a text or name cannot run over two lines)"
                        .into(),
            });
        }
        if !piece.trim().is_empty() {
            cur.push(Piece {
                line,
                text: piece,
                off,
            });
        }
    }
    if !cur.is_empty() {
        steps.push(cur);
    }
    Ok(steps)
}

/// The line a parser message points at ("... at Line: 2, Column: 5"), with
/// the place taken out of the message.
fn place(message: &str) -> (Option<usize>, String) {
    match message.find(" at Line: ") {
        Some(i) => {
            let rest = &message[i + 10..];
            let n = rest.split(',').next().and_then(|n| n.trim().parse().ok());
            (n, message[..i].to_owned())
        }
        None => (None, message.to_owned()),
    }
}

/// Reads the text back into steps. Steps end at `;` (the last one may
/// leave it out) and may run over several lines. Every step is checked
/// with the step rules and `limits`; the first that fails is reported with
/// its line and nothing else is returned.
pub fn steps_from_text(
    text: &str,
    names: &[(String, Id)],
    limits: &Limits,
) -> Result<StepsText, LineError> {
    if text.len() > MAX_TEXT_BYTES {
        return Err(LineError {
            line: 0,
            message: format!("The text is longer than {} KB.", MAX_TEXT_BYTES / 1024),
        });
    }
    let mut steps = Vec::new();
    let mut off = Vec::new();
    for pieces in split_steps(text)? {
        let first = pieces[0].line;
        let at = |line: usize, message: String| LineError { line, message };
        let is_off = pieces[0].off;
        if let Some(p) = pieces.iter().find(|p| p.off != is_off) {
            return Err(at(
                p.line,
                "a step is switched off only when every one of its lines starts with --; \
                 end the step before this line with ; or match its other lines"
                    .into(),
            ));
        }
        let body = pieces
            .iter()
            .map(|p| p.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let read = Reader::new(&body, names).and_then(|mut r| {
            r.step().map_err(|m| {
                // Where the reader stopped, if the message does not say.
                let l = r.p.peek_token().span.start.line;
                if m.contains(" at Line: ") || l == 0 {
                    m
                } else {
                    format!("{m} at Line: {l}, Column: 1")
                }
            })
        });
        let step = match read {
            Ok(s) => s,
            Err(m) => {
                // A new step on a later line most likely lacks the ; before it.
                if let Some(p) = pieces.iter().skip(1).find(|p| {
                    let w = p.text.trim_start();
                    let w: String = w
                        .chars()
                        .take_while(|c| c.is_ascii_alphabetic() || *c == '_')
                        .collect();
                    STEP_STARTS.contains(&w.to_ascii_uppercase().as_str())
                }) {
                    return Err(at(
                        p.line,
                        "a new step starts here, so end the step before it with ;".into(),
                    ));
                }
                let (n, message) = place(&m);
                let line = n
                    .and_then(|n| pieces.get(n.saturating_sub(1)))
                    .map_or_else(|| pieces[pieces.len() - 1].line, |p| p.line);
                return Err(at(line, message));
            }
        };
        step.validate(limits).map_err(|e| {
            at(
                first,
                match e {
                    crate::PipelineError::Step { reason, .. } => reason,
                    other => other.to_string(),
                },
            )
        })?;
        if is_off {
            off.push(steps.len());
        }
        steps.push(step);
        if steps.len() > limits.max_steps {
            return Err(at(
                first,
                format!("a view has at most {} steps.", limits.max_steps),
            ));
        }
    }
    Ok(StepsText { steps, off })
}

type R<T> = Result<T, String>;

struct Reader<'a> {
    p: Parser<'a>,
    names: &'a [(String, Id)],
}

fn clean(e: impl std::fmt::Display) -> String {
    // steps_from_text turns the place into the text's own line number.
    let s = e.to_string();
    s.strip_prefix("sql parser error: ")
        .unwrap_or(&s)
        .to_owned()
}

fn col(s: &str) -> R<ColumnName> {
    ColumnName::new(s).map_err(|e| e.to_string())
}

impl<'a> Reader<'a> {
    fn new(line: &'a str, names: &'a [(String, Id)]) -> R<Self> {
        static DIALECT: DuckDbDialect = DuckDbDialect {};
        let p = Parser::new(&DIALECT)
            .with_recursion_limit(64)
            .try_with_sql(line)
            .map_err(clean)?;
        Ok(Self { p, names })
    }

    fn peek(&self) -> Token {
        self.p.peek_token().token
    }

    /// Takes the next token if it is the bare word `w`.
    fn word(&mut self, w: &str) -> bool {
        match self.peek() {
            Token::Word(x) if x.quote_style.is_none() && x.value.eq_ignore_ascii_case(w) => {
                self.p.next_token();
                true
            }
            _ => false,
        }
    }

    fn words(&mut self, ws: &[&str]) -> bool {
        for (n, w) in ws.iter().enumerate() {
            match self.p.peek_nth_token(n).token {
                Token::Word(x) if x.quote_style.is_none() && x.value.eq_ignore_ascii_case(w) => {}
                _ => return false,
            }
        }
        for _ in ws {
            self.p.next_token();
        }
        true
    }

    /// The total rows asked for, and whether subtotals go on top.
    fn totals(&mut self) -> (GroupTotals, bool) {
        if self.words(&["WITH", "GRAND", "TOTAL"]) {
            (GroupTotals::Grand, false)
        } else if self.words(&["WITH", "SUBTOTALS"]) {
            (GroupTotals::Subtotals, self.words(&["ON", "TOP"]))
        } else {
            (GroupTotals::None, false)
        }
    }

    /// The formulas that the summaries name, if given.
    fn calculated(&mut self) -> R<Vec<Calculated>> {
        let mut out = Vec::new();
        if self.word("CALCULATE") {
            loop {
                let name = self.column()?;
                self.expect(&Token::Eq)?;
                let e = self.p.parse_expr().map_err(clean)?;
                out.push(Calculated {
                    name,
                    expr: expr(&e)?,
                });
                if !self.token(&Token::Comma) {
                    break;
                }
            }
        }
        Ok(out)
    }

    /// The order of the rows and which are kept, if given.
    fn arrange(&mut self) -> R<Option<Arrange>> {
        let mut a = Arrange::default();
        if self.word("ORDER") {
            loop {
                let field = self.column()?;
                self.expect_word("BY")?;
                let by = if self.word("LABEL") {
                    OrderBy::Label
                } else if self.word("CALENDAR") {
                    OrderBy::Calendar
                } else if self.word("RANGES") {
                    OrderBy::Ranges
                } else {
                    OrderBy::Summary(self.summary()?)
                };
                let descending = self.word("DESC");
                a.order.push(FieldOrder {
                    field,
                    by,
                    descending,
                });
                if !self.token(&Token::Comma) {
                    break;
                }
            }
        }
        if self.word("KEEP") {
            loop {
                let field = self.column()?;
                let few: Option<fn(u32) -> KeepTest> = if self.word("TOP") {
                    Some(KeepTest::Top)
                } else if self.word("BOTTOM") {
                    Some(KeepTest::Bottom)
                } else {
                    None
                };
                let (summary, test) = if let Some(few) = few {
                    let count = self.amount()?;
                    self.expect_word("BY")?;
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let count = count.clamp(0.0, f64::from(u32::MAX)) as u32;
                    (self.summary()?, few(count))
                } else {
                    self.expect_word("WHERE")?;
                    let summary = self.summary()?;
                    let test = if self.word("BETWEEN") {
                        let from = self.amount()?;
                        self.expect_word("AND")?;
                        KeepTest::Between {
                            from,
                            to: self.amount()?,
                        }
                    } else {
                        let op = match self.p.next_token().token {
                            Token::Eq => CompareOp::Eq,
                            Token::Neq => CompareOp::Ne,
                            Token::Lt => CompareOp::Lt,
                            Token::LtEq => CompareOp::Le,
                            Token::Gt => CompareOp::Gt,
                            Token::GtEq => CompareOp::Ge,
                            t => return Err(format!("expected a sign such as >, found \"{t}\"")),
                        };
                        KeepTest::Is {
                            op,
                            value: self.amount()?,
                        }
                    };
                    (summary, test)
                };
                a.keep.push(KeepItems {
                    field,
                    summary,
                    test,
                });
                if !self.token(&Token::Comma) {
                    break;
                }
            }
        }
        Ok((!a.is_empty()).then_some(a))
    }

    /// `SUMMARY 2`: one of the step's summaries.
    fn summary(&mut self) -> R<usize> {
        self.expect_word("SUMMARY")?;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Ok(self.amount()?.max(0.0) as usize)
    }

    /// A number.
    #[allow(clippy::cast_precision_loss)]
    fn amount(&mut self) -> R<f64> {
        match self.literal()? {
            Value::Int(n) => Ok(n as f64),
            Value::Float(n) => Ok(n),
            _ => Err("expected a number".into()),
        }
    }

    fn expect_word(&mut self, w: &str) -> R<()> {
        if self.word(w) {
            Ok(())
        } else {
            Err(format!("expected {w}, found {}", self.found()))
        }
    }

    fn token(&mut self, t: &Token) -> bool {
        self.p.consume_token(t)
    }

    fn expect(&mut self, t: &Token) -> R<()> {
        if self.token(t) {
            Ok(())
        } else {
            Err(format!("expected {t}, found {}", self.found()))
        }
    }

    fn found(&self) -> String {
        match self.peek() {
            Token::EOF => "the end of the step".into(),
            t => format!("\"{t}\""),
        }
    }

    fn end(&mut self) -> R<()> {
        match self.peek() {
            Token::EOF => Ok(()),
            _ => Err(format!(
                "this step ends before {}; remove what follows or end the step with ; before it",
                self.found()
            )),
        }
    }

    fn column(&mut self) -> R<ColumnName> {
        match self.p.next_token().token {
            Token::Word(w) if w.quote_style.is_none() || w.quote_style == Some('"') => {
                col(&w.value)
            }
            Token::EOF => Err("a column name is missing at the end of the step".into()),
            t => Err(format!(
                "expected a column name, found \"{t}\" (put names with spaces or other letters in double quotes)"
            )),
        }
    }

    fn columns(&mut self) -> R<Vec<ColumnName>> {
        let mut out = vec![self.column()?];
        while self.token(&Token::Comma) {
            out.push(self.column()?);
        }
        Ok(out)
    }

    fn sort_keys(&mut self) -> R<Vec<SortKey>> {
        let mut out = Vec::new();
        loop {
            let column = self.column()?;
            let descending = if self.word("DESC") {
                true
            } else {
                self.word("ASC");
                false
            };
            out.push(SortKey { column, descending });
            if !self.token(&Token::Comma) {
                return Ok(out);
            }
        }
    }

    fn literal(&mut self) -> R<Value> {
        let e = self.p.parse_prefix().map_err(clean)?;
        literal_value(&e).ok_or_else(|| {
            "expected a value: a number, 'text', DATE '2024-12-31', TRUE, FALSE or NULL".into()
        })
    }

    fn text(&mut self) -> R<String> {
        match self.literal()? {
            Value::Text(t) => Ok(t),
            _ => Err("expected text in single quotes".into()),
        }
    }

    fn input(&mut self) -> R<Input> {
        let id = |s: &str| Id::new(s).map_err(|e| e.to_string());
        if self.word("SOURCE") {
            let c = self.column()?;
            return Ok(Input::Source(id(c.as_str())?));
        }
        if self.word("VIEW") {
            let c = self.column()?;
            return Ok(Input::Pipeline(id(c.as_str())?));
        }
        let c = self.column()?;
        self.names
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(c.as_str()))
            .map(|(_, i)| Input::Pipeline(i.clone()))
            .ok_or_else(|| {
                let here: Vec<&str> = self
                    .names
                    .iter()
                    .map(|(n, _)| n.as_str())
                    .take(20)
                    .collect();
                format!(
                    "there is no Data view called {:?}; the names here: {}",
                    c.as_str(),
                    here.join(", ")
                )
            })
    }

    /// `link1` or `link1 REVERSE`, of a RELATED step.
    fn hop(&mut self) -> R<Hop> {
        let link = self.column()?;
        let relationship = Id::new(link.as_str()).map_err(|_| {
            format!(
                "after RELATED, give the link's name, such as link1; found {:?}",
                link.as_str()
            )
        })?;
        Ok(Hop {
            relationship,
            reverse: self.word("REVERSE"),
        })
    }

    /// `Region`, `Region AS Area` or `SUM(Amount) AS Amount`.
    fn related_column(&mut self) -> R<RelatedColumn> {
        let summed = self.p.peek_nth_token(1).token == Token::LParen;
        let (summary, column) = if summed {
            let (function, column) = self.aggregate()?;
            let column = column.ok_or("name the column that is counted, as in COUNT(Id)")?;
            (Some(function), column)
        } else {
            (None, self.column()?)
        };
        let alias = if self.word("AS") {
            self.column()?
        } else {
            column.clone()
        };
        Ok(RelatedColumn {
            column,
            alias,
            summary,
        })
    }

    fn aggregate(&mut self) -> R<(Aggregate, Option<ColumnName>)> {
        let fname = match self.p.next_token().token {
            Token::Word(w) if w.quote_style.is_none() => w.value.to_ascii_uppercase(),
            t => {
                return Err(format!(
                    "expected a summary such as SUM(Amount) or COUNT(*), found \"{t}\""
                ));
            }
        };
        self.expect(&Token::LParen)?;
        let out = match fname.as_str() {
            "COUNT" => {
                if self.token(&Token::Mul) {
                    (Aggregate::Count, None)
                } else if self.word("DISTINCT") {
                    (Aggregate::CountDistinct, Some(self.column()?))
                } else {
                    (Aggregate::Count, Some(self.column()?))
                }
            }
            "SUM" | "AVG" | "AVERAGE" | "MIN" | "MAX" | "MEDIAN" | "STDDEV" | "VARIANCE"
            | "PRODUCT" | "FIRST" | "LAST" | "FORMULA" => {
                let f = match fname.as_str() {
                    "SUM" => Aggregate::Sum,
                    "AVG" | "AVERAGE" => Aggregate::Average,
                    "MIN" => Aggregate::Min,
                    "MAX" => Aggregate::Max,
                    "STDDEV" => Aggregate::StandardDeviation,
                    "VARIANCE" => Aggregate::Variance,
                    "PRODUCT" => Aggregate::Product,
                    "FIRST" => Aggregate::First,
                    "LAST" => Aggregate::Last,
                    "FORMULA" => Aggregate::Formula,
                    _ => Aggregate::Median,
                };
                (f, Some(self.column()?))
            }
            other => {
                return Err(format!(
                    "{other} is not a summary here; use COUNT, SUM, AVG, MIN, MAX, MEDIAN, \
                     STDDEV, VARIANCE, PRODUCT, FIRST, LAST or FORMULA"
                ));
            }
        };
        self.expect(&Token::RParen)?;
        Ok(out)
    }

    /// `SHOW ...` after a summary, if it is there.
    fn show(&mut self) -> R<Option<ShowAs>> {
        if !self.word("SHOW") {
            return Ok(None);
        }
        if self.words(&["SHARE", "OF"]) {
            let show = if self.words(&["GRAND", "TOTAL"]) {
                ShowAs::ShareOfGrandTotal
            } else if self.words(&["ROW", "TOTAL"]) {
                ShowAs::ShareOfRowTotal
            } else if self.words(&["COLUMN", "TOTAL"]) {
                ShowAs::ShareOfColumnTotal
            } else if self.words(&["PARENT", "TOTAL"]) {
                ShowAs::ShareOfParentTotal
            } else {
                return Err(format!(
                    "after SHARE OF, say GRAND TOTAL, ROW TOTAL, COLUMN TOTAL or PARENT TOTAL; \
                     found {}",
                    self.found()
                ));
            };
            return Ok(Some(show));
        }
        let percent = self.word("PERCENT");
        if self.words(&["DIFFERENCE", "FROM"]) {
            let field = self.column()?;
            self.expect(&Token::Eq)?;
            let item = value_text(&self.literal()?);
            return Ok(Some(if percent {
                ShowAs::PercentDifferenceFrom { field, item }
            } else {
                ShowAs::DifferenceFrom { field, item }
            }));
        }
        if !percent && self.word("RANK") {
            let smallest_first = self.words(&["SMALLEST", "FIRST"]);
            if !smallest_first {
                self.words(&["LARGEST", "FIRST"]);
            }
            return Ok(Some(ShowAs::Rank { smallest_first }));
        }
        if !percent && self.words(&["RUNNING", "TOTAL", "IN"]) {
            let field = self.column()?;
            return Ok(Some(ShowAs::RunningTotal { field }));
        }
        Err(format!(
            "after SHOW, say SHARE OF, DIFFERENCE FROM, PERCENT DIFFERENCE FROM, RANK or \
             RUNNING TOTAL IN; found {}",
            self.found()
        ))
    }

    fn step(&mut self) -> R<Step> {
        let step = self.step_inner()?;
        self.end()?;
        Ok(step)
    }

    #[allow(clippy::too_many_lines)]
    fn step_inner(&mut self) -> R<Step> {
        if self.word("FILTER") {
            let e = self.p.parse_expr().map_err(clean)?;
            return Ok(Step::Filter {
                condition: condition(&e)?,
            });
        }
        if self.word("SELECT") {
            return Ok(Step::Select {
                columns: self.columns()?,
            });
        }
        if self.word("DROP") {
            return Ok(Step::Drop {
                columns: self.columns()?,
            });
        }
        if self.word("RENAME") {
            let mut renames = Vec::new();
            loop {
                let from = self.column()?;
                self.expect_word("AS")?;
                let to = self.column()?;
                renames.push(Rename { from, to });
                if !self.token(&Token::Comma) {
                    break;
                }
            }
            return Ok(Step::Rename { renames });
        }
        if self.words(&["ADD", "COLUMN"]) {
            let n = self.column()?;
            self.expect(&Token::Eq)?;
            let e = self.p.parse_expr().map_err(clean)?;
            return add_column(n, &e);
        }
        if self.word("GROUP") {
            let by = if self.word("BY") {
                self.columns()?
            } else {
                Vec::new()
            };
            self.expect(&Token::Colon)?;
            let mut aggregates = Vec::new();
            loop {
                let (function, column) = self.aggregate()?;
                let show = self.show()?;
                self.expect_word("AS")?;
                let name = self.column()?;
                aggregates.push(AggregateColumn {
                    name,
                    function,
                    column,
                    show,
                });
                if !self.token(&Token::Comma) {
                    break;
                }
            }
            let calculated = self.calculated()?;
            let (totals, subtotals_on_top) = self.totals();
            let arrange = self.arrange()?;
            return Ok(Step::Group {
                by,
                aggregates,
                totals,
                subtotals_on_top,
                arrange,
                calculated,
            });
        }
        if self.word("JOIN") {
            let how = if self.word("INNER") {
                JoinKind::Inner
            } else if self.word("LEFT") {
                JoinKind::Left
            } else if self.word("RIGHT") {
                JoinKind::Right
            } else if self.word("FULL") {
                JoinKind::Full
            } else if self.word("ASOF") {
                JoinKind::Asof
            } else {
                return Err(format!(
                    "after JOIN, say INNER, LEFT, RIGHT, FULL or ASOF; found {}",
                    self.found()
                ));
            };
            let right = self.input()?;
            self.expect_word("ON")?;
            let mut on = Vec::new();
            loop {
                let left = self.column()?;
                self.expect(&Token::Eq)?;
                let r = self.column()?;
                on.push(JoinKey { left, right: r });
                if !self.word("AND") {
                    break;
                }
            }
            let mut columns = Vec::new();
            if self.word("TAKE") {
                loop {
                    let column = self.column()?;
                    let alias = if self.word("AS") {
                        self.column()?
                    } else {
                        column.clone()
                    };
                    columns.push(JoinColumn { column, alias });
                    if !self.token(&Token::Comma) {
                        break;
                    }
                }
            }
            return Ok(Step::Join {
                right,
                how,
                on,
                columns,
            });
        }
        if self.word("PIVOT") {
            let pivot_column = self.column()?;
            self.expect_word("VALUES")?;
            self.expect(&Token::LParen)?;
            let mut values = Vec::new();
            loop {
                let value = self.literal()?;
                self.expect_word("AS")?;
                let alias = self.column()?;
                values.push(PivotValue { value, alias });
                if !self.token(&Token::Comma) {
                    break;
                }
            }
            self.expect(&Token::RParen)?;
            self.expect_word("USING")?;
            let (function, column) = self.aggregate()?;
            let show = self.show()?;
            let mut measures = Vec::new();
            while self.token(&Token::Comma) {
                let (function, column) = self.aggregate()?;
                let measure_show = self.show()?;
                self.expect_word("AS")?;
                self.expect(&Token::LParen)?;
                let names = self.columns()?;
                self.expect(&Token::RParen)?;
                measures.push(PivotMeasure {
                    function,
                    column,
                    names,
                    show: measure_show,
                });
            }
            let total_names = if self.words(&["TOTAL", "AS"]) {
                self.expect(&Token::LParen)?;
                let names = self.columns()?;
                self.expect(&Token::RParen)?;
                names
            } else {
                Vec::new()
            };
            let rows = if self.word("ROWS") {
                self.columns()?
            } else {
                Vec::new()
            };
            let calculated = self.calculated()?;
            let (totals, subtotals_on_top) = self.totals();
            let arrange = self.arrange()?;
            return Ok(Step::Pivot {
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
            });
        }
        if self.word("DISTINCT") {
            return Ok(Step::Distinct);
        }
        if self.words(&["SORT", "BY"]) {
            return Ok(Step::Sort {
                by: self.sort_keys()?,
            });
        }
        if self.word("LIMIT") {
            return match self.literal()? {
                Value::Int(n) if n > 0 => Ok(Step::Limit {
                    count: n.unsigned_abs(),
                }),
                _ => Err("LIMIT needs a whole number of rows, 1 or more".into()),
            };
        }
        if self.word("RELATED") {
            let first = self.hop()?;
            let mut then = Vec::new();
            while self.word("THEN") {
                then.push(self.hop()?);
            }
            self.expect_word("TAKE")?;
            let mut columns = Vec::new();
            loop {
                columns.push(self.related_column()?);
                if !self.token(&Token::Comma) {
                    break;
                }
            }
            return Ok(Step::Related {
                relationship: first.relationship,
                reverse: first.reverse,
                then,
                columns,
            });
        }
        if self.word("APPEND") {
            return Ok(Step::Append {
                right: self.input()?,
            });
        }
        if self.word("UNPIVOT") {
            let columns = self.columns()?;
            self.expect_word("INTO")?;
            let name = self.column()?;
            self.expect(&Token::Comma)?;
            let value = self.column()?;
            return Ok(Step::Unpivot {
                columns,
                name,
                value,
            });
        }
        if self.words(&["CHANGE", "TYPE"]) {
            let columns = self.columns()?;
            self.expect_word("TO")?;
            let to = if self.word("NUMBER") {
                ValueType::Number
            } else if self.words(&["WHOLE", "NUMBER"]) {
                ValueType::Whole
            } else if self.word("TEXT") {
                ValueType::Text
            } else if self.word("DATE") {
                ValueType::Date
            } else if self.words(&["TRUE", "OR", "FALSE"]) {
                ValueType::TrueFalse
            } else {
                return Err(format!(
                    "after TO, say NUMBER, WHOLE NUMBER, TEXT, DATE or TRUE OR FALSE; found {}",
                    self.found()
                ));
            };
            return Ok(Step::ChangeType { columns, to });
        }
        if self.words(&["FILL", "DOWN"]) {
            return Ok(Step::FillDown {
                columns: self.columns()?,
            });
        }
        if self.word("SPLIT") {
            let column = self.column()?;
            self.expect_word("AT")?;
            let separator = self.text()?;
            self.expect_word("INTO")?;
            let into = self.columns()?;
            return Ok(Step::SplitColumn {
                column,
                separator,
                into,
            });
        }
        if self.word("REPLACE") {
            let find = self.literal()?;
            self.expect_word("WITH")?;
            let replace = self.literal()?;
            self.expect_word("IN")?;
            let columns = self.columns()?;
            return Ok(Step::ReplaceValues {
                columns,
                find,
                replace,
            });
        }
        Err(format!(
            "{} does not start a step. Steps start with FILTER, SELECT, DROP, RENAME, ADD COLUMN, GROUP, JOIN, PIVOT, DISTINCT, SORT BY, LIMIT, APPEND, UNPIVOT, CHANGE TYPE, FILL DOWN, SPLIT or REPLACE",
            match self.peek() {
                Token::Word(w) => format!("\"{}\"", w.value),
                _ => self.found(),
            }
        ))
    }
}

fn add_column(n: ColumnName, e: &sql::Expr) -> R<Step> {
    if let sql::Expr::Function(f) = e
        && let Some(over) = &f.over
    {
        let fname = function_word(&f.name)?;
        let function = window_by_name(&fname).ok_or_else(|| {
            format!(
                "{fname} cannot be used with OVER; use RUNNING_TOTAL, RANK, ROW_NUMBER, PERCENT_OF_TOTAL, PREVIOUS or NEXT"
            )
        })?;
        let args = plain_args(f)?;
        let column = match args.as_slice() {
            [] => None,
            [a] => Some(column_of(a)?),
            _ => return Err(format!("{fname} takes one column")),
        };
        let WindowType::WindowSpec(spec) = over else {
            return Err("write the window in brackets, as OVER (PARTITION BY … ORDER BY …)".into());
        };
        if spec.window_name.is_some() || spec.window_frame.is_some() {
            return Err("OVER takes only PARTITION BY and ORDER BY".into());
        }
        let partition_by = spec
            .partition_by
            .iter()
            .map(column_of)
            .collect::<R<Vec<_>>>()?;
        let order_by = spec
            .order_by
            .iter()
            .map(|o| {
                if o.options.nulls_first.is_some() || o.with_fill.is_some() {
                    return Err("ORDER BY takes column names with ASC or DESC".to_owned());
                }
                let descending = match &o.options.sort {
                    None | Some(OrderBySort::Asc) => false,
                    Some(OrderBySort::Desc) => true,
                    Some(OrderBySort::Using(_)) => {
                        return Err("ORDER BY takes column names with ASC or DESC".to_owned());
                    }
                };
                Ok(SortKey {
                    column: column_of(&o.expr)?,
                    descending,
                })
            })
            .collect::<R<Vec<_>>>()?;
        return Ok(Step::Window {
            name: n,
            function,
            column,
            partition_by,
            order_by,
        });
    }
    Ok(Step::CalculatedColumn {
        name: n,
        expr: expr(e)?,
    })
}

fn column_of(e: &sql::Expr) -> R<ColumnName> {
    match e {
        sql::Expr::Identifier(i) => col(&i.value),
        _ => Err(format!("expected a column name, found {e}")),
    }
}

fn function_word(n: &sql::ObjectName) -> R<String> {
    match n.0.as_slice() {
        [ObjectNamePart::Identifier(i)] if i.quote_style.is_none() => {
            Ok(i.value.to_ascii_uppercase())
        }
        _ => Err(format!("{n} is not a function this editor knows")),
    }
}

fn plain_args(f: &sql::Function) -> R<Vec<&sql::Expr>> {
    let name = &f.name;
    if f.filter.is_some()
        || f.null_treatment.is_some()
        || !f.within_group.is_empty()
        || !matches!(f.parameters, FunctionArguments::None)
        || f.uses_odbc_syntax
    {
        return Err(format!("{name}: only plain arguments are allowed"));
    }
    match &f.args {
        FunctionArguments::None => Ok(Vec::new()),
        FunctionArguments::Subquery(_) => Err(format!("{name}: sub-queries are not allowed")),
        FunctionArguments::List(l) => {
            if l.duplicate_treatment.is_some() || !l.clauses.is_empty() {
                return Err(format!("{name}: only plain arguments are allowed"));
            }
            l.args
                .iter()
                .map(|a| match a {
                    FunctionArg::Unnamed(FunctionArgExpr::Expr(e)) => Ok(e),
                    _ => Err(format!("{name}: only plain arguments are allowed")),
                })
                .collect()
        }
    }
}

fn number(s: &str, negative: bool) -> Option<Value> {
    let s = s.replace('_', "");
    let signed = if negative { format!("-{s}") } else { s };
    if signed.contains(['.', 'e', 'E']) {
        signed
            .parse::<f64>()
            .ok()
            .filter(|f| f.is_finite())
            .map(Value::Float)
    } else {
        signed.parse::<i64>().ok().map(Value::Int).or_else(|| {
            signed
                .parse::<f64>()
                .ok()
                .filter(|f| f.is_finite())
                .map(Value::Float)
        })
    }
}

/// A literal value, or `None` when `e` is not one.
fn literal_value(e: &sql::Expr) -> Option<Value> {
    match e {
        sql::Expr::Value(v) => match &v.value {
            sql::Value::Null => Some(Value::Null(())),
            sql::Value::Boolean(b) => Some(Value::Bool(*b)),
            sql::Value::Number(n, false) => number(n, false),
            sql::Value::SingleQuotedString(s) => Some(Value::Text(s.clone())),
            _ => None,
        },
        sql::Expr::UnaryOp {
            op: UnaryOperator::Minus,
            expr,
        } => match &**expr {
            sql::Expr::Value(v) => match &v.value {
                sql::Value::Number(n, false) => number(n, true),
                _ => None,
            },
            _ => None,
        },
        sql::Expr::TypedString(t) if t.data_type == DataType::Date && !t.uses_odbc_syntax => {
            match &t.value.value {
                sql::Value::SingleQuotedString(s) if is_iso_date(s) => {
                    Some(Value::Date(DateValue { date: s.clone() }))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

const IF_TAKES: &str = "IF takes a test and one or two values: IF(Sales > 0, Cost / Sales, 0)";

/// Reads one formula and nothing after it.
pub(crate) fn expr_from_text(text: &str) -> R<Expr> {
    let mut r = Reader::new(text, &[])?;
    let e = r.p.parse_expr().map_err(clean)?;
    if r.peek() != Token::EOF {
        return Err(format!("{} can't stand there", r.found()));
    }
    expr(&e)
}

fn expr(e: &sql::Expr) -> R<Expr> {
    if let Some(v) = literal_value(e) {
        return Ok(Expr::Literal { value: v });
    }
    Ok(match e {
        sql::Expr::Identifier(i) => Expr::Column {
            name: col(&i.value)?,
        },
        sql::Expr::Nested(inner) => expr(inner)?,
        sql::Expr::BinaryOp { left, op, right } => {
            let op = match op {
                BinaryOperator::Plus => BinaryOp::Add,
                BinaryOperator::Minus => BinaryOp::Sub,
                BinaryOperator::Multiply => BinaryOp::Mul,
                BinaryOperator::Divide => BinaryOp::Div,
                BinaryOperator::StringConcat => {
                    return Err("use CONCAT(a, b) to join text".into());
                }
                other => {
                    return Err(format!(
                        "\"{other}\" gives true or false; a column's formula needs CASE WHEN … THEN … END for that"
                    ));
                }
            };
            Expr::Binary {
                op,
                left: Box::new(expr(left)?),
                right: Box::new(expr(right)?),
            }
        }
        sql::Expr::UnaryOp {
            op: UnaryOperator::Minus,
            expr: inner,
        } => Expr::Negate {
            expr: Box::new(expr(inner)?),
        },
        sql::Expr::UnaryOp {
            op: UnaryOperator::Plus,
            expr: inner,
        } => expr(inner)?,
        sql::Expr::Ceil { expr: x, field } | sql::Expr::Floor { expr: x, field } => {
            if !matches!(
                field,
                CeilFloorKind::DateTimeField(DateTimeField::NoDateTime)
            ) {
                return Err("CEIL and FLOOR take one number".into());
            }
            Expr::Call {
                function: if matches!(e, sql::Expr::Ceil { .. }) {
                    Function::Ceil
                } else {
                    Function::Floor
                },
                args: vec![expr(x)?],
            }
        }
        sql::Expr::Trim {
            expr: x,
            trim_where: None,
            trim_what: None,
            trim_characters: None,
        } => Expr::Call {
            function: Function::Trim,
            args: vec![expr(x)?],
        },
        sql::Expr::Function(f) => {
            if f.over.is_some() {
                return Err(
                    "OVER is allowed only as a whole new column: ADD COLUMN Name = RANK() OVER (…)"
                        .into(),
                );
            }
            let fname = function_word(&f.name)?;
            // As in Excel: another way to write CASE WHEN.
            if fname == "IF" {
                let [test, then, rest @ ..] = &plain_args(f)?[..] else {
                    return Err(IF_TAKES.into());
                };
                let otherwise = match rest {
                    [] => None,
                    [e] => Some(Box::new(expr(e)?)),
                    _ => return Err(IF_TAKES.into()),
                };
                return Ok(Expr::Case {
                    when: vec![CaseBranch {
                        condition: condition(test)?,
                        then: expr(then)?,
                    }],
                    otherwise,
                });
            }
            if fname == SETTING {
                return match plain_args(f)?.as_slice() {
                    [e] if let Some(Value::Text(name)) = literal_value(e) => {
                        Ok(Expr::Setting { name: col(&name)? })
                    }
                    _ => Err("SETTING takes one name in quotes: SETTING('Period')".into()),
                };
            }
            let function = function_by_name(&fname).ok_or_else(|| {
                if matches!(
                    fname.as_str(),
                    "CONTAINS" | "STARTS_WITH" | "ENDS_WITH" | "MATCHES"
                ) {
                    format!("{fname} gives true or false; use it in FILTER or in CASE WHEN")
                } else {
                    format!(
                        "{fname} is not one of the functions steps can use: {}",
                        ALL_FUNCTIONS
                            .iter()
                            .map(|f| function_name(*f))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            })?;
            let args = plain_args(f)?
                .into_iter()
                .map(expr)
                .collect::<R<Vec<_>>>()?;
            Expr::Call { function, args }
        }
        sql::Expr::Case {
            operand,
            conditions,
            else_result,
            ..
        } => {
            if operand.is_some() {
                return Err(
                    "write CASE WHEN condition THEN value …, not CASE column WHEN …".into(),
                );
            }
            Expr::Case {
                when: conditions
                    .iter()
                    .map(|w| {
                        Ok(CaseBranch {
                            condition: condition(&w.condition)?,
                            then: expr(&w.result)?,
                        })
                    })
                    .collect::<R<Vec<_>>>()?,
                otherwise: match else_result {
                    Some(x) => Some(Box::new(expr(x)?)),
                    None => None,
                },
            }
        }
        sql::Expr::CompoundIdentifier(_) => {
            return Err(format!(
                "{e}: name one column; put a name with a dot in double quotes"
            ));
        }
        sql::Expr::Value(_) | sql::Expr::TypedString(_) => {
            return Err(format!(
                "{e} is not a value steps can use: write numbers, 'text', DATE '2024-12-31', TRUE, FALSE or NULL"
            ));
        }
        _ => {
            return Err(format!("{e} is not something a step can calculate"));
        }
    })
}

fn flatten(e: &sql::Expr, op: &BinaryOperator, out: &mut Vec<Condition>) -> R<()> {
    match e {
        sql::Expr::BinaryOp { left, op: o, right } if o == op => {
            flatten(left, op, out)?;
            flatten(right, op, out)
        }
        _ => {
            out.push(condition(e)?);
            Ok(())
        }
    }
}

fn condition(e: &sql::Expr) -> R<Condition> {
    Ok(match e {
        sql::Expr::Nested(inner) => condition(inner)?,
        sql::Expr::BinaryOp {
            op: op @ (BinaryOperator::And | BinaryOperator::Or),
            ..
        } => {
            let mut conditions = Vec::new();
            flatten(e, op, &mut conditions)?;
            if *op == BinaryOperator::And {
                Condition::All { conditions }
            } else {
                Condition::Any { conditions }
            }
        }
        sql::Expr::UnaryOp {
            op: UnaryOperator::Not,
            expr: inner,
        } => Condition::Not {
            condition: Box::new(condition(inner)?),
        },
        sql::Expr::BinaryOp { left, op, right } => {
            let op = match op {
                BinaryOperator::Eq => CompareOp::Eq,
                BinaryOperator::NotEq => CompareOp::Ne,
                BinaryOperator::Lt => CompareOp::Lt,
                BinaryOperator::LtEq => CompareOp::Le,
                BinaryOperator::Gt => CompareOp::Gt,
                BinaryOperator::GtEq => CompareOp::Ge,
                other => {
                    return Err(format!(
                        "\"{other}\" does not compare; use =, <>, <, <=, > or >="
                    ));
                }
            };
            Condition::Compare {
                left: expr(left)?,
                op,
                right: expr(right)?,
            }
        }
        sql::Expr::IsNull(x) => Condition::IsNull {
            expr: expr(x)?,
            null: true,
        },
        sql::Expr::IsNotNull(x) => Condition::IsNull {
            expr: expr(x)?,
            null: false,
        },
        sql::Expr::In {
            expr: x,
            target,
            negated,
            global: false,
        } => {
            let sql::InTarget::List(list) = target else {
                return Err("IN lists only values, as in Branch IN ('Dhaka', 'Khulna')".into());
            };
            let values = list
                .iter()
                .map(|v| {
                    literal_value(v)
                        .ok_or_else(|| format!("IN lists only values; {v} is not a value"))
                })
                .collect::<R<Vec<_>>>()?;
            let c = Condition::In {
                expr: expr(x)?,
                values,
            };
            if *negated {
                Condition::Not {
                    condition: Box::new(c),
                }
            } else {
                c
            }
        }
        sql::Expr::Function(f) if f.over.is_none() => {
            let fname = function_word(&f.name)?;
            let op = match fname.as_str() {
                "CONTAINS" => TextOp::Contains,
                "STARTS_WITH" => TextOp::StartsWith,
                "ENDS_WITH" => TextOp::EndsWith,
                "MATCHES" => TextOp::MatchesPattern,
                _ => {
                    return Err(format!(
                        "{fname}(…) is not a condition; compare it, as in {fname}(…) > 0"
                    ));
                }
            };
            let args = plain_args(f)?;
            let (target, needle, case_sensitive) = match args.as_slice() {
                [a, b] => (a, b, false),
                [a, b, sql::Expr::Identifier(c)]
                    if c.quote_style.is_none() && c.value.eq_ignore_ascii_case("MATCH_CASE") =>
                {
                    (a, b, true)
                }
                _ => {
                    return Err(format!(
                        "write {fname}(column, 'text'), adding , MATCH_CASE for exact upper and lower case"
                    ));
                }
            };
            let Some(Value::Text(text)) = literal_value(needle) else {
                return Err(format!("{fname} looks for 'text' in single quotes"));
            };
            Condition::Text {
                expr: expr(target)?,
                op,
                text,
                case_sensitive,
            }
        }
        sql::Expr::Like { .. } | sql::Expr::ILike { .. } => {
            return Err(
                "LIKE is not used here; use CONTAINS(col, 'x'), STARTS_WITH, ENDS_WITH or MATCHES"
                    .into(),
            );
        }
        sql::Expr::Between { .. } => {
            return Err("write BETWEEN as two comparisons: col >= a AND col <= b".into());
        }
        _ => {
            return Err(format!(
                "{e} is not a condition; compare something, as in Amount > 100"
            ));
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Vec<(String, Id)> {
        vec![
            ("branches".into(), Id::new("p_branches").expect("id")),
            ("rates".into(), Id::new("p_rates").expect("id")),
        ]
    }

    fn read(text: &str) -> Result<StepsText, LineError> {
        steps_from_text(text, &names(), &Limits::default())
    }

    fn round_trip(text: &str) -> StepsText {
        let first = read(text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        let written = steps_to_text(&first.steps, &first.off, &names()).expect("write");
        let again = read(&written).unwrap_or_else(|e| panic!("{e}\n{written}"));
        assert_eq!(first, again, "{written}");
        let rewritten = steps_to_text(&again.steps, &again.off, &names()).expect("write");
        assert_eq!(written, rewritten);
        first
    }

    #[test]
    fn every_kind_of_step_round_trips() {
        let text = "\
FILTER Amount > 100 AND (Branch IN ('Dhaka', 'Khulna') OR Branch IS NULL);
FILTER NOT (CONTAINS(Name, 'ltd')) AND STARTS_WITH(Code, 'A', MATCH_CASE);
FILTER \"Due date\" >= DATE '2024-01-31' AND Paid IS NOT NULL AND ENDS_WITH(Code, 'x') AND MATCHES(Code, '^[A-Z]+$');
SELECT Branch, Amount, \"Due date\", Code, Name, Paid;
DROP Paid;
RENAME Branch AS \"শাখা\", Amount AS Taka;
ADD COLUMN Tax = Taka * 0.15 + (Taka - 2) / -3;
ADD COLUMN Band = CASE WHEN Taka > 1000 THEN 'big' WHEN Taka > 10 THEN 'mid' ELSE 'small' END;
ADD COLUMN Up = UPPER(TRIM(Name));
ADD COLUMN R = ROUND(CEIL(Taka) + FLOOR(-Taka) + ABS(-(5)), 2);
ADD COLUMN Y = YEAR(\"Due date\") + MONTH_END(\"Due date\");
ADD COLUMN Running = RUNNING_TOTAL(Taka) OVER (PARTITION BY \"শাখা\" ORDER BY \"Due date\" DESC, Code);
ADD COLUMN N = ROW_NUMBER() OVER (ORDER BY Code);
-- SORT BY Taka DESC, Code;
JOIN LEFT branches ON \"শাখা\" = Code AND Code = Code2 TAKE Region, Manager AS Boss;
JOIN INNER SOURCE src_one ON Code = Code;
APPEND rates;
APPEND VIEW p_other;
GROUP BY \"শাখা\", Region: SUM(Taka) AS Total, COUNT(*) AS Rows, COUNT(DISTINCT Code) AS Codes, AVG(Taka) AS Mean WITH SUBTOTALS;
GROUP: MEDIAN(Total) AS Mid, COUNT(Total) AS N WITH GRAND TOTAL;
PIVOT Month VALUES ('Jan' AS Jan, 2 AS Feb, DATE '2024-03-01' AS Mar) USING SUM(Taka), MAX(Taka) AS (JanMax, FebMax, MarMax) ROWS Region;
PIVOT Month VALUES ('Jan' AS Jan) USING COUNT(*);
PIVOT Month VALUES ('Jan' AS Jan) USING SUM(Taka), COUNT(*) AS (N) TOTAL AS (\"Total\", \"All\") ROWS Region, Code WITH SUBTOTALS ON TOP;
PIVOT Month VALUES ('Jan' AS Jan) USING SUM(Taka) ROWS Region WITH GRAND TOTAL;
GROUP BY Region, Code: SUM(Taka) AS T WITH SUBTOTALS ON TOP;
DISTINCT;
LIMIT 50;
UNPIVOT Jan, Feb INTO Month, Amount;
CHANGE TYPE Jan, Feb TO WHOLE NUMBER;
CHANGE TYPE Ok TO TRUE OR FALSE;
FILL DOWN Region;
SPLIT Code AT '-' INTO Part1, Part2;
REPLACE NULL WITH 0 IN Jan, Feb;
REPLACE 'it''s' WITH 1.5 IN Code;
RELATED link1 TAKE Region, Manager AS Boss;
RELATED link2 REVERSE TAKE \"Related\";
RELATED link1 THEN link3 REVERSE THEN link2 TAKE Region AS \"Then\";
RELATED link2 REVERSE TAKE SUM(Amount) AS Amount, COUNT(Id) AS Deals;
";
        let got = round_trip(text);
        assert_eq!(got.steps.len(), 36);
        assert_eq!(got.off, vec![13]);
        assert!(matches!(
            got.steps[13],
            Step::Sort { ref by } if by.len() == 2 && by[0].descending
        ));
    }

    #[test]
    fn writing_quotes_names_that_need_it() {
        let steps = vec![Step::Select {
            columns: vec![
                col("Amount").expect("c"),
                col("Due date").expect("c"),
                col("Year").expect("c"),
                col("filter").expect("c"),
                col("say \"hi\"").expect("c"),
                col("2024").expect("c"),
            ],
        }];
        let t = steps_to_text(&steps, &[], &names()).expect("write");
        assert_eq!(
            t,
            "SELECT Amount, \"Due date\", \"Year\", \"filter\", \"say \"\"hi\"\"\", \"2024\";\n"
        );
        assert_eq!(read(&t).expect("read").steps, steps);
    }

    #[test]
    fn numbers_keep_their_kind() {
        let t = "FILTER a = 1 AND b = 1.0 AND c = -2 AND d = -2.5 AND e = 1e3 AND f = -9223372036854775808";
        let got = round_trip(t);
        let Step::Filter {
            condition: Condition::All { conditions },
        } = &got.steps[0]
        else {
            panic!("not a filter");
        };
        let rights: Vec<_> = conditions
            .iter()
            .map(|c| match c {
                Condition::Compare {
                    right: Expr::Literal { value },
                    ..
                } => value.clone(),
                _ => panic!("not a comparison"),
            })
            .collect();
        assert_eq!(
            rights,
            vec![
                Value::Int(1),
                Value::Float(1.0),
                Value::Int(-2),
                Value::Float(-2.5),
                Value::Float(1000.0),
                Value::Int(i64::MIN),
            ]
        );
    }

    #[test]
    fn nested_groups_keep_their_shape() {
        let a = |n: &str| Condition::IsNull {
            expr: Expr::Column {
                name: col(n).expect("c"),
            },
            null: true,
        };
        let steps = vec![Step::Filter {
            condition: Condition::All {
                conditions: vec![
                    Condition::All {
                        conditions: vec![a("x"), a("y")],
                    },
                    Condition::Any {
                        conditions: vec![a("z"), a("w")],
                    },
                    Condition::Not {
                        condition: Box::new(a("v")),
                    },
                ],
            },
        }];
        let t = steps_to_text(&steps, &[], &names()).expect("write");
        assert_eq!(
            t,
            "FILTER (x IS NULL AND y IS NULL)\n    AND (z IS NULL OR w IS NULL)\n    AND NOT (v IS NULL);\n"
        );
        assert_eq!(read(&t).expect("read").steps, steps);
    }

    #[test]
    fn bad_lines_say_which_line_and_change_nothing() {
        let cases = [
            ("FILTER a > 1;\nSELEC a", 2, "does not start a step"),
            ("\n\nFILTER a LIKE '%x%'", 3, "CONTAINS"),
            (
                "ADD COLUMN x = read_csv('/etc/passwd')",
                1,
                "not one of the functions",
            ),
            ("FILTER a IN (SELECT 1)", 1, "IN lists only values"),
            (
                "ADD COLUMN x = (SELECT 1)",
                1,
                "not something a step can calculate",
            ),
            ("FILTER a > 1 DROP b", 1, "ends before"),
            ("SELECT a, a", 1, "appears twice"),
            ("LIMIT 0", 1, "whole number"),
            ("LIMIT 99999999999", 1, ""),
            ("JOIN LEFT nothing ON a = b", 1, "no Data view called"),
            ("JOIN SIDEWAYS branches ON a = b", 1, "INNER, LEFT"),
            ("-- FILTER a > 1\nDROP b;", 2, "every one of its lines"),
            ("FILTER a > 1\nDROP b", 2, "end the step before it with ;"),
            ("FILTER a > 1\n  AND b <\n  AND c = 2;", 3, ""),
            ("FILTER a = 'open", 1, "not closed"),
            ("FILTER a", 1, "not a condition"),
            ("ADD COLUMN x = a > 1", 1, "CASE WHEN"),
            (
                "ADD COLUMN x = SUM(a) OVER ()",
                1,
                "cannot be used with OVER",
            ),
            ("GROUP BY a: LIST(b) AS c", 1, "not a summary"),
            ("FILTER a = DATE '2024-13-45'", 1, "not a value"),
            ("FILTER a = 'x' COLLATE nocase", 1, ""),
            ("FILTER a.b = 1", 1, "double quotes"),
            ("ADD COLUMN x = a || b", 1, "CONCAT"),
        ];
        for (text, line, want) in cases {
            let err = read(text).expect_err(text);
            assert_eq!(err.line, line, "{text}: {err}");
            assert!(err.message.contains(want), "{text}: {err}");
        }
    }

    #[test]
    fn limits_apply() {
        let limits = Limits {
            max_steps: 2,
            ..Limits::default()
        };
        let err = steps_from_text("DISTINCT;\nDISTINCT;\nDISTINCT", &names(), &limits)
            .expect_err("too many");
        assert_eq!(err.line, 3);
        let deep = format!("ADD COLUMN x = {}1{}", "(".repeat(200), ")".repeat(200));
        assert!(read(&deep).is_err());
        let long = "\n".repeat(MAX_TEXT_LINES + 1);
        assert_eq!(read(&long).expect_err("lines").line, 0);
    }

    #[test]
    fn line_breaks_in_text_cannot_be_written() {
        let steps = vec![Step::ReplaceValues {
            columns: vec![col("a").expect("c")],
            find: Value::Text("x\ny".into()),
            replace: Value::Null(()),
        }];
        let err = steps_to_text(&steps, &[], &names()).expect_err("line break");
        assert_eq!(err.line, 1);
    }

    #[test]
    fn empty_text_is_no_steps() {
        assert_eq!(
            read("  \n\n").expect("empty"),
            StepsText {
                steps: Vec::new(),
                off: Vec::new()
            }
        );
    }

    #[test]
    fn steps_may_run_over_lines() {
        let text = "\
-- a note after two dashes is skipped
FILTER Amount > 100   -- big ones
    AND Name = 'semi;colon';
GROUP BY Branch:
    SUM(Amount) AS Total,
    COUNT(*) AS Rows
    WITH GRAND TOTAL;
-- SORT BY Total
--     DESC;
LIMIT 5; DISTINCT
";
        let err = read(text).expect_err("a note line is read as a switched-off step");
        assert_eq!(err.line, 2);
        let got = read(&text.replacen("-- a note after two dashes is skipped\n", "", 1))
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(got.steps.len(), 5);
        assert_eq!(got.off, vec![2]);
        assert!(matches!(
            &got.steps[0],
            Step::Filter { condition: Condition::All { conditions } } if conditions.len() == 2
        ));
        assert!(matches!(&got.steps[4], Step::Distinct));
    }

    #[test]
    fn long_steps_are_written_over_lines() {
        let text = "GROUP BY Branch: SUM(Amount) AS Total, COUNT(*) AS Rows, AVG(Amount) AS Mean WITH GRAND TOTAL; \
                    JOIN LEFT branches ON Branch = Code AND Region = Area TAKE Region, Manager AS Boss, Phone; \
                    LIMIT 5";
        let tidy = tidy_steps_text(text, &names(), &Limits::default()).expect("tidy");
        assert_eq!(
            tidy,
            "GROUP BY Branch:\n    SUM(Amount) AS \"Total\",\n    COUNT(*) AS \"Rows\",\n    AVG(Amount) AS Mean\n    WITH GRAND TOTAL;\n\
             JOIN LEFT branches\n    ON Branch = Code\n    AND Region = Area\n    TAKE Region, Manager AS Boss, Phone;\n\
             LIMIT 5;\n"
        );
        let off = steps_to_text(&read(text).expect("read").steps, &[0], &names()).expect("write");
        assert!(off.lines().take(5).all(|l| l.starts_with("-- ")), "{off}");
        assert_eq!(read(&off).expect("read").off, vec![0]);
    }
}
