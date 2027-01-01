//! The AST-to-Typst compiler (blueprint §4.1: "Never store raw Typst markup
//! in `.dgd`. Compile strictly from the Canonical AST").
//!
//! Escaping rule: **every piece of text from the document, the theme or the
//! data becomes a Typst string literal** (`#"…";`), built by [`lit`]. Text
//! is never spliced into markup or code, so `#read("/etc/passwd")`, `]`,
//! `$` or `<script>` typed into a paragraph prints as those characters. The
//! only other inputs that reach Typst are numbers, `#RRGGBB` colours and
//! IDs that the AST has already checked, plus LaTeX converted by MiTeX and
//! checked in [`crate::math`].

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::ops::Range;

use docugrid_ast::{
    AssetRef, Block, BlockContent, BlockId, ChartWidth, Citations, ContentsList, Direction,
    Document, EndnotePlace, IndexItem, IndexPlace, Inline, Lang, ListItem, Marks, ParagraphStyle,
    Placement, Section, Sparkline, index_items, index_mark_at, styled_blocks,
};
use docugrid_ast::{Canvas, FrameContent, Shape, SidebarText, TENTHS_PER_MM};
use docugrid_charts::ChartSet;
use docugrid_media::{AssetStore, ExportPreset, Format};
use typst::utils::hash128;

use crate::data::DocumentData;
use crate::figcache::{CachedFile, FigureCache};
use crate::fonts::{FAMILIES, MATH_FAMILY};
use crate::layers::Layer;
use crate::pcfonts::{DocFonts, Missing, own_name};
use crate::sparkline::{HEIGHT_EM, draw_sparkline};

/// What an empty reference list says.
pub const NO_SOURCES: &str = "No sources are cited yet.";
use crate::picture::{PictureBox, Room};
use crate::textmap::{Slot, TextMap, TextPlace};
use crate::theme::{
    BindingSide, Generated, LineRestart, MasterPage, Orientation, Paper, Running, RunningPair,
    RunningPart, Theme,
};

mod changes;
mod characters;
mod letters;
mod linked;
mod lists;
mod notes;
mod page_look;
mod sidebars;
mod spacing;
mod tables;

use linked::{LinkedText, text_width};

pub use characters::change_color;
pub use lists::marker_look;
pub use page_look::{cover_width_mm, faded_picture};

/// Largest generated markup accepted.
pub const MAX_MARKUP_BYTES: usize = 256 * 1024 * 1024;
/// Most cells in one table.
pub const MAX_TABLE_CELLS: usize = 2_000_000;
/// Columns above which an Auto-Landscape table is always turned.
pub const LANDSCAPE_COLUMNS: usize = 9;

/// Why a document could not be compiled.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CompileError {
    /// References that do not resolve; PDF export is blocked until they are
    /// fixed (blueprint §5.2 "flagging broken references").
    #[error("broken references: {}", .0.join(", "))]
    BrokenReferences(Vec<String>),
    /// An equation was refused.
    #[error("equation in block {block}: {error}")]
    Math { block: String, error: String },
    /// A chart could not be rendered.
    #[error("chart {chart}: {error}")]
    Chart { chart: String, error: String },
    /// An image could not be prepared.
    #[error("image {asset}: {error}")]
    Image { asset: String, error: String },
    /// The document or theme is invalid, or too large.
    #[error("{0}")]
    Invalid(String),
}

/// Typst markup and the files it refers to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compiled {
    /// Generated `main.typ`.
    pub markup: String,
    /// Virtual files (`assets/…`, `charts/…`) the world serves.
    pub files: BTreeMap<String, Vec<u8>>,
    /// Non-fatal notes (fonts not available, and so on).
    pub warnings: Vec<String>,
    /// Every chart and picture figure in document order, with its layer
    /// ([`Layer::Charts`] or [`Layer::Images`]) and its block id. The PDF
    /// layer pass matches them to the `Figure` elements of the structure
    /// tree; the preview hides them by label.
    pub figures: Vec<(Layer, String)>,
    /// Where each section's markup lies in the body (the part after the
    /// prologue), for laying a long report out in pieces.
    pub(crate) spans: Vec<SectionSpan>,
    /// Block ids that carry a location label (link targets).
    pub(crate) labelled: BTreeSet<String>,
    /// Length of the body.
    pub(crate) body_len: usize,
    /// Headings, figures, equations and link targets, in order.
    pub(crate) elems: Vec<ElemSource>,
    /// Where the document's text lies in the markup ([`compile_live`]
    /// only; empty otherwise).
    pub text: TextMap,
}

/// Where a section's markup lies in the body (offsets in bytes).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SectionSpan {
    /// Where the section starts (its `#set page(...)` line).
    pub start: usize,
    /// Just after that line.
    pub head_end: usize,
    /// Where the next section starts.
    pub end: usize,
    /// Places a long section can be split, in order.
    pub cuts: Vec<Cut>,
    /// The contents lists in it: where each is, and what it lists.
    pub outlines: Vec<(usize, ContentsList)>,
}

/// A block other pieces of a long report may need to know about: where it
/// lands, its number. `section` and `block` say where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ElemSource {
    pub section: usize,
    pub block: usize,
    pub id: String,
    pub kind: crate::chunks::ElemKind,
}

/// A place a long section can be split: before a heading (`level` 1 or 2),
/// or after a page break (`level` 0, `pagebreak` = where its
/// `#pagebreak()` lies).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Cut {
    /// The first block after the cut.
    pub block: usize,
    /// Offset of the cut in the body.
    pub at: usize,
    pub level: u8,
    pub pagebreak: Option<usize>,
}

/// What a piece of a long report knows about the rest (see
/// `crate::chunks`). For a document laid out whole these are empty: real
/// headings and figures take no extra arguments (`dg-hx`, `dg-fx`), no
/// contents entry stands in for one laid out elsewhere (`dg-ph`), no
/// reference goes to another piece (`dg-far`), the page count is read
/// from the layout (`dg-total`), and no page comes before the first
/// (`dg-before`: only whether that number is odd matters, for facing
/// pages).
pub(crate) const CHUNK_DEFAULTS: &str = concat!(
    "#let dg-hx = (:)\n",
    "#let dg-fx = (:)\n",
    "#let dg-ph = (:)\n",
    "#let dg-far = (:)\n",
    "#let dg-total = none\n",
    "#let dg-before = 0\n",
);

/// References, links, the page count and the contents entries, written
/// through [`CHUNK_DEFAULTS`]. A reference or link to a block in another
/// piece goes to `dgd-goto:<id>`, which the piece joiner turns into a link
/// to that block; it keeps the text colour a reference has. Typst's own
/// outline entry puts an invisible WORD JOINER before the page number (and
/// direction marks around right-to-left entries). Copied out of the PDF,
/// those show as boxes in plain-text editors, so the entry is rebuilt from
/// its parts with a no-break space instead. An entry that stands in for a
/// heading or figure laid out in another piece (label `dgp:<id>`) shows the
/// page it lands on there.
pub(crate) const CHUNK_FNS: &str = concat!(
    "#let dg-ref(id) = if id in dg-far { context { let f = text.fill; ",
    "link(\"dgd-goto:\" + id, text(fill: f, dg-far.at(id))) } } else { ref(label(id)) }\n",
    "#let dg-link(id, body) = if id in dg-far { link(\"dgd-goto:\" + id, body) } ",
    "else { link(label(id), body) }\n",
    "#let dg-page-count() = if dg-total == none { context counter(page).final().first() } ",
    "else { [#dg-total] }\n",
    "#show outline.entry: it => {\n",
    "  let l = if it.element.has(\"label\") { str(it.element.label) } else { \"\" }\n",
    "  let id = if l.starts-with(\"dgp:\") { l.slice(4) } else { none }\n",
    "  let pg = if id != none and id in dg-ph { dg-ph.at(id) } else { none }\n",
    "  let dest = if pg == none { it.element.location() } else { \"dgd-goto:\" + id }\n",
    "  link(dest, it.indented(it.prefix(), ",
    "[#it.body()#if it.fill != none [ #box(width: 1fr, it.fill) ] else [#h(1fr)]",
    "#sym.space.nobreak#if pg == none { it.page() } else { pg }]))\n",
    "}\n",
);

/// The page numbers of an index entry (Phase 11), each a link to its
/// place: `ids` are the labels of the places, in reading order. A page is
/// given once. A place laid out in another piece is in `dg-ph`, as for a
/// contents list.
const INDEX_FN: &str = concat!(
    "#let dg-ix(..ids) = context {\n",
    "  let seen = ()\n",
    "  for id in ids.pos() {\n",
    "    let pg = none\n",
    "    let dest = none\n",
    "    if id in dg-ph {\n",
    "      pg = dg-ph.at(id)\n",
    "      dest = \"dgd-goto:\" + id\n",
    "    } else {\n",
    "      let found = query(label(id))\n",
    "      if found.len() == 0 { continue }\n",
    "      dest = found.first().location()\n",
    "      let pn = dest.page-numbering()\n",
    "      pg = numbering(if pn == none { \"1\" } else { pn }, ..counter(page).at(dest))\n",
    "    }\n",
    "    if pg in seen { continue }\n",
    "    seen.push(pg)\n",
    "    [, #link(dest, pg)]\n",
    "  }\n",
    "}\n",
);

/// Which header or footer a page shows, in a section whose Master Page has
/// more than one: `first` on the page with the section's `<dg-first>` mark
/// (value = section), `even` on even pages of the report, `other` on the
/// rest; `none` where the Master Page has no such pages of their own.
const PICK_FN: &str = concat!(
    "#let dg-pick(sec, first, even, other) = context {\n",
    "  let pg = here().page()\n",
    "  if first != none and query(<dg-first>).any(m => m.value == sec and m.location().page() == pg) { first }\n",
    "  else if even != none and calc.even(pg + dg-before) { even }\n",
    "  else { other }\n",
    "}\n",
);

/// What the index shows when no term is marked.
pub const NO_TERMS: &str = "No terms are marked for the index yet.";

/// The line the preview replaces with rules that hide layers.
pub(crate) const PREVIEW_LAYERS_MARKER: &str = "// docugrid: preview layers\n";

/// Colour of the line between page columns.
pub const COLUMN_RULE_COLOR: &str = "#B8BEC6";

/// Draws the line between page columns (page view part 1). Typst's
/// `columns` has no rule of its own, so every run of columns is marked at
/// its start and end (`<dg-col-start>`, `<dg-col-end>`, value = section),
/// and the page background draws a line down each gap between the marks
/// that fall on (or span) that page. `xs` are the gap centres from the page
/// edge, `ytop` the top margin and `yfoot` the bottom of the text area.
/// With mirrored margins the text of an even page is `shift` further right.
const COLUMN_RULES_FN: &str = concat!(
    "#let dg-col-rules(sec, xs, ytop, yfoot, shift) = context {\n",
    "  let pg = here().page()\n",
    "  let xs = if calc.even(pg + dg-before) { xs.map(x => x + shift) } else { xs }\n",
    "  let starts = query(<dg-col-start>).filter(m => m.value == sec)\n",
    "  let ends = query(<dg-col-end>).filter(m => m.value == sec)\n",
    "  for (s, e) in starts.zip(ends) {\n",
    "    let a = s.location().position()\n",
    "    let b = e.location().position()\n",
    "    if a.page <= pg and pg <= b.page {\n",
    "      let y0 = if a.page == pg { a.y } else { ytop }\n",
    "      let y1 = if b.page == pg { b.y } else { yfoot }\n",
    "      if y1 > y0 {\n",
    "        for x in xs {\n",
    "          place(top + left, dx: x, dy: y0, line(length: y1 - y0, angle: 90deg, stroke: 0.5pt + rgb(\"#B8BEC6\")))\n",
    "        }\n",
    "      }\n",
    "    }\n",
    "  }\n",
    "}\n",
);

/// Balances the last page of a run of page columns (page view part 2).
///
/// Typst fills page columns one after another and never balances them, so a
/// run that ends low in its first column left the rest of the page empty and
/// sent the next full-width block (often a heading) to a new page. The run's
/// blocks come in as `items` (`(content, is-column-break)`); each block holds
/// a `<dg-ri>` mark (`(key, index)`) and the run ends with a `<dg-re>` mark.
/// From the previous layout pass the function finds the first block that
/// starts on the run's last page. Blocks before it flow through `columns` as
/// before; blocks from it on are laid out in a grid of `n` columns, whole
/// blocks per column, with the smallest column height that holds them (a
/// binary search on measured heights). It is used only when that block
/// starts in the first column and the grid fits the space left on the page
/// (`foot` is the bottom of the text area, measured from the top of the
/// page); otherwise the blocks flow through `columns` as before. `x0` is
/// the left edge of the text area (on an odd and on an even page) and `tw`
/// its width. With `rtl` (Phase 10 part 5) the run is
/// Arabic: the text direction is set right to left around the call, so
/// `columns` and the grid both fill from the right, and the first column
/// is the rightmost.
const DG_RUN_FN: &str = concat!(
    "#let dg-run(key, n, gap, x0, tw, foot, rtl, items) = context {\n",
    "  let body(xs) = {\n",
    "    let parts = ()\n",
    "    for it in xs { parts.push(if it.at(1) { colbreak() } else { it.at(0) }) }\n",
    "    parts.join(parbreak())\n",
    "  }\n",
    "  let w = (tw - (n - 1) * gap) / n\n",
    "  let marks = query(<dg-ri>).filter(m => m.value.at(0) == key)\n",
    "  let ends = query(<dg-re>).filter(m => m.value == key)\n",
    "  let split = items.len()\n",
    "  let y0 = none\n",
    "  if ends.len() == 1 and marks.len() == items.filter(it => not it.at(1)).len() {\n",
    "    let last = ends.first().location().page()\n",
    "    let first = marks.find(m => m.location().page() == last)\n",
    "    if first != none {\n",
    "      let p = first.location().position()\n",
    "      let x0 = x0.at(calc.rem(p.page + dg-before + 1, 2))\n",
    "      let col = calc.clamp(calc.floor((p.x - x0 + gap / 2).pt() / (w + gap).pt()), 0, n - 1)\n",
    "      if col == (if rtl { n - 1 } else { 0 }) {\n",
    "        split = first.value.at(1)\n",
    "        y0 = p.y\n",
    "      }\n",
    "    }\n",
    "  }\n",
    "  if split >= items.len() {\n",
    "    columns(n, gutter: gap, body(items))\n",
    "  } else {\n",
    "    let a = items.slice(0, split)\n",
    "    while a.len() > 0 and a.last().at(1) { a = a.slice(0, a.len() - 1) }\n",
    "    if a.len() > 0 { columns(n, gutter: gap, body(a)) }\n",
    "    [#metadata(key) <dg-ra>]\n",
    "    let ra = query(<dg-ra>).filter(m => m.value == key)\n",
    "    if ra.len() == 1 { y0 = ra.first().location().position().y }\n",
    "    let xs = ()\n",
    "    let brk = false\n",
    "    for it in items.slice(split) {\n",
    "      if it.at(1) { brk = xs.len() > 0 } else { xs.push((it.at(0), brk)); brk = false }\n",
    "    }\n",
    "    let hs = xs.map(x => measure(block(width: w, x.at(0))).height.pt())\n",
    "    let cum = range(xs.len()).map(j => measure(block(width: w, xs.slice(0, j + 1).map(x => x.at(0)).join(parbreak()))).height.pt())\n",
    "    let height(i, j) = cum.at(j) - cum.at(i) + hs.at(i)\n",
    "    let pack(h) = {\n",
    "      let cols = ((),)\n",
    "      let s = 0\n",
    "      for j in range(xs.len()) {\n",
    "        if j > s and (xs.at(j).at(1) or height(s, j) > h) {\n",
    "          cols.push(())\n",
    "          s = j\n",
    "        }\n",
    "        cols.last().push(xs.at(j).at(0))\n",
    "      }\n",
    "      cols\n",
    "    }\n",
    "    let lo = if hs.len() > 0 { calc.max(..hs) } else { 0.0 }\n",
    "    let hi = if cum.len() > 0 { cum.last() } else { 0.0 }\n",
    "    let room = if y0 == none { 0.0 } else { (foot - y0).pt() - 4.0 }\n",
    "    if xs.len() > 0 and pack(hi).len() <= n and hi > 0.0 {\n",
    "      for _ in range(16) {\n",
    "        let mid = (lo + hi) / 2\n",
    "        if pack(mid).len() <= n { hi = mid } else { lo = mid }\n",
    "      }\n",
    "    }\n",
    "    if xs.len() > 0 and pack(hi).len() <= n and hi <= room {\n",
    "      let cols = pack(hi)\n",
    "      while cols.len() < n { cols.push(()) }\n",
    "      grid(columns: (w,) * n, column-gutter: gap, ..cols.map(c => c.join(parbreak())))\n",
    "    } else {\n",
    "      columns(n, gutter: gap, body(items.slice(split)))\n",
    "    }\n",
    "  }\n",
    "}\n",
);

/// Everything the compiler reads.
#[derive(Clone, Copy)]
pub struct Input<'a> {
    pub document: &'a Document,
    pub theme: &'a Theme,
    pub data: &'a dyn DocumentData,
    pub charts: &'a ChartSet,
    pub assets: &'a AssetStore,
    pub preset: ExportPreset,
    /// Fonts beyond the bundled ones (PC fonts the document uses).
    pub fonts: &'a DocFonts,
}

impl std::fmt::Debug for Input<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Input")
            .field("title", &self.document.title)
            .field("preset", &self.preset)
            .finish_non_exhaustive()
    }
}

/// A Typst string literal for any text.
#[must_use]
pub fn lit(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') => {
                let _ = write!(out, "\\u{{{:x}}}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// What an empty line holds so that it takes its height (see
/// `Ctx::empty_line`): a no-break space.
pub(crate) const EMPTY_LINE: &str = "\u{A0}";

/// Text as markup: `#"text";`.
pub(crate) fn text(s: &str) -> String {
    format!("#{};", lit(s))
}

/// Whether a colour is exactly `#RRGGBB` (cell fills come from the
/// workbook, which another program may have written).
fn is_hex_colour(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn rgb(color: &str) -> String {
    // Colours are validated as #RRGGBB by the AST and theme.
    format!("rgb({})", lit(color))
}

fn lang_code(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "en",
        Lang::Bn => "bn",
        Lang::Ar => "ar",
    }
}

fn num(v: f64) -> String {
    let v = if v.is_finite() { v } else { 0.0 };
    format!("{v:.2}")
}

/// A figure at its place across the column, its caption with it. Typst
/// centres figures itself.
fn placed(figure: String, place: Placement) -> String {
    let side = match place {
        Placement::Center => return figure,
        Placement::Left => "left",
        Placement::Right => "right",
    };
    format!("#[#show figure: set align({side})\n{figure}]")
}

/// Before a block that starts below the picture the text above it goes around
/// (see `vendor/typst-layout`, `flow/beside.rs`).
const WRAP_END: &str = "#metadata(none) <dg-wrap-end>\n";

/// How far below its foot a picture keeps text narrow, in tenths of a mm.
const WRAP_BELOW: u8 = 30;

/// A figure `width_mm` wide at one side, with the text after it beside it.
fn wrapped(figure: &str, side: Placement, width_mm: f64) -> String {
    format!(
        "#place({}, block(width: {}mm)[\n{figure}]) <dg-wrap-{:.0}-{WRAP_BELOW}>\n\n",
        if side == Placement::Left {
            "left"
        } else {
            "right"
        },
        num(width_mm),
        docugrid_ast::WRAP_GAP_MM * TENTHS_PER_MM,
    )
}

/// The paper of `#set page`: a name Typst knows, or a width and height.
fn paper_args(paper: Paper) -> String {
    match paper.typst() {
        Some(name) => format!("paper: {}", lit(name)),
        None => {
            let (w, h) = paper.size_mm();
            format!("width: {}mm, height: {}mm", num(w), num(h))
        }
    }
}

/// Distance from the page's left edge to the middle of each gap between
/// `count` columns `gap_mm` apart, in millimetres.
pub(crate) fn column_gap_centres_mm(mp: &MasterPage, count: u8, gap_mm: f64) -> Vec<f64> {
    let n = f64::from(count.max(1));
    let width = mp.text_width_mm();
    let left = mp.page_margins().left;
    let col = ((width - gap_mm * (n - 1.0)) / n).max(0.0);
    (1..count)
        .map(|i| {
            let i = f64::from(i);
            left + i * col + (i - 1.0) * gap_mm + gap_mm / 2.0
        })
        .collect()
}

/// Plain text of inlines (for alt text and unnumbered cross-references).
fn plain(inlines: &[Inline], data: &dyn DocumentData) -> String {
    let mut s = String::new();
    for i in inlines {
        match i {
            Inline::Text { text, .. } => s.push_str(text),
            Inline::DataPill { reference, .. } => {
                s.push_str(&data.pill(reference).unwrap_or_default());
            }
            Inline::Math { latex, .. } => s.push_str(latex),
            Inline::LineBreak { .. } => s.push(' '),
            Inline::CrossRef { .. }
            | Inline::Footnote { .. }
            | Inline::Sparkline(_)
            | Inline::Citation(_) => {}
        }
    }
    s.trim().to_string()
}

/// A heading's level and words as a contents list has them; none for what is
/// no heading, or was taken out.
fn listed_heading(block: &Block, data: &dyn DocumentData) -> Option<(u8, String)> {
    match &block.content {
        BlockContent::Heading { level, inlines, .. } if !block.is_gone() => {
            Some(((*level).clamp(1, 3), plain(inlines, data)))
        }
        _ => None,
    }
}

/// The headings of a document with their ids, levels and words, in order.
pub(crate) fn headings(input: Input<'_>) -> Vec<(String, u8, String)> {
    let blocks = input.document.sections.iter().flat_map(|s| &s.blocks);
    blocks
        .filter_map(|b| {
            let (level, words) = listed_heading(b, input.data)?;
            Some((b.id.to_string(), level, words))
        })
        .collect()
}

/// What a block id refers to, for cross-references.
#[derive(Debug, Clone)]
enum Target {
    /// Numbered element: `ref` prints "Table 3", "Figure 2", "Section 1.2",
    /// "(4)".
    Numbered,
    /// Anything else: a link with this text.
    Text(String),
}

struct Ctx<'a> {
    input: Input<'a>,
    /// Finished charts and pictures from earlier compiles (see
    /// [`compile_live`]).
    cache: Option<&'a mut FigureCache>,
    out: String,
    files: BTreeMap<String, Vec<u8>>,
    warnings: Vec<String>,
    letters: letters::Letters,
    broken: BTreeSet<String>,
    targets: BTreeMap<String, Target>,
    /// Block ids that need a location label (link targets).
    labelled: BTreeSet<String>,
    uses_math: bool,
    /// Whether the section being written has columns (a column break
    /// on a one-column page would start a new page, so it is left out).
    col_breaks: bool,
    /// The width of the section's text, and of one of its columns, in mm.
    text_mm: f64,
    column_mm: f64,
    /// Whether what is written stands in a frame of a free-layout page: its
    /// width is `column_mm`, and nothing turns to a landscape page.
    in_frame: bool,
    chart_files: BTreeMap<String, String>,
    figures: Vec<(Layer, String)>,
    /// Write the page-map marks (see [`compile_marked`]).
    marks: bool,
    /// Section spans so far.
    spans: Vec<SectionSpan>,
    /// Whether the section being written can be split between blocks (it
    /// has no columns).
    cut_ok: bool,
    /// The document's text runs so far, with their text lengths and where
    /// each starts in its text (the live compile only, see
    /// [`crate::textmap`]).
    runs: Option<Vec<(TextPlace, usize, usize)>>,
    /// Which text of the block being written the next inlines are.
    slot: Slot,
    /// Index path of the inline being written (see [`TextPlace::inlines`]).
    inline_path: Vec<usize>,
    /// How each source is cited (Phase 11).
    cites: Citations<'a>,
    /// The terms of the index; `None` when the report has no index, and
    /// then the marked words are not named in the markup.
    index: Option<Vec<IndexItem>>,
    /// Whether the text being written is a heading's.
    in_heading: bool,
    /// Whether the paragraph being written has a tab (see
    /// `spacing::TAB_FN`), and a decimal tab stop.
    tabbed: bool,
    decimal: bool,
    /// The large first letter of the paragraph being written, until its
    /// text comes, and whether the text is in small capitals.
    drop: Option<characters::DropLetter>,
    small_caps: bool,
    /// How the paragraph style of the block being written makes its words
    /// look. Texts have it in their marks already (`styled_blocks`); this is
    /// for what has none, such as a live value.
    style_text: Option<Marks>,
    /// The report's endnotes, as far as they are written.
    endnotes: notes::Endnotes,
    /// Whose tracked changes it has, which gives their colours.
    change_authors: Vec<&'a str>,
    /// Whether the markup shows them all by itself (a PDF with the changes);
    /// on the live pages the app draws what is not text.
    shows_changes: bool,
    /// What goes at the end of the last item of the list being written.
    list_end: String,
    /// The first numbers of the lists that don't start at 1.
    list_starts: BTreeMap<&'a str, u32>,
    /// Whether the text being written may stand beside a picture above it.
    wrapping: bool,
    /// How the box being written sets its text, and its first block.
    sidebar: Option<(SidebarText, usize)>,
    /// The block being written was taken out (a tracked change): it is
    /// shown, but not numbered or listed.
    gone: bool,
}

/// Compiles a document to Typst markup and files.
///
/// # Errors
/// [`CompileError`] for broken references, refused equations, charts or
/// images, or an invalid document or theme.
pub fn compile(input: Input<'_>) -> Result<Compiled, CompileError> {
    compile_with(input, false, None)
}

/// As [`compile`], with invisible marks for the page map (page view part
/// 2): `<dg-s>` where each section starts (value: section id), and
/// `<dg-b>` / `<dg-be>` where each block starts and ends (value: block id).
/// The marks take no space, so the pages are laid out exactly as in the PDF.
///
/// # Errors
/// As [`compile`].
pub fn compile_marked(input: Input<'_>) -> Result<Compiled, CompileError> {
    compile_with(input, true, None)
}

/// As [`compile_marked`], for typing on the pages: charts and pictures
/// come from `cache` when they were made before, and the cache keeps only
/// the ones this document uses.
///
/// # Errors
/// As [`compile`].
pub fn compile_live(input: Input<'_>, cache: &mut FigureCache) -> Result<Compiled, CompileError> {
    compile_with(input, true, Some(cache))
}

fn compile_with<'a>(
    input: Input<'a>,
    marks: bool,
    cache: Option<&'a mut FigureCache>,
) -> Result<Compiled, CompileError> {
    input
        .document
        .validate()
        .map_err(|e| CompileError::Invalid(e.to_string()))?;
    input
        .theme
        .validate()
        .map_err(|e| CompileError::Invalid(e.to_string()))?;
    let cache_live = cache.is_some();
    let mut ctx = Ctx {
        input,
        cache,
        out: String::new(),
        files: BTreeMap::new(),
        warnings: Vec::new(),
        letters: letters::Letters::default(),
        broken: BTreeSet::new(),
        targets: BTreeMap::new(),
        labelled: BTreeSet::new(),
        uses_math: false,
        col_breaks: false,
        text_mm: 0.0,
        column_mm: 0.0,
        in_frame: false,
        chart_files: BTreeMap::new(),
        figures: Vec::new(),
        marks,
        spans: Vec::new(),
        cut_ok: false,
        // The live compile (the one with a figure cache) also maps the text.
        runs: cache_live.then(Vec::new),
        slot: Slot::Body,
        inline_path: Vec::new(),
        cites: Citations::new(input.document),
        index: input
            .document
            .sections
            .iter()
            .flat_map(|s| &s.blocks)
            .any(|b| matches!(b.content, BlockContent::Index))
            .then(|| index_items(input.document)),
        in_heading: false,
        tabbed: false,
        decimal: false,
        drop: None,
        small_caps: false,
        style_text: None,
        endnotes: notes::Endnotes::default(),
        shows_changes: !cache_live && input.document.has_changes(),
        list_end: String::new(),
        list_starts: input
            .document
            .list_starts()
            .into_iter()
            .map(|(id, n)| (id.as_str(), n))
            .collect(),
        change_authors: input.document.change_authors(),
        wrapping: false,
        sidebar: None,
        gone: false,
    };
    // The pages show a missing reference where it is (see `inlines`), so
    // that a deleted block does not stop them; an export stops.
    if !cache_live {
        for id in input.document.broken_references() {
            ctx.broken.insert(format!("#{id}"));
        }
    }
    for id in input.document.broken_citations() {
        ctx.broken.insert(format!("citation of source {id}"));
    }
    ctx.scan();
    let mut body = String::new();
    let last = input.document.sections.len().saturating_sub(1);
    for (n, section) in input.document.sections.iter().enumerate() {
        let start = body.len();
        ctx.spans.push(SectionSpan {
            start,
            head_end: start,
            end: start,
            cuts: Vec::new(),
            outlines: Vec::new(),
        });
        ctx.section(section, n == last, &mut body)?;
        if let Some(span) = ctx.spans.last_mut() {
            span.end = body.len();
        }
    }
    if !ctx.broken.is_empty() {
        return Err(CompileError::BrokenReferences(
            ctx.broken.into_iter().collect(),
        ));
    }
    ctx.prologue();
    let body_start = ctx.out.len();
    let (body, mut text) = match ctx.runs.take() {
        Some(places) => {
            let (clean, text, shift) = crate::textmap::take_marks(&body, places, ctx.out.len());
            for span in &mut ctx.spans {
                span.start = shift.apply(span.start);
                span.head_end = shift.apply(span.head_end);
                span.end = shift.apply(span.end);
                for cut in &mut span.cuts {
                    cut.at = shift.apply(cut.at);
                    cut.pagebreak = cut.pagebreak.map(|p| shift.apply(p));
                }
                for (at, _) in &mut span.outlines {
                    *at = shift.apply(*at);
                }
            }
            for (from, to) in &mut ctx.endnotes.lists {
                *from = body_start + shift.apply(*from);
                *to = body_start + shift.apply(*to);
            }
            (clean, text)
        }
        None => (body, TextMap::default()),
    };
    if cache_live {
        text.set_endnotes(std::mem::take(&mut ctx.endnotes.lists));
        text.set_section_starts(ctx.spans.iter().map(|s| body_start + s.start).collect());
    }
    ctx.out.push_str(&body);
    ctx.note_left_out(&body);
    if ctx.out.len() > MAX_MARKUP_BYTES {
        return Err(CompileError::Invalid(
            "document is too large to typeset".into(),
        ));
    }
    let elems = ctx.elems();
    if let Some(cache) = ctx.cache.as_deref_mut() {
        cache.sweep();
    }
    Ok(Compiled {
        markup: ctx.out,
        files: ctx.files,
        warnings: ctx.warnings,
        figures: ctx.figures,
        spans: ctx.spans,
        elems,
        labelled: ctx.labelled,
        body_len: body.len(),
        text,
    })
}

/// The arguments of a heading or figure that was taken out.
const UNLISTED: &str = "numbering: none, outlined: false";

impl Ctx<'_> {
    fn data(&self) -> &dyn DocumentData {
        self.input.data
    }

    /// The chart or picture made from `key`: from the cache when there is
    /// one and it was made before, else made now.
    fn figure_file(
        &mut self,
        key: u128,
        make: impl FnOnce() -> Result<CachedFile, CompileError>,
    ) -> Result<CachedFile, CompileError> {
        match self.cache.as_deref_mut() {
            Some(cache) => cache.get_or_make(key, make),
            None => make(),
        }
    }

    /// Headings, figures, equations and link targets, in order (see
    /// [`ElemSource`]).
    fn elems(&self) -> Vec<ElemSource> {
        use crate::chunks::ElemKind;
        let caption = |c: &[Inline]| (!c.is_empty()).then(|| plain(c, self.data()));
        // The places the index lists, inside paragraphs and lists.
        let mut marked: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for item in self.index.iter().flatten() {
            for place in std::iter::once(item)
                .chain(&item.subs)
                .flat_map(|i| &i.places)
                .filter(|p| p.inline.is_some())
            {
                let block = marked.entry(place.block.as_str()).or_default();
                block.push(place.label());
            }
        }
        let mut out = Vec::new();
        for (si, s) in self.input.document.sections.iter().enumerate() {
            for (bi, b) in s.blocks.iter().enumerate() {
                let id = b.id.as_str();
                for label in marked.remove(id).unwrap_or_default() {
                    out.push(ElemSource {
                        section: si,
                        block: bi,
                        id: label,
                        kind: ElemKind::Anchor,
                    });
                }
                for label in self.endnotes.marks_in(id) {
                    out.push(ElemSource {
                        section: si,
                        block: bi,
                        id: label,
                        kind: ElemKind::Anchor,
                    });
                }
                let heading = listed_heading(b, self.data());
                let kind = match &b.content {
                    _ if b.is_gone() => continue,
                    _ if let Some((level, text)) = heading => ElemKind::Heading { level, text },
                    BlockContent::Table { caption: c, .. } => ElemKind::Table { text: caption(c) },
                    BlockContent::Chart { caption: c, .. }
                    | BlockContent::Image { caption: c, .. } => {
                        ElemKind::Image { text: caption(c) }
                    }
                    BlockContent::Equation { .. } => ElemKind::Equation,
                    _ if self.labelled.contains(id) => ElemKind::Anchor,
                    _ => continue,
                };
                out.push(ElemSource {
                    section: si,
                    block: bi,
                    id: id.to_string(),
                    kind,
                });
            }
            for label in self.endnotes.printed_after(si) {
                out.push(ElemSource {
                    section: si,
                    block: s.blocks.len(),
                    id: label,
                    kind: ElemKind::Anchor,
                });
            }
        }
        out
    }

    /// First pass: what each id is, which ids are linked to, whether math
    /// is used.
    fn scan(&mut self) {
        let typo = &self.input.theme.typography;
        let mut linked = BTreeSet::new();
        fn walk(inlines: &[Inline], linked: &mut BTreeSet<String>, math: &mut bool) {
            for i in inlines {
                match i {
                    Inline::CrossRef { target, .. } => {
                        linked.insert(target.as_str().to_string());
                    }
                    Inline::Text { marks, .. } => {
                        if let Some(id) = marks
                            .link
                            .as_ref()
                            .and_then(|l| l.as_str().strip_prefix('#'))
                        {
                            linked.insert(id.to_string());
                        }
                    }
                    Inline::Footnote { inlines, .. } => walk(inlines, linked, math),
                    Inline::Math { .. } => *math = true,
                    _ => {}
                }
            }
        }
        fn walk_items(items: &[ListItem], linked: &mut BTreeSet<String>, math: &mut bool) {
            for it in items {
                walk(&it.inlines, linked, math);
                walk_items(&it.children, linked, math);
            }
        }
        let mut math = false;
        for s in &self.input.document.sections {
            for b in &s.blocks {
                let id = b.id.as_str().to_string();
                let target = match &b.content {
                    BlockContent::Paragraph { inlines, .. } => {
                        walk(inlines, &mut linked, &mut math);
                        Target::Text(truncate(&plain(inlines, self.data()), 60))
                    }
                    BlockContent::Heading { inlines, .. } => {
                        walk(inlines, &mut linked, &mut math);
                        if typo.number_headings {
                            Target::Numbered
                        } else {
                            Target::Text(plain(inlines, self.data()))
                        }
                    }
                    BlockContent::List { items, .. } => {
                        walk_items(items, &mut linked, &mut math);
                        Target::Text("list".into())
                    }
                    BlockContent::Table { caption, .. }
                    | BlockContent::Chart { caption, .. }
                    | BlockContent::Image { caption, .. } => {
                        walk(caption, &mut linked, &mut math);
                        Target::Numbered
                    }
                    BlockContent::Equation { .. } => {
                        math = true;
                        if typo.number_equations {
                            Target::Numbered
                        } else {
                            Target::Text("equation".into())
                        }
                    }
                    BlockContent::PageBreak => Target::Text("page".into()),
                    BlockContent::ColumnBreak => Target::Text("column".into()),
                    BlockContent::Bibliography { .. } => Target::Text("references".into()),
                    BlockContent::Index => Target::Text("index".into()),
                    BlockContent::Contents { .. } => Target::Text("contents".into()),
                };
                // What was taken out is no longer there to refer to.
                if !b.is_gone() {
                    self.targets.insert(id, target);
                }
            }
        }
        self.uses_math = math;
        self.labelled = linked;
    }

    fn prologue(&mut self) {
        let doc = self.input.document;
        let typo = &self.input.theme.typography;
        let fonts: Vec<String> = FAMILIES.iter().map(|f| lit(f)).collect();
        let body_fonts = match typo.font.clone() {
            Some(font) => self.font_list(&font),
            None => None,
        }
        .unwrap_or_else(|| format!("({},)", fonts.join(", ")));
        let typo = &self.input.theme.typography;
        let mut p = String::new();
        p.push_str("// Generated by DocuGrid from document.json. Not stored, not editable.\n");
        if self.uses_math {
            p.push_str("#import \"mitex/specs/mod.typ\": mitex-scope\n");
        }
        let _ = writeln!(p, "#set document(title: {})", lit(&doc.title));
        let details = &doc.details;
        if !details.author.is_empty() {
            let _ = writeln!(p, "#set document(author: {})", lit(&details.author));
        }
        if !details.subject.is_empty() {
            let _ = writeln!(p, "#set document(description: {})", lit(&details.subject));
        }
        if !details.keywords.is_empty() {
            let words: Vec<String> = details.keywords.iter().map(|w| lit(w)).collect();
            let _ = writeln!(p, "#set document(keywords: ({},))", words.join(", "));
        }
        let _ = writeln!(
            p,
            "#set text(font: {}, size: {}pt, fill: {}, lang: \"en\")",
            body_fonts,
            num(typo.body_size_pt),
            rgb(&typo.text_color)
        );
        let _ = writeln!(p, "#set par(leading: {}em)", num(typo.leading_em));
        if typo.hyphenate {
            p.push_str("#set text(hyphenate: true)\n");
        }
        if self
            .input
            .theme
            .master_pages
            .values()
            .any(|m| m.line_numbers.is_some())
        {
            // As in Word, the lines of tables have no numbers.
            p.push_str("#show table: set par.line(numbering: none)\n");
        }
        let _ = writeln!(
            p,
            "#show math.equation: set text(font: ({}, {}))",
            lit(MATH_FAMILY),
            fonts.join(", ")
        );
        let _ = writeln!(
            p,
            "#show heading: set text(fill: {})",
            rgb(&typo.heading_color)
        );
        for (i, size) in typo.heading_size_pt.all().iter().enumerate() {
            let _ = writeln!(
                p,
                "#show heading.where(level: {}): set text(size: {}pt)",
                i + 1,
                num(*size)
            );
        }
        if typo.number_headings {
            p.push_str("#set heading(numbering: \"1.1\")\n");
        }
        if typo.number_equations {
            p.push_str("#set math.equation(numbering: \"(1)\")\n");
        }
        let _ = writeln!(
            p,
            "#show figure.where(kind: table): set figure(supplement: [{}])",
            text(&typo.table_supplement)
        );
        let _ = writeln!(
            p,
            "#show figure.where(kind: image): set figure(supplement: [{}])",
            text(&typo.figure_supplement)
        );
        p.push_str("#show figure.where(kind: table): set figure.caption(position: top)\n");
        // A figure is one unbreakable block by default, so a table longer than
        // a page had its last rows drawn on top of each other at the foot of
        // every page. Let table figures break, so rows flow onto the next page
        // under the repeated header.
        p.push_str("#show figure.where(kind: table): set block(breakable: true)\n");
        // Typst's own outline entry puts an invisible WORD JOINER before the
        // page number (and direction marks around right-to-left entries).
        // Copied out of the PDF, those show as boxes in plain-text editors, so
        // the entry is rebuilt from its parts with a no-break space instead.
        //
        // A long report is laid out in pieces (see `crate::chunks`); the
        // piece writer replaces CHUNK_DEFAULTS with what the piece needs to
        // know about the others.
        p.push_str(CHUNK_DEFAULTS);
        p.push_str(CHUNK_FNS);
        if self.index.is_some() {
            p.push_str(INDEX_FN);
        }
        if !self.endnotes.is_empty() {
            p.push_str(notes::HIDE_IN_LISTS);
        }
        if doc.sections.iter().flat_map(|s| &s.blocks).any(|b| {
            matches!(&b.content, BlockContent::Paragraph { inlines, .. } if spacing::has_tab(inlines))
        }) {
            p.push_str(spacing::TAB_FN);
        }
        let _ = writeln!(p, "#show link: set text(fill: {})", rgb(&typo.link_color));
        p.push_str("#set table(stroke: 0.5pt + rgb(\"#C9CED6\"), inset: 5pt)\n");
        p.push_str("#show table.cell.where(y: 0): set text(weight: \"bold\")\n");
        if doc
            .sections
            .iter()
            .any(|s| s.columns.is_some_and(|c| c.line && c.count > 1))
        {
            p.push_str(COLUMN_RULES_FN);
        }
        if doc
            .sections
            .iter()
            .any(|s| s.columns.is_some_and(|c| c.count > 1))
        {
            p.push_str(DG_RUN_FN);
        }
        if doc
            .sections
            .iter()
            .filter_map(|s| self.master(&s.master_page))
            .any(|mp| mp.first_page.is_some() || mp.even_pages.is_some())
        {
            p.push_str(PICK_FN);
        }
        p.push_str(&self.changes_prologue());
        p.push_str(PREVIEW_LAYERS_MARKER);
        p.push('\n');
        self.out = p;
    }

    fn master(&self, name: &str) -> Option<&MasterPage> {
        self.input.theme.master_pages.get(name)
    }

    /// The header of `section`'s pages, or with `footer` their footer, as an
    /// argument of `#set page`.
    fn running(
        &mut self,
        mp: &MasterPage,
        section: &Section,
        footer: bool,
    ) -> Result<String, CompileError> {
        let side = |p: &RunningPair| (if footer { &p.footer } else { &p.header }).clone();
        let other = if footer { &mp.footer } else { &mp.header };
        let first = mp.first_page.as_ref().map(side);
        let even = mp.even_pages.as_ref().map(side);
        if [Some(other), first.as_ref(), even.as_ref()]
            .into_iter()
            .flatten()
            .all(Running::is_empty)
        {
            return Ok("none".into());
        }
        let mut shown = self.running_line(other, mp, section, footer)?;
        if first.is_some() || even.is_some() {
            let mut own = |r: Option<Running>| match r {
                Some(r) => self.running_line(&r, mp, section, footer),
                None => Ok("none".into()),
            };
            let (first, even) = (own(first)?, own(even)?);
            shown = format!(
                "dg-pick({}, {first}, {even}, {shown})",
                lit(section.id.as_str())
            );
        }
        let kind = if footer { "footer" } else { "header" };
        Ok(format!("pdf.artifact(kind: \"{kind}\", {shown})"))
    }

    /// One header or footer: its three slots on a line.
    fn running_line(
        &mut self,
        r: &Running,
        mp: &MasterPage,
        section: &Section,
        footer: bool,
    ) -> Result<String, CompileError> {
        if r.is_empty() {
            return Ok("[]".into());
        }
        let mut slots = [&r.start, &r.center, &r.end].map(|_| String::new());
        for (s, parts) in slots.iter_mut().zip([&r.start, &r.center, &r.end]) {
            for p in parts {
                match p {
                    RunningPart::Text { text: t } => s.push_str(&text(t)),
                    RunningPart::PageNumber => {
                        let pattern = mp.numbering.typst().unwrap_or("1");
                        let _ = write!(s, "#context counter(page).display({});", lit(pattern));
                    }
                    RunningPart::PageCount => {
                        s.push_str("#dg-page-count();");
                    }
                    RunningPart::DocumentTitle => s.push_str(&text(&self.input.document.title)),
                    RunningPart::SectionTitle => {
                        s.push_str(&text(section.title.as_deref().unwrap_or("")));
                    }
                    RunningPart::Date { style } => {
                        let day = self.data().today();
                        s.push_str(&text(&day.map_or_else(String::new, |d| style.write(d))));
                    }
                    RunningPart::Picture { asset, height_mm } => {
                        s.push_str(&self.running_picture(asset, *height_mm, mp, footer)?);
                    }
                }
                s.push(' ');
            }
        }
        // Words beside a picture stand on its foot in a header, and level
        // with its top in a footer: the side nearest the text.
        let align = if r.has_picture() && !footer {
            "(start + bottom, center + bottom, end + bottom)"
        } else {
            "(start, center, end)"
        };
        Ok(format!(
            "[#set text(size: 8.5pt, fill: rgb(\"#5B6470\")); #grid(columns: (1fr, auto, 1fr), align: {align}, [{}], [{}], [{}])]",
            slots[0], slots[1], slots[2]
        ))
    }

    /// A picture in a header or footer.
    fn running_picture(
        &mut self,
        asset: &AssetRef,
        height_mm: u8,
        mp: &MasterPage,
        footer: bool,
    ) -> Result<String, CompileError> {
        let asset = asset.as_str();
        let Some(bytes) = self.input.assets.get(asset) else {
            self.broken.insert(format!("image {asset}"));
            return Ok(String::new());
        };
        let size = docugrid_media::picture_size(bytes).unwrap_or((1, 1));
        let width = mp.running_picture_width_mm(height_mm, footer, size);
        let path = self.picture_file(asset, bytes, width, None)?;
        Ok(format!(
            "#box(image({}, width: {}mm));",
            lit(&path),
            num(width)
        ))
    }

    /// Writes `section`; `last` is whether it is the report's last.
    fn section(
        &mut self,
        section: &Section,
        last: bool,
        out: &mut String,
    ) -> Result<(), CompileError> {
        let Some(mp) = self.master(&section.master_page).cloned() else {
            self.broken
                .insert(format!("master page {}", section.master_page));
            return Ok(());
        };
        let m = mp.page_margins();
        // Typst's inside margin is at the left on odd pages. Whether a
        // page is odd depends on the pages before: `chunks.rs` tells a piece
        // of a long report, `live/warm.rs` a section laid out on its own (it
        // sets the binding itself).
        let (left, right, binding) = match (mp.mirror_margins, self.runs.is_some()) {
            (false, _) => ("left", "right", ""),
            (true, true) => ("inside", "outside", ""),
            (true, false) => (
                "inside",
                "outside",
                "binding: if calc.odd(dg-before) { right } else { left }, ",
            ),
        };
        let _ = write!(
            out,
            "#set page({}, flipped: {}, {binding}margin: (top: {}mm, bottom: {}mm, {left}: {}mm, {right}: {}mm), columns: {}, numbering: {}",
            paper_args(mp.paper),
            mp.orientation == Orientation::Landscape,
            num(m.top),
            num(m.bottom),
            num(m.left),
            num(m.right),
            if section.columns.is_some() {
                1
            } else {
                mp.columns
            },
            mp.numbering.typst().map_or_else(|| "none".to_string(), lit),
        );
        let bleed = self.input.preset.bleed_mm();
        if bleed > 0.0 {
            let _ = write!(out, ", bleed: {}mm", num(bleed));
        }
        if mp.binding.side == BindingSide::Top && !mp.binding.is_none() {
            // Typst puts the header 30% of the top margin above the text:
            // of the margin without the binding, or it would be bound in.
            let _ = write!(out, ", header-ascent: {}mm", num(mp.margins.top * 0.3));
        }
        let header = self.running(&mp, section, false)?;
        let footer = self.running(&mp, section, true)?;
        let background = self.page_look(&mp, section)?;
        let _ = writeln!(
            out,
            ", header: {header}, footer: {footer}, background: {background})"
        );
        if let Some(canvas) = &section.canvas {
            // Frames stand where they were put, from the paper's corner.
            out.push_str("#set page(margin: 0mm, header: none, footer: none)\n");
            if let Some(span) = self.spans.last_mut() {
                span.head_end = out.len();
            }
            if mp.restart_numbering {
                out.push_str("#counter(page).update(1)\n");
            }
            if self.marks {
                let _ = writeln!(out, "#metadata({}) <dg-s>", lit(section.id.as_str()));
            }
            self.canvas(section, canvas, &mp, out)?;
            out.push_str("#pagebreak(weak: true)\n\n");
            return Ok(());
        }
        // In the head, which each piece of a long section repeats.
        self.line_numbers(&mp, out);
        if let Some(span) = self.spans.last_mut() {
            span.head_end = out.len();
        }
        if mp.restart_numbering {
            out.push_str("#counter(page).update(1)\n");
        }
        if mp
            .line_numbers
            .is_some_and(|l| l.restart == LineRestart::Section)
        {
            out.push_str("#metadata(none) <dg-lnr>\n");
        }
        if mp.first_page.is_some() {
            let _ = writeln!(out, "#metadata({}) <dg-first>", lit(section.id.as_str()));
        }
        if self.marks {
            let _ = writeln!(out, "#metadata({}) <dg-s>", lit(section.id.as_str()));
        }
        if mp.show_document_title {
            out.push_str("#title()\n\n");
        }
        for g in &mp.generated {
            let list = match g {
                Generated::TableOfContents => ContentsList::Headings,
                Generated::ListOfTables => ContentsList::Tables,
                Generated::ListOfFigures => ContentsList::Figures,
            };
            self.note_contents(list, out.len());
            let _ = writeln!(out, "{}\n", self.contents(list, None, None));
        }
        let blocks = &*styled_blocks(&section.blocks, &self.input.theme.styles);
        self.col_breaks = section.columns.is_some_and(|c| c.count > 1) || mp.columns > 1;
        self.cut_ok = !self.col_breaks;
        self.text_mm = mp.text_width_mm();
        self.column_mm = match section.columns {
            Some(c) => {
                let n = f64::from(c.count.max(1));
                (self.text_mm - (n - 1.0) * f64::from(c.gap_mm)) / n
            }
            None => self.text_mm / f64::from(mp.columns.max(1)),
        };
        // Below a title or a contents list the first block is not the first
        // on its page.
        let top = !mp.show_document_title && mp.generated.is_empty();
        match section.columns {
            Some(cols) if cols.count > 1 => {
                // Runs of blocks flow through the columns; a block that
                // spans the columns ends the run and sits full width. The
                // source order is kept, so the reading order is too.
                let mut i = 0;
                let mut run = 0usize;
                while i < blocks.len() {
                    out.push_str(&self.gap(blocks, i, top));
                    if blocks[i].spans_columns() {
                        self.blocks(blocks, i..i + 1, &mp, out)?;
                        i += 1;
                        continue;
                    }
                    let mut j = i;
                    while j < blocks.len() && !blocks[j].spans_columns() {
                        j += 1;
                    }
                    // Arabic runs fill their columns right to left.
                    let rtl = blocks[i..j].iter().all(Block::is_rtl);
                    for b in &blocks[i..j] {
                        if let BlockContent::Contents { list, .. } = b.content {
                            self.note_contents(list, out.len());
                        }
                    }
                    // Marks for the line between the columns (see
                    // COLUMN_RULES_FN): where this run starts and ends.
                    let (mark_start, mark_end) = if cols.line {
                        let id = lit(section.id.as_str());
                        (
                            format!("#metadata({id}) <dg-col-start>\n"),
                            format!("#metadata({id}) <dg-col-end>\n"),
                        )
                    } else {
                        (String::new(), String::new())
                    };
                    // The last page of the run is balanced (DG_RUN_FN);
                    // an Arabic run fills its columns right to left.
                    let key = lit(&format!("{}/{run}", section.id));
                    let items = self.block_items(blocks, i..j, &mp)?;
                    let mut list = String::new();
                    for (k, (markup, brk, _)) in items.into_iter().enumerate() {
                        if brk {
                            list.push_str("([], true),\n");
                        } else {
                            let _ = write!(
                                list,
                                "([\n#metadata(({key}, {k})) <dg-ri>\n{markup}], false),\n"
                            );
                        }
                    }
                    let (width, height) = mp.page_size_mm();
                    let inner = format!(
                        "{}#dg-run({key}, {}, {}mm, {}, {}mm, {}mm, {rtl}, (\n{list}))\n#metadata({key}) <dg-re>\n",
                        if rtl { "#set text(dir: rtl)\n" } else { "" },
                        cols.count,
                        cols.gap_mm,
                        format_args!(
                            "({}mm, {}mm)",
                            num(m.left),
                            num(mp.even_page_margins().left)
                        ),
                        num(width - m.left - m.right),
                        num(height - m.bottom),
                    );
                    let _ = writeln!(
                        out,
                        "#block(width: 100%)[\n{mark_start}{inner}{mark_end}]\n"
                    );
                    run += 1;
                    i = j;
                }
            }
            _ => {
                if !blocks.is_empty() {
                    out.push_str(&self.gap(blocks, 0, top));
                }
                self.blocks(blocks, 0..blocks.len(), &mp, out)?;
            }
        }
        self.cut_ok = false;
        if last || self.input.document.endnotes_at == EndnotePlace::Section {
            self.print_endnotes(out)?;
        }
        // Each section starts on a new page.
        out.push_str("#pagebreak(weak: true)\n\n");
        Ok(())
    }

    /// The pages of a free-layout section (Phase 14). Each frame is a block
    /// placed from the page's top left corner; frames are written in the
    /// order of [`CanvasPage::draw_plan`], so the tagged PDF reads them in
    /// reading order, and shapes are artifacts.
    fn canvas(
        &mut self,
        section: &Section,
        canvas: &Canvas,
        mp: &MasterPage,
        out: &mut String,
    ) -> Result<(), CompileError> {
        let blocks = &*styled_blocks(&section.blocks, &self.input.theme.styles);
        let position: BTreeMap<&str, usize> = blocks
            .iter()
            .enumerate()
            .map(|(i, b)| (b.id.as_str(), i))
            .collect();
        let at = |b: &BlockId| position.get(b.as_str()).copied().unwrap_or(usize::MAX);
        self.col_breaks = false;
        self.cut_ok = false;
        self.in_frame = true;
        // Text that runs through several frames is written once, as a variable.
        let mut linked: BTreeMap<&str, LinkedText> = BTreeMap::new();
        for (pi, page) in canvas.pages.iter().enumerate() {
            if pi > 0 {
                out.push_str("#pagebreak()\n");
            }
            // The page is there even with nothing on it.
            out.push_str("#box()\n");
            for i in canvas.draw_plan(pi, at).order {
                let frame = &page.frames[i];
                let [x, y, w, h] = frame.rect.mm();
                let inset = f64::from(frame.inset) / TENTHS_PER_MM;
                let fill = frame
                    .fill
                    .as_ref()
                    .map_or("none".to_string(), |c| rgb(c.as_str()));
                let stroke = frame.line.as_ref().map_or("none".to_string(), |l| {
                    format!(
                        "{}mm + {}",
                        num(f64::from(l.width) / TENTHS_PER_MM),
                        rgb(l.color.as_str())
                    )
                });
                let mut label = String::new();
                // A line starts at the height of a capital; Bangla signs, accents
                // and brackets reach higher and must not be cut off. The
                // outset would grow a fill or an outline too, so there the
                // inset has to leave the room.
                let above = if frame.fill.is_none() && frame.line.is_none() {
                    "outset: (top: 10mm), "
                } else {
                    ""
                };
                let block = |body: &str| {
                    format!(
                        "block(width: {}mm, height: {}mm, inset: {}mm, {above}fill: {fill}, stroke: {stroke}, clip: true, breakable: false, {body})",
                        num(w),
                        num(h),
                        num(inset)
                    )
                };
                let shown = match &frame.content {
                    FrameContent::Shape { shape } => {
                        let drawn = match shape {
                            Shape::Rectangle => format!(
                                "rect(width: {}mm, height: {}mm, fill: {fill}, stroke: {stroke})",
                                num(w),
                                num(h)
                            ),
                            Shape::RoundedRectangle => format!(
                                "rect(width: {}mm, height: {}mm, radius: {}mm, fill: {fill}, stroke: {stroke})",
                                num(w),
                                num(h),
                                num((w.min(h) * 0.15).min(6.0))
                            ),
                            Shape::Ellipse => format!(
                                "ellipse(width: {}mm, height: {}mm, fill: {fill}, stroke: {stroke})",
                                num(w),
                                num(h)
                            ),
                            Shape::Line => format!(
                                "line(start: (0mm, 0mm), end: ({}mm, {}mm), stroke: {})",
                                num(w),
                                num(h),
                                if stroke == "none" {
                                    "0.5pt".into()
                                } else {
                                    stroke
                                }
                            ),
                        };
                        format!("pdf.artifact(kind: \"other\", {drawn})")
                    }
                    FrameContent::Blocks { blocks: ids } => {
                        let (Some(first), Some(last)) = (ids.first(), ids.last()) else {
                            continue;
                        };
                        let range = at(first)..at(last).saturating_add(1);
                        if range.end > blocks.len() {
                            continue;
                        }
                        let chain = canvas.chain(frame);
                        // Pictures and charts size themselves to the frame.
                        self.text_mm = f64::from(text_width(&chain)) / TENTHS_PER_MM;
                        self.column_mm = self.text_mm;
                        let mut inner = String::new();
                        self.blocks(blocks, range, mp, &mut inner)?;
                        if chain.len() > 1 {
                            let text = LinkedText::new(linked.len(), &chain);
                            let _ = writeln!(out, "#let {} = [\n{inner}]", text.name);
                            let part = text.part(0, block);
                            linked.insert(frame.id.as_str(), text);
                            label = format!(" <dg-chain:{}>", frame.id);
                            part
                        } else {
                            block(&format!("[\n{inner}]"))
                        }
                    }
                    // Written after the frames before it, as `draw_plan` has it.
                    FrameContent::Linked { .. } => {
                        let (head, links) = canvas.head(frame);
                        let Some(text) = linked.get(head.id.as_str()) else {
                            continue;
                        };
                        text.part(links, block)
                    }
                };
                let _ = writeln!(
                    out,
                    "#place(top + left, dx: {}mm, dy: {}mm, {shown}){label}",
                    num(x),
                    num(y)
                );
            }
        }
        self.in_frame = false;
        Ok(())
    }

    /// The blocks of `range` in order; consecutive half-width charts sit
    /// side by side.
    fn blocks(
        &mut self,
        blocks: &[Block],
        range: Range<usize>,
        mp: &MasterPage,
        out: &mut String,
    ) -> Result<(), CompileError> {
        let cut_ok = self.cut_ok;
        for (markup, brk, at) in self.block_items(blocks, range, mp)? {
            let start = out.len();
            if let BlockContent::Contents { list, .. } = blocks[at].content {
                self.note_contents(list, start);
            }
            if !brk {
                out.push_str(&markup);
            } else if self.col_breaks {
                out.push_str("#colbreak()\n\n");
            }
            // Not in a box, which goes with the block above it.
            if !cut_ok || at == 0 || blocks[at].sidebar.is_some() {
                continue;
            }
            let cut = match &blocks[at].content {
                BlockContent::Heading { level, .. } if *level <= 2 => Some(Cut {
                    block: at,
                    at: start,
                    level: *level,
                    pagebreak: None,
                }),
                BlockContent::PageBreak if at + 1 < blocks.len() => {
                    markup.rfind("#pagebreak()").map(|pb| Cut {
                        block: at + 1,
                        at: out.len(),
                        level: 0,
                        pagebreak: Some(start + pb),
                    })
                }
                _ => None,
            };
            if let (Some(cut), Some(span)) = (cut, self.spans.last_mut()) {
                span.cuts.push(cut);
            }
        }
        Ok(())
    }

    /// The markup of each block of `range` in order, as `(markup,
    /// is-column-break, index)`, each but the first with the space before it;
    /// consecutive half-width charts sit side by side in one item. With
    /// page-map marks on, each item starts with `<dg-b>` and ends with
    /// `<dg-be>` marks for its blocks.
    fn block_items(
        &mut self,
        blocks: &[Block],
        range: Range<usize>,
        mp: &MasterPage,
    ) -> Result<Vec<(String, bool, usize)>, CompileError> {
        let mut items: Vec<(String, bool, usize)> = Vec::new();
        self.wrapping = false;
        let mut i = range.start;
        while i < range.end {
            if matches!(blocks[i].content, BlockContent::ColumnBreak) {
                if let Some((above, ..)) = items.last_mut() {
                    above.push_str(&self.break_sign(&blocks[i]));
                }
                items.push((String::new(), true, i));
                i += 1;
                continue;
            }
            if let (Some(run), Some(s)) = (self.sidebar_at(blocks, &range, i), &blocks[i].sidebar) {
                let (mut out, placed) = self.sidebar(blocks, &run, s, mp)?;
                if !(placed && run.beside) {
                    if i > range.start {
                        out.insert_str(0, &self.gap(blocks, i, false));
                    }
                    if self.wrapping && !placed {
                        out.insert_str(0, WRAP_END);
                    }
                    self.wrapping = placed;
                }
                items.push((out, false, i));
                i = run.blocks.end;
                continue;
            }
            let mut j = i + 1;
            let mut out = String::new();
            let wrap = self.wraps(&blocks[i], mp);
            // The box below it stands beside it.
            let beside = self.sidebar_beside(blocks, &range, i);
            self.wrapping |= beside;
            // Consecutive half-width charts sit side by side.
            if self.half_chart(&blocks[i], mp) {
                while j < range.end && self.half_chart(&blocks[j], mp) {
                    j += 1;
                }
                let mut cells = Vec::new();
                for b in &blocks[i..j] {
                    self.gone = b.is_gone();
                    cells.push(format!("[{}]", self.chart_figure(b, mp, "100%")?));
                }
                let _ = writeln!(
                    out,
                    "#grid(columns: (1fr, 1fr), gutter: 12pt, {})\n",
                    cells.join(", ")
                );
            } else {
                self.block(&blocks[i], mp, &mut out)?;
            }
            out = self.with_marks(&blocks[i..j], mp, out);
            if self.marks {
                let mut start = String::new();
                let mut end = String::new();
                for b in &blocks[i..j] {
                    let id = lit(b.id.as_str());
                    let _ = writeln!(start, "#metadata({id}) <dg-b>");
                    let _ = writeln!(end, "#metadata({id}) <dg-be>");
                }
                // The end marks go right after the block (before the blank
                // line), so they sit on the page where it ends.
                let body = out.trim_end_matches('\n');
                out = format!("{start}{body}\n{end}\n");
            }
            if let Some((side, width)) = wrap {
                out = wrapped(&out, side, width);
            }
            out = self.sidebar_text(i, out);
            if beside {
                out.insert_str(0, sidebars::SIDE_START);
            }
            if i > range.start {
                out.insert_str(0, &self.gap(blocks, i, false));
            }
            if self.wrapping && !blocks[i].content.is_text() {
                out.insert_str(0, WRAP_END);
                self.wrapping = false;
            }
            self.wrapping |= wrap.is_some();
            items.push((out, false, i));
            i = j;
        }
        Ok(items)
    }

    /// Whether `block` is a half-width chart that stands beside its like.
    fn half_chart(&self, block: &Block, mp: &MasterPage) -> bool {
        let half = matches!(
            block.content,
            BlockContent::Chart {
                width: ChartWidth::Half,
                ..
            }
        );
        half && self.wraps(block, mp).is_none()
    }

    /// The side a picture or chart with text beside it stands at, and its
    /// width in mm; `None` for what has none. Text goes around nothing in
    /// columns or in a frame.
    fn wraps(&self, block: &Block, mp: &MasterPage) -> Option<(Placement, f64)> {
        if self.col_breaks || self.in_frame {
            return None;
        }
        let width = match &block.content {
            BlockContent::Image { asset, .. } => {
                let bytes = self.input.assets.get(asset.as_str())?;
                self.picture_box(&block.content, bytes, mp)?.box_width
            }
            BlockContent::Chart {
                width: ChartWidth::Half,
                ..
            } => self.text_mm / 2.0,
            _ => return None,
        };
        let side = block.content.wrap_side(width, self.text_mm)?;
        Some((side, width))
    }

    fn anchor(&self, id: &BlockId) -> String {
        if self.labelled.contains(id.as_str()) {
            format!("#metadata(none) <{id}>\n")
        } else {
            String::new()
        }
    }

    /// `inner` in the block's language and direction, hyphenated and its
    /// lines numbered or not.
    fn wrap_lang(block: &Block, inner: &str) -> String {
        let mut set = String::new();
        if let Some(lang) = block.lang {
            let _ = writeln!(set, "#set text(lang: \"{}\")", lang_code(lang));
        }
        match block.dir {
            Direction::Auto => {}
            Direction::Ltr => set.push_str("#set text(dir: ltr)\n"),
            Direction::Rtl => set.push_str("#set text(dir: rtl)\n"),
        }
        if block.format.no_hyphenation {
            set.push_str("#set text(hyphenate: false)\n");
        }
        if block.format.no_line_numbers {
            set.push_str("#set par.line(numbering: none)\n");
        }
        if set.is_empty() {
            inner.to_string()
        } else {
            format!("#[\n{set}{inner}\n]")
        }
    }

    fn block(
        &mut self,
        block: &Block,
        mp: &MasterPage,
        out: &mut String,
    ) -> Result<(), CompileError> {
        if matches!(block.content, BlockContent::ColumnBreak) {
            if self.col_breaks {
                out.push_str("#colbreak()\n\n");
            }
            return Ok(());
        }
        let id = &block.id;
        self.gone = block.is_gone();
        self.style_text = block.style_text(&self.input.theme.styles).cloned();
        let typo = self.input.theme.typography.clone();
        let body = match &block.content {
            BlockContent::Paragraph {
                style,
                align,
                inlines,
            } => {
                self.slot = Slot::Body;
                self.tabbed = spacing::has_tab(inlines);
                self.decimal = self.tabbed
                    && block
                        .format
                        .tabs
                        .iter()
                        .any(|t| t.align == docugrid_ast::TabAlign::Decimal);
                self.drop = self.drop_letter(block);
                let inner = self.inlines(inlines, &block.id);
                let mut inner = match inner {
                    Ok(inner) => inner,
                    Err(e) => {
                        self.tabbed = false;
                        return Err(e);
                    }
                };
                inner.push_str(&self.empty_line(inlines, &block.id));
                inner.push_str(
                    &self.end_sign(block.track.inserted.as_ref(), block.track.deleted.as_ref()),
                );
                inner.push_str(&self.text_end(block));
                let inner = self.paragraph(block, *align, inner);
                self.tabbed = false;
                match style {
                    ParagraphStyle::Normal => inner,
                    ParagraphStyle::Callout => format!(
                        "#block(fill: {}, inset: 9pt, radius: 3pt, width: 100%)[{inner}]",
                        rgb(&typo.callout_fill)
                    ),
                    ParagraphStyle::Quote => format!("#quote(block: true)[{inner}]"),
                }
            }
            BlockContent::Heading {
                level,
                align,
                inlines,
            } => {
                self.slot = Slot::Body;
                self.in_heading = true;
                let inner = self.inlines(inlines, &block.id);
                self.in_heading = false;
                let mut inner = inner?;
                inner.push_str(&self.empty_line(inlines, &block.id));
                inner.push_str(
                    &self.end_sign(block.track.inserted.as_ref(), block.track.deleted.as_ref()),
                );
                let heading = format!(
                    "#heading(level: {}, {})[{inner}] <{id}>",
                    (*level).clamp(1, BlockContent::MAX_HEADING_LEVEL),
                    if self.gone { UNLISTED } else { "..dg-hx" }
                );
                let heading = self.heading_number(heading);
                let heading = self.line_spacing(block, heading);
                spacing::aligned_heading(*align, heading)
            }
            BlockContent::List {
                ordered,
                look,
                items,
            } => {
                self.list_end = self.text_end(block);
                let list = self.list(block, *ordered, look, items)?;
                self.line_spacing(block, list)
            }
            BlockContent::PageBreak => format!("{}#pagebreak()", self.break_sign(block)),
            BlockContent::ColumnBreak => String::new(),
            BlockContent::Bibliography { all } => self.bibliography(*all),
            BlockContent::Index => self.index(),
            BlockContent::Contents {
                list,
                title,
                levels,
            } => self.contents(*list, title.as_deref(), *levels),
            BlockContent::Equation { latex } => {
                let math = self.math(latex, &block.id)?;
                // The mark after it gives the equation's bottom on the
                // pages (Phase 10 part 5: a double-click there opens its
                // editor); it takes no room.
                format!(
                    "#math.equation(block: true, {}alt: {}, {math}) <{id}>\n#metadata({}) <dg-eq-end>",
                    if self.gone { "numbering: none, " } else { "" },
                    lit(&truncate(latex, 500)),
                    lit(id.as_str())
                )
            }
            BlockContent::Table {
                table,
                layout,
                lines,
                caption,
            } => self.table(table, (*layout, *lines), caption, block, mp)?,
            BlockContent::Chart { .. } | BlockContent::Image { .. }
                if self.wraps(block, mp).is_some() =>
            {
                self.figure(block, mp)?
            }
            BlockContent::Chart { width, place, .. } => {
                let fig = self.chart_figure(block, mp, "100%")?;
                if *width == ChartWidth::AutoLandscape
                    && mp.orientation == Orientation::Portrait
                    && !self.in_frame
                {
                    format!("#page(flipped: true)[{fig}]")
                } else {
                    placed(fig, *place)
                }
            }
            BlockContent::Image { place, .. } => placed(self.figure(block, mp)?, *place),
        };
        self.style_text = None;
        let anchor = if matches!(
            block.content,
            BlockContent::Heading { .. }
                | BlockContent::Equation { .. }
                | BlockContent::Table { .. }
                | BlockContent::Chart { .. }
                | BlockContent::Image { .. }
        ) {
            String::new()
        } else {
            self.anchor(id)
        };
        out.push_str(&anchor);
        out.push_str(&Self::flow(
            block,
            Self::wrap_lang(block, &self.indented(block, self.boxed(block, body))),
        ));
        out.push_str("\n\n");
        Ok(())
    }

    fn math(&mut self, latex: &str, id: &BlockId) -> Result<String, CompileError> {
        let data = self.input.data;
        let converted =
            crate::math::convert(latex, &|r| data.pill(r)).map_err(|e| CompileError::Math {
                block: id.to_string(),
                error: e.to_string(),
            })?;
        Ok(format!(
            "eval({}, mode: \"math\", scope: mitex-scope)",
            lit(&converted)
        ))
    }

    fn inlines(&mut self, inlines: &[Inline], id: &BlockId) -> Result<String, CompileError> {
        let mut s = String::new();
        for (n, i) in inlines.iter().enumerate() {
            self.inline_path.push(n);
            let from = s.len();
            match i {
                Inline::Text { text: t, marks } => {
                    s.push_str(&self.index_mark(inlines, n, id));
                    s.push_str(&self.marked_text(t, marks, id));
                }
                Inline::DataPill { reference, .. } => match self.data().pill(reference) {
                    Some(v) => {
                        let _ = write!(s, "#text(number-width: \"tabular\")[{}];", text(&v));
                    }
                    None => {
                        self.broken.insert(format!("data pill {reference}"));
                    }
                },
                Inline::Sparkline(sparkline) => s.push_str(&self.sparkline(sparkline)?),
                Inline::Citation(c) => {
                    // A missing source is listed as broken at the start.
                    if let Some(label) = self.cites.cite(c) {
                        s.push_str(&text(&label));
                    }
                }
                Inline::Math { latex, .. } => {
                    let m = self.math(latex, id)?;
                    let _ = write!(
                        s,
                        "#math.equation(block: false, alt: {}, {m});",
                        lit(&truncate(latex, 500))
                    );
                }
                Inline::CrossRef { target, .. } => match self.targets.get(target.as_str()) {
                    Some(Target::Numbered) => {
                        let _ = write!(s, "#dg-ref({});", lit(target.as_str()));
                    }
                    Some(Target::Text(t)) => {
                        let label = if t.is_empty() { "↗" } else { t.as_str() };
                        let _ = write!(s, "#dg-link({})[{}];", lit(target.as_str()), text(label));
                    }
                    // It was taken out along with what it refers to.
                    None if i.is_deleted() => s.push('↗'),
                    None if self.runs.is_some() => s.push_str(notes::MISSING_REFERENCE),
                    None => {
                        self.broken.insert(format!("#{target}"));
                    }
                },
                // Its text would take a number and room at the foot.
                Inline::Footnote { .. } if self.gone || i.is_deleted() => {
                    s.push_str(notes::NOTE_TAKEN_OUT);
                }
                Inline::Footnote {
                    inlines,
                    endnote: true,
                    ..
                } => s.push_str(&self.endnote(inlines, id)),
                Inline::Footnote { inlines, .. } => {
                    // A note looks as notes do, whatever style its number is in.
                    let style = self.style_text.take();
                    let inner = self.inlines(inlines, id);
                    self.style_text = style;
                    let inner = inner?;
                    let _ = write!(s, "#footnote[{inner}];");
                }
                Inline::LineBreak { .. } if self.tabbed => {
                    s.push_str(spacing::LINE_END_MARK);
                    s.push_str("#linebreak();");
                }
                Inline::LineBreak { .. } => s.push_str("#linebreak();"),
            }
            if !matches!(
                i,
                Inline::Text { .. } | Inline::Footnote { .. } | Inline::LineBreak { .. }
            ) && let Some(look) = self.style_text.clone()
            {
                let piece = s.split_off(from);
                s.push_str(&self.marked(piece, &look));
            }
            if i.is_changed() && !matches!(i, Inline::LineBreak { .. }) {
                let piece = s.split_off(from);
                s.push_str(&self.tracked(piece, i));
            }
            self.inline_path.pop();
        }
        Ok(s)
    }

    /// The name of the place where a term of the index is marked, when
    /// inline `n` starts one. It takes no room. A heading or a caption is
    /// found by its block's own label (see [`IndexPlace`]).
    fn index_mark(&self, inlines: &[Inline], n: usize, id: &BlockId) -> String {
        let item = match &self.slot {
            Slot::Body if !self.in_heading => Vec::new(),
            Slot::Item(path) => path.clone(),
            _ => return String::new(),
        };
        if self.index.is_none() || index_mark_at(inlines, n).is_none() {
            return String::new();
        }
        let place = IndexPlace {
            block: id.clone(),
            inline: Some((item, self.inline_path.clone())),
        };
        format!("#metadata(none)<{}>", place.label())
    }

    /// The index: one paragraph a term, the terms under it set in, with
    /// some room before each new first letter (Phase 11).
    fn index(&self) -> String {
        let items = self.index.as_deref().unwrap_or_default();
        if items.is_empty() {
            return format!("#emph[{}]", text(NO_TERMS));
        }
        let entry = |item: &IndexItem| {
            let mut s = text(&item.term);
            if !item.places.is_empty() {
                let ids: Vec<String> = item.places.iter().map(|p| lit(&p.label())).collect();
                let _ = write!(s, "#dg-ix({});", ids.join(", "));
            }
            s
        };
        let mut s = String::from(
            "#block[#set par(hanging-indent: 2em, first-line-indent: 0em, justify: false, spacing: 0.65em)\n",
        );
        let mut letter = None;
        for item in items {
            if letter.is_some() && letter != item.letter() {
                s.push_str("#v(0.5em)\n");
            }
            letter = item.letter();
            let _ = writeln!(s, "#par[{}]", entry(item));
            for sub in &item.subs {
                let _ = writeln!(s, "#pad(left: 1em, par[{}])", entry(sub));
            }
        }
        s.push(']');
        s
    }

    /// The reference list: one paragraph a work, with a hanging indent
    /// (Phase 11). Made by DocuGrid, never by Typst's `bibliography` (see
    /// `docugrid_ast::Citations`).
    fn bibliography(&self, all: bool) -> String {
        let entries = self.cites.entries(all);
        if entries.is_empty() {
            return format!("#emph[{}]", text(NO_SOURCES));
        }
        let mut s = String::from("#block[#set par(hanging-indent: 2em, first-line-indent: 0em)\n");
        for e in entries {
            let mut line = String::new();
            if let Some(n) = &e.number {
                let _ = write!(line, "{}#h(0.5em)", text(n));
            }
            for r in &e.runs {
                if r.italic {
                    let _ = write!(line, "#emph[{}]", text(&r.text));
                } else {
                    line.push_str(&text(&r.text));
                }
            }
            let _ = writeln!(s, "#par[{line}]");
        }
        s.push(']');
        s
    }

    /// A small chart in the line, standing on the baseline.
    fn sparkline(&mut self, sparkline: &Sparkline) -> Result<String, CompileError> {
        let Some(values) = self.data().series(&sparkline.reference) else {
            self.broken
                .insert(format!("sparkline {}", sparkline.reference));
            return Ok(String::new());
        };
        if values.is_empty() {
            return Ok(text("#REF!"));
        }
        let bad = |error| CompileError::Chart {
            chart: sparkline.reference.clone(),
            error,
        };
        let drawn = draw_sparkline(sparkline, &values).map_err(bad)?;
        // Named by what it shows, so the same one twice is one file.
        let path = format!("charts/s{:032x}.svg", hash128(&drawn.svg));
        self.files
            .entry(path.clone())
            .or_insert_with(|| drawn.svg.into_bytes());
        Ok(format!(
            "#box(image({}, height: {HEIGHT_EM}em, alt: {}));",
            lit(&path),
            lit(&drawn.alt)
        ))
    }

    /// The document's text `t`, `from` bytes into its inline, as markup
    /// (`#"t";`), recorded as a run of block `id` in the live compile.
    fn doc_text(&mut self, t: &str, from: usize, id: &BlockId) -> String {
        if self.tabbed && (t.contains('\t') || (self.decimal && t.contains('.'))) {
            return self.tabbed_text(t, from, id);
        }
        self.text_piece(t, from, id)
    }

    /// The text `t` of a paragraph with tab stops: in pieces, each tab
    /// ending its piece and followed by the room up to its stop, and with
    /// a decimal stop a mark before each `.` (see `spacing::TAB_FN`). In
    /// the live compile each piece is a run of its own.
    fn tabbed_text(&mut self, t: &str, from: usize, id: &BlockId) -> String {
        let mut out = String::new();
        let mut start = 0;
        for (i, c) in t.char_indices() {
            let (cut, mark) = match c {
                '\t' => (i + 1, spacing::TAB_MARK),
                '.' if self.decimal => (i, spacing::DECIMAL_MARK),
                _ => continue,
            };
            if cut > start {
                out.push_str(&self.text_piece(&t[start..cut], from + start, id));
            }
            out.push_str(mark);
            start = cut;
        }
        if start < t.len() {
            out.push_str(&self.text_piece(&t[start..], from + start, id));
        }
        out
    }

    /// The piece `t` of a text, `from` bytes into it, as markup.
    fn text_piece(&mut self, t: &str, from: usize, id: &BlockId) -> String {
        if self.small_caps {
            self.small_caps_piece(t, from, id)
        } else {
            self.run_piece(t, from, id)
        }
    }

    /// A piece of text as it is shown, as markup (`#"t";`), recorded as a
    /// run of block `id` in the live compile.
    fn run_piece(&mut self, t: &str, from: usize, id: &BlockId) -> String {
        let Some(runs) = self.runs.as_mut() else {
            return text(t);
        };
        let place = TextPlace {
            block: id.clone(),
            slot: self.slot.clone(),
            inlines: self.inline_path.clone(),
        };
        runs.push((place, t.len(), from));
        crate::textmap::marked_literal(runs.len() - 1, &lit(t))
    }

    /// A table cell's text as markup, recorded in the live compile as a
    /// run of the table block's cell (`row` 0 the header row), so a click
    /// on it finds the cell (Phase 10 part 1). The cell's text is Calc's,
    /// not the document's: it has one run, inline 0. An empty cell holds
    /// a no-break space (see `empty_line`), on the pages and in the PDF
    /// alike, so it can be clicked; its run has no length.
    /// Without a `place`, the cell is in no Calc table and has no run.
    fn cell_text(&mut self, t: &str, id: &BlockId, place: Option<(usize, usize)>) -> String {
        let shown = if t.is_empty() { EMPTY_LINE } else { t };
        let (Some(runs), Some((row, col))) = (self.runs.as_mut(), place) else {
            return text(shown);
        };
        runs.push((
            TextPlace {
                block: id.clone(),
                slot: Slot::Cell { row, col },
                inlines: vec![0],
            },
            t.len(),
            0,
        ));
        crate::textmap::marked_literal(runs.len() - 1, &lit(shown))
    }

    /// Phase 9 part 2 (list items too, part 3): a paragraph, heading or
    /// list item with no text, or whose last
    /// line is empty (it ends in a line break), would take no line on the
    /// page, so there would be nowhere to show the caret. A no-break space
    /// (invisible; a zero-width space leaves no glyph to put the caret by)
    /// gives that line its height, on the pages and in the PDF alike (the
    /// pages are laid out as the PDF is). In the live compile it is a run
    /// of no length at the place just past the last inline, so the caret
    /// can stand there.
    fn empty_line(&mut self, inlines: &[Inline], id: &BlockId) -> String {
        if !inlines
            .last()
            .is_none_or(|i| matches!(i, Inline::LineBreak { .. }))
        {
            return String::new();
        }
        let line = self.empty_line_text(inlines, id);
        // As tall as the words of its style would be.
        match self.style_text.as_ref().and_then(|t| t.size_half_pt) {
            Some(size) => format!("#text(size: {}pt)[{line}];", num(f64::from(size) / 2.0)),
            None => line,
        }
    }

    fn empty_line_text(&mut self, inlines: &[Inline], id: &BlockId) -> String {
        let Some(runs) = self.runs.as_mut() else {
            return text(EMPTY_LINE);
        };
        runs.push((
            TextPlace {
                block: id.clone(),
                slot: self.slot.clone(),
                inlines: vec![inlines.len()],
            },
            0,
            0,
        ));
        crate::textmap::marked_literal(runs.len() - 1, &lit(EMPTY_LINE))
    }

    /// The font list for `family`: it first, then the bundled families, so
    /// Bangla and Arabic letters it lacks come from Noto. `None`, with a
    /// warning, when the sandbox does not have it.
    fn font_list(&mut self, family: &str) -> Option<String> {
        if self.input.fonts.has(family) {
            let mut list = vec![lit(family)];
            let own = own_name(family);
            if self.input.fonts.has(&own) {
                list.push(lit(&own));
            }
            list.extend(FAMILIES.iter().filter(|f| **f != family).map(|f| lit(f)));
            return Some(format!("({},)", list.join(", ")));
        }
        let note = match self.input.fonts.missing.get(family) {
            Some(Missing::NoEmbedding) => {
                format!("font \"{family}\" does not allow putting it in a PDF; using Noto Sans")
            }
            _ => format!("font \"{family}\" is not installed on this PC; using Noto Sans"),
        };
        if !self.warnings.contains(&note) {
            self.warnings.push(note);
        }
        None
    }

    /// `heading` with its number in the look its paragraph style gives the
    /// words (which have it in their own marks).
    fn heading_number(&mut self, heading: String) -> String {
        let Some(style) = self.style_text.as_ref().map(lists::marker_look) else {
            return heading;
        };
        let args = self.text_args(&Marks {
            bold: false,
            italic: false,
            ..style
        });
        if args.is_empty() {
            return heading;
        }
        format!("#[#show heading: set text({args})\n{heading}]")
    }

    /// What a figure takes besides its own: its number and place in the
    /// lists.
    fn figure_args(&self) -> &'static str {
        if self.gone { UNLISTED } else { "..dg-fx" }
    }

    fn caption(&mut self, caption: &[Inline], id: &BlockId) -> Result<String, CompileError> {
        if caption.is_empty() {
            Ok("none".into())
        } else {
            self.slot = Slot::Caption;
            Ok(format!("[{}]", self.inlines(caption, id)?))
        }
    }

    /// A picture, or a chart as wide as its place, with its caption.
    fn figure(&mut self, block: &Block, mp: &MasterPage) -> Result<String, CompileError> {
        match &block.content {
            BlockContent::Image { .. } => self.image(block, mp),
            _ => self.chart_figure(block, mp, "100%"),
        }
    }

    fn chart_figure(
        &mut self,
        block: &Block,
        mp: &MasterPage,
        width: &str,
    ) -> Result<String, CompileError> {
        let BlockContent::Chart { chart, caption, .. } = &block.content else {
            return Ok(String::new());
        };
        let _ = mp;
        let charts = self.input.charts;
        let Some(spec) = charts.charts.get(chart) else {
            self.broken.insert(format!("chart {chart}"));
            return Ok(String::new());
        };
        let path = if let Some(p) = self.chart_files.get(chart) {
            p.clone()
        } else {
            let key = hash128(&("chart", serde_json::to_string(spec).unwrap_or_default()));
            let svg = self
                .figure_file(key, || {
                    let rendered =
                        docugrid_charts::render(spec).map_err(|e| CompileError::Chart {
                            chart: chart.clone(),
                            error: e.to_string(),
                        })?;
                    let bytes =
                        crate::outline::outline_text(rendered.svg.as_bytes()).map_err(|error| {
                            CompileError::Chart {
                                chart: chart.clone(),
                                error,
                            }
                        })?;
                    Ok(CachedFile {
                        name: String::new(),
                        bytes,
                    })
                })?
                .bytes;
            let path = format!("charts/c{}.svg", self.chart_files.len());
            self.files.insert(path.clone(), svg);
            self.chart_files.insert(chart.clone(), path.clone());
            path
        };
        let mut alt = plain(caption, self.data());
        if alt.is_empty() {
            alt = spec.title.clone().unwrap_or_default();
        }
        if alt.is_empty() {
            alt = format!("Chart {chart}");
        }
        let cap = self.caption(caption, &block.id)?;
        self.figures.push((Layer::Charts, block.id.to_string()));
        Ok(format!(
            "#figure(kind: image, {}, caption: {cap}, image({}, width: {width}, alt: {}{})) <{}>",
            self.figure_args(),
            lit(&path),
            lit(&alt),
            // In a frame too low for it a chart is smaller, not cut off.
            if self.in_frame {
                ", fit: \"contain\""
            } else {
                ""
            },
            block.id
        ))
    }

    /// Makes the file of a picture shown `shown` mm wide, and gives its
    /// path in the markup's files.
    fn picture_file(
        &mut self,
        asset: &str,
        bytes: &[u8],
        shown: f64,
        crop: Option<&docugrid_ast::Crop>,
    ) -> Result<String, CompileError> {
        let preset = self.input.preset;
        let crop = crop.map(|c| docugrid_media::Crop {
            left: c.left,
            top: c.top,
            right: c.right,
            bottom: c.bottom,
        });
        let key = hash128(&(
            "image",
            asset,
            shown.to_bits(),
            crop.map(|c| (c.left, c.top, c.right, c.bottom)),
            format!("{preset:?}"),
        ));
        let failed = |error: String| CompileError::Image {
            asset: asset.to_string(),
            error,
        };
        let CachedFile { name, bytes } = self.figure_file(key, || {
            let prepared = docugrid_media::prepare_for_export(bytes, shown, crop, preset)
                .map_err(|e| failed(e.to_string()))?;
            let bytes = if prepared.format == Format::Svg {
                crate::outline::outline_text(&prepared.bytes).map_err(failed)?
            } else {
                prepared.bytes
            };
            let name = docugrid_media::asset_name(&bytes, prepared.format);
            Ok(CachedFile { name, bytes })
        })?;
        let path = format!("assets/{name}");
        self.files.entry(path.clone()).or_insert(bytes);
        Ok(path)
    }

    /// The sizes a picture is shown at.
    fn picture_box(
        &self,
        content: &BlockContent,
        bytes: &[u8],
        mp: &MasterPage,
    ) -> Option<PictureBox> {
        let room = if self.in_frame {
            Room {
                width: self.column_mm,
                height: None,
            }
        } else {
            Room {
                width: mp.text_width_mm() / f64::from(mp.columns.max(1)),
                height: Some(mp.text_height_mm()),
            }
        };
        PictureBox::of(content, bytes, room)
    }

    fn image(&mut self, block: &Block, mp: &MasterPage) -> Result<String, CompileError> {
        let BlockContent::Image {
            asset,
            alt,
            crop,
            rotate,
            border,
            caption,
            ..
        } = &block.content
        else {
            return Ok(String::new());
        };
        let asset = asset.as_str();
        let assets = self.input.assets;
        let shown = assets
            .get(asset)
            .and_then(|bytes| Some((bytes, self.picture_box(&block.content, bytes, mp)?)));
        let Some((bytes, size)) = shown else {
            self.broken.insert(format!("image {asset}"));
            return Ok(String::new());
        };
        let path = self.picture_file(asset, bytes, size.width, crop.as_ref())?;
        let mut alt = alt.trim().to_string();
        if alt.is_empty() {
            alt = plain(caption, self.data());
        }
        if alt.is_empty() {
            alt = "Image".into();
        }
        let cap = self.caption(caption, &block.id)?;
        self.figures.push((Layer::Images, block.id.to_string()));
        let mut picture = format!(
            "image({}, width: {}mm, alt: {})",
            lit(&path),
            num(size.width),
            lit(&alt)
        );
        if let Some(line) = border {
            // The line's middle is on the picture's edge and it is over the
            // picture, as in Word; a block's own stroke would be under it.
            picture = format!(
                "pad({}mm, block({picture} + place(top + left, pdf.artifact(kind: \"other\", rect(width: {}mm, height: {}mm, stroke: {}mm + {})))))",
                num(size.border / 2.0),
                num(size.width),
                num(size.height),
                num(size.border),
                rgb(line.color.as_str())
            );
        }
        if *rotate != 0 {
            picture = format!("rotate({rotate}deg, reflow: true, {picture})");
        }
        Ok(format!(
            "#figure(kind: image, {}, caption: {cap}, {picture}) <{}>",
            self.figure_args(),
            block.id
        ))
    }
}

fn truncate(s: &str, chars: usize) -> String {
    s.chars().take(chars).collect()
}

/// Rough check whether a table is wider than the portrait text area: each
/// column needs its longest cell at about 0.55 em per character plus
/// padding. (The Word export uses the same rule.)
#[must_use]
pub fn needs_landscape(data: &crate::data::TableData, text_width_mm: f64, size_pt: f64) -> bool {
    let columns = &data.columns;
    if columns.len() >= LANDSCAPE_COLUMNS {
        return true;
    }
    let size = if columns.len() > 6 {
        size_pt * 0.85
    } else {
        size_pt
    };
    let char_mm = size * 0.55 * 0.3528;
    let mut total = 0.0;
    for (k, c) in columns.iter().enumerate() {
        let longest = data
            .rows
            .iter()
            .enumerate()
            .take(500)
            // A cell merged across has the room of all its columns.
            .filter(|(r, _)| data.merges.at(r + 1, k).cols == 1)
            .filter_map(|(_, r)| r.get(k))
            .map(|s| s.chars().count())
            .chain([c.header.chars().count()])
            .max()
            .unwrap_or(0)
            .min(40);
        total += longest as f64 * char_mm + 4.0;
    }
    total > text_width_mm
}
