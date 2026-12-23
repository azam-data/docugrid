//! Inline sparklines (blueprint §6 entry point 3): a tiny line or bar chart
//! that sits in a sentence. Drawn here directly; `charts-rs` would add axes
//! and padding that do not fit inside a line of text.

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::{ChartError, spec::is_color};

/// Most values in one sparkline.
pub const MAX_SPARK_POINTS: usize = 500;

/// `values` as a sparkline can hold them: when there are more than
/// [`MAX_SPARK_POINTS`], the lowest and highest of each stretch, in the
/// order they come, so that no peak is lost.
#[must_use]
pub fn thin_out(values: &[f64]) -> Vec<f64> {
    if values.len() <= MAX_SPARK_POINTS {
        return values.to_vec();
    }
    let stretch = values.len().div_ceil(MAX_SPARK_POINTS / 2);
    values
        .chunks(stretch)
        .flat_map(|part| {
            let by_value = |a: &(usize, &f64), b: &(usize, &f64)| a.1.total_cmp(b.1);
            let low = part.iter().enumerate().min_by(by_value);
            let high = part.iter().enumerate().max_by(by_value);
            let mut ends: Vec<(usize, &f64)> = low.into_iter().chain(high).collect();
            ends.sort_by_key(|&(at, _)| at);
            ends.into_iter().map(|(_, v)| *v)
        })
        .collect()
}

/// Sparkline style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SparklineKind {
    Line,
    MiniBar,
}

/// A sparkline bound to one row or column.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sparkline {
    pub kind: SparklineKind,
    pub values: Vec<f64>,
    /// `#RRGGBB`.
    pub color: String,
}

impl Sparkline {
    /// Renders an SVG 100 units wide and 20 high (the renderer scales it to
    /// the cap height of the text around it), passed through the sanitizer.
    ///
    /// # Errors
    /// [`ChartError::Invalid`] for an empty, too long or non-finite series or
    /// a bad colour.
    pub fn svg(&self) -> Result<String, ChartError> {
        if self.values.is_empty() || self.values.len() > MAX_SPARK_POINTS {
            return Err(ChartError::Invalid(format!(
                "a sparkline needs 1 to {MAX_SPARK_POINTS} values"
            )));
        }
        if !self.values.iter().all(|v| v.is_finite()) {
            return Err(ChartError::Invalid("values must be finite numbers".into()));
        }
        if !is_color(&self.color) {
            return Err(ChartError::Invalid("colour must be #RRGGBB".into()));
        }
        let (w, h) = (100.0_f64, 20.0_f64);
        let min = self.values.iter().copied().fold(f64::INFINITY, f64::min);
        let max = self
            .values
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        let span = if (max - min).abs() < f64::EPSILON {
            1.0
        } else {
            max - min
        };
        let n = self.values.len();
        let mut body = String::new();
        match self.kind {
            SparklineKind::Line => {
                // Clear of the edges by the half of the line that is outside.
                let step = if n > 1 {
                    (w - 2.0) / (n - 1) as f64
                } else {
                    0.0
                };
                let mut pts = String::new();
                for (i, v) in self.values.iter().enumerate() {
                    let x = 1.0 + i as f64 * step;
                    let y = 1.0 + (h - 2.0) * (1.0 - (v - min) / span);
                    let _ = write!(pts, "{x:.2},{y:.2} ");
                }
                let _ = write!(
                    body,
                    r#"<polyline points="{}" fill="none" stroke="{}" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round"/>"#,
                    pts.trim_end(),
                    self.color
                );
            }
            SparklineKind::MiniBar => {
                let base = min.min(0.0);
                let top = max.max(0.0);
                let span = if (top - base).abs() < f64::EPSILON {
                    1.0
                } else {
                    top - base
                };
                let zero = h * (top / span);
                let slot = w / n as f64;
                for (i, v) in self.values.iter().enumerate() {
                    let bh = h * (v.abs() / span);
                    let y = if *v >= 0.0 { zero - bh } else { zero };
                    let _ = write!(
                        body,
                        r#"<rect x="{:.2}" y="{y:.2}" width="{:.2}" height="{bh:.2}" fill="{}"/>"#,
                        i as f64 * slot + slot * 0.1,
                        slot * 0.8,
                        self.color
                    );
                }
            }
        }
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}">{body}</svg>"#
        );
        Ok(docugrid_svg::sanitize(&svg)?.svg)
    }
}
