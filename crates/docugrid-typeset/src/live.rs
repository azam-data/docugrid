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
//! * [`LiveLayout::hit`] turns a click on a page into the text under it:
//!   the piece of markup the glyph came from and the place in its text
//!   where the caret goes.
//!
//! The world is the same sandbox as the export's ([`SandboxWorld`]), so a
//! live layout can see nothing the PDF can't. Like [`crate::run_job`], call
//! [`LiveLayout::update`] on a thread with a [`crate::job::STACK_SIZE`]
//! stack.

use std::ops::Range;

use typst::WorldExt as _;
use typst::layout::{Abs, Frame, FrameItem, Point, Transform};
use typst::utils::hash128;
use typst_layout::PagedDocument;

use crate::TypesetError;
use crate::job::Prepared;
use crate::world::{Cancel, SandboxWorld};

/// How many layouts Typst's cache keeps entries for after they were last
/// used (the number `typst watch` uses). Older entries are dropped after
/// each update, so a long typing session does not keep growing.
const CACHE_AGE: usize = 10;

/// A document kept laid out while it is edited.
pub struct LiveLayout {
    world: SandboxWorld,
    document: Option<PagedDocument>,
    /// A hash of each page's content, to tell which pages an edit changed.
    page_hashes: Vec<u128>,
}

impl std::fmt::Debug for LiveLayout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LiveLayout")
            .field("world", &self.world)
            .field("pages", &self.page_hashes.len())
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
}

/// The text under a point on a page.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    /// Where the glyph's piece of text lies in the markup (for DocuGrid's
    /// markup, a string literal holding one run of the document's text).
    pub node: Range<usize>,
    /// Byte offset in that piece's text (the string's value, not its
    /// escaped markup) where the caret goes: before the glyph, or after it
    /// when the point is on its far half.
    pub offset: usize,
    /// Distance in points from the point to the glyph's box; 0 when the
    /// point is on the glyph.
    pub distance: f64,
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
            document: None,
            page_hashes: Vec::new(),
        }
    }

    /// Lays the document out again with `markup` in place of the markup
    /// before. The layout before stays in place when the new markup does
    /// not compile.
    ///
    /// # Errors
    /// [`TypesetError::Compile`] when the markup does not compile.
    pub fn update(&mut self, markup: &str) -> Result<Update, TypesetError> {
        self.world.edit_main(markup);
        let result = typst::compile::<PagedDocument>(&self.world).output;
        typst::comemo::evict(CACHE_AGE);
        let document = result.map_err(|errs| {
            TypesetError::Compile(errs.iter().map(|e| e.message.to_string()).collect())
        })?;
        let hashes: Vec<u128> = document.pages().iter().map(|p| hash128(&p.frame)).collect();
        let changed = hashes
            .iter()
            .enumerate()
            .filter(|(i, h)| self.page_hashes.get(*i) != Some(*h))
            .map(|(i, _)| i)
            .collect();
        self.page_hashes = hashes;
        self.document = Some(document);
        Ok(Update {
            pages: self.page_hashes.len(),
            changed,
        })
    }

    /// The document as last laid out, if any update succeeded.
    #[must_use]
    pub fn document(&self) -> Option<&PagedDocument> {
        self.document.as_ref()
    }

    /// One page (0-based) as a standalone SVG image, as the preview draws
    /// it.
    #[must_use]
    pub fn page_svg(&self, page: usize) -> Option<String> {
        let page = self.document.as_ref()?.pages().get(page)?;
        Some(typst_svg::svg(page, &typst_svg::SvgOptions::default()))
    }

    /// The text nearest to the point (`x`, `y`), in points from the top
    /// left of page `page` (0-based). `None` when the page has no text of
    /// the markup on it.
    #[must_use]
    pub fn hit(&self, page: usize, x: f64, y: f64) -> Option<Hit> {
        let frame = &self.document.as_ref()?.pages().get(page)?.frame;
        let mut best: Option<GlyphHit> = None;
        nearest_glyph(
            frame,
            Transform::identity(),
            Point::new(Abs::pt(x), Abs::pt(y)),
            &mut best,
        );
        let best = best?;
        let node = self.world.range(best.span)?;
        Some(Hit {
            node,
            offset: best.offset,
            distance: best.distance,
        })
    }
}

/// The best glyph found so far by [`nearest_glyph`].
struct GlyphHit {
    span: typst::syntax::Span,
    offset: usize,
    distance: f64,
}

/// Walks `frame` (placed by `ts` on the page) for the glyph nearest to
/// `click`. A glyph's box is its advance across, and from 0.9 em above the
/// baseline to 0.3 em below it, which covers the line of text it sits on.
/// Rotated and skewed groups are measured as if they were not.
fn nearest_glyph(frame: &Frame, ts: Transform, click: Point, best: &mut Option<GlyphHit>) {
    for (pos, item) in frame.items() {
        match item {
            FrameItem::Group(group) => {
                let inner = ts
                    .pre_concat(Transform::translate(pos.x, pos.y))
                    .pre_concat(group.transform);
                nearest_glyph(&group.frame, inner, click, best);
            }
            FrameItem::Text(text) => {
                let scale = ts.sx.get().abs();
                let size = text.size.to_pt() * scale;
                let origin = pos.transform(ts);
                let (top, bottom) = (origin.y.to_pt() - 0.9 * size, origin.y.to_pt() + 0.3 * size);
                let dy = axis_distance(click.y.to_pt(), top, bottom);
                if best.as_ref().is_some_and(|b| b.distance <= dy) {
                    continue;
                }
                let mut left = origin.x.to_pt();
                for glyph in &text.glyphs {
                    let width = glyph.x_advance.at(text.size).to_pt() * scale;
                    let right = left + width;
                    let (span, at) = glyph.span;
                    if !span.is_detached() {
                        let dx = axis_distance(click.x.to_pt(), left, right);
                        let distance = dx.hypot(dy);
                        if best.as_ref().is_none_or(|b| distance < b.distance) {
                            let far_half = click.x.to_pt() > left + width / 2.0;
                            let len = glyph.range().len();
                            *best = Some(GlyphHit {
                                span,
                                offset: usize::from(at) + if far_half { len } else { 0 },
                                distance,
                            });
                        }
                    }
                    left = right;
                }
            }
            _ => {}
        }
    }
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
