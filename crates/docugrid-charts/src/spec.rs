use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{ChartError, MAX_CANVAS_PX, MAX_DATA_POINTS, MAX_LABEL_CHARS, MAX_SERIES};

/// The chart types of the Chart Creator (blueprint §6, step 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum ChartKind {
    Bar,
    HorizontalBar,
    StackedBar,
    Line,
    /// Bars on the left axis, lines on the right axis.
    DualAxisCombo,
    /// One series of changes; `totals` marks running-total bars.
    Waterfall,
    /// One slice per category, from the first series.
    Pie,
    /// As `Pie`, with a hole.
    Donut,
    /// Rows are series, columns are categories.
    Heatmap,
    /// `x_values` against each series.
    Scatter,
}

/// Which value axis a series uses (dual-axis combo charts).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Axis {
    #[default]
    Left,
    Right,
}

/// One data series. `values[i]` belongs to `categories[i]`; `null` is a gap.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Series {
    pub name: String,
    pub values: Vec<Option<f64>>,
    #[serde(default)]
    pub axis: Axis,
}

/// A chart as the Chart Creator describes it. Data are already resolved
/// (the app reads them from the calc table or Data Panel view the user
/// picked, and keeps the source binding next to the spec).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ChartSpec {
    pub kind: ChartKind,
    /// The chart's own name, as listed when picking a chart (the title is
    /// what is drawn on it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// X-axis categories (labels).
    #[serde(default)]
    pub categories: Vec<String>,
    /// Numeric x values (scatter charts only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_values: Option<Vec<f64>>,
    pub series: Vec<Series>,
    /// Indexes of running-total bars (waterfall only).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub totals: Vec<usize>,
    #[serde(default)]
    pub data_labels: bool,
    /// Series colours as `#RRGGBB`, from `theme.json`'s chart palette.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub palette: Vec<String>,
    #[serde(default = "default_width")]
    pub width_px: u32,
    #[serde(default = "default_height")]
    pub height_px: u32,
}

fn default_width() -> u32 {
    800
}
fn default_height() -> u32 {
    450
}

/// The contents of `charts.json`: chart specs by chart ID.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChartSet {
    pub charts: BTreeMap<String, ChartSpec>,
    /// Live charts: which calculation table feeds each chart. A chart with a
    /// binding has its categories and series values refreshed from the
    /// table whenever the workbook changes; the stored values are the last
    /// refresh, so the file still renders on its own.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bindings: BTreeMap<String, ChartBinding>,
}

/// Where a live chart takes its values from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ChartBinding {
    /// Calculation table name (empty when the chart reads a Data view).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub table: String,
    /// Data Panel view (pipeline ID) the chart reads instead of a table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    /// Column that gives the category (x axis) labels, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_column: Option<String>,
    /// One column per series, in the order of the chart's series.
    pub series_columns: Vec<String>,
    /// Leave out rows that a Group step's totals made (a cell reading
    /// "Total"), so a grand total does not dwarf the bars it sums.
    #[serde(default, skip_serializing_if = "is_false")]
    pub skip_totals: bool,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(b: &bool) -> bool {
    !*b
}

impl ChartSet {
    /// Parses `charts.json` and validates every chart in it.
    ///
    /// # Errors
    /// [`ChartError::Invalid`] for malformed JSON or bad IDs, other variants
    /// from [`ChartSpec::validate`].
    pub fn from_json(bytes: &[u8]) -> Result<Self, ChartError> {
        let set: Self =
            serde_json::from_slice(bytes).map_err(|e| ChartError::Invalid(e.to_string()))?;
        if set.charts.len() > 10_000 {
            return Err(ChartError::Invalid("more than 10,000 charts".into()));
        }
        for (id, spec) in &set.charts {
            if !is_id(id) {
                return Err(ChartError::Invalid(format!("bad chart id {id:?}")));
            }
            spec.validate()?;
        }
        for (id, binding) in &set.bindings {
            let Some(spec) = set.charts.get(id) else {
                return Err(ChartError::Invalid(format!(
                    "binding for unknown chart {id:?}"
                )));
            };
            if binding.series_columns.len() != spec.series.len() {
                return Err(ChartError::Invalid(format!(
                    "chart {id:?} binds {} columns to {} series",
                    binding.series_columns.len(),
                    spec.series.len()
                )));
            }
            match (&binding.view, binding.table.is_empty()) {
                (Some(v), true) if is_id(v) => {}
                (None, false) => {}
                _ => {
                    return Err(ChartError::Invalid(format!(
                        "chart {id:?} must read one table or one Data view"
                    )));
                }
            }
            let names = binding
                .category_column
                .iter()
                .chain(&binding.series_columns)
                .chain(Some(&binding.table).filter(|t| !t.is_empty()));
            for name in names {
                if name.is_empty() || name.chars().count() > 255 {
                    return Err(ChartError::Invalid(format!(
                        "chart {id:?} has a bad table or column name"
                    )));
                }
            }
        }
        Ok(set)
    }
}

pub(crate) fn is_id(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub(crate) fn is_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn check_label(what: &str, s: &str) -> Result<(), ChartError> {
    if s.chars().count() > MAX_LABEL_CHARS {
        return Err(ChartError::Invalid(format!(
            "{what} is longer than {MAX_LABEL_CHARS} characters"
        )));
    }
    if s.chars().any(|c| c.is_control() && c != '\t') {
        return Err(ChartError::Invalid(format!(
            "{what} contains control characters"
        )));
    }
    Ok(())
}

fn invalid(msg: impl Into<String>) -> ChartError {
    ChartError::Invalid(msg.into())
}

impl ChartSpec {
    /// Checks the spec and returns the number of data values it plots.
    ///
    /// # Errors
    /// [`ChartError::TooManyPoints`] above [`MAX_DATA_POINTS`],
    /// [`ChartError::Invalid`] for anything else out of bounds.
    pub fn validate(&self) -> Result<usize, ChartError> {
        if !(50..=MAX_CANVAS_PX).contains(&self.width_px)
            || !(50..=MAX_CANVAS_PX).contains(&self.height_px)
        {
            return Err(invalid(format!(
                "width and height must be 50 to {MAX_CANVAS_PX} pixels"
            )));
        }
        if self.series.is_empty() {
            return Err(invalid("a chart needs at least one series"));
        }
        if self.series.len() > MAX_SERIES {
            return Err(invalid(format!("more than {MAX_SERIES} series")));
        }
        if let Some(t) = &self.title {
            check_label("title", t)?;
        }
        if let Some(n) = &self.name {
            check_label("name", n)?;
        }
        for c in &self.categories {
            check_label("category", c)?;
        }
        for s in &self.series {
            check_label("series name", &s.name)?;
        }
        for p in &self.palette {
            if !is_color(p) {
                return Err(invalid("palette colours must be #RRGGBB"));
            }
        }
        if self.palette.len() > MAX_SERIES {
            return Err(invalid("palette is too long"));
        }
        // Count before looking at values, so a huge spec is refused cheaply.
        let mut points: usize = self.series.iter().map(|s| s.values.len()).sum();
        if let Some(xs) = &self.x_values {
            points = points.saturating_add(xs.len());
        }
        if points > MAX_DATA_POINTS {
            return Err(ChartError::TooManyPoints {
                points,
                limit: MAX_DATA_POINTS,
            });
        }
        let finite = |v: &f64| v.is_finite() && v.abs() < 1e300;
        for s in &self.series {
            if !s.values.iter().flatten().all(finite) {
                return Err(invalid("values must be finite numbers"));
            }
        }
        if let Some(xs) = &self.x_values
            && !xs.iter().all(finite)
        {
            return Err(invalid("x values must be finite numbers"));
        }

        let n = self.categories.len();
        let same_len = |what: &str| -> Result<(), ChartError> {
            if self.series.iter().all(|s| s.values.len() == n) {
                Ok(())
            } else {
                Err(invalid(format!(
                    "every series of a {what} needs one value per category"
                )))
            }
        };
        match self.kind {
            ChartKind::Scatter => {
                let xs = self
                    .x_values
                    .as_ref()
                    .ok_or_else(|| invalid("a scatter chart needs x values"))?;
                if self.series.iter().any(|s| s.values.len() != xs.len()) {
                    return Err(invalid("every scatter series needs one value per x value"));
                }
            }
            other => {
                if self.x_values.is_some() {
                    return Err(invalid("only scatter charts take x values"));
                }
                if n == 0 {
                    return Err(invalid("a chart needs at least one category"));
                }
                same_len(match other {
                    ChartKind::Heatmap => "heatmap",
                    _ => "chart",
                })?;
            }
        }
        match self.kind {
            ChartKind::Waterfall | ChartKind::Pie | ChartKind::Donut if self.series.len() != 1 => {
                return Err(invalid("waterfall, pie and donut charts take one series"));
            }
            ChartKind::DualAxisCombo
                if !self.series.iter().any(|s| s.axis == Axis::Left)
                    || !self.series.iter().any(|s| s.axis == Axis::Right) =>
            {
                return Err(invalid("a dual-axis combo needs a series on each axis"));
            }
            _ => {}
        }
        if self.kind != ChartKind::DualAxisCombo
            && self.series.iter().any(|s| s.axis == Axis::Right)
        {
            return Err(invalid("only dual-axis combo charts use the right axis"));
        }
        if !self.totals.is_empty() {
            if self.kind != ChartKind::Waterfall {
                return Err(invalid("only waterfall charts have totals"));
            }
            if self.totals.iter().any(|&i| i >= n) {
                return Err(invalid("a total index is past the last category"));
            }
        }
        if matches!(self.kind, ChartKind::Pie | ChartKind::Donut)
            && self.series[0].values.iter().flatten().any(|v| *v < 0.0)
        {
            return Err(invalid("pie and donut values cannot be negative"));
        }
        Ok(points)
    }
}
