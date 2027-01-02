//! The Visual Pipeline AST stored in `data_queries.json` (blueprint §4.1).
//!
//! Everything a user can build in the Applied Steps panel is one of these
//! typed values. There is deliberately no variant that carries SQL text, a
//! function name chosen by the user, a file path inside a step, or a DuckDB
//! setting: the compiler turns this closed vocabulary into SQL, so statements
//! such as `COPY ... TO`, `ATTACH`, `INSTALL`, `LOAD` or `SET` cannot be
//! expressed at all.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::PipelineError;
use crate::arrange::Arrange;
use crate::formula::Calculated;
use crate::names::{ColumnName, Id};
use crate::source::Source;

/// Current `data_queries.json` schema version.
pub const DATA_QUERIES_VERSION: u32 = 1;

/// The whole `data_queries.json` part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DataQueries {
    /// Schema version; must equal [`DATA_QUERIES_VERSION`].
    pub version: u32,
    /// Data sources (linked files, pasted data, embedded snapshots).
    #[serde(default)]
    pub sources: Vec<Source>,
    /// Saved pipelines (Applied Steps stacks).
    #[serde(default)]
    pub pipelines: Vec<Pipeline>,
    /// What SQL changed in this document's SQL tables, oldest first (part
    /// 4b-6b). A record only: DocuGrid never runs these statements again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub change_log: Vec<ChangeEntry>,
    /// The "saved here" mark over the saved SQL views (part 4b-6b-2): 64 hex
    /// characters of HMAC-SHA-256 made with a key that only the Windows
    /// account that saved the file holds. The host checks it on open; a
    /// file without a valid mark shows its views in the Trust Banner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_mark: Option<String>,
    /// Links between Data panel tables (part 4b-7d): set once, then a
    /// Related columns step, a pivot or a chart reads the other table's
    /// columns without a Merge step of its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub relationships: Vec<Relationship>,
}

/// Most relationships one document keeps.
pub const MAX_RELATIONSHIPS: usize = 64;

/// A link between two Data panel tables, like a relationship in Power BI's
/// model view: a column of the "many" table matches a column of the "one"
/// table, whose values should each appear once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Relationship {
    /// Relationship ID (its own namespace; `link1`, `link2`, ...).
    pub id: Id,
    /// The table whose key may repeat (sales rows, say).
    pub many: Id,
    /// Its matching column.
    pub many_column: ColumnName,
    /// The table whose key should appear once (customers, say).
    pub one: Id,
    /// Its matching column.
    pub one_column: ColumnName,
    /// One to many, or one to one.
    #[serde(default)]
    pub kind: Cardinality,
}

/// How rows of two linked tables match.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Cardinality {
    /// Each row of the "one" table matches any number of "many" rows.
    #[default]
    OneToMany,
    /// Each row matches at most one row on the other side, so columns can
    /// be read either way.
    OneToOne,
}

/// Most entries the change log keeps (the oldest go first).
pub const MAX_CHANGE_LOG: usize = 500;
/// Longest statement the change log keeps, in characters.
pub const MAX_LOGGED_SQL_CHARS: usize = 4_000;

/// One SQL change to a SQL table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeEntry {
    /// When it ran (`YYYY-MM-DDTHH:MM:SSZ`).
    pub at: String,
    /// The statement as typed (cut to [`MAX_LOGGED_SQL_CHARS`]), or `UNDO`.
    pub statement: String,
    /// The SQL table's name.
    pub table: String,
    /// Rows it changed (rows in the table, for CREATE).
    pub rows: u64,
    /// BLAKE3 of the table's saved bytes before, if it existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    /// BLAKE3 of the table's saved bytes after, unless it was dropped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

/// One Applied Steps stack.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pipeline {
    /// Pipeline ID (unique across sources and pipelines).
    pub id: Id,
    /// Where the rows come from.
    pub input: Input,
    /// Steps, applied in order.
    #[serde(default)]
    pub steps: Vec<Step>,
    /// Steps switched off (by position): kept, but skipped when it runs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub off: Vec<usize>,
    /// The name shown for a view built on another pipeline (a pivot table,
    /// say); pipelines on a source show the source's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The pivot table builder's layout for a view it made, so the builder
    /// can open it again ("Edit pivot"). Only the builder reads it; the
    /// steps alone decide the rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pivot: Option<PivotLayout>,
}

/// Longest pipeline name, in characters.
pub const MAX_PIPELINE_NAME_CHARS: usize = 200;

/// How a pivot view was laid out in the pivot table builder.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PivotLayout {
    /// Fields in Filters, each with the values kept.
    #[serde(default)]
    pub filters: Vec<PivotFilter>,
    /// Fields in Rows, in order.
    #[serde(default)]
    pub rows: Vec<ColumnName>,
    /// Fields in Columns, in order.
    #[serde(default)]
    pub columns: Vec<ColumnName>,
    /// Fields in Values, each with its summary.
    #[serde(default)]
    pub values: Vec<PivotSummary>,
    /// Total rows asked for (used when there are rows).
    #[serde(default)]
    pub totals: GroupTotals,
    /// Each subtotal stands above its group; the grand total stays last.
    #[serde(default, skip_serializing_if = "is_false")]
    pub subtotals_on_top: bool,
    /// A Total column after the columns of each summary (used when there are
    /// columns).
    #[serde(default, skip_serializing_if = "is_false")]
    pub total_column: bool,
    /// How the rows stand in the report. This and the fields below change
    /// only the report's table, never the rows that the steps give.
    #[serde(default, skip_serializing_if = "PivotForm::is_tabular")]
    pub form: PivotForm,
    /// A group's label stands only in its first row, not in each.
    #[serde(default, skip_serializing_if = "is_false")]
    pub labels_once: bool,
    /// An empty line after each group.
    #[serde(default, skip_serializing_if = "is_false")]
    pub blank_lines: bool,
    /// The closed groups, which show only their subtotal: each as its label,
    /// after those of the groups that it is in.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub closed: Vec<Vec<String>>,
    /// The order of its fields, each as the pivot commands take it: "Branch
    /// by Sum of Amount", "Month descending".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sort: Vec<String>,
    /// What is kept, each as the pivot commands take it: "Branch top 10 by
    /// Sum of Amount", "Branch contains Dhaka".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<String>,
    /// Its calculated fields, each as the pivot commands take it: "Profit =
    /// Sales - Cost". A summary with the function `formula` names one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub calculated: Vec<String>,
}

/// How a pivot table's row labels stand in the report.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum PivotForm {
    /// A column for each field, with a group's label beside its first row.
    #[default]
    Tabular,
    /// A column for each field, with a row for each group's name.
    Outline,
    /// One column for all fields, each group's rows moved in under its name.
    Compact,
}

impl PivotForm {
    #[allow(clippy::trivially_copy_pass_by_ref)] // as serde calls it
    fn is_tabular(&self) -> bool {
        *self == Self::Tabular
    }
}

/// A field in a pivot layout's Filters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PivotFilter {
    /// The filtered column.
    pub column: ColumnName,
    /// Values kept; empty when every value is kept.
    #[serde(default)]
    pub keep: Vec<Value>,
    /// The document setting whose value is kept, in place of `keep`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setting: Option<ColumnName>,
}

/// A field in a pivot layout's Values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PivotSummary {
    /// The summarised column (none for a plain row count).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<ColumnName>,
    /// How it is summarised.
    pub function: Aggregate,
    /// The number format of its columns in a Calc table made from the pivot:
    /// a preset (`thousands`) or a code as in Excel (`#,##0.0`). Left out,
    /// the table's own stays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// How its values are shown; left out, as they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show: Option<ShowAs>,
}

/// Longest number format, in characters.
pub const MAX_FORMAT_CHARS: usize = 100;

impl PivotLayout {
    fn validate(&self, limits: &Limits) -> Result<(), PipelineError> {
        let bad = |what: &str| PipelineError::Value(format!("pivot layout: {what}"));
        for (len, what) in [
            (self.filters.len(), "too many filters"),
            (self.rows.len(), "too many row fields"),
            (self.columns.len(), "too many column fields"),
            (self.values.len(), "too many value fields"),
            (self.closed.len(), "too many closed groups"),
        ] {
            if len > limits.max_list_items {
                return Err(bad(what));
            }
        }
        for f in &self.filters {
            if f.keep.len() > limits.max_list_items {
                return Err(bad("too many kept values"));
            }
            f.keep.iter().try_for_each(|v| v.validate(limits))?;
        }
        for list in [&self.sort, &self.conditions, &self.calculated] {
            let long = |t: &String| {
                t.chars().count() > limits.max_text_value_chars || t.chars().any(char::is_control)
            };
            if list.len() > limits.max_list_items || list.iter().any(long) {
                return Err(bad(
                    "its order, conditions or calculated fields are too long",
                ));
            }
        }
        for path in &self.closed {
            if path.is_empty()
                || path.len() >= self.rows.len().max(1)
                || path
                    .iter()
                    .any(|l| l.chars().count() > limits.max_text_value_chars)
            {
                return Err(bad("a closed group is no group of its rows"));
            }
        }
        for v in &self.values {
            check_agg(v.function, v.column.as_ref())
                .map_err(|_| bad("a summary needs a column"))?;
            if let Some(f) = &v.format
                && (f.trim().is_empty()
                    || f.chars().count() > MAX_FORMAT_CHARS
                    || f.chars().any(char::is_control))
            {
                return Err(bad("a number format has 1 to 100 characters"));
            }
            if let Some(show) = &v.show {
                let fields: Vec<&ColumnName> = self.rows.iter().chain(&self.columns).collect();
                // The steps know whether a calculated field adds up.
                let adds_up = v.function.adds_up() || v.function == Aggregate::Formula;
                show.validate(adds_up, &fields, limits)?;
            }
        }
        Ok(())
    }
}

/// What a pipeline (or the right side of a join) reads from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Input {
    /// A data source by ID.
    Source(Id),
    /// The output of another pipeline by ID.
    Pipeline(Id),
}

/// A literal value. In SQL it is always a bound parameter, never inline text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Value {
    /// JSON `null`.
    Null(()),
    /// JSON `true` / `false`.
    Bool(bool),
    /// A JSON integer that fits in `i64`.
    Int(i64),
    /// Any other JSON number (must be finite).
    Float(f64),
    /// A JSON string (at most [`Limits::max_text_value_chars`] characters).
    Text(String),
    /// `{"date": "YYYY-MM-DD"}`.
    Date(DateValue),
}

/// A calendar date literal, `{"date": "2026-03-31"}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct DateValue {
    /// ISO 8601 calendar date.
    pub date: String,
}

/// Comparison operators for filters and conditional columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum CompareOp {
    /// `=`
    Eq,
    /// `<>`
    Ne,
    /// `<`
    Lt,
    /// `<=`
    Le,
    /// `>`
    Gt,
    /// `>=`
    Ge,
}

/// Text matching operators (literal text, never a pattern language).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum TextOp {
    /// Contains the text.
    Contains,
    /// Starts with the text.
    StartsWith,
    /// Ends with the text.
    EndsWith,
    /// Matches a pattern (RE2 regular expression, linear time).
    MatchesPattern,
}

/// A row condition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Condition {
    /// All of the conditions hold (an empty list is true).
    All {
        /// Sub-conditions.
        conditions: Vec<Condition>,
    },
    /// Any of the conditions holds (an empty list is false).
    Any {
        /// Sub-conditions.
        conditions: Vec<Condition>,
    },
    /// The condition does not hold.
    Not {
        /// Sub-condition.
        condition: Box<Condition>,
    },
    /// `expr <op> value`.
    Compare {
        /// Left side.
        left: Expr,
        /// Operator.
        op: CompareOp,
        /// Right side.
        right: Expr,
    },
    /// The expression is (not) empty.
    IsNull {
        /// Tested expression.
        expr: Expr,
        /// `false` means "is not empty".
        #[serde(default = "yes")]
        null: bool,
    },
    /// The expression equals one of the listed values.
    In {
        /// Tested expression.
        expr: Expr,
        /// Accepted values (1..=1000).
        values: Vec<Value>,
    },
    /// Literal text match (no wildcards: `%` and `_` match themselves).
    Text {
        /// Tested expression (converted to text).
        expr: Expr,
        /// Match kind.
        op: TextOp,
        /// Text to look for.
        text: String,
        /// Match upper/lower case exactly.
        #[serde(default)]
        case_sensitive: bool,
    },
}

fn yes() -> bool {
    true
}

/// Arithmetic operators. Division by zero gives an empty value, not an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum BinaryOp {
    /// `+`
    Add,
    /// `-`
    Sub,
    /// `*`
    Mul,
    /// `/` (empty when the divisor is 0)
    Div,
}

/// The closed set of functions a calculated column may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Function {
    /// Absolute value (1 argument).
    Abs,
    /// Round half away from zero; the second argument is an integer literal 0..=12.
    Round,
    /// Round down (1 argument).
    Floor,
    /// Round up (1 argument).
    Ceil,
    /// Upper case (1 argument).
    Upper,
    /// Lower case (1 argument).
    Lower,
    /// Remove leading and trailing spaces (1 argument).
    Trim,
    /// Number of characters (1 argument).
    Length,
    /// Join texts (1..=32 arguments); empty values count as "".
    Concat,
    /// First non-empty argument (1..=32 arguments).
    Coalesce,
    /// Year of a date (1 argument).
    Year,
    /// Month of a date (1 argument).
    Month,
    /// Day of a date (1 argument).
    Day,
    /// Convert to a number; empty when it is not a number (1 argument).
    ToNumber,
    /// Convert to text (1 argument).
    ToText,
    /// Convert to a date; empty when it is not a date (1 argument).
    ToDate,
    /// Quarter of a date, 1 to 4 (1 argument).
    Quarter,
    /// Last day of the date's month (1 argument).
    MonthEnd,
    /// English month name of a date (1 argument).
    MonthName,
    /// English weekday name of a date (1 argument).
    WeekdayName,
    /// The part of a text that matches a pattern; the second argument is a
    /// text literal (RE2 regular expression). Empty when nothing matches.
    ExtractPattern,
    /// The Sunday that a date's week starts with (1 argument).
    WeekStart,
    /// The range that a number is in, as "100 to 200": from the first number
    /// up to the second, without it. The second argument is the size of the
    /// ranges, a number above 0.
    NumberRange,
}

/// A scalar expression (calculated columns, conditions).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Expr {
    /// The value of a column in the current row.
    Column {
        /// Column name.
        name: ColumnName,
    },
    /// A literal (bound as a parameter).
    Literal {
        /// The value.
        value: Value,
    },
    /// A setting of the open document, such as its period: each document of
    /// the file gets its own rows ([`DataQueries::with_settings`]).
    Setting {
        /// The setting's name; capitals make no difference.
        name: ColumnName,
    },
    /// Arithmetic.
    Binary {
        /// Operator.
        op: BinaryOp,
        /// Left operand.
        left: Box<Expr>,
        /// Right operand.
        right: Box<Expr>,
    },
    /// Negation.
    Negate {
        /// Operand.
        expr: Box<Expr>,
    },
    /// A function from the closed list.
    Call {
        /// Function.
        function: Function,
        /// Arguments.
        args: Vec<Expr>,
    },
    /// `CASE WHEN ... THEN ... ELSE ... END`.
    Case {
        /// Branches, tried in order (1..=64).
        when: Vec<CaseBranch>,
        /// Value when no branch matches (empty if omitted).
        #[serde(default)]
        otherwise: Option<Box<Expr>>,
    },
}

/// One `WHEN condition THEN value` branch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CaseBranch {
    /// Condition.
    pub condition: Condition,
    /// Value when the condition holds.
    pub then: Expr,
}

/// Aggregate functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Aggregate {
    /// Number of rows (no column) or of non-empty values (with a column).
    Count,
    /// Number of distinct non-empty values (needs a column).
    CountDistinct,
    /// Sum (needs a column).
    Sum,
    /// Mean (needs a column).
    Average,
    /// Smallest value (needs a column).
    Min,
    /// Largest value (needs a column).
    Max,
    /// Median (needs a column).
    Median,
    /// Standard deviation of a sample (needs a column and two numbers).
    StandardDeviation,
    /// Variance of a sample (needs a column and two numbers).
    Variance,
    /// The numbers multiplied together (needs a column).
    Product,
    /// The first non-empty value, in the order of the rows read (needs a
    /// column).
    First,
    /// The last non-empty value, in the order of the rows read (needs a
    /// column).
    Last,
    /// A calculated field of the step, which `column` names: worked out from
    /// the sums of the columns in its formula, as in Excel.
    Formula,
}

impl Aggregate {
    /// Whether the order of the rows decides the result.
    #[must_use]
    pub fn needs_order(self) -> bool {
        matches!(self, Self::First | Self::Last)
    }

    /// Whether the summaries of parts add up to that of the whole. Some
    /// calculated fields do too ([`Calculated::adds_up`]).
    #[must_use]
    pub fn adds_up(self) -> bool {
        matches!(self, Self::Sum | Self::Count)
    }
}

/// One aggregate output column of a Group step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct AggregateColumn {
    /// Output column name.
    pub name: ColumnName,
    /// Function.
    pub function: Aggregate,
    /// Input column (omit only for `count`).
    #[serde(default)]
    pub column: Option<ColumnName>,
    /// How its values are shown; left out, as they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show: Option<ShowAs>,
}

/// How the values of a summary are shown (Excel's "Show values as"): worked
/// out by the data engine from the summary, in the same query. A share is a
/// fraction (0.25 for 25%), its divisor summed up from the rows themselves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum ShowAs {
    /// Each value as a share of the grand total.
    ShareOfGrandTotal,
    /// Each value as a share of its row's total (of all its columns).
    ShareOfRowTotal,
    /// Each value as a share of its column's grand total.
    ShareOfColumnTotal,
    /// Each value as a share of the group that it is in (the grand total
    /// for the first row field).
    ShareOfParentTotal,
    /// Each value less the value of `item` in `field`, the other fields the
    /// same. Empty for `item` itself and where `field` is summed up.
    DifferenceFrom {
        /// A row field, or the column whose values became columns.
        field: ColumnName,
        /// The item compared with, as text.
        item: String,
    },
    /// The same difference as a share of the value of `item`.
    PercentDifferenceFrom {
        /// A row field, or the column whose values became columns.
        field: ColumnName,
        /// The item compared with, as text.
        item: String,
    },
    /// Each value's place among the rows of its group, 1 for the largest.
    Rank {
        /// 1 for the smallest.
        #[serde(default, skip_serializing_if = "is_false")]
        smallest_first: bool,
    },
    /// Each value added to those of the items of `field` before it, the other
    /// fields the same (for a sum or a count). Empty where `field` is summed up.
    RunningTotal {
        /// A row field, or the column whose values became columns.
        field: ColumnName,
    },
}

impl ShowAs {
    /// The field whose items it goes along: for a difference and a running
    /// total.
    #[must_use]
    pub fn field(&self) -> Option<&ColumnName> {
        match self {
            Self::DifferenceFrom { field, .. }
            | Self::PercentDifferenceFrom { field, .. }
            | Self::RunningTotal { field } => Some(field),
            _ => None,
        }
    }

    /// The field and item compared with, for a difference.
    #[must_use]
    pub fn compared(&self) -> Option<(&ColumnName, &str)> {
        match self {
            Self::DifferenceFrom { field, item } | Self::PercentDifferenceFrom { field, item } => {
                Some((field, item))
            }
            _ => None,
        }
    }

    fn validate(
        &self,
        adds_up: bool,
        fields: &[&ColumnName],
        limits: &Limits,
    ) -> Result<(), PipelineError> {
        if let Self::RunningTotal { field } = self {
            if !fields.contains(&field) {
                return Err(step_err(format!(
                    "a running total goes along a row field or the pivot column, not {field}"
                )));
            }
            if !adds_up {
                return Err(step_err(
                    "a running total is of a sum or a count, or of a formula that adds up",
                ));
            }
        }
        let Some((field, item)) = self.compared() else {
            return Ok(());
        };
        if !fields.contains(&field) {
            return Err(step_err(format!(
                "a difference is from an item of a row field or of the pivot column, not of {field}"
            )));
        }
        if item.chars().count() > limits.max_text_value_chars || item.contains('\0') {
            return Err(PipelineError::Value(
                "the item compared with is too long".into(),
            ));
        }
        Ok(())
    }
}

/// A value as its text: what an item compared with is matched against.
#[must_use]
pub fn value_text(v: &Value) -> String {
    match v {
        Value::Null(()) => String::new(),
        Value::Bool(b) => b.to_string(),
        Value::Int(n) => n.to_string(),
        Value::Float(n) => n.to_string(),
        Value::Text(t) => t.clone(),
        Value::Date(d) => d.date.clone(),
    }
}

/// Join kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum JoinKind {
    /// Only matching rows.
    Inner,
    /// All left rows.
    Left,
    /// All right rows.
    Right,
    /// All rows from both sides.
    Full,
    /// All left rows, each with the nearest earlier right row: the last key
    /// pair matches `left >= right` (DuckDB `ASOF LEFT JOIN`), the others
    /// match exactly.
    Asof,
}

/// Totals a Group step adds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum GroupTotals {
    /// No total rows.
    #[default]
    None,
    /// One grand total row.
    Grand,
    /// A subtotal for each level and a grand total (`ROLLUP`).
    Subtotals,
}

/// The type a Change type step converts to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum ValueType {
    /// Decimal number.
    Number,
    /// Whole number.
    Whole,
    /// Text.
    Text,
    /// Calendar date.
    Date,
    /// True or false.
    TrueFalse,
}

/// Row-by-row calculations over neighbouring rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum WindowFunction {
    /// Sum of the column up to this row (needs a column and an order).
    RunningTotal,
    /// Rank, with ties sharing a rank and gaps after them (needs an order).
    Rank,
    /// Row number 1, 2, 3, ... (needs an order).
    RowNumber,
    /// The value as a share (0 to 1) of the column's total in the group
    /// (needs a column).
    PercentOfTotal,
    /// The value in the row before (needs a column and an order).
    Previous,
    /// The value in the row after (needs a column and an order).
    Next,
}

/// One join key pair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct JoinKey {
    /// Column on the current (left) side.
    pub left: ColumnName,
    /// Column on the joined (right) side.
    pub right: ColumnName,
}

/// A right-side column brought into the result, under a new name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct JoinColumn {
    /// Column on the right side.
    pub column: ColumnName,
    /// Name in the result (must not clash with a left column; checked by DuckDB).
    #[serde(rename = "as")]
    pub alias: ColumnName,
}

/// A column of a linked table, brought into the result under a new name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct RelatedColumn {
    /// Column of the linked table.
    pub column: ColumnName,
    /// Name in the result.
    #[serde(rename = "as")]
    pub alias: ColumnName,
    /// How the rows that match one row here are summed up first (sum, count,
    /// min or max): needed when the links lead to a "many" side, and only then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<Aggregate>,
}

/// One link on the way to another table, and which way it is read.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Hop {
    /// The relationship.
    pub relationship: Id,
    /// Read from the "one" side to the "many" side.
    #[serde(default, skip_serializing_if = "is_false")]
    pub reverse: bool,
}

/// Most links that one Related columns step goes through.
pub const MAX_HOPS: usize = 5;

/// The summaries of a linked table's rows that can be summed up again: a sum
/// of sums is the sum of all the rows, an average of averages isn't.
pub const SUMMED_FIRST: [Aggregate; 4] = [
    Aggregate::Sum,
    Aggregate::Count,
    Aggregate::Min,
    Aggregate::Max,
];

/// A renamed column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Rename {
    /// Current name.
    pub from: ColumnName,
    /// New name.
    pub to: ColumnName,
}

/// One pivot output column: rows whose pivot column equals `value`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PivotValue {
    /// Value of the pivot column.
    pub value: Value,
    /// Output column name.
    #[serde(rename = "as")]
    pub alias: ColumnName,
}

/// A further summary in a Pivot step: its own function and column, with
/// its own output name for each pivot value (same order as `values`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PivotMeasure {
    /// How to combine the cells.
    pub function: Aggregate,
    /// Column to aggregate (omit only for `count`).
    #[serde(default)]
    pub column: Option<ColumnName>,
    /// One output column name per pivot value.
    pub names: Vec<ColumnName>,
    /// How its values are shown; left out, as they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show: Option<ShowAs>,
}

/// One sort key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SortKey {
    /// Column.
    pub column: ColumnName,
    /// Largest first.
    #[serde(default)]
    pub descending: bool,
}

/// One Applied Step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Step {
    /// Keep rows matching the condition.
    Filter {
        /// Condition.
        condition: Condition,
    },
    /// Keep only these columns, in this order.
    Select {
        /// Columns.
        columns: Vec<ColumnName>,
    },
    /// Remove these columns.
    Drop {
        /// Columns.
        columns: Vec<ColumnName>,
    },
    /// Rename columns.
    Rename {
        /// Renames.
        renames: Vec<Rename>,
    },
    /// Add a computed column.
    CalculatedColumn {
        /// New column name.
        name: ColumnName,
        /// Formula.
        expr: Expr,
    },
    /// Group rows and aggregate.
    Group {
        /// Grouping columns (may be empty for a grand total).
        by: Vec<ColumnName>,
        /// Aggregates (at least one).
        aggregates: Vec<AggregateColumn>,
        /// Grand total or subtotal rows.
        #[serde(default, skip_serializing_if = "is_no_totals")]
        totals: GroupTotals,
        /// A subtotal stands above its group, not below it; the grand total
        /// stays last.
        #[serde(default, skip_serializing_if = "is_false")]
        subtotals_on_top: bool,
        /// The order of the rows, and which are kept; left out, all of them
        /// as the engine gives them (with totals, by their labels).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        arrange: Option<Arrange>,
        /// The calculated fields that its summaries name; left out, none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        calculated: Vec<Calculated>,
    },
    /// Join another source or pipeline.
    Join {
        /// The right side.
        right: Input,
        /// Join kind.
        how: JoinKind,
        /// Key pairs (at least one).
        on: Vec<JoinKey>,
        /// Right-side columns to bring in (the keys themselves are not repeated).
        #[serde(default)]
        columns: Vec<JoinColumn>,
    },
    /// Bring in columns of the table a relationship links to (part 4b-7d):
    /// a left join on the relationship's columns, worked out when it runs,
    /// so changing the relationship changes every step that uses it. Each
    /// key of the other table brings one row at most, so rows never repeat.
    /// `then` goes on through more links, to a table further away.
    Related {
        /// The relationship.
        relationship: Id,
        /// Read the "many" table from the "one" side. Of a one-to-many link,
        /// each column then needs a `summary`.
        #[serde(default, skip_serializing_if = "is_false")]
        reverse: bool,
        /// The links after that one, each from the table that the one before
        /// it leads to.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        then: Vec<Hop>,
        /// The last table's columns to bring in (at least one).
        columns: Vec<RelatedColumn>,
    },
    /// Turn the values of one column into columns.
    Pivot {
        /// Columns that stay as row labels.
        rows: Vec<ColumnName>,
        /// Column whose values become new columns.
        pivot_column: ColumnName,
        /// The values to turn into columns (explicit, so the output shape is fixed).
        values: Vec<PivotValue>,
        /// How to combine the cells.
        function: Aggregate,
        /// Column to aggregate (omit only for `count`).
        #[serde(default)]
        column: Option<ColumnName>,
        /// Further summaries (Excel's several Values fields).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        measures: Vec<PivotMeasure>,
        /// Grand total or subtotal rows (used when there are row labels).
        #[serde(default, skip_serializing_if = "is_no_totals")]
        totals: GroupTotals,
        /// A subtotal stands above its group, not below it; the grand total
        /// stays last.
        #[serde(default, skip_serializing_if = "is_false")]
        subtotals_on_top: bool,
        /// The names of the Total columns, one for each summary (the step's
        /// own first); empty for none. A Total column sums up the rows of all
        /// the values above together.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        total_names: Vec<ColumnName>,
        /// How the first summary's values are shown; left out, as they are.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        show: Option<ShowAs>,
        /// The order of the rows, and which are kept, as in a Group step.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        arrange: Option<Arrange>,
        /// The calculated fields that its summaries name; left out, none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        calculated: Vec<Calculated>,
    },
    /// Remove duplicate rows.
    Distinct,
    /// Sort rows.
    Sort {
        /// Keys, most significant first.
        by: Vec<SortKey>,
    },
    /// Keep at most `count` rows.
    Limit {
        /// Row count (1..=10,000,000).
        count: u64,
    },
    /// Add the rows of another source or pipeline below, matching columns
    /// by name (missing columns are empty).
    Append {
        /// What to add.
        right: Input,
    },
    /// Turn columns into rows: one row per column, with its name and value.
    Unpivot {
        /// Columns to turn into rows (at least one).
        columns: Vec<ColumnName>,
        /// Output column that holds the old column name.
        name: ColumnName,
        /// Output column that holds the value.
        value: ColumnName,
    },
    /// Convert columns to another type; values that do not convert become
    /// empty.
    ChangeType {
        /// Columns.
        columns: Vec<ColumnName>,
        /// New type.
        to: ValueType,
    },
    /// Fill empty cells with the value above.
    FillDown {
        /// Columns.
        columns: Vec<ColumnName>,
    },
    /// Split a text column at a separator into new columns.
    SplitColumn {
        /// Column to split (kept).
        column: ColumnName,
        /// Separator text (1 to 16 characters, bound as a parameter).
        separator: String,
        /// New columns, one per piece (2 to 16).
        into: Vec<ColumnName>,
    },
    /// Replace one value with another in some columns.
    ReplaceValues {
        /// Columns.
        columns: Vec<ColumnName>,
        /// Value to find (`null` finds empty cells).
        find: Value,
        /// New value.
        replace: Value,
    },
    /// Add a column calculated over neighbouring rows.
    Window {
        /// New column name.
        name: ColumnName,
        /// Calculation.
        function: WindowFunction,
        /// Column it reads (not needed for Rank and Row number).
        #[serde(default)]
        column: Option<ColumnName>,
        /// Calculate separately within each group of these columns.
        #[serde(default)]
        partition_by: Vec<ColumnName>,
        /// Row order for running totals, ranks and previous/next values.
        #[serde(default)]
        order_by: Vec<SortKey>,
    },
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(b: &bool) -> bool {
    !*b
}

fn is_no_totals(t: &GroupTotals) -> bool {
    *t == GroupTotals::None
}

/// Size limits applied to everything in `data_queries.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Largest `data_queries.json` accepted, in bytes.
    pub max_json_bytes: usize,
    /// Most sources.
    pub max_sources: usize,
    /// Most pipelines.
    pub max_pipelines: usize,
    /// Most steps in one pipeline.
    pub max_steps: usize,
    /// Most steps across a compiled query, including joined pipelines.
    pub max_total_steps: usize,
    /// Deepest pipeline-in-pipeline nesting.
    pub max_pipeline_depth: usize,
    /// Deepest expression/condition nesting.
    pub max_expr_depth: usize,
    /// Most nodes in one expression/condition tree.
    pub max_expr_nodes: usize,
    /// Most items in one list (columns, values, branches, keys).
    pub max_list_items: usize,
    /// Longest text literal, in characters.
    pub max_text_value_chars: usize,
    /// Most bound parameters in one compiled query.
    pub max_params: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_json_bytes: 4 * 1024 * 1024,
            max_sources: 256,
            max_pipelines: 256,
            max_steps: 128,
            max_total_steps: 512,
            max_pipeline_depth: 8,
            max_expr_depth: 32,
            max_expr_nodes: 2_000,
            max_list_items: 1_000,
            max_text_value_chars: 4_096,
            max_params: 20_000,
        }
    }
}

/// Largest `Limit` step.
pub const MAX_LIMIT_ROWS: u64 = 10_000_000;

impl DataQueries {
    /// The first of `prefix1`, `prefix2`… that no source or view has as its
    /// ID.
    ///
    /// # Errors
    /// There are too many.
    pub fn next_id(&self, prefix: &str) -> Result<Id, String> {
        let sources = self.sources.iter().map(|s| s.id.as_str());
        let views = self.pipelines.iter().map(|p| p.id.as_str());
        let taken: BTreeSet<&str> = sources.chain(views).collect();
        let next = (1..10_000)
            .map(|n| format!("{prefix}{n}"))
            .find(|id| !taken.contains(id.as_str()))
            .ok_or("too many data sources")?;
        Id::new(&next).map_err(|e| e.to_string())
    }

    /// Parses and validates `data_queries.json`.
    pub fn from_json(bytes: &[u8], limits: &Limits) -> Result<Self, PipelineError> {
        if bytes.len() > limits.max_json_bytes {
            return Err(PipelineError::Limit(format!(
                "data_queries.json is {} bytes; the limit is {}",
                bytes.len(),
                limits.max_json_bytes
            )));
        }
        let q: Self =
            serde_json::from_slice(bytes).map_err(|e| PipelineError::Json(e.to_string()))?;
        q.validate(limits)?;
        Ok(q)
    }

    /// Serialises to JSON.
    pub fn to_json(&self) -> Result<Vec<u8>, PipelineError> {
        serde_json::to_vec_pretty(self).map_err(|e| PipelineError::Json(e.to_string()))
    }

    /// The bytes the "saved here" mark covers: every saved SQL view's ID,
    /// name and SQL in file order, each field ended by a NUL (which none of
    /// them may hold). `None` when the document has no saved SQL views.
    #[must_use]
    pub fn view_mark_message(&self) -> Option<Vec<u8>> {
        let mut out = b"docugrid-sql-views-v1\0".to_vec();
        let mut any = false;
        for s in &self.sources {
            if let Some(sql) = s.view_sql() {
                any = true;
                for part in [s.id.as_str(), s.display_name.as_str(), sql] {
                    out.extend_from_slice(part.as_bytes());
                    out.push(0);
                }
            }
        }
        any.then_some(out)
    }

    /// Checks limits, unique IDs, references and every step.
    pub fn validate(&self, limits: &Limits) -> Result<(), PipelineError> {
        if self.version != DATA_QUERIES_VERSION {
            return Err(PipelineError::Json(format!(
                "unsupported data_queries.json version {}",
                self.version
            )));
        }
        if self.sources.len() > limits.max_sources {
            return Err(PipelineError::Limit("too many sources".into()));
        }
        if self.pipelines.len() > limits.max_pipelines {
            return Err(PipelineError::Limit("too many pipelines".into()));
        }
        if self
            .view_mark
            .as_ref()
            .is_some_and(|m| m.len() != 64 || !m.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(PipelineError::Value("invalid saved-here mark".into()));
        }
        if self.change_log.len() > MAX_CHANGE_LOG
            || self.change_log.iter().any(|e| {
                e.statement.chars().count() > MAX_LOGGED_SQL_CHARS + 1
                    || e.at.len() > 40
                    || e.table.chars().count() > 200
                    || [&e.before, &e.after]
                        .iter()
                        .any(|h| h.as_ref().is_some_and(|h| h.len() != 64))
            })
        {
            return Err(PipelineError::Limit(
                "the SQL change log is too long".into(),
            ));
        }
        let mut ids = std::collections::BTreeSet::new();
        for s in &self.sources {
            s.validate()?;
            if !ids.insert(s.id.clone()) {
                return Err(PipelineError::Duplicate(s.id.to_string()));
            }
        }
        for p in &self.pipelines {
            if !ids.insert(p.id.clone()) {
                return Err(PipelineError::Duplicate(p.id.to_string()));
            }
        }
        for p in &self.pipelines {
            p.validate(limits)?;
            for input in p.inputs() {
                let (Input::Source(id) | Input::Pipeline(id)) = input;
                let ok = match input {
                    Input::Source(_) => self.sources.iter().any(|s| &s.id == id),
                    Input::Pipeline(_) => self.pipelines.iter().any(|q| &q.id == id),
                };
                if !ok {
                    return Err(PipelineError::UnknownReference(id.to_string()));
                }
            }
        }
        self.validate_relationships()?;
        // Compiling each pipeline catches cycles and the depth/total limits.
        // Whichever document's settings they run with.
        let queries = self.with_settings(|_| Some(Value::Null(())));
        for p in &self.pipelines {
            crate::compile::compile(&queries, &p.id, limits)?;
        }
        Ok(())
    }

    /// Checks the relationships and the Related columns steps that use them.
    fn validate_relationships(&self) -> Result<(), PipelineError> {
        if self.relationships.len() > MAX_RELATIONSHIPS {
            return Err(PipelineError::Limit("too many relationships".into()));
        }
        let mut ids = std::collections::BTreeSet::new();
        let mut pairs = std::collections::BTreeSet::new();
        for r in &self.relationships {
            if !ids.insert(r.id.clone()) {
                return Err(PipelineError::Duplicate(r.id.to_string()));
            }
            for t in [&r.many, &r.one] {
                if self.pipeline(t).is_none() {
                    return Err(PipelineError::UnknownReference(t.to_string()));
                }
            }
            if r.many == r.one {
                return Err(PipelineError::Value(format!(
                    "relationship {}: a table cannot be linked to itself",
                    r.id
                )));
            }
            // One link per pair of columns, whichever way round.
            let a = (r.many.clone(), r.many_column.as_str().to_lowercase());
            let b = (r.one.clone(), r.one_column.as_str().to_lowercase());
            let key = if a <= b { (a, b) } else { (b, a) };
            if !pairs.insert(key) {
                return Err(PipelineError::Value(format!(
                    "relationship {}: these columns are already linked",
                    r.id
                )));
            }
        }
        for p in &self.pipelines {
            for (i, step) in p.steps.iter().enumerate() {
                let Step::Related { columns, .. } = step else {
                    continue;
                };
                self.validate_path(&step.hops(), columns)
                    .map_err(|reason| PipelineError::Step {
                        pipeline: p.id.to_string(),
                        step: i,
                        reason,
                    })?;
            }
        }
        Ok(())
    }

    /// Checks the links that a Related columns step goes through: all towards
    /// the "one" side (each row finds one row), or all towards the "many"
    /// side (its rows are summed up first). Mixed, a value would count more
    /// than once.
    fn validate_path(&self, hops: &[Hop], columns: &[RelatedColumn]) -> Result<(), String> {
        let (mut to_one, mut to_many) = (false, false);
        for hop in hops {
            let r = self
                .relationship(&hop.relationship)
                .ok_or_else(|| format!("there is no relationship {}", hop.relationship))?;
            if r.kind == Cardinality::OneToMany {
                to_one |= !hop.reverse;
                to_many |= hop.reverse;
            }
        }
        if to_one && to_many {
            return Err(
                "its links go to a \"one\" side and to a \"many\" side, so values would count \
                 more than once"
                    .into(),
            );
        }
        for c in columns {
            match c.summary {
                None if to_many => {
                    return Err(format!(
                        "{} has many rows for each row here: give its sum, count, min or max",
                        c.column
                    ));
                }
                Some(f) if to_many && !SUMMED_FIRST.contains(&f) => {
                    return Err(format!(
                        "{} can be brought in as a sum, count, min or max only",
                        c.column
                    ));
                }
                Some(_) if !to_many => {
                    return Err(format!(
                        "{} has one row for each row here, so it takes no summary",
                        c.column
                    ));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Whether a Related columns step through `hops` leads to a "many" side.
    #[must_use]
    pub fn leads_to_many(&self, hops: &[Hop]) -> bool {
        hops.iter().any(|h| {
            h.reverse
                && self
                    .relationship(&h.relationship)
                    .is_some_and(|r| r.kind == Cardinality::OneToMany)
        })
    }

    /// Everything that `p` reads: its input, the right side of every join,
    /// and every table on the way through its links.
    #[must_use]
    pub fn inputs_of(&self, p: &Pipeline) -> Vec<Input> {
        let linked = p.steps.iter().flat_map(Step::hops).filter_map(|h| {
            let r = self.relationship(&h.relationship)?;
            let there = if h.reverse { &r.many } else { &r.one };
            Some(Input::Pipeline(there.clone()))
        });
        p.inputs().cloned().chain(linked).collect()
    }

    /// Finds a relationship by ID.
    #[must_use]
    pub fn relationship(&self, id: &Id) -> Option<&Relationship> {
        self.relationships.iter().find(|r| &r.id == id)
    }

    /// Finds a source by ID.
    #[must_use]
    pub fn source(&self, id: &Id) -> Option<&Source> {
        self.sources.iter().find(|s| &s.id == id)
    }

    /// Finds a pipeline by ID.
    #[must_use]
    pub fn pipeline(&self, id: &Id) -> Option<&Pipeline> {
        self.pipelines.iter().find(|p| &p.id == id)
    }
}

impl Step {
    /// The links that a Related columns step goes through, in order; none for
    /// any other step.
    #[must_use]
    pub fn hops(&self) -> Vec<Hop> {
        let Self::Related {
            relationship,
            reverse,
            then,
            ..
        } = self
        else {
            return Vec::new();
        };
        let first = Hop {
            relationship: relationship.clone(),
            reverse: *reverse,
        };
        std::iter::once(first).chain(then.iter().cloned()).collect()
    }
}

impl Pipeline {
    /// The main input and every join's right side.
    pub fn inputs(&self) -> impl Iterator<Item = &Input> {
        std::iter::once(&self.input).chain(self.steps.iter().filter_map(|s| match s {
            Step::Join { right, .. } | Step::Append { right } => Some(right),
            _ => None,
        }))
    }

    /// Structural checks for every step.
    pub fn validate(&self, limits: &Limits) -> Result<(), PipelineError> {
        if self.steps.len() > limits.max_steps {
            return Err(PipelineError::Limit(format!(
                "pipeline {} has more than {} steps",
                self.id, limits.max_steps
            )));
        }
        if let Some(name) = &self.name {
            let n = name.chars().count();
            if n == 0 || n > MAX_PIPELINE_NAME_CHARS || name.chars().any(char::is_control) {
                return Err(PipelineError::Value(format!(
                    "pipeline {}: a name is 1 to {MAX_PIPELINE_NAME_CHARS} characters, without control characters",
                    self.id
                )));
            }
        }
        if let Some(layout) = &self.pivot {
            layout.validate(limits)?;
        }
        let mut seen_off = std::collections::BTreeSet::new();
        for &i in &self.off {
            if i >= self.steps.len() || !seen_off.insert(i) {
                return Err(PipelineError::Value(format!(
                    "pipeline {}: switched-off step {i} does not exist",
                    self.id
                )));
            }
        }
        for (i, step) in self.steps.iter().enumerate() {
            let fail = |reason: &str| PipelineError::Step {
                pipeline: self.id.to_string(),
                step: i,
                reason: reason.to_owned(),
            };
            step.validate(limits).map_err(|e| match e {
                PipelineError::Step { reason, .. } => fail(&reason),
                other => other,
            })?;
        }
        Ok(())
    }
}

pub(crate) fn step_err(reason: impl Into<String>) -> PipelineError {
    PipelineError::Step {
        pipeline: String::new(),
        step: 0,
        reason: reason.into(),
    }
}

fn check_list<T>(
    items: &[T],
    what: &str,
    min: usize,
    limits: &Limits,
) -> Result<(), PipelineError> {
    if items.len() < min {
        return Err(step_err(format!("{what}: at least {min} needed")));
    }
    if items.len() > limits.max_list_items {
        return Err(step_err(format!("{what}: too many items")));
    }
    Ok(())
}

pub(crate) fn check_unique<'a>(
    names: impl IntoIterator<Item = &'a ColumnName>,
    what: &str,
) -> Result<(), PipelineError> {
    let mut seen = std::collections::BTreeSet::new();
    for n in names {
        // DuckDB compares identifiers case-insensitively.
        if !seen.insert(n.as_str().to_lowercase()) {
            return Err(step_err(format!("{what}: {:?} appears twice", n.as_str())));
        }
    }
    Ok(())
}

fn check_agg(function: Aggregate, column: Option<&ColumnName>) -> Result<(), PipelineError> {
    if column.is_none() && function != Aggregate::Count {
        return Err(step_err(format!("{function:?} needs a column")));
    }
    Ok(())
}

/// The calculated fields of a step: each name once, each a formula of sums.
fn check_calculated(all: &[Calculated], limits: &Limits) -> Result<(), PipelineError> {
    check_list(all, "calculated fields", 0, limits)?;
    check_unique(all.iter().map(|c| &c.name), "calculated fields")?;
    all.iter().try_for_each(|c| c.validate(limits))
}

/// Whether a summary adds up; one of a formula must name a field that is there.
fn check_formula(
    function: Aggregate,
    column: Option<&ColumnName>,
    calculated: &[Calculated],
) -> Result<bool, PipelineError> {
    if function != Aggregate::Formula {
        return Ok(function.adds_up());
    }
    let found = column.and_then(|name| calculated.iter().find(|c| c.name == *name));
    found.map(Calculated::adds_up).ok_or_else(|| {
        step_err(format!(
            "the step has no calculated field {}",
            column.map_or("", ColumnName::as_str)
        ))
    })
}

impl Step {
    pub(crate) fn validate(&self, limits: &Limits) -> Result<(), PipelineError> {
        match self {
            Step::Filter { condition } => condition.validate(limits),
            Step::Select { columns } | Step::Drop { columns } => {
                check_list(columns, "columns", 1, limits)?;
                check_unique(columns, "columns")
            }
            Step::Rename { renames } => {
                check_list(renames, "renames", 1, limits)?;
                check_unique(renames.iter().map(|r| &r.from), "renamed columns")?;
                check_unique(renames.iter().map(|r| &r.to), "new names")
            }
            Step::CalculatedColumn { expr, .. } => expr.validate(limits),
            Step::Group {
                by,
                aggregates,
                arrange,
                calculated,
                ..
            } => {
                check_calculated(calculated, limits)?;
                check_list(by, "group columns", 0, limits)?;
                check_list(aggregates, "aggregates", 1, limits)?;
                if let Some(a) = arrange {
                    a.validate(by, aggregates.len(), limits)?;
                }
                for a in aggregates {
                    check_agg(a.function, a.column.as_ref())?;
                    let adds_up = check_formula(a.function, a.column.as_ref(), calculated)?;
                    if let Some(show) = &a.show {
                        show.validate(adds_up, &by.iter().collect::<Vec<_>>(), limits)?;
                    }
                }
                check_unique(
                    by.iter().chain(aggregates.iter().map(|a| &a.name)),
                    "output columns",
                )
            }
            Step::Related { then, columns, .. } => {
                if then.len() >= MAX_HOPS {
                    return Err(step_err(format!(
                        "it goes through more than {MAX_HOPS} links"
                    )));
                }
                check_list(columns, "related columns", 1, limits)?;
                check_unique(columns.iter().map(|c| &c.alias), "related column names")
            }
            Step::Join { on, columns, .. } => {
                check_list(on, "join keys", 1, limits)?;
                check_list(columns, "joined columns", 0, limits)?;
                check_unique(columns.iter().map(|c| &c.alias), "joined column names")
            }
            Step::Pivot {
                rows,
                pivot_column,
                values,
                function,
                column,
                measures,
                total_names,
                show,
                arrange,
                calculated,
                ..
            } => {
                check_calculated(calculated, limits)?;
                if let Some(a) = arrange {
                    a.validate(rows, 1 + measures.len(), limits)?;
                }
                let fields: Vec<&ColumnName> = rows.iter().chain([pivot_column]).collect();
                let shows = std::iter::once((*function, column, show))
                    .chain(measures.iter().map(|m| (m.function, &m.column, &m.show)));
                for (f, c, s) in shows {
                    let adds_up = check_formula(f, c.as_ref(), calculated)?;
                    let Some(s) = s else { continue };
                    s.validate(adds_up, &fields, limits)?;
                    if let Some((field, item)) = s.compared()
                        && field == pivot_column
                        && !values.iter().any(|v| value_text(&v.value) == item)
                    {
                        return Err(step_err(format!(
                            "{item:?} is none of the values that became columns"
                        )));
                    }
                }
                check_list(rows, "row columns", 0, limits)?;
                check_list(values, "pivot values", 1, limits)?;
                check_list(measures, "pivot summaries", 0, limits)?;
                check_agg(*function, column.as_ref())?;
                for v in values {
                    v.value.validate(limits)?;
                    if matches!(v.value, Value::Null(())) {
                        return Err(step_err("pivot values cannot be empty"));
                    }
                }
                for m in measures {
                    check_agg(m.function, m.column.as_ref())?;
                    if m.names.len() != values.len() {
                        return Err(step_err(
                            "each pivot summary needs one name per pivot value",
                        ));
                    }
                }
                if !total_names.is_empty() && total_names.len() != 1 + measures.len() {
                    return Err(step_err("a pivot needs one Total name per summary"));
                }
                if values.len() * (1 + measures.len()) + total_names.len() > limits.max_list_items {
                    return Err(step_err("this pivot makes too many columns"));
                }
                check_unique(
                    rows.iter()
                        .chain(values.iter().map(|v| &v.alias))
                        .chain(measures.iter().flat_map(|m| m.names.iter()))
                        .chain(total_names),
                    "output columns",
                )
            }
            Step::Distinct => Ok(()),
            Step::Sort { by } => {
                check_list(by, "sort keys", 1, limits)?;
                check_unique(by.iter().map(|k| &k.column), "sort keys")
            }
            Step::Limit { count } => {
                if *count == 0 || *count > MAX_LIMIT_ROWS {
                    return Err(step_err("row limit must be 1 to 10,000,000"));
                }
                Ok(())
            }
            Step::Append { .. } => Ok(()),
            Step::Unpivot {
                columns,
                name,
                value,
            } => {
                check_list(columns, "columns", 1, limits)?;
                check_unique(columns, "columns")?;
                check_unique([name, value], "new column names")
            }
            Step::ChangeType { columns, .. } | Step::FillDown { columns } => {
                check_list(columns, "columns", 1, limits)?;
                check_unique(columns, "columns")
            }
            Step::SplitColumn {
                separator, into, ..
            } => {
                let n = separator.chars().count();
                if n == 0 || n > 16 || separator.contains('\0') {
                    return Err(step_err("the separator is 1 to 16 characters"));
                }
                if into.len() < 2 || into.len() > 16 {
                    return Err(step_err("split into 2 to 16 columns"));
                }
                check_unique(into, "new column names")
            }
            Step::ReplaceValues {
                columns,
                find,
                replace,
            } => {
                check_list(columns, "columns", 1, limits)?;
                check_unique(columns, "columns")?;
                find.validate(limits)?;
                replace.validate(limits)
            }
            Step::Window {
                function,
                column,
                partition_by,
                order_by,
                ..
            } => {
                check_list(partition_by, "group columns", 0, limits)?;
                check_list(order_by, "order", 0, limits)?;
                check_unique(order_by.iter().map(|k| &k.column), "order columns")?;
                let needs_column =
                    !matches!(function, WindowFunction::Rank | WindowFunction::RowNumber);
                if needs_column && column.is_none() {
                    return Err(step_err(format!("{function:?} needs a column")));
                }
                if *function != WindowFunction::PercentOfTotal && order_by.is_empty() {
                    return Err(step_err(format!("{function:?} needs a row order")));
                }
                Ok(())
            }
        }
    }
}

impl Value {
    pub(crate) fn validate(&self, limits: &Limits) -> Result<(), PipelineError> {
        match self {
            Value::Float(f) if !f.is_finite() => {
                Err(PipelineError::Value("numbers must be finite".into()))
            }
            Value::Text(t) => {
                if t.chars().count() > limits.max_text_value_chars {
                    return Err(PipelineError::Value("text value too long".into()));
                }
                if t.contains('\0') {
                    return Err(PipelineError::Value("text cannot contain NUL".into()));
                }
                Ok(())
            }
            Value::Date(d) => {
                if is_iso_date(&d.date) {
                    Ok(())
                } else {
                    Err(PipelineError::Value(format!(
                        "{:?} is not a YYYY-MM-DD date",
                        d.date.chars().take(40).collect::<String>()
                    )))
                }
            }
            _ => Ok(()),
        }
    }
}

/// `YYYY-MM-DD` with a real month/day (leap years included), years 1..=9999.
#[must_use]
pub fn is_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let num = |r: std::ops::Range<usize>| -> Option<u32> {
        let part = &s[r];
        part.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| part.parse().ok())
            .flatten()
    };
    let (Some(y), Some(m), Some(d)) = (num(0..4), num(5..7), num(8..10)) else {
        return false;
    };
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    y >= 1 && d >= 1 && d <= days
}

/// Walks an expression/condition tree counting nodes and depth.
struct Budget<'l> {
    limits: &'l Limits,
    nodes: usize,
}

impl Budget<'_> {
    fn enter(&mut self, depth: usize) -> Result<(), PipelineError> {
        self.nodes += 1;
        if depth > self.limits.max_expr_depth {
            return Err(PipelineError::Limit("formula nested too deeply".into()));
        }
        if self.nodes > self.limits.max_expr_nodes {
            return Err(PipelineError::Limit("formula too large".into()));
        }
        Ok(())
    }
}

impl Condition {
    /// Validates the condition tree.
    pub fn validate(&self, limits: &Limits) -> Result<(), PipelineError> {
        self.walk(&mut Budget { limits, nodes: 0 }, 0)
    }

    fn walk(&self, b: &mut Budget<'_>, depth: usize) -> Result<(), PipelineError> {
        b.enter(depth)?;
        match self {
            Condition::All { conditions } | Condition::Any { conditions } => {
                check_list(conditions, "conditions", 0, b.limits)?;
                conditions.iter().try_for_each(|c| c.walk(b, depth + 1))
            }
            Condition::Not { condition } => condition.walk(b, depth + 1),
            Condition::Compare { left, right, .. } => {
                left.walk(b, depth + 1)?;
                right.walk(b, depth + 1)
            }
            Condition::IsNull { expr, .. } => expr.walk(b, depth + 1),
            Condition::In { expr, values } => {
                check_list(values, "values", 1, b.limits)?;
                values.iter().try_for_each(|v| v.validate(b.limits))?;
                expr.walk(b, depth + 1)
            }
            Condition::Text { expr, text, .. } => {
                Value::Text(text.clone()).validate(b.limits)?;
                expr.walk(b, depth + 1)
            }
        }
    }
}

impl Expr {
    /// Validates the expression tree.
    pub fn validate(&self, limits: &Limits) -> Result<(), PipelineError> {
        self.walk(&mut Budget { limits, nodes: 0 }, 0)
    }

    fn walk(&self, b: &mut Budget<'_>, depth: usize) -> Result<(), PipelineError> {
        b.enter(depth)?;
        match self {
            Expr::Column { .. } | Expr::Setting { .. } => Ok(()),
            Expr::Literal { value } => value.validate(b.limits),
            Expr::Binary { left, right, .. } => {
                left.walk(b, depth + 1)?;
                right.walk(b, depth + 1)
            }
            Expr::Negate { expr } => expr.walk(b, depth + 1),
            Expr::Call { function, args } => {
                let (min, max) = function.arity();
                if args.len() < min || args.len() > max {
                    return Err(step_err(format!(
                        "{function:?} takes {min} to {max} arguments"
                    )));
                }
                if *function == Function::Round {
                    match args.get(1) {
                        Some(Expr::Literal {
                            value: Value::Int(0..=12),
                        }) => {}
                        _ => {
                            return Err(step_err(
                                "Round's second argument is a whole number 0 to 12",
                            ));
                        }
                    }
                }
                if *function == Function::ExtractPattern {
                    match args.get(1) {
                        Some(Expr::Literal {
                            value: Value::Text(p),
                        }) if !p.is_empty() => {}
                        _ => {
                            return Err(step_err("Extract needs a pattern as its second argument"));
                        }
                    }
                }
                if *function == Function::NumberRange && range_size(args).is_none() {
                    return Err(step_err(
                        "Number range's second argument is a number above 0",
                    ));
                }
                args.iter().try_for_each(|a| a.walk(b, depth + 1))
            }
            Expr::Case { when, otherwise } => {
                check_list(when, "branches", 1, b.limits)?;
                for br in when {
                    br.condition.walk(b, depth + 1)?;
                    br.then.walk(b, depth + 1)?;
                }
                otherwise.as_ref().map_or(Ok(()), |e| e.walk(b, depth + 1))
            }
        }
    }
}

/// The size of the ranges that a Number range function is asked for.
#[allow(clippy::cast_precision_loss)]
pub(crate) fn range_size(args: &[Expr]) -> Option<f64> {
    let size = match args.get(1) {
        Some(Expr::Literal {
            value: Value::Int(n),
        }) => *n as f64,
        Some(Expr::Literal {
            value: Value::Float(n),
        }) => *n,
        _ => return None,
    };
    (size.is_finite() && size > 0.0).then_some(size)
}

impl Function {
    /// Minimum and maximum argument counts.
    #[must_use]
    pub fn arity(self) -> (usize, usize) {
        match self {
            Function::Round | Function::ExtractPattern | Function::NumberRange => (2, 2),
            Function::Concat | Function::Coalesce => (1, 32),
            _ => (1, 1),
        }
    }
}
