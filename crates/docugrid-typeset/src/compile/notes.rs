//! Endnotes and contents lists (Phase WP).
//!
//! Typst has no endnotes. DocuGrid numbers them itself (i, ii, iii, so
//! that they are not taken for footnotes) and writes the numbers into the
//! markup, so they are the same whether the report is laid out whole, in
//! pieces or a section at a time. A number in the text links to its note
//! (`dg-en.<n>`), and the note's own number back to it (`dg-er.<n>`). A
//! full stop can't be in a block's id, so these are never a block's.

use std::fmt::Write as _;

use docugrid_ast::{BlockContent, BlockId, ContentsList, Inline, endnote_number};

use super::{CompileError, Ctx, lit, text};
use crate::textmap::Slot;

/// Shown on the pages for a cross-reference to a block that is gone.
pub(super) const MISSING_REFERENCE: &str =
    "#text(fill: rgb(\"#B3261E\"))[\\[missing reference\\]];";

/// The sign of a footnote or endnote that was taken out (a tracked change).
pub(super) const NOTE_TAKEN_OUT: &str = "#super(typographic: false, size: 0.72em)[†];";

/// A contents list shows a heading or a caption without the numbers of its
/// endnotes.
pub(super) const HIDE_IN_LISTS: &str = "#show outline: it => { show <dg-en-mark>: none; it }\n";

/// An endnote whose number is written, and whose text is not yet.
#[derive(Debug)]
struct Waiting {
    number: usize,
    block: BlockId,
    /// Where it is in its block, for the text map.
    slot: Slot,
    path: Vec<usize>,
    inlines: Vec<Inline>,
    /// The label its number links back to.
    back: String,
}

/// The endnotes written so far.
#[derive(Debug, Default)]
pub(super) struct Endnotes {
    count: usize,
    /// Numbered, to be printed at the end of the section or the report.
    waiting: Vec<Waiting>,
    /// The labels of numbers in the text: the block and the label.
    marks: Vec<(BlockId, String)>,
    /// The labels of printed notes, with the section they are after.
    printed: Vec<(usize, String)>,
    /// Where each list of notes starts and ends in the body.
    pub(super) lists: Vec<(usize, usize)>,
}

impl Endnotes {
    pub(super) fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub(super) fn marks_in<'a>(&'a self, block: &'a str) -> impl Iterator<Item = String> + 'a {
        let own = self.marks.iter().filter(move |(b, _)| b.as_str() == block);
        own.map(|(_, label)| label.clone())
    }

    pub(super) fn printed_after(&self, section: usize) -> impl Iterator<Item = String> + '_ {
        let own = self.printed.iter().filter(move |(s, _)| *s == section);
        own.map(|(_, label)| label.clone())
    }
}

impl Ctx<'_> {
    /// The number of an endnote in block `id`'s text; the note itself waits
    /// for [`Self::print_endnotes`].
    pub(super) fn endnote(&mut self, inlines: &[Inline], id: &BlockId) -> String {
        self.endnotes.count += 1;
        let number = self.endnotes.count;
        // A heading or a caption is shown again in the contents lists, where
        // a label of its own would be there twice: the block's own serves.
        let (back, label) = if self.in_heading || self.slot == Slot::Caption {
            (id.to_string(), String::new())
        } else {
            let back = format!("dg-er.{number}");
            self.endnotes.marks.push((id.clone(), back.clone()));
            let label = format!("#metadata(none)<{back}>");
            (back, label)
        };
        self.endnotes.waiting.push(Waiting {
            number,
            block: id.clone(),
            slot: self.slot.clone(),
            path: self.inline_path.clone(),
            inlines: inlines.to_vec(),
            back,
        });
        format!(
            "{label}#[{}<dg-en-mark>]",
            self.note_link(&format!("dg-en.{number}"), number)
        )
    }

    /// Note `number` as a small raised number in the text's colour, linked
    /// to `label`. A size of its own, as few fonts have raised letters.
    fn note_link(&self, label: &str, number: usize) -> String {
        format!(
            "#dg-link({})[#text(fill: {})[#super(typographic: false, size: 0.72em)[{}]]]",
            lit(label),
            super::rgb(&self.input.theme.typography.text_color),
            text(&endnote_number(number))
        )
    }

    /// Prints the endnotes that wait, under a short line as footnotes have.
    pub(super) fn print_endnotes(&mut self, out: &mut String) -> Result<(), CompileError> {
        let waiting = std::mem::take(&mut self.endnotes.waiting);
        if waiting.is_empty() {
            return Ok(());
        }
        let section = self.spans.len().saturating_sub(1);
        let start = out.len();
        out.push_str(
            "#v(1.4em, weak: true)\n#block(sticky: true, pdf.artifact(line(length: 30%, stroke: 0.5pt)))\n#[\n\
             #set text(size: 0.85em)\n\
             #set par(hanging-indent: 1.6em, first-line-indent: 0em, spacing: 0.65em)\n\
             #set par.line(numbering: none)\n",
        );
        for note in waiting {
            self.slot = note.slot;
            self.inline_path = note.path;
            let inner = self.inlines(&note.inlines, &note.block);
            self.inline_path = Vec::new();
            let inner = inner?;
            let label = format!("dg-en.{}", note.number);
            let par = format!(
                "#par[#metadata(none)<{label}>#box(width: 1.6em)[{}]{inner}]",
                self.note_link(&note.back, note.number)
            );
            self.endnotes.printed.push((section, label));
            let par = match self.input.document.block(&note.block) {
                Some(block) => Self::wrap_lang(block, &par),
                None => par,
            };
            out.push_str(&par);
            out.push('\n');
        }
        out.push_str("]\n\n");
        self.endnotes.lists.push((start, out.len()));
        Ok(())
    }

    /// A list of the report's headings, tables or figures. `title` `None`
    /// is the theme's, empty is none.
    pub(super) fn contents(
        &self,
        list: ContentsList,
        title: Option<&str>,
        levels: Option<u8>,
    ) -> String {
        let typo = &self.input.theme.typography;
        let (own, target) = match list {
            ContentsList::Headings => (&typo.contents_title, "heading"),
            ContentsList::Tables => (&typo.tables_title, "figure.where(kind: table)"),
            ContentsList::Figures => (&typo.figures_title, "figure.where(kind: image)"),
        };
        let title = title.unwrap_or(own);
        let title = if title.trim().is_empty() {
            "none".to_owned()
        } else {
            format!("[{}]", text(title))
        };
        let mut s = format!("#outline(title: {title}, target: {target}");
        if list == ContentsList::Headings {
            let n = levels.unwrap_or(BlockContent::USUAL_CONTENTS_LEVELS);
            let _ = write!(s, ", depth: {n}");
        }
        s.push(')');
        s
    }

    /// Notes that a contents list is at `at` in the body: a piece of a long
    /// report needs what it lists (see `crate::chunks`).
    pub(super) fn note_contents(&mut self, list: ContentsList, at: usize) {
        if let Some(span) = self.spans.last_mut() {
            span.outlines.push((at, list));
        }
    }
}
