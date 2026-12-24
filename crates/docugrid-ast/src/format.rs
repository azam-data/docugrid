//! The spacing of a block of text (Phase WP): the space around it, between
//! its lines, and its indents.

use serde::{Deserialize, Serialize};

use crate::model::BlockContent;

/// How a paragraph, heading or list is spaced. What is left out is
/// automatic: as the report spaces that kind of block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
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
    /// The least room for text that indents leave in a column, in mm.
    const MIN_TEXT_MM: f64 = 15.0;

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
