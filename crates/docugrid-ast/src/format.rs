//! The spacing of a block of text (Phase WP): the space around it, between
//! its lines, its indents and tab stops, and how it flows from page to page.

use serde::{Deserialize, Serialize};

use crate::model::BlockContent;

/// How a paragraph, heading or list is spaced. What is left out is
/// automatic: as the report spaces that kind of block.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ParagraphFormat {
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
