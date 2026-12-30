//! Live layout for typing on the pages (Phase 7, the WYSIWYG editor).
//!
//! The export path ([`crate::run_job`]) builds a new world for every job,
//! so each layout starts from nothing. Typing on the laid-out pages needs a
//! new layout after every key, so [`LiveLayout`] keeps one world and one
//! laid-out document alive between edits:
//!
//! * [`LiveLayout::update`] puts the new markup in place of the old one.
//!   Only the part of the markup that changed is parsed again, and Typst's
//!   cache reuses the layout of everything the edit did not touch. It
//!   reports which pages came out different, so only those are drawn again.
//!   Each layout starts from what the one before found, so a key that moves
//!   no page number or heading is laid out in one pass (Phase 8 part 1).
//!   Each section's markup is a file of its own, so a key reads only its
//!   own section's markup again (Phase 8 part 2, `split.rs`), and each
//!   section is laid out as a piece of its own, so a key lays out again
//!   only its section's pages (part 3, `warm.rs`).
//! * [`LiveLayout::start_check`] lays the document out from nothing on a
//!   thread of its own when typing pauses, and [`LiveLayout::finish_check`]
//!   shows that layout if any page differs; [`trim_cache`]
//!   drops Typst's cache when the process nears its memory limit (part 4).
//! * [`LiveLayout::hit`] turns a click on a page into the text under it:
//!   the piece of markup the glyph came from and the place in its text
//!   where the caret goes.
//! * With the map of the document's text ([`crate::textmap`]),
//!   [`LiveLayout::caret_at`] turns a click into a place in the document
//!   (block, text and letter), [`LiveLayout::caret_box`] says where to draw
//!   the caret for a place, and [`LiveLayout::selection`] gives the boxes
//!   to shade for a selection, which may run over many pages.
//!
//! The world is the same sandbox as the export's ([`SandboxWorld`]), so a
//! live layout can see nothing the PDF can't. Like [`crate::run_job`], call
//! [`LiveLayout::update`] on a thread with a [`crate::job::STACK_SIZE`]
//! stack.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;
use std::sync::mpsc;

use typst::layout::{Dir, Frame, FrameItem, Point, Transform};
use typst::syntax::{LinkedNode, Span, SyntaxKind, ast};
use typst::utils::hash128;
use typst::{World as _, WorldExt as _};
use typst_layout::PagedDocument;

use crate::TypesetError;
use crate::job::Prepared;
use crate::textmap::{Caret, TextMap, TextPos};
use crate::world::{Cancel, SandboxWorld};

mod changes;
mod hidden;
mod keys;
mod split;
mod warm;
pub use changes::{ChangesAt, ChangesCall};
pub use hidden::{HiddenAt, HiddenCall, HiddenEnd, HiddenKind, HiddenMark};
pub use keys::{CaretMove, Moved};

/// How many layouts Typst's cache keeps entries for after they were last
/// used (the number `typst watch` uses). Older entries are dropped after
/// each update, so a long typing session does not keep growing.
const CACHE_AGE: usize = 10;

/// Selection boxes on one line closer than this (points) are joined.
const JOIN_GAP: f64 = 0.5;

/// A document kept laid out while it is edited.
pub struct LiveLayout {
    world: SandboxWorld,
    /// How the markup is split into files (one per section).
    parts: split::Parts,
    document: Option<PagedDocument>,
    /// Each piece (section) of the document as laid out, to tell which
    /// pieces a key laid out again.
    pieces: Vec<PagedDocument>,
    /// A hash of each page's content, to tell which pages an edit changed.
    page_hashes: Vec<u128>,
    /// Where the document's text lies in the markup laid out.
    text: TextMap,
    /// Which run each glyph belongs to; found on first use after each
    /// update (see [`LiveLayout::runs`]).
    runs: OnceCell<RunIndex>,
    /// The check from nothing running on a thread of its own, if any
    /// (see [`LiveLayout::start_check`]).
    check: Option<Check>,
}

/// A layout from nothing running on a thread of its own, over a copy of
/// the world as it was when the check started.
struct Check {
    cancel: Cancel,
    done: mpsc::Receiver<Result<warm::Warm, TypesetError>>,
}

/// How glyphs are told apart by run, for one layout.
#[derive(Debug, Default)]
struct RunIndex {
    /// The run of each text literal's span: a glyph carries its literal's
    /// span.
    spans: HashMap<Span, usize>,
    /// The pages (0-based, first and last) of each run's block, from the
    /// page-map marks. Text the PDF shows again elsewhere (a heading in
    /// the contents list, a caption in the list of figures) has the same
    /// span; only the copy on its block's pages counts. `None` for an
    /// endnote, which is printed once, on a page of its own.
    pages: Vec<Option<(usize, usize)>>,
    /// Each run's text, as the markup's literal holds it (for copying).
    values: Vec<Option<String>>,
}

impl RunIndex {
    /// The run of a glyph with `span` on `page`, if it is a run's own text
    /// there.
    fn run(&self, span: Span, page: usize) -> Option<usize> {
        let run = *self.spans.get(&span)?;
        match self.pages.get(run).copied().flatten() {
            Some((first, last)) if page < first || page > last => None,
            _ => Some(run),
        }
    }
}

fn compile_error(message: &str) -> TypesetError {
    TypesetError::Compile(vec![message.to_owned()])
}

/// Drops entries older than [`CACHE_AGE`] layouts from Typst's cache and
/// turns a failed layout into an error.
fn finish(
    result: Result<warm::Warm, Vec<typst::diag::SourceDiagnostic>>,
) -> Result<warm::Warm, TypesetError> {
    typst::comemo::evict(CACHE_AGE);
    result
        .map_err(|errs| TypesetError::Compile(errs.iter().map(|e| e.message.to_string()).collect()))
}

/// The memory limit for the kept layout (Phase 8 part 4): when the process
/// uses more than `limit` bytes now (`memory`, `None` when unknown), the
/// whole of Typst's cache is dropped, so a long typing session on a long
/// report can not grow until the render worker runs out of memory. The
/// laid-out document stays, so clicks and the next key still work; that
/// key lays every section out again and the cache fills from there.
/// Returns whether the cache was dropped.
pub fn trim_cache(memory: Option<u64>, limit: u64) -> bool {
    let over = memory.is_some_and(|m| m > limit);
    if over {
        typst::comemo::evict(0);
    }
    over
}

impl std::fmt::Debug for LiveLayout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LiveLayout")
            .field("world", &self.world)
            .field("pages", &self.page_hashes.len())
            .field("runs", &self.text.len())
            .finish_non_exhaustive()
    }
}

/// What one [`LiveLayout::update`] changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    /// Number of pages now.
    pub pages: usize,
    /// The pages (0-based) whose content differs from the layout before,
    /// in order. Pages added at the end count as changed; pages removed
    /// from the end are not listed (see `pages`).
    pub changed: Vec<usize>,
    /// Layout passes started from the layout before (usually 1 for a key);
    /// 0 when the document was laid out from nothing, as at first.
    pub passes: usize,
    /// Pieces (sections) laid out again; the others were taken as they
    /// were (Phase 8 part 3). A key usually lays out only its own section.
    pub pieces_laid_out: usize,
}

/// The text under a point on a page.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    /// Where the glyph's piece of text lies in the markup (for DocuGrid's
    /// markup, a string literal holding one run of the document's text).
    pub node: Range<usize>,
    /// Byte offset in that piece's text (the string's value, not its
    /// escaped markup) where the caret goes: before the glyph, or after it
    /// when the point is on its far half (the left half in right-to-left
    /// text).
    pub offset: usize,
    /// Distance in points from the point to the glyph's box; 0 when the
    /// point is on the glyph.
    pub distance: f64,
}

/// Where a click puts the caret in the document.
#[derive(Debug, Clone, PartialEq)]
pub struct CaretHit {
    /// The place in this layout (to order it against other places).
    pub pos: TextPos,
    /// The same place in terms of the document.
    pub caret: Caret,
    /// Distance in points from the click to the nearest letter of the
    /// document's text; 0 on a letter.
    pub distance: f64,
    /// Where to draw the caret: by the side of the letter clicked. `None`
    /// on an empty line, where [`LiveLayout::caret_box`] places it.
    pub at: Option<CaretBox>,
}

/// Where to draw the caret: a line on page `page` at `x`, from `top` to
/// `bottom` (points from the page's top left).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CaretBox {
    pub page: usize,
    pub x: f64,
    pub top: f64,
    pub bottom: f64,
}

/// A part of page `page` (points from its top left): what one of several
/// linked frames shows of their text (Phase 15). With no `bottom` it reaches
/// down past the page's foot, where text goes that has no room.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct LiveArea {
    pub page: usize,
    pub left: f64,
    pub right: f64,
    pub top: f64,
    #[serde(default)]
    pub bottom: Option<f64>,
}

impl LiveArea {
    /// Whether the middle of what is drawn from `left` to `right` and from
    /// `top` to `bottom` on page `page` is in the area.
    fn holds(&self, page: usize, (left, right): (f64, f64), (top, bottom): (f64, f64)) -> bool {
        let (x, y) = (f64::midpoint(left, right), f64::midpoint(top, bottom));
        page == self.page
            && (self.left..=self.right).contains(&x)
            && y >= self.top
            && self.bottom.is_none_or(|end| y <= end)
    }
}

/// One box to shade for a selection, on page `page` (points from the
/// page's top left).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SelectionBox {
    pub page: usize,
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// A box of one of the stretches of text marked on the pages (Phase 11:
/// what a search found).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MarkBox {
    /// Which stretch, as numbered in the call.
    pub mark: usize,
    /// Its page (0-based) and place on it, as in [`SelectionBox`].
    pub at: SelectionBox,
}

/// A picture or chart laid out on a page (Phase 10 part 4): the block it
/// belongs to and its box, in points from the page's top left (the drawing
/// alone, not its caption).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FigureBox {
    pub block: String,
    pub page: usize,
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    /// A display equation (Phase 10 part 5), not a picture: it is not
    /// selected or resized, a double-click opens its editor. Its box runs
    /// from the column's left edge (`left` = `right`: the page editor knows
    /// the column's width) and from its top to the mark after it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub equation: bool,
    /// The width and height of a turned picture before it is turned, in
    /// points (Phase 14); its box is what it takes up turned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<[f64; 2]>,
}

/// Where a block is on one page.
struct BlockBox {
    at: FigureBox,
    /// The box of its picture, chart or equation, not of its text.
    picture: bool,
}

impl LiveLayout {
    /// A live layout for a compiled document. Long reports are laid out
    /// whole here (the piece-by-piece plan of [`crate::chunks`] is for
    /// exports), and nothing is laid out until the first
    /// [`LiveLayout::update`].
    #[must_use]
    pub fn new(prepared: Prepared) -> Self {
        let Prepared {
            markup,
            files,
            fonts,
            ..
        } = prepared;
        Self {
            world: SandboxWorld::for_document(markup, files, fonts, Cancel::default()),
            parts: split::Parts::default(),
            document: None,
            pieces: Vec::new(),
            page_hashes: Vec::new(),
            text: TextMap::default(),
            runs: OnceCell::new(),
            check: None,
        }
    }

    /// Stops the check under way, if any.
    pub fn stop_check(&mut self) {
        if let Some(check) = self.check.take() {
            check.cancel.cancel();
        }
    }

    /// Lays the document out again with `markup` in place of the markup
    /// before, and `text` (the map from the same compile, see
    /// [`crate::prepare_live`]) in place of its map. The layout and map
    /// before stay in place when the new markup does not compile. The
    /// layout starts from what the layout before found (page numbers,
    /// counters), so a key usually takes one pass instead of three (see
    /// `warm.rs`). Each section of the markup (where `text` says they
    /// start) goes in a file of its own, so only the sections that changed
    /// are read again (see `split.rs`).
    ///
    /// # Errors
    /// [`TypesetError::Compile`] when the markup does not compile.
    pub fn update(&mut self, markup: &str, text: TextMap) -> Result<Update, TypesetError> {
        // A check started on the markup before is out of date.
        self.stop_check();
        let files = split::split(markup, text.section_starts());
        self.world.edit_parts(
            &files.main,
            files.parts.iter().map(|(p, m)| (p.as_str(), m.as_str())),
        );
        self.parts = files.map;
        let before = self.document.as_ref().map(|d| (d, self.pieces.as_slice()));
        let result = warm::compile(&self.world, self.parts.roots(), before);
        let warm = finish(result)?;
        self.text = text;
        Ok(self.put(warm, true))
    }

    /// Lays the document out again from nothing, as the first layout was,
    /// and puts that layout in place of the one shown when any page
    /// differs (Phase 8 part 4): [`LiveLayout::start_check`], then waits
    /// for [`LiveLayout::finish_check`].
    ///
    /// # Errors
    /// As [`LiveLayout::start_check`] and [`LiveLayout::finish_check`].
    pub fn recheck(&mut self) -> Result<Update, TypesetError> {
        self.start_check()?;
        self.finish_check(true)
            .unwrap_or_else(|| Err(compile_error("the check did not run")))
    }

    /// Starts laying the document out from nothing on a thread of its own,
    /// over a copy of the markup as it is now, unless a check is running
    /// already (Phase 8 part 4). Each key's layout starts from the one
    /// before (see `warm.rs`), so the app starts a check when typing
    /// pauses: it makes sure the pages shown are the ones the markup gives
    /// from nothing. The check never holds up a key or a click: an
    /// [`LiveLayout::update`] stops a check that is running and drops it.
    /// Typst's cache keeps whatever the keys laid out that still holds.
    ///
    /// # Errors
    /// [`TypesetError::Compile`] when nothing is laid out yet.
    pub fn start_check(&mut self) -> Result<(), TypesetError> {
        if self.document.is_none() {
            return Err(compile_error(crate::livehost::NOT_LAID_OUT));
        }
        if self.check.is_some() {
            return Ok(());
        }
        let cancel = Cancel::default();
        let world = self.world.snapshot(cancel.clone());
        let roots = self.parts.roots().to_vec();
        let (tx, done) = mpsc::channel();
        std::thread::Builder::new()
            .name("docugrid-live-check".into())
            .stack_size(crate::job::STACK_SIZE)
            .spawn(move || {
                let result = warm::compile(&world, &roots, None).map_err(|errs| {
                    TypesetError::Compile(errs.iter().map(|e| e.message.to_string()).collect())
                });
                let _ = tx.send(result);
            })
            .map_err(|e| compile_error(&e.to_string()))?;
        self.check = Some(Check { cancel, done });
        Ok(())
    }

    /// The end of the check [`LiveLayout::start_check`] started: `None`
    /// while it runs (or when none was started), waiting for it first when
    /// `wait`. When it ended, its layout takes the place of the one shown
    /// if any page differs; `changed` is empty when the layout shown was
    /// right.
    ///
    /// # Errors
    /// [`TypesetError::Compile`] when the markup did not compile (the
    /// layout shown stays).
    pub fn finish_check(&mut self, wait: bool) -> Option<Result<Update, TypesetError>> {
        let check = self.check.take()?;
        let result = if wait {
            check.done.recv().map_err(|_| ())
        } else {
            match check.done.try_recv() {
                Ok(r) => Ok(r),
                Err(mpsc::TryRecvError::Empty) => {
                    self.check = Some(check);
                    return None;
                }
                Err(mpsc::TryRecvError::Disconnected) => Err(()),
            }
        };
        let Ok(result) = result else {
            return Some(Err(compile_error("the check stopped unexpectedly")));
        };
        typst::comemo::evict(CACHE_AGE);
        Some(result.map(|warm| {
            let differs = warm.document.pages().len() != self.page_hashes.len()
                || warm
                    .document
                    .pages()
                    .iter()
                    .zip(&self.page_hashes)
                    .any(|(p, h)| hash128(&p.frame) != *h);
            self.put(warm, differs)
        }))
    }

    /// Shows `warm` when `swap`, and says what changed against the layout
    /// shown before.
    fn put(&mut self, warm: warm::Warm, swap: bool) -> Update {
        let pieces_laid_out = warm.new_pieces(&self.pieces);
        let passes = warm.passes;
        if !swap {
            return Update {
                pages: self.page_hashes.len(),
                changed: Vec::new(),
                passes,
                pieces_laid_out,
            };
        }
        let warm::Warm {
            document, pieces, ..
        } = warm;
        let hashes: Vec<u128> = document.pages().iter().map(|p| hash128(&p.frame)).collect();
        let changed = hashes
            .iter()
            .enumerate()
            .filter(|(i, h)| self.page_hashes.get(*i) != Some(*h))
            .map(|(i, _)| i)
            .collect();
        self.page_hashes = hashes;
        self.document = Some(document);
        self.pieces = pieces;
        self.runs = OnceCell::new();
        Update {
            pages: self.page_hashes.len(),
            changed,
            passes,
            pieces_laid_out,
        }
    }

    /// The document as last laid out, if any update succeeded.
    #[must_use]
    pub fn document(&self) -> Option<&PagedDocument> {
        self.document.as_ref()
    }

    /// Each page's width and height in points, in page order.
    #[must_use]
    pub fn page_sizes(&self) -> Vec<(f64, f64)> {
        self.document.as_ref().map_or_else(Vec::new, |d| {
            d.pages()
                .iter()
                .map(|p| (p.frame.width().to_pt(), p.frame.height().to_pt()))
                .collect()
        })
    }

    /// The page each section starts on.
    #[must_use]
    pub fn section_places(&self) -> Vec<crate::PagePlace> {
        self.document
            .as_ref()
            .map_or_else(Vec::new, crate::section_places)
    }

    /// The map of the document's text for the layout shown.
    #[must_use]
    pub fn text_map(&self) -> &TextMap {
        &self.text
    }

    /// One page (0-based) as a standalone SVG image, as the preview draws
    /// it.
    #[must_use]
    pub fn page_svg(&self, page: usize) -> Option<String> {
        let page = self.document.as_ref()?.pages().get(page)?;
        Some(typst_svg::svg(page, &typst_svg::SvgOptions::default()))
    }

    /// The pictures and charts on page `page` (0-based), in the page's
    /// order. A drawing belongs to the figure whose markup holds it
    /// (`#figure(..image(..)) <block-id>`); drawings of anything else (a
    /// cover logo of the theme) are left out.
    #[must_use]
    pub fn figures(&self, page: usize) -> Vec<FigureBox> {
        let Some(frame) = self.document.as_ref().and_then(|d| d.pages().get(page)) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for_each_image(
            &frame.frame,
            Transform::identity(),
            &mut |span, (l, t, r, b), own| {
                if let Some(block) = self.figure_of(span) {
                    out.push(FigureBox {
                        block,
                        page,
                        left: l,
                        top: t,
                        right: r,
                        bottom: b,
                        equation: false,
                        own,
                    });
                }
            },
        );
        out.extend(self.equations(page));
        out
    }

    /// Where these blocks are, in their order: the box of a block's picture,
    /// chart or equation, else of its text on the first page it is on. One
    /// that is not laid out has no box.
    #[must_use]
    pub fn block_boxes(&self, blocks: &[docugrid_ast::BlockId]) -> Vec<FigureBox> {
        self.block_boxes_in(blocks, None)
    }

    /// As [`LiveLayout::block_boxes`], of what is in `area` alone.
    #[must_use]
    pub fn block_boxes_in(
        &self,
        blocks: &[docugrid_ast::BlockId],
        area: Option<LiveArea>,
    ) -> Vec<FigureBox> {
        let pages = match area {
            Some(area) => area.page..area.page.saturating_add(1),
            None => 0..self.document.as_ref().map_or(0, |d| d.pages().len()),
        };
        let wanted = blocks.iter().map(docugrid_ast::BlockId::as_str).collect();
        let boxes: Vec<_> = pages
            .map(|page| self.boxes_on(page, &wanted, area))
            .collect();
        let found = |id: &docugrid_ast::BlockId| {
            let mut on_pages = boxes.iter().filter_map(|on| on.get(id.as_str()));
            let first = on_pages.next()?;
            // A picture's caption can be on the page before it.
            let picture = on_pages.find(|b| b.picture).filter(|_| !first.picture);
            Some(picture.unwrap_or(first).at.clone())
        };
        blocks.iter().filter_map(found).collect()
    }

    /// The boxes on page `page` (0-based) of those of `wanted` that are on
    /// it (and in `area`): of a block's picture, chart or equation, else of
    /// its text there.
    fn boxes_on<'a>(
        &self,
        page: usize,
        wanted: &BTreeSet<&'a str>,
        area: Option<LiveArea>,
    ) -> BTreeMap<&'a str, BlockBox> {
        let inside = |across, down| area.is_none_or(|a| a.holds(page, across, down));
        let mut boxes: BTreeMap<&str, BlockBox> = BTreeMap::new();
        let Some(p) = self.document.as_ref().and_then(|d| d.pages().get(page)) else {
            return boxes;
        };
        if wanted.is_empty() {
            return boxes;
        }
        for at in self.figures(page) {
            if !inside((at.left, at.right), (at.top, at.bottom)) {
                continue;
            }
            if let Some(id) = wanted.get(at.block.as_str()) {
                boxes.entry(id).or_insert(BlockBox { at, picture: true });
            }
        }
        let runs = self.runs();
        for_each_glyph(&p.frame, Transform::identity(), &mut |g| {
            if !inside((g.left, g.right), (g.top, g.bottom)) {
                return;
            }
            let block = runs.run(g.span, page).and_then(|run| self.text.block(run));
            let Some(id) = block.and_then(|b| wanted.get(b.as_str())) else {
                return;
            };
            let b = boxes.entry(id).or_insert_with(|| BlockBox {
                at: FigureBox {
                    block: (*id).to_owned(),
                    page,
                    left: g.left,
                    top: g.top,
                    right: g.right,
                    bottom: g.bottom,
                    equation: false,
                    own: None,
                },
                picture: false,
            });
            if !b.picture {
                b.at.left = b.at.left.min(g.left);
                b.at.top = b.at.top.min(g.top);
                b.at.right = b.at.right.max(g.right);
                b.at.bottom = b.at.bottom.max(g.bottom);
            }
        });
        boxes
    }

    /// The display equations on page `page` (0-based): each one's top from
    /// its own label, its bottom from the `<dg-eq-end>` mark the compiler
    /// puts after it (Phase 10 part 5).
    fn equations(&self, page: usize) -> Vec<FigureBox> {
        use typst::foundations::{Label, Selector, Value};
        use typst::utils::PicoStr;
        let Some(doc) = self.document.as_ref() else {
            return Vec::new();
        };
        let intro = doc.introspector();
        let Some(end) = Label::new(PicoStr::intern("dg-eq-end")) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for mark in intro.elements().query(&Selector::Label(end)) {
            let Ok(Value::Str(id)) = mark.get_by_name("value") else {
                continue;
            };
            let Some(label) = Label::new(PicoStr::intern(id.as_str())) else {
                continue;
            };
            let Some(eq) = intro
                .elements()
                .query_label(label)
                .ok()
                .and_then(|c| c.location())
            else {
                continue;
            };
            let (Some(top), Some(bottom)) = (
                intro.position(eq),
                mark.location().and_then(|l| intro.position(l)),
            ) else {
                continue;
            };
            if top.page.get() != page + 1 || bottom.page != top.page {
                continue;
            }
            out.push(FigureBox {
                block: id.to_string(),
                page,
                left: top.point.x.to_pt(),
                top: top.point.y.to_pt(),
                right: top.point.x.to_pt(),
                bottom: bottom.point.y.to_pt(),
                equation: true,
                own: None,
            });
        }
        out
    }

    /// The block id of the figure whose markup holds the drawing at `span`:
    /// the label right after the `#figure(..)` call around it.
    fn figure_of(&self, span: Span) -> Option<String> {
        let source = self.world.source(span.id()?).ok()?;
        let mut node = source.find(span)?;
        loop {
            if node.kind() == SyntaxKind::FuncCall
                && node
                    .children()
                    .next()
                    .is_some_and(|callee| callee.get().leaf_text() == "figure")
            {
                let mut next = node.next_sibling();
                while let Some(n) = next {
                    match n.kind() {
                        SyntaxKind::Label => {
                            let label = n.get().leaf_text();
                            return Some(
                                label.trim_start_matches('<').trim_end_matches('>').into(),
                            );
                        }
                        SyntaxKind::Space => next = n.next_sibling(),
                        _ => return None,
                    }
                }
                return None;
            }
            node = node.parent()?.clone();
        }
    }

    /// The text nearest to the point (`x`, `y`), in points from the top
    /// left of page `page` (0-based). `None` when the page has no text of
    /// the markup on it.
    #[must_use]
    pub fn hit(&self, page: usize, x: f64, y: f64) -> Option<Hit> {
        let (node, offset, distance, _) = self.nearest(page, x, y, |g| {
            self.parts
                .markup_range(g.span.id()?, self.world.range(g.span)?)
        })?;
        Some(Hit {
            node,
            offset,
            distance,
        })
    }

    /// Where a click at (`x`, `y`) on page `page` puts the caret: by the
    /// nearest letter of the document's own text (not page numbers,
    /// headers, list numbers or table figures). `None` when the page has
    /// none.
    #[must_use]
    pub fn caret_at(&self, page: usize, x: f64, y: f64) -> Option<CaretHit> {
        self.caret_in(page, x, y, &[], None)
    }

    /// As [`LiveLayout::caret_at`], by the text of `blocks` alone: a click in
    /// a frame of a free-layout page stays in that frame (Phase 14). With no
    /// blocks, all the page's text counts; with an `area`, only what is in it:
    /// linked frames show parts of the same blocks (Phase 15).
    #[must_use]
    pub fn caret_in(
        &self,
        page: usize,
        x: f64,
        y: f64,
        blocks: &[docugrid_ast::BlockId],
        area: Option<LiveArea>,
    ) -> Option<CaretHit> {
        let runs = self.runs();
        let (run, offset, distance, glyph) = self.nearest(page, x, y, |g| {
            if area.is_some_and(|a| !a.holds(page, (g.left, g.right), (g.top, g.bottom))) {
                return None;
            }
            let run = runs.run(g.span, page)?;
            (blocks.is_empty() || blocks.contains(self.text.block(run)?)).then_some(run)
        })?;
        let len = self.text.run_len(run)?;
        let pos = TextPos {
            run,
            offset: offset.min(len),
        };
        // The caret goes by the side of the letter clicked: where the
        // directions change (an English word in Arabic text) the same
        // place in the text has another edge too (Phase 9 part 5).
        let at = (offset <= len && len > 0).then(|| self.letter_edge(page, run, &glyph));
        Some(CaretHit {
            pos,
            caret: self.text.caret(pos)?,
            distance,
            at,
        })
    }

    /// The caret's box at the start (or, when `glyph.after`, the end)
    /// edge of the letter `glyph` belongs to, on its line: the outer edge
    /// of all the glyphs a font draws for that letter.
    fn letter_edge(&self, page: usize, run: usize, glyph: &NearGlyph) -> CaretBox {
        let runs = self.runs();
        let mut edge: Option<CaretBox> = None;
        if let Some(p) = self.document.as_ref().and_then(|d| d.pages().get(page)) {
            for_each_glyph(&p.frame, Transform::identity(), &mut |g| {
                if g.at != glyph.at
                    || (g.top - glyph.top).abs() >= 0.01
                    || runs.run(g.span, page) != Some(run)
                {
                    return;
                }
                let x = if glyph.after == g.rtl {
                    g.left
                } else {
                    g.right
                };
                keep_edge(&mut edge, page, x, &g, glyph.after == g.rtl);
            });
        }
        edge.unwrap_or(CaretBox {
            page,
            x: glyph.x,
            top: glyph.top,
            bottom: glyph.bottom,
        })
    }

    /// Where to draw the caret for `pos`. `None` when that text is not on
    /// any page (an empty run, or text the layout hides).
    #[must_use]
    pub fn caret_box(&self, pos: TextPos) -> Option<CaretBox> {
        let document = self.document.as_ref()?;
        let runs = self.runs();
        let first = runs
            .pages
            .get(pos.run)
            .copied()
            .flatten()
            .map_or(0, |p| p.0);
        // The caret sits before the letter starting at the offset or,
        // failing that, after the letter ending there (end of a line or of
        // the text). A cluster of several glyphs (joined letters) is one
        // letter: its outer edge counts. An offset inside such a letter
        // (undo can leave the text's caret there) is drawn after the
        // letter, where the next key typed joins it (Phase 9 part 4).
        // Where the letters on either side run in different directions
        // (an Arabic word in English text), the two edges are apart on the
        // page: the caret is drawn by the letter before, where the next
        // letter typed in its script goes (Phase 9 part 5). After a space
        // the next word starts: it is drawn by the letter after.
        let mut before: Option<CaretBox> = None;
        let mut after: Option<CaretBox> = None;
        let mut inside: Option<CaretBox> = None;
        let (mut before_rtl, mut after_rtl) = (None, None);
        for (page, p) in document.pages().iter().enumerate().skip(first) {
            for_each_glyph(&p.frame, Transform::identity(), &mut |g| {
                if runs.run(g.span, page) != Some(pos.run) {
                    return;
                }
                if g.at == pos.offset {
                    let x = if g.rtl { g.right } else { g.left };
                    keep_edge(&mut before, page, x, &g, !g.rtl);
                    before_rtl.get_or_insert(g.rtl);
                } else if g.at + g.len == pos.offset {
                    let x = if g.rtl { g.left } else { g.right };
                    keep_edge(&mut after, page, x, &g, g.rtl);
                    after_rtl.get_or_insert(g.rtl);
                } else if g.at < pos.offset && pos.offset < g.at + g.len {
                    let x = if g.rtl { g.left } else { g.right };
                    keep_edge(&mut inside, page, x, &g, g.rtl);
                }
            });
            if before.is_some() {
                break;
            }
        }
        let after_space = runs
            .values
            .get(pos.run)
            .and_then(Option::as_deref)
            .and_then(|v| v.get(..pos.offset))
            .and_then(|head| head.chars().next_back())
            .is_some_and(char::is_whitespace);
        match (before_rtl, after_rtl) {
            (Some(b), Some(a)) if a != b && !after_space => after.or(before),
            _ => before.or(after).or(inside),
        }
    }

    /// The boxes to shade for the text between `a` and `b` (in either
    /// order), on every page it runs over, in page and line order. Boxes
    /// next to each other on a line are joined.
    #[must_use]
    pub fn selection(&self, a: TextPos, b: TextPos) -> Vec<SelectionBox> {
        let (from, to) = if a <= b { (a, b) } else { (b, a) };
        let Some(document) = self.document.as_ref() else {
            return Vec::new();
        };
        if from == to {
            return Vec::new();
        }
        let runs = self.runs();
        let mut boxes = Vec::new();
        for (page, p) in document.pages().iter().enumerate() {
            let mut on_page = Vec::new();
            for_each_glyph(&p.frame, Transform::identity(), &mut |g| {
                let Some(run) = runs.run(g.span, page) else {
                    return;
                };
                let at = TextPos { run, offset: g.at };
                if from <= at && at < to {
                    on_page.push(SelectionBox {
                        page,
                        left: g.left,
                        top: g.top,
                        right: g.right,
                        bottom: g.bottom,
                    });
                }
            });
            boxes.extend(join_boxes(on_page));
        }
        boxes
    }

    /// The boxes of many stretches of the document's text at once (Phase
    /// 11: every match of a search), each numbered, in page order. The
    /// stretches must not overlap; one that is not laid out has no box.
    #[must_use]
    pub fn marks(&self, places: &[(usize, Caret, Caret)]) -> Vec<MarkBox> {
        let Some(document) = self.document.as_ref() else {
            return Vec::new();
        };
        let stretches = self.text.stretches(places);
        if stretches.is_empty() {
            return Vec::new();
        }
        let runs = self.runs();
        // Only the pages that a marked block is on.
        let mut marked = vec![false; document.pages().len()];
        for (from, to, _) in &stretches {
            for run in from.run..=to.run {
                // Text whose pages aren't known is looked for on all.
                let (first, last) = runs
                    .pages
                    .get(run)
                    .copied()
                    .flatten()
                    .unwrap_or((0, usize::MAX));
                for on in marked.iter_mut().take(last.saturating_add(1)).skip(first) {
                    *on = true;
                }
            }
        }
        let mut out = Vec::new();
        for (page, p) in document.pages().iter().enumerate() {
            if !marked[page] {
                continue;
            }
            let mut on_page: BTreeMap<usize, Vec<SelectionBox>> = BTreeMap::new();
            for_each_glyph(&p.frame, Transform::identity(), &mut |g| {
                let Some(run) = runs.run(g.span, page) else {
                    return;
                };
                let at = TextPos { run, offset: g.at };
                let after = stretches.partition_point(|s| s.0 <= at);
                let Some((_, to, mark)) = after.checked_sub(1).map(|i| stretches[i]) else {
                    return;
                };
                if at < to {
                    on_page.entry(mark).or_default().push(SelectionBox {
                        page,
                        left: g.left,
                        top: g.top,
                        right: g.right,
                        bottom: g.bottom,
                    });
                }
            });
            for (mark, boxes) in on_page {
                out.extend(join_boxes(boxes).into_iter().map(|at| MarkBox { mark, at }));
            }
        }
        out
    }

    /// The ids of the blocks with text on `pages` (0-based), in reading
    /// order.
    #[must_use]
    pub fn blocks_on(&self, pages: &[usize]) -> Vec<String> {
        if self.document.is_none() {
            return Vec::new();
        }
        let mut out: Vec<String> = Vec::new();
        for (run, on) in self.runs().pages.iter().enumerate() {
            let Some((first, last)) = on else { continue };
            if !pages.iter().any(|p| (first..=last).contains(&p)) {
                continue;
            }
            if let Some(id) = self.text.block(run)
                && out.last().map(String::as_str) != Some(id.as_str())
            {
                out.push(id.as_str().to_owned());
            }
        }
        out
    }

    /// How glyphs are told apart by run, for the layout shown.
    fn runs(&self) -> &RunIndex {
        self.runs.get_or_init(|| {
            let mut index = RunIndex::default();
            let starts: Vec<usize> = self.text.starts().collect();
            index.values = vec![None; starts.len()];
            // Each file holds the runs that start in its stretch of the
            // markup; their places in the file are shifted by its start.
            for (id, stretch, header) in self.parts.files() {
                let Ok(source) = self.world.source(id) else {
                    continue;
                };
                let first = starts.partition_point(|&s| s < stretch.start);
                let last = starts.partition_point(|&s| s < stretch.end);
                let local: Vec<usize> = starts[first..last]
                    .iter()
                    .map(|&s| s - stretch.start + header)
                    .collect();
                let mut found = Found {
                    first,
                    next: 0,
                    index: &mut index,
                };
                find_literals(&LinkedNode::new(source.root()), &local, &mut found);
            }
            // An empty line's run holds a no-break space that is not the
            // document's text (see `Ctx::empty_line`): it has no length.
            for (run, value) in index.values.iter_mut().enumerate() {
                if let (Some(value), Some(len)) = (value.as_mut(), self.text.run_len(run))
                    && value.len() > len
                {
                    value.truncate(len);
                }
            }
            if let Some(document) = &self.document {
                let blocks: HashMap<String, (usize, usize)> = crate::read_page_map(document)
                    .blocks
                    .into_iter()
                    .map(|b| (b.id, (b.page.saturating_sub(1), b.end.saturating_sub(1))))
                    .collect();
                index.pages = (0..self.text.len())
                    .map(|run| {
                        if self.text.in_endnotes(run) {
                            return None;
                        }
                        blocks.get(self.text.block(run)?.as_str()).copied()
                    })
                    .collect();
            }
            index
        })
    }

    /// The glyph nearest to (`x`, `y`) on page `page` among those `accept`
    /// gives a value for, with that value, the caret's byte offset in the
    /// glyph's text and the distance to the glyph.
    fn nearest<R>(
        &self,
        page: usize,
        x: f64,
        y: f64,
        mut accept: impl FnMut(&PlacedGlyph) -> Option<R>,
    ) -> Option<(R, usize, f64, NearGlyph)> {
        let frame = &self.document.as_ref()?.pages().get(page)?.frame;
        // The nearest line first, then the nearest letter on it: a click
        // past the end of a short line (or on an empty one) stays on that
        // line (Phase 9 part 2). A large first letter reaches over the line
        // below it: of two letters clicked at once, the smaller counts.
        let mut best: Option<(R, usize, f64, NearGlyph)> = None;
        for_each_glyph(frame, Transform::identity(), &mut |g| {
            let dx = axis_distance(x, g.left, g.right);
            let dy = axis_distance(y, g.top, g.bottom);
            let rank = (dy, dx, g.bottom - g.top);
            if best.as_ref().is_some_and(|b| b.3.rank <= rank) {
                return;
            }
            let Some(value) = accept(&g) else {
                return;
            };
            let middle = f64::midpoint(g.left, g.right);
            let after = if g.rtl { x < middle } else { x > middle };
            best = Some((
                value,
                g.at + if after { g.len } else { 0 },
                dx.hypot(dy),
                NearGlyph {
                    rank,
                    at: g.at,
                    after,
                    x: if after == g.rtl { g.left } else { g.right },
                    top: g.top,
                    bottom: g.bottom,
                },
            ));
        });
        best
    }
}

/// The glyph a click is nearest to, and which side of it the caret goes.
struct NearGlyph {
    /// How far the click is from it: down, then across; then its height.
    rank: (f64, f64, f64),
    at: usize,
    /// The caret goes after the letter (its far side was clicked).
    after: bool,
    /// That side's edge, and the glyph's top and bottom.
    x: f64,
    top: f64,
    bottom: f64,
}

/// Where [`find_literals`] is in one file's runs.
struct Found<'a> {
    /// The run number of the file's first run.
    first: usize,
    /// The next of the file's runs to find (index in its starts).
    next: usize,
    index: &'a mut RunIndex,
}

/// Finds the string literals that start at `starts[found.next..]` (offsets
/// in the file, in order) under `node`, and maps each one's span to its
/// run (`found.first` plus its index in `starts`) and keeps its text. Only
/// the children holding a start are opened, so one pass costs about as
/// much as the top level of the markup.
fn find_literals(node: &LinkedNode, starts: &[usize], found: &mut Found) {
    for child in node.children() {
        let range = child.range();
        // A start that fell before this child was not a literal; skip it.
        while starts.get(found.next).is_some_and(|s| *s < range.start) {
            found.next += 1;
        }
        let Some(&start) = starts.get(found.next) else {
            return;
        };
        if start >= range.end {
            continue;
        }
        if child.kind() == SyntaxKind::Str && range.start == start {
            let run = found.first + found.next;
            found.index.spans.insert(child.span(), run);
            if let Some(value) = found.index.values.get_mut(run) {
                *value = child.get().cast::<ast::Str>().map(|s| s.get().to_string());
            }
            found.next += 1;
        } else {
            find_literals(&child, starts, found);
        }
    }
}

/// One glyph as placed on a page.
struct PlacedGlyph {
    /// The markup its text came from; detached for what the layout adds (a
    /// footnote's number).
    span: Span,
    /// Byte offset of its letter in that text's value, and the letter's
    /// length (a cluster of joined glyphs shares one letter).
    at: usize,
    len: usize,
    /// Its box in points from the page's top left: its advance across, and
    /// from 0.9 em above the baseline to 0.3 em below it, which covers the
    /// line of text it sits on.
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
    /// Whether it is set right to left (Arabic).
    rtl: bool,
}

/// Calls `visit` for every glyph in `frame` (placed by `ts`
/// on the page), in the frame's order: line by line, and left to right on
/// a line. Rotated and skewed groups are measured as if they were not.
fn for_each_glyph(frame: &Frame, ts: Transform, visit: &mut impl FnMut(PlacedGlyph)) {
    for (pos, item) in frame.items() {
        match item {
            FrameItem::Group(group) => {
                let inner = ts
                    .pre_concat(Transform::translate(pos.x, pos.y))
                    .pre_concat(group.transform);
                for_each_glyph(&group.frame, inner, visit);
            }
            FrameItem::Text(text) => {
                let scale = ts.sx.get().abs();
                let size = text.size.to_pt() * scale;
                let origin = pos.transform(ts);
                let (top, bottom) = (origin.y.to_pt() - 0.9 * size, origin.y.to_pt() + 0.3 * size);
                let rtl = runs_right_to_left(text);
                let mut left = origin.x.to_pt();
                for glyph in &text.glyphs {
                    let right = left + glyph.x_advance.at(text.size).to_pt() * scale;
                    let (span, at) = glyph.span;
                    visit(PlacedGlyph {
                        span,
                        at: usize::from(at),
                        len: glyph.range().len(),
                        left,
                        right,
                        top,
                        bottom,
                        rtl,
                    });
                    left = right;
                }
            }
            _ => {}
        }
    }
}

/// Calls `visit` with the span and box (left, top, right, bottom, points
/// on the page) of every picture in `frame` placed by `ts`.
fn for_each_image(
    frame: &Frame,
    ts: Transform,
    visit: &mut impl FnMut(Span, (f64, f64, f64, f64), Option<[f64; 2]>),
) {
    for (pos, item) in frame.items() {
        match item {
            FrameItem::Group(group) => {
                let inner = ts
                    .pre_concat(Transform::translate(pos.x, pos.y))
                    .pre_concat(group.transform);
                for_each_image(&group.frame, inner, visit);
            }
            FrameItem::Image(_, size, span) if !span.is_detached() => {
                let (w, h) = (size.x, size.y);
                let corners = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(x, y)| {
                    let corner = Point::new(w * f64::from(x), h * f64::from(y));
                    let at = (*pos + corner).transform(ts);
                    (at.x.to_pt(), at.y.to_pt())
                });
                let (mut l, mut t, mut r, mut b) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
                for (x, y) in corners {
                    (l, r) = (l.min(x), r.max(x));
                    (t, b) = (t.min(y), b.max(y));
                }
                let turned = !(ts.kx.is_zero() && ts.ky.is_zero()) || ts.sx.get() < 0.0;
                let own = turned.then(|| [w.to_pt(), h.to_pt()]);
                visit(*span, (l, t, r, b), own);
            }
            _ => {}
        }
    }
}

/// Whether a text item's glyphs are set right to left. Typst shapes each
/// stretch of one direction apart (an English word or a number inside
/// Arabic text is a stretch of its own) and keeps its glyphs in the order
/// they are drawn, left to right: their places in the text go down in
/// right-to-left text. A single letter goes by its own script, and only a
/// sign that has none (a space, a stop) by the text's language (Phase 9
/// part 5; it went by the language alone before).
fn runs_right_to_left(text: &typst::text::TextItem) -> bool {
    if let (Some(first), Some(last)) = (text.glyphs.first(), text.glyphs.last())
        && first.range.start != last.range.start
    {
        return first.range.start > last.range.start;
    }
    text.text
        .chars()
        .find_map(strong_direction)
        .unwrap_or(text.lang.dir() == Dir::RTL)
}

/// `Some(true)` for a letter of a right-to-left script (Hebrew, Arabic,
/// Syriac, Thaana, N'Ko), `Some(false)` for any other letter, `None` for
/// digits, spaces and signs, which take their direction from the text
/// around them.
fn strong_direction(c: char) -> Option<bool> {
    if !c.is_alphabetic() {
        return None;
    }
    Some(matches!(
        u32::from(c),
        0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF
    ))
}

/// Keeps the caret at `x` by glyph `g` on `page` in `slot`. Glyphs of one
/// letter (a cluster of joined glyphs) widen it: the caret goes to their
/// leftmost edge when `leftmost`, else to their rightmost.
fn keep_edge(slot: &mut Option<CaretBox>, page: usize, x: f64, g: &PlacedGlyph, leftmost: bool) {
    match slot {
        None => {
            *slot = Some(CaretBox {
                page,
                x,
                top: g.top,
                bottom: g.bottom,
            });
        }
        Some(old) if old.page == page && (old.top - g.top).abs() < 0.01 => {
            old.x = if leftmost { old.x.min(x) } else { old.x.max(x) };
        }
        Some(_) => {}
    }
}

/// Joins boxes of one page that sit side by side on the same line.
fn join_boxes(mut boxes: Vec<SelectionBox>) -> Vec<SelectionBox> {
    boxes.sort_by(|a, b| a.top.total_cmp(&b.top).then(a.left.total_cmp(&b.left)));
    let mut out: Vec<SelectionBox> = Vec::with_capacity(boxes.len());
    for b in boxes {
        if let Some(last) = out.last_mut()
            && (last.top - b.top).abs() < 0.01
            && (last.bottom - b.bottom).abs() < 0.01
            && b.left <= last.right + JOIN_GAP
        {
            last.right = last.right.max(b.right);
            continue;
        }
        out.push(b);
    }
    out
}

/// How far `v` lies outside `lo..=hi` (0 inside).
fn axis_distance(v: f64, lo: f64, hi: f64) -> f64 {
    if v < lo {
        lo - v
    } else if v > hi {
        v - hi
    } else {
        0.0
    }
}
