//! The spacing of a block of text (Phase WP): the space around it, between
//! its lines, its indents and tab stops, how it flows from page to page, its
//! border and shading, whether it is hyphenated and its lines numbered, and
//! its large first letter.

use serde::{Deserialize, Serialize};

use crate::model::BlockContent;
use crate::{FormatPart, StyleId};

/// How a paragraph, heading or list is spaced. What is left out is
/// automatic: as the report spaces that kind of block.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ParagraphFormat {
    /// The paragraph style of the report's own that it follows (Phase 12;
    /// the theme's `styles`): what is left out below comes from it. One that
    /// isn't there says nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<StyleId>,
    /// The parts that stay as given here though the style sets them, so
    /// that they can be automatic again: `["indents"]` with no indents has
    /// none, whatever the style has.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_from_style: Vec<FormatPart>,
    /// Space above it in points, 0 to 200. Between two blocks the larger of
    /// the upper one's `space_after_pt` and the lower one's
    /// `space_before_pt` holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub space_before_pt: Option<u16>,
    /// Space below it in points, 0 to 200.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub space_after_pt: Option<u16>,
    /// Line spacing in percent of the report's own, 70 to 400: 100 is
    /// single, 150 is 1.5 lines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_percent: Option<u16>,
    /// Indent of the side the text starts at (the left; the right for
    /// Arabic), in tenths of a mm, 0 to 1000.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub indent_start_tenths_mm: u16,
    /// Indent of the other side, in tenths of a mm, 0 to 1000.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub indent_end_tenths_mm: u16,
    /// How much further in the first line starts, in tenths of a mm, -500 to
    /// 500. Negative is a hanging indent: every line but the first is that
    /// much further in. Paragraphs only; no effect on headings and lists.
    #[serde(default, skip_serializing_if = "is_zero_signed")]
    pub first_line_tenths_mm: i16,
    /// Tab stops (session 5), in order of where they stand, at most
    /// [`Self::MAX_TABS`]. A tab in the text goes on to the next stop;
    /// past the last one, to the next of the stops every 12.7 mm, as in
    /// Word. Paragraphs only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tabs: Vec<TabStop>,
    /// Keeps it on the same page as the block after it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub keep_with_next: bool,
    /// Keeps all its lines on one page.
    #[serde(default, skip_serializing_if = "is_false")]
    pub keep_together: bool,
    /// Starts it on a new page.
    #[serde(default, skip_serializing_if = "is_false")]
    pub page_break_before: bool,
    /// Lets a page start or end with a single line of it. Left out, as in
    /// Word, a page keeps at least two of its lines together.
    #[serde(default, skip_serializing_if = "is_false")]
    pub allow_lone_lines: bool,
    /// Lines round it (session 6). Only the bottom edge, round an empty
    /// paragraph, is a divider line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border: Option<ParagraphBorder>,
    /// Colour behind it, `#RRGGBB`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shading: Option<String>,
    /// Leaves its lines out of the line numbers of the page.
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_line_numbers: bool,
    /// Never breaks its words with a hyphen, when the report hyphenates.
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_hyphenation: bool,
    /// Makes the first letter this many lines tall, 2 to 6, with the lines
    /// beside it set in (session 7). Paragraphs only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drop_cap_lines: Option<u8>,
}

/// Lines round a paragraph, heading or list, inside its indents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ParagraphBorder {
    /// A line above it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub top: bool,
    /// A line below it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub bottom: bool,
    /// A line at the side the text starts at (the left; the right for
    /// Arabic).
    #[serde(default, skip_serializing_if = "is_false")]
    pub start: bool,
    /// A line at the other side.
    #[serde(default, skip_serializing_if = "is_false")]
    pub end: bool,
    /// How the lines are drawn.
    #[serde(default, skip_serializing_if = "is_default")]
    pub style: BorderStyle,
    /// Thickness in tenths of a point, 2 to 60.
    #[serde(default = "ParagraphBorder::default_width")]
    pub width_tenths_pt: u8,
    /// `#RRGGBB`; left out, the text's colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Room between the lines and the text, in tenths of a mm, 0 to 100.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub padding_tenths_mm: u16,
}

impl Default for ParagraphBorder {
    fn default() -> Self {
        Self {
            top: true,
            bottom: true,
            start: true,
            end: true,
            style: BorderStyle::Solid,
            width_tenths_pt: Self::default_width(),
            color: None,
            padding_tenths_mm: 15,
        }
    }
}

impl ParagraphBorder {
    pub const MIN_WIDTH_TENTHS_PT: u8 = 2;
    pub const MAX_WIDTH_TENTHS_PT: u8 = 60;
    pub const MAX_PADDING_TENTHS_MM: u16 = 100;

    const fn default_width() -> u8 {
        5
    }

    /// A divider line: the bottom edge alone.
    #[must_use]
    pub fn divider() -> Self {
        Self {
            top: false,
            start: false,
            end: false,
            padding_tenths_mm: 0,
            ..Self::default()
        }
    }

    /// Whether it has no edge to draw.
    #[must_use]
    pub fn is_none(&self) -> bool {
        !(self.top || self.bottom || self.start || self.end)
    }
}

/// How the lines of a paragraph's border are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum BorderStyle {
    #[default]
    Solid,
    Dashed,
    Dotted,
    /// Two lines, as far apart as they are thick.
    Double,
}

/// Where a tab goes to, and how the text after it stands there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TabStop {
    /// From the column's start (the left; the right for Arabic), not from
    /// the indent, in tenths of a mm, 1 to 5000.
    pub at_tenths_mm: u16,
    #[serde(default, skip_serializing_if = "is_default")]
    pub align: TabAlign,
    #[serde(default, skip_serializing_if = "is_default")]
    pub leader: TabLeader,
}

/// How the text after a tab stands at its stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum TabAlign {
    /// Starts at the stop (a left stop; a right one in Arabic).
    #[default]
    Start,
    /// Centred on the stop.
    Center,
    /// Ends at the stop.
    End,
    /// Its decimal point (or its end, when it has none) at the stop.
    Decimal,
}

/// What fills the room before a tab's stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum TabLeader {
    #[default]
    None,
    Dots,
    Dashes,
    Line,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if signature
fn is_false(v: &bool) -> bool {
    !*v
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if signature
fn is_zero(v: &u16) -> bool {
    *v == 0
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if signature
fn is_zero_signed(v: &i16) -> bool {
    *v == 0
}

/// Indents in millimetres, as laid out in a column of a known width.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Indents {
    pub start: f64,
    pub end: f64,
    /// See [`ParagraphFormat::first_line_tenths_mm`].
    pub first_line: f64,
}

impl ParagraphFormat {
    pub const MAX_SPACE_PT: u16 = 200;
    pub const MIN_LINE_PERCENT: u16 = 70;
    pub const MAX_LINE_PERCENT: u16 = 400;
    pub const MAX_INDENT_TENTHS_MM: u16 = 1000;
    pub const MAX_FIRST_LINE_TENTHS_MM: u16 = 500;
    pub const MIN_DROP_CAP_LINES: u8 = 2;
    pub const MAX_DROP_CAP_LINES: u8 = 6;
    pub const MAX_TABS: usize = 20;
    pub const MAX_TAB_TENTHS_MM: u16 = 5000;
    /// Word's stops when no stop of its own is further on, in mm.
    pub const DEFAULT_TAB_MM: f64 = 12.7;
    /// The least room for text that indents leave in a column, in mm.
    const MIN_TEXT_MM: f64 = 15.0;

    /// Whether it says how the block flows from page to page.
    #[must_use]
    pub fn has_flow(&self) -> bool {
        self.keep_with_next || self.keep_together || self.page_break_before || self.allow_lone_lines
    }

    /// Whether everything is automatic.
    #[must_use]
    pub fn is_auto(&self) -> bool {
        *self == Self::default()
    }

    /// Whether `content` can be spaced this way: running text, not what is
    /// drawn (tables, charts, pictures) or made by DocuGrid.
    #[must_use]
    pub fn applies_to(content: &BlockContent) -> bool {
        matches!(
            content,
            BlockContent::Paragraph { .. }
                | BlockContent::Heading { .. }
                | BlockContent::List { .. }
        )
    }

    /// Its indents in a column `column_mm` wide: made smaller in proportion
    /// where they would leave the text no room (a narrow page column).
    #[must_use]
    pub fn indents(&self, content: &BlockContent, column_mm: f64) -> Indents {
        let mm = |tenths: u16| f64::from(tenths) / 10.0;
        let first_line = match content {
            BlockContent::Paragraph { .. } => f64::from(self.first_line_tenths_mm) / 10.0,
            _ => 0.0,
        };
        let (start, end) = (
            mm(self.indent_start_tenths_mm),
            mm(self.indent_end_tenths_mm),
        );
        let total = start + end + first_line.abs();
        let room = (column_mm - Self::MIN_TEXT_MM).max(0.0);
        let scale = if total > room { room / total } else { 1.0 };
        Indents {
            start: start * scale,
            end: end * scale,
            first_line: first_line * scale,
        }
    }
}
