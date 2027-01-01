//! DocuGrid charts (blueprint §4.2 "Chart Spec Validation & SVG DoS Guard"
//! and §6 "3-Entry-Point Visual Chart Creator").
//!
//! The UI never sends SVG. It sends a [`ChartSpec`]: a closed, typed
//! description of the chart (kind, categories, series, colours). This crate
//!
//! 1. checks the spec itself ([`ChartSpec::validate`]): `#RRGGBB` colours,
//!    finite numbers, sizes in range, and at most [`MAX_DATA_POINTS`] values,
//!    so a large table has to be aggregated in the Data Panel before it can
//!    become a chart;
//! 2. translates it into `charts-rs` options and runs `charts-rs`'s own
//!    schema validation with [`charts_rs::RenderLimits`];
//! 3. renders the SVG and passes it through [`docugrid_svg::sanitize`]
//!    before anyone sees it.
//!
//! [`ChartSpec`] is stored in `charts.json` inside the `.dgd` archive, keyed
//! by the chart ID that the `Chart` block of `document.json` names.

#![forbid(unsafe_code)]

mod spark;
mod spec;

pub use spark::{Sparkline, SparklineKind, thin_out};
pub use spec::{Axis, ChartBinding, ChartKind, ChartSet, ChartSpec, Series};

use serde_json::{Value, json};

/// Most data values a chart may plot (blueprint §4.2). Above this the UI
/// offers to aggregate the data in DuckDB first.
pub const MAX_DATA_POINTS: usize = 5_000;
/// Widest and tallest chart canvas, in CSS pixels.
pub const MAX_CANVAS_PX: u32 = 4_000;
/// Most series in one chart.
pub const MAX_SERIES: usize = 64;
/// Longest label (title, category, series name), in characters.
pub const MAX_LABEL_CHARS: usize = 200;

/// Font list written into chart SVG. Typst resolves it against the fonts
/// bundled with DocuGrid, so Bangla and Arabic labels render too.
pub const FONT_FAMILY: &str = "Noto Sans, Noto Sans Bengali, Noto Naskh Arabic";

/// Why a chart could not be rendered.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ChartError {
    /// More than [`MAX_DATA_POINTS`] values.
    #[error(
        "the chart has {points} data points; the limit is {limit}. Aggregate the data (for example Group by month) in the Data Panel first"
    )]
    TooManyPoints {
        /// Values in the spec.
        points: usize,
        /// The limit.
        limit: usize,
    },
    /// The spec is not acceptable.
    #[error("invalid chart: {0}")]
    Invalid(String),
    /// `charts-rs` refused the translated options.
    #[error("chart options rejected: {0}")]
    Rejected(String),
    /// The SVG `charts-rs` produced did not pass the sanitizer.
    #[error("chart SVG refused: {0}")]
    Svg(#[from] docugrid_svg::SvgError),
}

/// A chart rendered to clean SVG.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedChart {
    /// Sanitized SVG.
    pub svg: String,
    /// Number of data values plotted.
    pub points: usize,
}

/// Renders a chart spec to sanitized SVG.
///
/// # Errors
/// [`ChartError`] if the spec is invalid, over the point cap, rejected by
/// `charts-rs`, or the output fails sanitizing.
pub fn render(spec: &ChartSpec) -> Result<RenderedChart, ChartError> {
    let points = spec.validate()?;
    let (chart_type, options) = to_charts_rs(spec);
    let mut limits = charts_rs::RenderLimits::default();
    limits.max_json_bytes = 2 * 1024 * 1024;
    limits.max_canvas_side = MAX_CANVAS_PX as f32;
    // Backstop only: charts-rs counts labels as well as values.
    limits.max_data_points = 4 * MAX_DATA_POINTS;
    let issues = charts_rs::validate_chart_json_with_limits(chart_type, &options, &limits)
        .map_err(|e| ChartError::Rejected(e.to_string()))?;
    if let Some(issue) = issues.first() {
        return Err(ChartError::Rejected(format!(
            "{} at {}",
            issue.message, issue.path
        )));
    }
    let raw = charts_rs::render_chart_from_value_with_limits(chart_type, &options, &limits)
        .map_err(|e| ChartError::Rejected(e.to_string()))?;
    let clean = docugrid_svg::sanitize(&raw)?;
    Ok(RenderedChart {
        svg: clean.svg,
        points,
    })
}

fn nums(values: &[Option<f64>]) -> Value {
    Value::Array(
        values
            .iter()
            .map(|v| v.map_or(Value::Null, |x| json!(x)))
            .collect(),
    )
}

/// A chart's numbers, each moved by as little as it takes for its data label
/// to round as in Excel: the chart library writes an exact half to the even
/// digit, and has no more than 7 digits of a number. Nothing moves in the
/// drawing, and the document's numbers stay as they are.
fn labelled(values: &[Option<f64>], decimals: impl Fn(f64) -> i32) -> Vec<Option<f64>> {
    let one = |v: f64| {
        let places = decimals(v);
        let wanted = docugrid_ast::round_to_show(v, places);
        let digits = usize::try_from(places).unwrap_or(0);
        let wanted = format!("{wanted:.digits$}");
        #[allow(clippy::cast_possible_truncation)]
        let near = v as f32;
        [near, near.next_up(), near.next_down()]
            .into_iter()
            .find(|f| format!("{f:.digits$}") == wanted)
            .map_or(v, f64::from)
    };
    values.iter().map(|v| v.map(one)).collect()
}

/// The decimals of a data label on bars, lines and heatmaps.
fn label_decimals(v: f64) -> i32 {
    if v < 1.1 { 2 } else { 1 }
}

/// Translates a validated spec into `charts-rs` options.
fn to_charts_rs(spec: &ChartSpec) -> (&'static str, Value) {
    let mut o = json!({
        "width": spec.width_px,
        "height": spec.height_px,
        "theme": "light",
        "background_color": "transparent",
        "font_family": FONT_FAMILY,
        "x_axis_data": spec.categories,
    });
    if let Some(title) = &spec.title {
        o["title_text"] = json!(title);
    }
    if !spec.palette.is_empty() {
        o["series_colors"] = json!(spec.palette);
    }
    let label = spec.data_labels;
    let values = |s: &Series| {
        if label {
            nums(&labelled(&s.values, label_decimals))
        } else {
            nums(&s.values)
        }
    };
    let series_list = |stack: Option<&str>, combo: bool| -> Value {
        Value::Array(
            spec.series
                .iter()
                .map(|s| {
                    let mut v = json!({"name": s.name, "data": values(s), "label_show": label});
                    if let Some(st) = stack {
                        v["stack"] = json!(st);
                    }
                    if combo && s.axis == Axis::Right {
                        v["y_axis_index"] = json!(1);
                        v["category"] = json!("line");
                    }
                    v
                })
                .collect(),
        )
    };
    let kind = match spec.kind {
        ChartKind::Bar => {
            o["series_list"] = series_list(None, false);
            "bar"
        }
        ChartKind::StackedBar => {
            o["series_list"] = series_list(Some("total"), false);
            o["series_label_position"] = json!("inside");
            "bar"
        }
        ChartKind::HorizontalBar => {
            o["series_list"] = series_list(None, false);
            "horizontal_bar"
        }
        ChartKind::Line => {
            o["series_list"] = series_list(None, false);
            "line"
        }
        ChartKind::DualAxisCombo => {
            o["series_list"] = series_list(None, true);
            o["y_axis_configs"] = json!([{}, {}]);
            "bar"
        }
        ChartKind::Waterfall => {
            let s = &spec.series[0];
            let data: Vec<Value> = labelled(&s.values, |_| 1)
                .iter()
                .enumerate()
                .map(|(i, v)| json!([v.unwrap_or(0.0), spec.totals.contains(&i)]))
                .collect();
            o["data"] = Value::Array(data);
            o["label_show"] = json!(label);
            "waterfall"
        }
        ChartKind::Pie | ChartKind::Donut => {
            // One slice per category, from the first series.
            let s = &spec.series[0];
            let slices: Vec<Value> = spec
                .categories
                .iter()
                .zip(labelled(&s.values, |_| 1))
                .map(|(name, v)| json!({"name": name, "data": [v.unwrap_or(0.0)], "label_show": label}))
                .collect();
            o["series_list"] = Value::Array(slices);
            o["rose_type"] = json!(false);
            let r = f64::from(spec.width_px.min(spec.height_px)) * 0.35;
            o["radius"] = json!(r);
            o["inner_radius"] = json!(if spec.kind == ChartKind::Donut {
                r * 0.55
            } else {
                0.0
            });
            "pie"
        }
        ChartKind::Heatmap => {
            // Rows are series (y axis, bottom to top), columns are categories.
            let cols = spec.categories.len();
            let mut cells = Vec::new();
            for (row, s) in spec.series.iter().enumerate() {
                for (col, v) in labelled(&s.values, label_decimals).iter().enumerate() {
                    if let Some(v) = v {
                        cells.push(json!([row * cols + col, v]));
                    }
                }
            }
            o["y_axis_data"] = json!(spec.series.iter().map(|s| &s.name).collect::<Vec<_>>());
            o["series"] = json!({"data": cells});
            "heatmap"
        }
        ChartKind::Scatter => {
            let xs = spec.x_values.as_deref().unwrap_or(&[]);
            let series: Vec<Value> = spec
                .series
                .iter()
                .map(|s| {
                    let mut flat = Vec::new();
                    for (x, y) in xs.iter().zip(&s.values) {
                        if let Some(y) = y {
                            flat.push(json!(x));
                            flat.push(json!(y));
                        }
                    }
                    json!({"name": s.name, "data": flat})
                })
                .collect();
            if let Some(obj) = o.as_object_mut() {
                obj.remove("x_axis_data");
            }
            o["series_list"] = Value::Array(series);
            "scatter"
        }
    };
    (kind, o)
}
