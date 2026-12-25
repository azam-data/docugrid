//! What a Master Page draws behind the text (Phase WP): a watermark, a page
//! background and page borders.

use std::collections::BTreeSet;

use docugrid_ast::AssetRef;
use serde::{Deserialize, Serialize};

use super::{BindingSide, MasterPage, ThemeError, bad, is_color, text_ok};

/// Sizes a text watermark can have, in points.
pub const WATERMARK_PT: std::ops::RangeInclusive<u16> = 12..=300;
/// Widths a picture watermark can have, in percent of the page's width.
pub const WATERMARK_WIDTH: std::ops::RangeInclusive<u8> = 5..=100;
/// Widths a coloured band can have, in millimetres.
pub const BAND_MM: std::ops::RangeInclusive<f64> = 1.0..=300.0;
/// Thicknesses a page border's line can have, in points.
pub const BORDER_PT: std::ops::RangeInclusive<f64> = 0.25..=6.0;
/// Distances a page border can stand from the paper's edge, in millimetres.
pub const BORDER_DISTANCE_MM: std::ops::RangeInclusive<f64> = 3.0..=40.0;

/// Words or a picture, faint, in the middle of every page behind the text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Watermark {
    /// The words; empty with a picture.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// The words' colour.
    #[serde(default = "watermark_color")]
    pub color: String,
    /// 0 (invisible) to 100 (solid).
    #[serde(default = "watermark_opacity")]
    pub opacity_percent: u8,
    /// The words' size in points (12 to 300).
    #[serde(default = "watermark_size", skip_serializing_if = "is_usual_size")]
    pub size_pt: u16,
    /// A picture of the report, such as a logo, in place of words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<WatermarkPicture>,
    /// Straight across the page: turned to read upwards without it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub straight: bool,
}

/// The picture of a [`Watermark`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct WatermarkPicture {
    pub asset: AssetRef,
    /// Percent of the page's width (5 to 100).
    #[serde(default = "watermark_width")]
    pub width_percent: u8,
}

fn watermark_color() -> String {
    "#9AA4AE".into()
}
fn watermark_opacity() -> u8 {
    18
}
fn watermark_size() -> u16 {
    64
}
#[allow(clippy::trivially_copy_pass_by_ref)] // serde passes a reference
fn is_usual_size(size: &u16) -> bool {
    *size == watermark_size()
}
fn watermark_width() -> u8 {
    50
}

impl Default for Watermark {
    fn default() -> Self {
        Self {
            text: String::new(),
            color: watermark_color(),
            opacity_percent: watermark_opacity(),
            size_pt: watermark_size(),
            picture: None,
            straight: false,
        }
    }
}

impl Watermark {
    /// Degrees that it is turned clockwise.
    #[must_use]
    pub fn turn(&self) -> i16 {
        if self.straight { 0 } else { -35 }
    }

    /// Whether there is nothing to draw.
    #[must_use]
    pub fn is_none(&self) -> bool {
        self.text.trim().is_empty() && self.picture.is_none()
    }

    fn validate(&self, at: &str) -> Result<(), ThemeError> {
        let words = !self.text.trim().is_empty();
        if words == self.picture.is_some() {
            return Err(bad(at, "a watermark is either words or a picture"));
        }
        if !text_ok(&self.text) {
            return Err(bad(
                format!("{at}.text"),
                "a watermark can have 1 to 200 characters",
            ));
        }
        check_color(&format!("{at}.color"), &self.color)?;
        check_opacity(at, self.opacity_percent)?;
        if !WATERMARK_PT.contains(&self.size_pt) {
            return Err(bad(
                format!("{at}.size_pt"),
                "a watermark's words must be 12 to 300 points",
            ));
        }
        if let Some(p) = &self.picture
            && !WATERMARK_WIDTH.contains(&p.width_percent)
        {
            return Err(bad(
                format!("{at}.picture.width_percent"),
                "a watermark's picture must be 5 to 100 percent of the page's width",
            ));
        }
        Ok(())
    }
}

/// An edge of the page. With mirrored margins, `left` is the bound edge and
/// `right` the outer one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

impl Edge {
    pub const ALL: [Self; 4] = [Self::Top, Self::Bottom, Self::Left, Self::Right];

    /// The edge on the facing page.
    #[must_use]
    pub fn facing(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
            other => other,
        }
    }
}

/// What fills the page behind the text, drawn in this order: a colour, a
/// picture, a band.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, default)]
pub struct PageBackground {
    /// The page's colour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// A picture over the whole page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<BackgroundPicture>,
    /// A coloured band along one edge.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub band: Option<Band>,
}

/// The picture of a [`PageBackground`]: it covers the page, and what does
/// not fit the page's shape is cut off evenly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct BackgroundPicture {
    pub asset: AssetRef,
    /// 0 (invisible) to 100 (as it is).
    #[serde(default = "solid")]
    pub opacity_percent: u8,
}

fn solid() -> u8 {
    100
}

/// A coloured band along an edge of the page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Band {
    pub edge: Edge,
    /// Millimetres from the edge (1 to 300).
    pub width_mm: f64,
    pub color: String,
}

impl PageBackground {
    /// Whether there is nothing to draw.
    #[must_use]
    pub fn is_none(&self) -> bool {
        self.color.is_none() && self.picture.is_none() && self.band.is_none()
    }

    fn validate(&self, at: &str, page: (f64, f64)) -> Result<(), ThemeError> {
        if let Some(color) = &self.color {
            check_color(&format!("{at}.color"), color)?;
        }
        if let Some(p) = &self.picture {
            check_opacity(&format!("{at}.picture"), p.opacity_percent)?;
        }
        if let Some(b) = &self.band {
            check_color(&format!("{at}.band.color"), &b.color)?;
            let across = match b.edge {
                Edge::Top | Edge::Bottom => page.1,
                Edge::Left | Edge::Right => page.0,
            };
            if !BAND_MM.contains(&b.width_mm) || b.width_mm > across {
                return Err(bad(
                    format!("{at}.band.width_mm"),
                    "a band must be 1 to 300 mm wide and no wider than the page",
                ));
            }
        }
        Ok(())
    }
}

/// How a page border's line is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum LineStyle {
    #[default]
    Solid,
    Dashed,
    Dotted,
    /// Two lines, as far apart as they are thick.
    Double,
}

/// A line round the page, in its margins.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, default)]
pub struct PageBorder {
    /// The edges that have one; all four when left out.
    pub edges: BTreeSet<Edge>,
    pub style: LineStyle,
    /// Points (0.25 to 6).
    pub width_pt: f64,
    pub color: String,
    /// Millimetres from the paper's edge (3 to 40), the binding margin not
    /// counted.
    pub distance_mm: f64,
}

impl Default for PageBorder {
    fn default() -> Self {
        Self {
            edges: Edge::ALL.into(),
            style: LineStyle::Solid,
            width_pt: 1.0,
            color: "#0B3D6B".into(),
            distance_mm: 10.0,
        }
    }
}

impl PageBorder {
    /// Whether there is nothing to draw.
    #[must_use]
    pub fn is_none(&self) -> bool {
        self.edges.is_empty()
    }

    /// How far the line stands from `edge` of an odd page's paper, in
    /// millimetres.
    #[must_use]
    pub fn inset_mm(&self, mp: &MasterPage, edge: Edge) -> f64 {
        let (text, own) = (mp.page_margins(), mp.unbound_margins());
        self.distance_mm + text.at(edge) - own.at(edge)
    }

    fn validate(&self, at: &str, mp: &MasterPage) -> Result<(), ThemeError> {
        check_color(&format!("{at}.color"), &self.color)?;
        if !BORDER_PT.contains(&self.width_pt) {
            return Err(bad(
                format!("{at}.width_pt"),
                "a page border must be 0.25 to 6 points thick",
            ));
        }
        if !BORDER_DISTANCE_MM.contains(&self.distance_mm) {
            return Err(bad(
                format!("{at}.distance_mm"),
                "a page border must be 3 to 40 mm from the paper's edge",
            ));
        }
        let margins = mp.unbound_margins();
        if self
            .edges
            .iter()
            .any(|e| self.distance_mm > margins.at(mp.odd_edge(*e)))
        {
            return Err(bad(
                format!("{at}.distance_mm"),
                "the page border must be in the margins: put it nearer the paper's edge, or make the margins wider",
            ));
        }
        Ok(())
    }
}

fn check_color(at: &str, color: &str) -> Result<(), ThemeError> {
    if is_color(color) {
        Ok(())
    } else {
        Err(bad(at, "colours must be #RRGGBB"))
    }
}

fn check_opacity(at: &str, percent: u8) -> Result<(), ThemeError> {
    if percent <= 100 {
        Ok(())
    } else {
        Err(bad(
            format!("{at}.opacity_percent"),
            "the strength must be 0 to 100 percent",
        ))
    }
}

impl MasterPage {
    /// The edge of an odd page that `edge` is: with mirrored margins `left`
    /// is the bound edge, which can be at the right.
    #[must_use]
    pub fn odd_edge(&self, edge: Edge) -> Edge {
        if self.mirror_margins && self.binding.side == BindingSide::Right {
            edge.facing()
        } else {
            edge
        }
    }

    /// The pictures behind its text.
    pub fn look_pictures(&self) -> impl Iterator<Item = &AssetRef> {
        let watermark = self.watermark.as_ref().and_then(|w| w.picture.as_ref());
        let background = self.background.picture.as_ref();
        watermark
            .map(|p| &p.asset)
            .into_iter()
            .chain(background.map(|p| &p.asset))
    }

    /// Whether it draws something that changes sides on even pages.
    #[must_use]
    pub fn look_faces(&self) -> bool {
        let sideways = |e: Edge| e != e.facing();
        let band = self.background.band.as_ref();
        let border = self.border.as_ref();
        self.mirror_margins
            && (band.is_some_and(|b| sideways(b.edge))
                || border.is_some_and(|b| {
                    b.edges.contains(&Edge::Left) != b.edges.contains(&Edge::Right)
                        || (b.inset_mm(self, Edge::Left) - b.inset_mm(self, Edge::Right)).abs()
                            > 0.01
                }))
    }

    pub(super) fn validate_look(&self, at: &str) -> Result<(), ThemeError> {
        if let Some(w) = &self.watermark {
            w.validate(&format!("{at}.watermark"))?;
        }
        self.background
            .validate(&format!("{at}.background"), self.page_size_mm())?;
        if let Some(b) = &self.border {
            b.validate(&format!("{at}.border"), self)?;
        }
        Ok(())
    }
}
