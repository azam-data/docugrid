//! A layout that starts from the one before (Phase 8 part 1), laid out a
//! section at a time (part 3).
//!
//! Typst lays a document out in passes. The first pass knows nothing about
//! the finished document (page numbers, counters, where each heading
//! lands); each later pass reads what the pass before found, until a pass
//! reads nothing that changed. From nothing, a report with a contents list
//! and page numbers takes three passes, so typing one letter cost three
//! whole layouts.
//!
//! [`compile`] is Typst's own loop ([`typst::compile`]) with two changes:
//!
//! * The first pass reads what the layout before the key found. A key
//!   seldom moves a heading or a page number, so that pass already reads
//!   nothing that changed and is the last. The test for the last pass is
//!   Typst's own: every fact the pass read must hold in the document it
//!   made. When a key does move something (a new page, a heading pushed
//!   over), the next pass reads the new facts, exactly as Typst's second
//!   pass would. A layout that does not settle within [`WARM_PASSES`] is
//!   made again from nothing, so the result is never one the loop would not
//!   give from nothing.
//! * Each section is laid out as a piece of its own (from its root file,
//!   see `split.rs`), and the pieces' pages are put together into one
//!   document. Every section starts a new page anyway, so the pages are the
//!   same as one document's. Typst keeps each piece's layout and reuses it
//!   while the piece's markup and every fact it read about the rest of the
//!   report (page numbers, counters, where headings landed) hold, so a key
//!   lays out only the pages of its own section; the other pieces are
//!   taken as they were. A key that moves a later page number or counter
//!   lays out again the pieces that show it, and only those.
//!
//! Every piece is laid out with the same tracked facts and a place of its
//! own among the report's elements, so headings, references and contents
//! lists work across pieces as in one document: the facts a piece reads
//! come from the whole report as last laid out.

use typst::World;
use typst::comemo::{Constraint, Track as _};
use typst::diag::{SourceDiagnostic, SourceResult};
use typst::ecow::EcoVec;
use typst::engine::{Engine, Route, Sink, Traced};
use typst::foundations::{Content, Output, StyleChain, TargetElem};
use typst::introspection::{EmptyIntrospector, Introspector, Locator};
use typst::syntax::{FileId, Span};
use typst::utils::Protected;
use typst_layout::PagedDocument;

/// Most passes started from the layout before; past this the document is
/// laid out from nothing. Typst itself stops at five.
pub(super) const WARM_PASSES: usize = 3;

/// Most passes from nothing, as Typst's own loop.
const COLD_PASSES: usize = 5;

/// A laid-out document and how it was made.
pub(super) struct Warm {
    pub document: PagedDocument,
    /// Passes started from the layout before; 0 when the document was
    /// laid out from nothing.
    pub passes: usize,
    /// Each piece as laid out, in order. A piece taken as it was laid out
    /// before shares its pages with that layout (see [`Warm::new_pieces`]).
    pub pieces: Vec<PagedDocument>,
}

impl Warm {
    /// How many pieces were laid out again rather than taken from the
    /// layout whose pieces were `before`. The pieces before must still be
    /// alive, so a new piece can not be at the same place in memory.
    pub fn new_pieces(&self, before: &[PagedDocument]) -> usize {
        self.pieces
            .iter()
            .enumerate()
            .filter(|(i, p)| {
                before
                    .get(*i)
                    .is_none_or(|b| b.pages().as_ptr() != p.pages().as_ptr())
            })
            .count()
    }
}

/// Lays out the document made of `roots` (one file per piece, in page
/// order), starting from `before` when there is one.
pub(super) fn compile(
    world: &dyn World,
    roots: &[FileId],
    before: Option<&PagedDocument>,
) -> Result<Warm, Vec<SourceDiagnostic>> {
    if let Some(before) = before {
        match run(
            world,
            roots,
            Some(Output::introspector(before)),
            WARM_PASSES,
        ) {
            Ok(Some(warm)) => return Ok(warm),
            Ok(None) => {}
            Err(errors) => return Err(errors.into_iter().collect()),
        }
    }
    match run(world, roots, None, COLD_PASSES) {
        Ok(Some(warm)) => Ok(warm),
        Ok(None) => unreachable!("a layout from nothing always ends"),
        Err(errors) => Err(errors.into_iter().collect()),
    }
}

/// Lays the pieces out, the first pass reading `start` (nothing when
/// `None`), for at most `passes` passes. `Ok(None)` when passes started from
/// a layout before do not settle; passes from nothing end with the last
/// one, settled or not, as Typst's own loop does.
fn run(
    world: &dyn World,
    roots: &[FileId],
    start: Option<&dyn Introspector>,
    passes: usize,
) -> SourceResult<Option<Warm>> {
    let world = world.track();
    let traced = Traced::default();
    let traced = traced.track();
    let library = world.library();
    let target = TargetElem::target.set(PagedDocument::target()).wrap();
    let base = StyleChain::new(&library.styles);
    let styles = base.chain(&target);

    let mut sink = Sink::new();
    let mut contents = Vec::with_capacity(roots.len());
    for &root in roots {
        let source = world.source(root).map_err(|e| {
            typst::ecow::eco_vec![SourceDiagnostic::error(Span::detached(), e.to_string())]
        })?;
        contents.push(
            typst_eval::eval(
                world,
                library,
                traced,
                sink.track_mut(),
                Route::default().track(),
                &source,
            )?
            .content(),
        );
    }

    let empty = EmptyIntrospector;
    let mut last: Option<PagedDocument> = None;
    for pass in 1..=passes {
        let read: &dyn Introspector = match (&last, start) {
            (Some(document), _) => Output::introspector(document),
            (None, Some(start)) => start,
            (None, None) => &empty,
        };
        let constraint = Constraint::new();
        let mut subsink = Sink::new();
        let mut engine = Engine {
            library,
            world,
            introspector: Protected::new(read.track_with(&constraint)),
            traced,
            sink: subsink.track_mut(),
            route: Route::default(),
        };
        let (document, pieces) = lay_out(&mut engine, &contents, styles)?;
        let settled = constraint.validate(Output::introspector(&document));
        if settled || (start.is_none() && pass == passes) {
            sink.extend_from_sink(subsink);
            let delayed = sink.delayed();
            if !delayed.is_empty() {
                return Err(delayed);
            }
            return Ok(Some(Warm {
                document,
                passes: if start.is_some() { pass } else { 0 },
                pieces,
            }));
        }
        last = Some(document);
    }
    Ok(None)
}

/// One pass: each piece laid out on its own, side by side (Typst reuses a
/// piece's layout while nothing it read changed), the pages put together
/// in order, with each piece's pages. One content (markup not split in
/// sections) is laid out as one document, as Typst does.
fn lay_out(
    engine: &mut Engine,
    contents: &[Content],
    styles: StyleChain,
) -> SourceResult<(PagedDocument, Vec<PagedDocument>)> {
    if let [content] = contents {
        let document = PagedDocument::create(engine, content, styles)?;
        return Ok((document.clone(), vec![document]));
    }
    let mut places = Locator::root().split();
    let work: Vec<_> = contents
        .iter()
        .enumerate()
        .map(|(n, content)| (content, places.next(&n)))
        .collect();
    let mut pages = EcoVec::new();
    let mut pieces = Vec::with_capacity(contents.len());
    let mut info = None;
    for piece in engine.parallelize(work, |engine, (content, place)| {
        typst_layout::layout_document_for_bundle(engine, content, place, styles)
    }) {
        let piece = piece?;
        if info.is_none() {
            info = Some(typst::model::Document::info(&piece).clone());
        }
        pages.extend(piece.pages().iter().cloned());
        pieces.push(piece);
    }
    Ok((PagedDocument::new(pages, info.unwrap_or_default()), pieces))
}
