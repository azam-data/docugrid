//! Spacing, line spacing and indents of the text (Phase WP;
//! `docugrid_ast::ParagraphFormat`).
//!
//! Typst measures the space between two blocks from the baseline of the
//! upper one's last line to the top of the letters below, where Word and
//! people count from line to line: with no space, the lines of two
//! paragraphs are as far apart as those of one. So the gap written here is
//! the lower block's line spacing plus the space between them. It is written
//! only between blocks where one says something about it, as weak spacing,
//! which takes the place of Typst's own and falls away at the top of a page
//! or column.

use docugrid_ast::{Align, Block, BlockContent};

use super::{Ctx, num};
use crate::theme::Typography;

/// The height of capitals in Noto Sans, by its size: what a line takes in
/// Typst besides the space between the lines.
const CAP_HEIGHT_EM: f64 = 0.714;

impl Typography {
    /// The distance between baselines in the body text, by its size.
    #[must_use]
    pub fn line_pitch_em(&self) -> f64 {
        CAP_HEIGHT_EM + self.leading_em
    }

    /// Typst's space between lines spaced `percent` of the report's own.
    fn leading_at(&self, percent: u16) -> f64 {
        (self.line_pitch_em() * f64::from(percent) / 100.0 - CAP_HEIGHT_EM).max(0.0)
    }

    /// The report's own space above and below a block, in points, when the
    /// block says nothing: Typst's, less a line's own (see the module).
    fn own_space_pt(&self, content: &BlockContent) -> (f64, f64) {
        let line = self.leading_em * self.body_size_pt;
        if let BlockContent::Heading { level, .. } = content {
            // `HeadingElem::show_set` in Typst.
            let (above, scale) = match level {
                0 | 1 => (1.8, 1.4),
                2 => (1.44, 1.2),
                _ => (1.44, 1.0),
            };
            let size = self.heading_size_pt[usize::from((*level).clamp(1, 3)) - 1] / scale;
            return (
                (above * size - line).max(0.0),
                (0.75 * size - line).max(0.0),
            );
        }
        (0.0, (1.2 * self.body_size_pt - line).max(0.0))
    }
}

impl Ctx<'_> {
    /// The space before `blocks[at]` when it or the block above it sets
    /// some, as markup; empty where Typst's own is right. `top` says that
    /// the first block starts a page.
    pub(super) fn gap(&self, blocks: &[Block], at: usize, top: bool) -> String {
        let block = &blocks[at];
        let typo = &self.input.theme.typography;
        let above = at.checked_sub(1).map(|i| &blocks[i]);
        let starts_page = match above {
            None => top,
            Some(b) => matches!(b.content, BlockContent::PageBreak),
        };
        if starts_page {
            // As in Word, the space above a block holds after a page break.
            return match block.format.space_before_pt {
                Some(pt) if pt > 0 => format!("#v({pt}pt)\n"),
                _ => String::new(),
            };
        }
        let (before, line) = (block.format.space_before_pt, block.format.line_percent);
        let after = above.and_then(|b| b.format.space_after_pt);
        if before.is_none() && after.is_none() && line.is_none() {
            return String::new();
        }
        let before = before.map_or_else(|| typo.own_space_pt(&block.content).0, f64::from);
        let after = after.map_or_else(
            || above.map_or(0.0, |b| typo.own_space_pt(&b.content).1),
            f64::from,
        );
        let lines = typo.leading_at(line.unwrap_or(100)) * typo.body_size_pt;
        format!("#v({}pt, weak: true)\n", num(before.max(after) + lines))
    }

    /// A paragraph's text with its line spacing, first line and justifying.
    /// These go on the paragraph itself: a `#set` would go on into the
    /// blocks after it.
    pub(super) fn paragraph(&self, block: &Block, align: Align, inner: String) -> String {
        let mut args = Vec::new();
        if align == Align::Justify {
            args.push("justify: true".to_owned());
        }
        if let Some(p) = block.format.line_percent {
            args.push(format!(
                "leading: {}em",
                num(self.input.theme.typography.leading_at(p))
            ));
        }
        let first = self.indents(block).first_line;
        if first > 0.0 {
            args.push(format!(
                "first-line-indent: (amount: {}mm, all: true)",
                num(first)
            ));
        } else if first < 0.0 {
            args.push(format!("hanging-indent: {}mm", num(-first)));
        }
        let inner = if args.is_empty() {
            inner
        } else {
            format!("#par({})[{inner}]", args.join(", "))
        };
        match align {
            Align::Start | Align::Justify => inner,
            Align::Center => format!("#align(center)[{inner}]"),
            Align::End => format!("#align(end)[{inner}]"),
        }
    }

    /// The line spacing of a heading or a list, with everything in it.
    pub(super) fn line_spacing(&self, block: &Block, inner: String) -> String {
        match block.format.line_percent {
            Some(p) => format!(
                "#[#set par(leading: {}em)\n{inner}]",
                num(self.input.theme.typography.leading_at(p))
            ),
            None => inner,
        }
    }

    /// `inner` between the block's indents.
    pub(super) fn indented(&self, block: &Block, inner: String) -> String {
        let i = self.indents(block);
        if i.start <= 0.0 && i.end <= 0.0 {
            return inner;
        }
        let (left, right) = if block.is_rtl() {
            (i.end, i.start)
        } else {
            (i.start, i.end)
        };
        format!(
            "#pad(left: {}mm, right: {}mm)[{inner}]",
            num(left),
            num(right)
        )
    }

    fn indents(&self, block: &Block) -> docugrid_ast::Indents {
        let width = if block.spans_columns() {
            self.text_mm
        } else {
            self.column_mm
        };
        block.format.indents(&block.content, width)
    }
}
