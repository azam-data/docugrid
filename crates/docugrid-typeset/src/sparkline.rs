//! Inline sparklines (Phase 11): the picture and the words for a screen
//! reader, the same in the PDF, the Word copy and the editor.

use docugrid_ast::{Sparkline, SparklineStyle};
use docugrid_charts::{SparklineKind, thin_out};

/// Height, in the size of the text around it: a capital letter's.
pub const HEIGHT_EM: f64 = 0.7;
/// Width, in the size of the text around it (the drawing is five times as
/// wide as it is high).
pub const WIDTH_EM: f64 = 5.0 * HEIGHT_EM;

/// The colour of a sparkline that names none.
const DEFAULT_COLOR: &str = "#1D4ED8";

/// A sparkline, drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawnSparkline {
    pub svg: String,
    /// What it shows, in words.
    pub alt: String,
}

/// Draws `sparkline` with the numbers its reference stands for.
///
/// # Errors
/// What is wrong with the numbers (none, or not finite), in words.
pub fn draw_sparkline(sparkline: &Sparkline, values: &[f64]) -> Result<DrawnSparkline, String> {
    let svg = docugrid_charts::Sparkline {
        kind: match sparkline.style {
            SparklineStyle::Line => SparklineKind::Line,
            SparklineStyle::Bars => SparklineKind::MiniBar,
        },
        values: thin_out(values),
        color: sparkline
            .color
            .as_ref()
            .map_or(DEFAULT_COLOR, |c| c.as_str())
            .to_owned(),
    }
    .svg()
    .map_err(|e| e.to_string())?;
    Ok(DrawnSparkline {
        svg,
        alt: in_words(sparkline.reference.trim(), values),
    })
}

fn in_words(reference: &str, values: &[f64]) -> String {
    let number = |v: f64| ((v * 100.0).round() / 100.0).to_string();
    let first = values.first().copied().unwrap_or_default();
    let last = values.last().copied().unwrap_or_default();
    let low = values.iter().copied().fold(f64::INFINITY, f64::min);
    let high = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    format!(
        "Sparkline of {reference}: {} values, from {} to {}, lowest {}, highest {}",
        values.len(),
        number(first),
        number(last),
        number(low),
        number(high)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sparkline_is_drawn_and_put_in_words() {
        let s = Sparkline {
            track: docugrid_ast::Track::NONE,
            reference: "Loans[Balance]".into(),
            style: SparklineStyle::Bars,
            color: None,
        };
        let drawn = draw_sparkline(&s, &[3.0, 1.005, 12.5]).expect("drawn");
        assert!(drawn.svg.contains("<rect"));
        assert_eq!(
            drawn.alt,
            "Sparkline of Loans[Balance]: 3 values, from 3 to 12.5, lowest 1, highest 12.5"
        );
        // More numbers than it can show are thinned out, not refused.
        let many: Vec<f64> = (0..5_000).map(f64::from).collect();
        assert!(draw_sparkline(&s, &many).is_ok());
        assert!(draw_sparkline(&s, &[]).is_err());
    }
}
