//! Sidebars, pull quotes and key figures (Phase 14): boxes beside the text of
//! ordinary pages (`docugrid_ast::Sidebar`).
//!
//! A box is written after the block it stands beside, so it is read after it,
//! and our Typst sets it higher up, beside that block (`vendor/typst-layout`,
//! `flow/beside.rs`); [`SIDE_START`] goes before the block. In columns, in a
//! frame, or with too little room beside it, it stands among the text.

use std::fmt::Write as _;
use std::ops::Range;

use docugrid_ast::{Block, Sidebar, SidebarRun, SidebarSide, SidebarText, TENTHS_PER_MM};

use super::{CompileError, Ctx, WRAP_BELOW, num, rgb};
use crate::theme::MasterPage;

/// Before a block that the box after it stands beside.
pub(super) const SIDE_START: &str = "#metadata(none) <dg-side-start>\n";

impl Ctx<'_> {
    /// Whether text goes around a box here.
    fn has_text_beside(&self, sidebar: &Sidebar) -> bool {
        !self.col_breaks && !self.in_frame && sidebar.has_room(self.text_mm)
    }

    /// The box that starts at `blocks[at]`, unless that is being written.
    pub(super) fn sidebar_at(
        &self,
        blocks: &[Block],
        range: &Range<usize>,
        at: usize,
    ) -> Option<SidebarRun> {
        SidebarRun::at(blocks, range, at).filter(|_| self.sidebar.is_none())
    }

    /// Whether the box after `blocks[at]` stands beside it.
    pub(super) fn sidebar_beside(&self, blocks: &[Block], range: &Range<usize>, at: usize) -> bool {
        self.sidebar_at(blocks, range, at + 1)
            .filter(|run| run.beside)
            .and_then(|_| blocks[at + 1].sidebar.as_ref())
            .is_some_and(|s| self.has_text_beside(s))
    }

    /// The block that `blocks[at]` stands below: the one before it, or the
    /// one before the boxes beside the text.
    pub(super) fn above(&self, blocks: &[Block], at: usize) -> Option<usize> {
        let mut above = at.checked_sub(1)?;
        while let Some(s) = &blocks[above].sidebar {
            if blocks[at].sidebar.as_ref() == Some(s) || !self.has_text_beside(s) {
                break;
            }
            match above.checked_sub(1) {
                Some(i) => above = i,
                None => break,
            }
        }
        Some(above)
    }

    /// A box with its blocks, and whether text goes around it.
    pub(super) fn sidebar(
        &mut self,
        blocks: &[Block],
        run: &SidebarRun,
        s: &Sidebar,
        mp: &MasterPage,
    ) -> Result<(String, bool), CompileError> {
        let placed = self.has_text_beside(s);
        let width = s.width_mm().min(self.column_mm);
        let inset = f64::from(s.inset) / TENTHS_PER_MM;

        // Its text is as wide as a frame's, and nothing breaks the page.
        let outside = (self.text_mm, self.column_mm, self.in_frame);
        let (col_breaks, wrapping) = (self.col_breaks, self.wrapping);
        self.text_mm = (width - 2.0 * inset).max(1.0);
        self.column_mm = self.text_mm;
        self.in_frame = true;
        self.col_breaks = true;
        self.sidebar = Some((s.text, run.blocks.start));
        let items = self.block_items(blocks, run.blocks.clone(), mp);
        self.sidebar = None;
        (self.text_mm, self.column_mm, self.in_frame) = outside;
        (self.col_breaks, self.wrapping) = (col_breaks, wrapping);
        let inner: String = items?.into_iter().map(|(markup, ..)| markup).collect();

        let mut look = format!("width: {}mm, inset: {}mm", num(width), num(inset));
        if let Some(fill) = &s.fill {
            let _ = write!(look, ", fill: {}", rgb(fill.as_str()));
        }
        if let Some(l) = &s.line {
            let line = format!(
                "{}mm + {}",
                num(f64::from(l.width) / TENTHS_PER_MM),
                rgb(l.color.as_str())
            );
            let _ = match s.text {
                SidebarText::Normal => write!(look, ", stroke: {line}"),
                _ => write!(look, ", stroke: (top: {line}, bottom: {line})"),
            };
        }
        let side = match s.side {
            SidebarSide::Left => "left",
            SidebarSide::Right => "right",
        };
        let body = format!("block({look})[\n#set align(start)\n{inner}]");
        let markup = if placed {
            format!(
                "#place({side}, {body}) <dg-side-{:.0}-{WRAP_BELOW}>\n\n",
                docugrid_ast::WRAP_GAP_MM * TENTHS_PER_MM
            )
        } else {
            format!("#align({side}, {body})\n\n")
        };
        Ok((markup, placed))
    }

    /// The markup of the box's `blocks[at]`, its words as large as the box
    /// has them.
    pub(super) fn sidebar_text(&self, at: usize, markup: String) -> String {
        let Some((text, first)) = self.sidebar else {
            return markup;
        };
        let n = at - first;
        if !text.stands_out(n) {
            return markup;
        }
        let shape = match text {
            SidebarText::Quote => "style: \"italic\"",
            _ => "weight: \"bold\"",
        };
        format!(
            "#[#set text(size: {}em, fill: {}, {shape}, hyphenate: false)\n#set par(spacing: {}em)\n{markup}]\n\n",
            num(text.scale(n)),
            rgb(&self.input.theme.typography.heading_color),
            // Typst's own space between paragraphs, not larger with the words.
            num(1.2 / text.scale(n))
        )
    }
}
