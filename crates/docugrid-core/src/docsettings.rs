//! A document's settings (Phase MD) in the form that each of their readers
//! takes them in.

use docugrid_ast::{Setting, SettingValue};
use docugrid_calc::SettingValues;
use docugrid_pipeline::{DateValue, Value};
use docugrid_typeset::theme::{DateStyle, Day};

/// As Calc's formulas and live values read them.
pub(crate) fn calc_values(settings: &[Setting]) -> SettingValues {
    SettingValues::new(settings, |year, month, day| {
        DateStyle::Long.write(Day { year, month, day })
    })
}

/// One as a step of a Data view compares it.
pub(crate) fn step_value(value: &SettingValue) -> Value {
    // Whole numbers a float holds exactly.
    const WHOLE: f64 = 9_007_199_254_740_992.0;
    match value {
        SettingValue::Text(text) => Value::Text(text.clone()),
        #[allow(clippy::cast_possible_truncation)]
        SettingValue::Number(n) if n.fract() == 0.0 && n.abs() < WHOLE => Value::Int(*n as i64),
        SettingValue::Number(n) => Value::Float(*n),
        SettingValue::Date(date) => Value::Date(DateValue { date: date.clone() }),
    }
}
