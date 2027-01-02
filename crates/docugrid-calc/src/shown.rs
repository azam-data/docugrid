//! A number as its number format shows it, rounded as in Excel.
//!
//! The engine formats the number, but rounds an exact half to the even digit
//! (105.25 as 105.2) and leaves the minus off a last digit of 1 (-0.1 as
//! 0.1). So it is given the number already rounded, and the minus is added
//! here. The cell's value stays as it is.

use docugrid_ast::{power_of_ten, round_to_show};
use ironcalc_base::formatter::parser::{NumberPart, ParsePart, Parser};
use ironcalc_base::number_format::format_number;

/// What the engine shows of a number in the general format: 9 decimals, or
/// 5 and a power of ten from here on.
const GENERAL: std::ops::Range<f64> = 1.0e-8..1.0e+11;

/// `value` as the number format `format` shows it.
pub(crate) fn number_text(value: f64, format: &str) -> String {
    let as_is = |v: f64| format_number(v, format, "en").text;
    if value == 0.0 || !value.is_finite() {
        return as_is(value);
    }
    let mut parser = Parser::new(format);
    parser.parse();
    // As the engine picks it: for negative numbers the second part, if any.
    let part = match parser.parts.as_slice() {
        [only] => only,
        [_, negative] | [_, negative, _] | [_, negative, _, _] if value < 0.0 => negative,
        [first, ..] => first,
        [] => return as_is(value),
    };
    let number = match part {
        ParsePart::Number(n) => n,
        ParsePart::General(_) => {
            let places = if GENERAL.contains(&value.abs()) {
                9
            } else {
                5 - power_of_ten(value)
            };
            return as_is(round_to_show(value, places));
        }
        _ => return as_is(value),
    };
    let rounded = round_to_show(value, places(value, number));
    // What rounds to zero shows as zero already, in the part for its sign.
    let shown = if rounded == 0.0 { value } else { rounded };
    if value < 0.0 && parser.parts.len() == 1 {
        let text = as_is(shown.abs());
        let minus = if rounded == 0.0 { "" } else { "-" };
        return format!("{minus}{text}");
    }
    as_is(shown)
}

/// The decimals of the number itself that are left, when percent, thousands
/// and powers of ten are taken into account.
fn places(value: f64, n: &NumberPart) -> i32 {
    if n.is_scientific {
        n.precision - power_of_ten(value)
    } else {
        n.precision + 2 * n.percent - 3 * n.comma
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves_show_as_in_excel() {
        for (value, format, shown) in [
            (105.25, "#,##0.0", "105.3"),
            (-105.25, "#,##0.0", "-105.3"),
            (105.25, "#,##0.0;(#,##0.0)", "105.3"),
            (-105.25, "#,##0.0;(#,##0.0)", "(105.3)"),
            (-105.25, "#,##0.0_);(#,##0.0);\"-\"", "(105.3)"),
            (1234.5, "#,##0", "1,235"),
            (1233.5, "#,##0", "1,234"),
            (-1232.5, "#,##0", "-1,233"),
            (0.5, "0", "1"),
            (-0.5, "0", "-1"),
            (1.005, "0.00", "1.01"),
            (-1.005, "0.00", "-1.01"),
            (999.95, "#,##0.0", "1,000.0"),
            (0.10125, "0.0%", "10.1%"),
            (0.1025, "0%", "10%"),
            (0.105, "0%", "11%"),
            (-0.1235, "0.0%", "-12.4%"),
            (1_250_000.0, "#,##0.0,,", "1.3"),
            (1_500.0, "#,##0,", "2"),
            (12_250.0, "0.00E+00", "1.23E+04"),
            (105.25, "general", "105.25"),
            (-0.1, "0.0", "-0.1"),
            (-0.04, "0.0", "0.0"),
            (-0.04, "0.0;(0.0)", "(0.0)"),
            (0.0, "0.0", "0.0"),
            (1_234_567.891, "#,##0.00", "1,234,567.89"),
            (105.0, "#,##0.0", "105.0"),
        ] {
            assert_eq!(number_text(value, format), shown, "{value} as {format}");
        }
    }
}
