//! Tracked changes in a PDF that shows them (Phase TC). The text itself has
//! its authors' colours on the live pages too (`characters.rs`); what the app
//! draws over those pages is markup here: a bar beside each block with a
//! change, a frame round one put in or taken out whole, a sign at such an end
//! of a paragraph and at such a break, and at the foot of the page whose
//! colour is whose. None of it moves the text.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use docugrid_ast::{Block, BlockContent, Change};

use super::characters::change_color;
use super::{Ctx, lit, num, rgb};
use crate::theme::MasterPage;

/// Draws the bars, frames and names of a page, from the marks `<dg-cb>` and
/// `<dg-ce>` where changed blocks start and end. In page columns a block that
/// goes on in another one has a bar in both. The bar of a block changed by several people is grey.
const CHANGES_FN: &str = concat!(
    "#let dg-changes() = context {\n",
    "  let pg = here().page()\n",
    "  let who = ()\n",
    "  for (s, e) in query(<dg-cb>).zip(query(<dg-ce>)) {\n",
    "    let (a, b, v) = (s.location().position(), e.location().position(), s.value)\n",
    "    if a.page > pg or b.page < pg { continue }\n",
    "    let y0 = if a.page == pg { a.y } else { v.top }\n",
    "    let y1 = if b.page == pg { b.y + v.down } else { v.foot }\n",
    "    let turns = calc.floor((b.x - a.x) / v.step + 0.01)\n",
    "    let count = if a.page == b.page { calc.abs(turns) } else { 0 }\n",
    "    let edge = if a.page == pg { a.x } else { a.x + turns * v.step }\n",
    "    if count == 0 and y1 <= y0 { continue }\n",
    "    who += v.who\n",
    "    let color = if v.who.len() == 1 { dg-authors.at(v.who.first()).last() } else { rgb(\"#6B7280\") }\n",
    "    for n in range(count + 1) {\n",
    "      let from = if n == 0 { y0 } else { v.top }\n",
    "      let to = if n == count { y1 } else { v.foot }\n",
    "      let x = edge + n * calc.clamp(turns, -1, 1) * v.step\n",
    "      place(top + left, dx: x - 7pt, dy: from, rect(width: 1.6pt, height: calc.max(to - from, 0pt), fill: color))\n",
    "    }\n",
    "    if v.frame != none and count == 0 {\n",
    "      place(top + left, dx: edge - 3pt, dy: y0 - 3pt, rect(width: v.wide + 6pt, height: y1 - y0 + 6pt, stroke: (paint: dg-authors.at(v.frame.at(0)).last(), thickness: 0.9pt, dash: if v.frame.at(1) { \"dashed\" })))\n",
    "    }\n",
    "  }\n",
    "  if who.len() > 0 {\n",
    "    let names = who.dedup().sorted().map(n => { let (name, color) = dg-authors.at(n); text(fill: color, weight: \"bold\", name) })\n",
    "    place(bottom + center, dy: -5mm, text(size: 6.5pt, fill: rgb(\"#475569\"))[Changes by #names.join(\", \"): underlined is put in, struck through is taken out, dotted looks different])\n",
    "  }\n",
    "}\n",
    "#set page(foreground: pdf.artifact(kind: \"other\", dg-changes()))\n",
    "#show outline: it => { show <dg-sign>: none; it }\n",
);

/// Where a changed block ends.
pub(super) const END_MARK: &str = "#metadata(none) <dg-ce>";

impl Ctx<'_> {
    /// What the prologue needs to show the changes.
    pub(super) fn changes_prologue(&self) -> String {
        if !self.shows_changes {
            return String::new();
        }
        let mut s = String::from("#let dg-authors = (");
        for (n, name) in self.change_authors.iter().enumerate() {
            let _ = write!(s, "({}, {}), ", lit(name), rgb(change_color(n)));
        }
        s.push_str(")\n");
        s.push_str(CHANGES_FN);
        s
    }

    fn author(&self, name: &str) -> usize {
        let at = self.change_authors.iter().position(|a| *a == name);
        at.unwrap_or(0)
    }

    /// The mark before `block`, if it has a change and the PDF shows it.
    pub(super) fn change_mark(&self, block: &Block, mp: &MasterPage) -> Option<String> {
        if !self.shows_changes {
            return None;
        }
        let mut who = BTreeSet::new();
        block.each_change(&mut |c| {
            who.insert(self.author(c.author));
        });
        if who.is_empty() {
            return None;
        }
        let whole = latest(block.track.inserted.as_ref(), block.track.deleted.as_ref());
        let frame = match whole {
            Some((c, out)) if !block.content.is_text() => {
                format!("({}, {out})", self.author(&c.author))
            }
            _ => "none".into(),
        };
        let wide = if block.spans_columns() {
            self.text_mm
        } else {
            self.column_mm
        };
        // How far the block goes on below its end mark: it is on the last
        // line of a paragraph or list (see `text_end`), at the foot of what
        // has a frame (see `with_marks`), and below the space that follows
        // anything else.
        let down = match &block.content {
            BlockContent::Paragraph { .. } | BlockContent::List { .. } => "3pt",
            _ if frame != "none" => "0pt",
            _ => "-6pt",
        };
        // From one page column to the next.
        let columns = (self.text_mm / wide).floor().max(1.0);
        let step = if columns > 1.0 {
            (self.text_mm - wide) / (columns - 1.0)
        } else {
            10_000.0
        };
        let m = mp.page_margins();
        let (_, height) = mp.page_size_mm();
        let who: String = who.iter().map(|n| format!("{n}, ")).collect();
        Some(format!(
            "#metadata((who: ({who}), frame: {frame}, wide: {}mm, step: {}mm, down: {down}, top: {}mm, foot: {}mm)) <dg-cb>\n",
            num(wide),
            num(step),
            num(m.top),
            num(height - m.bottom)
        ))
    }

    /// `markup` of `blocks` (one, or charts side by side) with its marks.
    pub(super) fn with_marks(&self, blocks: &[Block], mp: &MasterPage, markup: String) -> String {
        let is_break = |b: &Block| matches!(b.content, BlockContent::PageBreak);
        let starts: Vec<String> = blocks
            .iter()
            .filter(|b| !is_break(b))
            .filter_map(|b| self.change_mark(b, mp))
            .collect();
        if starts.is_empty() {
            return markup;
        }
        let body = markup.trim_end_matches('\n');
        let start = starts.concat();
        let ends = format!("{END_MARK}\n").repeat(starts.len());
        // A page of its own has them on it.
        let turned = "#page(flipped: true)[";
        if let Some(b) = body.strip_prefix(turned).and_then(|b| b.strip_suffix(']')) {
            return format!("{turned}{start}{b}\n{ends}]\n\n");
        }
        match &blocks[0].content {
            BlockContent::Paragraph { .. } | BlockContent::List { .. } => {
                format!("{start}{body}\n\n")
            }
            // In a block, the space below it is outside.
            c if !c.is_text() && !blocks[0].track.is_none() => {
                format!("#block(width: 100%)[\n{start}{body}\n{ends}]\n\n")
            }
            _ => format!("{start}{body}\n{ends}\n"),
        }
    }

    /// The end mark in the text of a paragraph or list with a change.
    pub(super) fn text_end(&self, block: &Block) -> String {
        let mut any = false;
        if self.shows_changes {
            block.each_change(&mut |_| any = true);
        }
        if any {
            // Typst moves a mark at the very end of a paragraph out of it.
            format!("#[{END_MARK}];#box(width: 0pt);")
        } else {
            String::new()
        }
    }

    /// The sign at the end of a paragraph that was put in or taken out; it
    /// takes no room.
    pub(super) fn end_sign(&self, inserted: Option<&Change>, deleted: Option<&Change>) -> String {
        let Some((change, out)) = latest(inserted, deleted).filter(|_| self.shows_changes) else {
            return String::new();
        };
        let color = rgb(change_color(self.author(&change.author)));
        let sign = if out { "#strike[¶]" } else { "¶" };
        format!(
            "#[#box(width: 0pt, place(bottom + left, text(size: 0.85em, weight: \"regular\", fill: {color})[{sign}]))<dg-sign>];"
        )
    }

    /// The sign at a page or column break that was put in or taken out.
    pub(super) fn break_sign(&self, block: &Block) -> String {
        let (inserted, deleted) = (block.track.inserted.as_ref(), block.track.deleted.as_ref());
        let Some((change, out)) = latest(inserted, deleted).filter(|_| self.shows_changes) else {
            return String::new();
        };
        let color = rgb(change_color(self.author(&change.author)));
        let what = match block.content {
            BlockContent::ColumnBreak => "Column break",
            _ => "Page break",
        };
        let done = if out { "taken out" } else { "put in" };
        format!(
            "#place(left, dy: 2pt, pdf.artifact(kind: \"other\", text(size: 6.5pt, fill: {color})[{what} {done}: #box(width: 60pt, baseline: -2pt, line(length: 100%, stroke: (paint: {color}, thickness: 0.7pt, dash: \"dashed\")))]))\n\n"
        )
    }
}

/// What such a change shows: that it was taken out, if it was both.
fn latest<'a>(
    inserted: Option<&'a Change>,
    deleted: Option<&'a Change>,
) -> Option<(&'a Change, bool)> {
    deleted
        .map(|c| (c, true))
        .or_else(|| inserted.map(|c| (c, false)))
}
