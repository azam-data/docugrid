//! How a number is rounded to be shown, in one place for Calc, the page, the
//! exports and charts: as Excel does it.

/// The digits that Excel keeps of a number.
const DIGITS: usize = 15;

/// `value` rounded to `places` decimals as Excel shows it: an exact half goes
/// away from zero (105.25 to 105.3, -2.5 to -3). The half is judged on the 15
/// digits that Excel keeps, so 1.005 gives 1.01 although the nearest number
/// that a computer stores is a little less. `places` below 0 rounds to tens,
/// hundreds and so on. For showing only: never store the result.
#[must_use]
pub fn round_to_show(value: f64, places: i32) -> f64 {
    if value == 0.0 || !value.is_finite() {
        return value;
    }
    let text = format!("{:.*e}", DIGITS - 1, value.abs());
    let Some((digits, exponent)) = text
        .split_once('e')
        .and_then(|(d, e)| Some((d.replace('.', ""), e.parse::<i32>().ok()?)))
    else {
        return value;
    };
    // How many of the digits stay.
    let keep = exponent.saturating_add(places).saturating_add(1);
    let Ok(keep) = usize::try_from(keep) else {
        return 0.0;
    };
    if keep >= DIGITS {
        return value;
    }
    let up = digits.as_bytes()[keep] >= b'5';
    let whole = digits[..keep].parse::<u64>().unwrap_or(0) + u64::from(up);
    let size = format!("{whole}e{}", places.saturating_neg())
        .parse::<f64>()
        .unwrap_or(value.abs());
    if value < 0.0 { -size } else { size }
}

/// The power of ten of a number's first digit: 2 for 105.25.
#[must_use]
pub fn power_of_ten(value: f64) -> i32 {
    format!("{:.*e}", DIGITS - 1, value)
        .split_once('e')
        .and_then(|(_, e)| e.parse().ok())
        .unwrap_or(0)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn halves_go_away_from_zero() {
        for (value, places, shown) in [
            (105.25, 1, 105.3),
            (-105.25, 1, -105.3),
            (105.249_999, 1, 105.2),
            (0.5, 0, 1.0),
            (2.5, 0, 3.0),
            (-2.5, 0, -3.0),
            (0.49, 0, 0.0),
            (0.05, 1, 0.1),
            (0.04, 1, 0.0),
            (0.004, 1, 0.0),
            (9.95, 1, 10.0),
            (1250.0, -2, 1300.0),
            (1_234_567.0, 2, 1_234_567.0),
            // Stored a little below the half, and written as the half.
            (1.005, 2, 1.01),
            (2.675, 2, 2.68),
            (0.285, 2, 0.29),
            (1.1 * 1.15, 3, 1.265),
            (0.1 + 0.2, 17, 0.1 + 0.2),
            (0.0, 2, 0.0),
        ] {
            assert_eq!(round_to_show(value, places), shown, "{value} to {places}");
        }
        assert!(round_to_show(f64::NAN, 1).is_nan());
        assert_eq!(power_of_ten(105.25), 2);
        assert_eq!(power_of_ten(-0.05), -2);
    }
}
