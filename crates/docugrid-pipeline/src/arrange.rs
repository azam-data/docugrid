//! The order of the rows that a Group or Pivot step makes, and which of them
//! it keeps (Phase 18): by a summary, by the calendar, by the size of number
//! ranges; the top or bottom few; those whose summary passes a test.
//!
//! Each works within the group that a label is in. The summaries are worked
//! out from all the rows first, so totals and shares still count what is then
//! left out, and a subtotal stays where it stood.

use serde::{Deserialize, Serialize};

use crate::PipelineError;
use crate::ast::{CompareOp, Limits, check_unique, step_err};
use crate::names::ColumnName;

/// How the rows are put in order, and which are kept.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Arrange {
    /// The order of some row fields' labels; the others go by their name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<FieldOrder>,
    /// Which labels are kept.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keep: Vec<KeepItems>,
}

/// The order of one row field's labels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FieldOrder {
    /// The row field.
    pub field: ColumnName,
    /// What its labels go by.
    #[serde(default)]
    pub by: OrderBy,
    /// The last, or the largest, first.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub descending: bool,
}

/// What labels are put in order by.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum OrderBy {
    /// The labels themselves: numbers by size, dates by time, text by name.
    #[default]
    Label,
    /// Names of months, with or without a year, as the calendar has them.
    Calendar,
    /// Ranges of numbers ("0 to 100"), by where they start.
    Ranges,
    /// One of the step's summaries: 1 for the first.
    Summary(usize),
}

/// Which labels of a row field are kept, by one of the step's summaries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct KeepItems {
    /// The row field.
    pub field: ColumnName,
    /// The summary that is tested: 1 for the first.
    pub summary: usize,
    /// What it must pass.
    pub test: KeepTest,
}

/// The test that a label's summary must pass.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum KeepTest {
    /// Among the largest few of its group; those alike share a place.
    Top(u32),
    /// Among the smallest few of its group.
    Bottom(u32),
    /// Compared with a number.
    Is {
        /// The comparison.
        op: CompareOp,
        /// The number.
        value: f64,
    },
    /// From one number to another, both counted.
    Between {
        /// The smallest.
        from: f64,
        /// The largest.
        to: f64,
    },
}

/// Most labels that a top or bottom few keeps.
pub const MAX_TOP: u32 = 10_000;

impl Arrange {
    /// Whether it changes nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.order.is_empty() && self.keep.is_empty()
    }

    /// The order asked for a field, if any.
    pub(crate) fn order_of(&self, field: &ColumnName) -> Option<&FieldOrder> {
        self.order.iter().find(|o| o.field == *field)
    }

    pub(crate) fn validate(
        &self,
        rows: &[ColumnName],
        summaries: usize,
        limits: &Limits,
    ) -> Result<(), PipelineError> {
        if self.order.len() + self.keep.len() > limits.max_list_items {
            return Err(step_err("too many ways to order or keep rows"));
        }
        check_unique(self.order.iter().map(|o| &o.field), "ordered fields")?;
        let fields = self.order.iter().map(|o| &o.field);
        if let Some(f) = fields
            .chain(self.keep.iter().map(|k| &k.field))
            .find(|f| !rows.contains(f))
        {
            return Err(step_err(format!(
                "only row fields are put in order or kept by a summary, and {f} is none"
            )));
        }
        let by = self.order.iter().filter_map(|o| match o.by {
            OrderBy::Summary(n) => Some(n),
            _ => None,
        });
        if let Some(n) = by
            .chain(self.keep.iter().map(|k| k.summary))
            .find(|n| *n == 0 || *n > summaries)
        {
            return Err(step_err(format!(
                "there is no summary {n}: this step has {summaries}"
            )));
        }
        for k in &self.keep {
            match k.test {
                KeepTest::Top(n) | KeepTest::Bottom(n) if n == 0 || n > MAX_TOP => {
                    return Err(step_err(format!("keep 1 to {MAX_TOP} labels")));
                }
                KeepTest::Is { value, .. } if !value.is_finite() => {
                    return Err(step_err("numbers must be finite"));
                }
                KeepTest::Between { from, to } if !(from <= to && (to - from).is_finite()) => {
                    return Err(step_err(
                        "between goes from the smaller number to the larger",
                    ));
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// How each month's names start, in small letters: in English, then in Bangla.
const MONTHS: [[&str; 2]; 12] = [
    ["jan", "জানু"],
    ["feb", "ফেব্রু"],
    ["mar", "মার্চ"],
    ["apr", "এপ্রি"],
    ["may", "মে"],
    ["jun", "জুন"],
    ["jul", "জুলা"],
    ["aug", "আগ"],
    ["sep", "সেপ্ট"],
    ["oct", "অক্ট"],
    ["nov", "নভে"],
    ["dec", "ডিসে"],
];
/// The months' names in full, in small letters.
const LONG_MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];
const BANGLA_DIGITS: &str = "০১২৩৪৫৬৭৮৯";

/// Where a label stands in the calendar, when it is the name of a month with
/// or without a year: "Jan", "January 2026", "Jan-26", "জানুয়ারি ২০২৬".
#[must_use]
pub fn month_place(label: &str) -> Option<i64> {
    let (mut name, mut year) = (String::new(), String::new());
    // A name or a year stands in one piece.
    let (mut names, mut years, mut last) = (0, 0, ' ');
    for c in label.trim().to_lowercase().chars() {
        let digit = BANGLA_DIGITS
            .chars()
            .zip('0'..='9')
            .find_map(|(b, d)| (b == c).then_some(d))
            .or_else(|| c.is_ascii_digit().then_some(c));
        let kind = if let Some(d) = digit {
            year.push(d);
            '0'
        } else if c.is_whitespace() || matches!(c, '-' | '/' | '\'' | '\u{2019}' | ',' | '.') {
            ' '
        } else {
            name.push(c);
            'a'
        };
        if kind != last {
            names += i32::from(kind == 'a');
            years += i32::from(kind == '0');
            last = kind;
        }
    }
    if names != 1 || years > 1 || !matches!(year.len(), 0 | 2 | 4) {
        return None;
    }
    let month = MONTHS
        .iter()
        .zip(LONG_MONTHS)
        .position(|([en, bn], long)| {
            name == *en || name == long || (name == "sept" && *en == "sep") || name.starts_with(bn)
        })?;
    let year: i64 = year.parse().unwrap_or(0);
    Some(year * 12 + i64::try_from(month).unwrap_or(0) + 1)
}

/// The same for the data engine, of labels that [`month_place`] reads.
pub(crate) fn month_place_sql(label: &str) -> String {
    let text = format!("lower(CAST({label} AS VARCHAR))");
    let year =
        format!("regexp_extract(translate({text}, '{BANGLA_DIGITS}', '0123456789'), '[0-9]+')");
    let months = MONTHS.iter().enumerate().map(|(i, [en, bn])| {
        format!(
            " WHEN strpos({text}, '{en}') > 0 OR strpos({text}, '{bn}') > 0 THEN {}",
            i + 1
        )
    });
    format!(
        "coalesce(TRY_CAST({year} AS BIGINT), 0) * 12 + CASE{} END",
        months.collect::<String>()
    )
}

/// The start of the label of the numbers below the first range.
pub const BELOW: &str = "Below ";

/// A whole number with its thousands apart: 100000 as 100,000. Others as
/// they are.
#[must_use]
pub fn range_number(n: f64) -> String {
    let text = n.to_string();
    let (sign, digits) = text.strip_prefix('-').map_or(("", &*text), |d| ("-", d));
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return text;
    }
    let mut out = String::from(sign);
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(d);
    }
    out
}

/// How many decimals the limits of ranges of this size are written with.
#[must_use]
pub fn range_decimals(size: f64) -> usize {
    let text = size.to_string();
    text.split_once('.').map_or(0, |(_, d)| d.len().min(6))
}

/// The label of the range that `n` is in, of ranges of this `size`: what
/// [`crate::Function::NumberRange`] gives.
#[must_use]
pub fn range_label(n: f64, size: f64) -> String {
    let at = ((n / size * 1e9).round() / 1e9).floor();
    let decimals = range_decimals(size);
    let limit = |x: f64| {
        if decimals == 0 {
            range_number(x)
        } else {
            format!("{x:.decimals$}")
        }
    };
    format!("{} to {}", limit(at * size), limit((at + 1.0) * size))
}

/// The same for the data engine; `size` is its value as SQL.
pub(crate) fn range_label_sql(x: &str, size: &str, decimals: usize) -> String {
    let at = format!("floor(round(CAST({x} AS DOUBLE) / CAST({size} AS DOUBLE), 9))");
    let limit = |more: &str| {
        let n = format!("({at}{more}) * CAST({size} AS DOUBLE)");
        if decimals == 0 {
            format!("format('{{:,}}', TRY_CAST({n} AS BIGINT))")
        } else {
            format!("CAST(TRY_CAST({n} AS DECIMAL(18, {decimals})) AS VARCHAR)")
        }
    };
    format!("({} || ' to ' || {})", limit(""), limit(" + 1"))
}

/// Where a range starts, read from its label; the numbers below the first
/// range come before all.
#[must_use]
pub fn range_start(label: &str) -> Option<f64> {
    if label.starts_with(BELOW) {
        return Some(f64::MIN);
    }
    let end = label
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '-' | '.' | ',')))
        .unwrap_or(label.len());
    label[..end].replace(',', "").parse().ok()
}

/// The same for the data engine.
pub(crate) fn range_start_sql(label: &str) -> String {
    let text = format!("CAST({label} AS VARCHAR)");
    format!(
        "CASE WHEN starts_with({text}, '{BELOW}') THEN -1e300 ELSE \
         TRY_CAST(replace(regexp_extract({text}, '^-?[0-9,.]+'), ',', '') AS DOUBLE) END"
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn months_stand_as_in_the_calendar() {
        let mut labels = [
            "Apr", "Jan", "Dec", "sept", "February", "March", "May", "Nov", "Aug", "Oct", "JULY",
            "Jun.",
        ];
        labels.sort_by_key(|l| month_place(l).unwrap());
        assert_eq!(
            labels,
            [
                "Jan", "February", "March", "Apr", "May", "Jun.", "JULY", "Aug", "sept", "Oct",
                "Nov", "Dec"
            ]
        );
        for (a, b) in [
            ("Dec 2025", "Jan 2026"),
            ("Dec-25", "Jan-26"),
            ("ডিসেম্বর ২০২৫", "জানুয়ারি ২০২৬"),
            ("মার্চ", "এপ্রিল"),
            ("জুন", "জুলাই"),
            ("2025 Nov", "2025 December"),
        ] {
            assert!(month_place(a).unwrap() < month_place(b).unwrap(), "{a} {b}");
        }
        for no in [
            "",
            "2025",
            "Marchmont",
            "Jan Feb",
            "Dhaka",
            "Mar 5 2025",
            "Jan 5",
            "May Street",
            "Total",
        ] {
            assert_eq!(month_place(no), None, "{no}");
        }
    }

    #[test]
    fn ranges_are_named_by_their_limits() {
        assert_eq!(range_label(250_000.0, 100_000.0), "200,000 to 300,000");
        assert_eq!(range_label(100.0, 100.0), "100 to 200");
        assert_eq!(range_label(-1.0, 100.0), "-100 to 0");
        assert_eq!(range_label(0.3, 0.1), "0.3 to 0.4");
        assert_eq!(range_start("200,000 to 300,000"), Some(200_000.0));
        assert_eq!(range_start("-100 to 0"), Some(-100.0));
        assert_eq!(range_start("500 and above"), Some(500.0));
        assert!(range_start("Below 0").unwrap() < -1e299);
        assert_eq!(range_start("Dhaka"), None);
    }
}
