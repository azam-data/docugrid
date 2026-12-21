//! A layout that starts from the one before (Phase 8 part 1).
//!
//! Typst lays a document out in passes. The first pass knows nothing about
//! the finished document (page numbers, counters, where each heading
//! lands); each later pass reads what the pass before found, until a pass
//! reads nothing that changed. From nothing, a report with a contents list
//! and page numbers takes three passes, so typing one letter cost three
//! whole layouts.
//!
//! [`compile`] is Typst's own loop ([`typst::compile`]) with one change: the
//! first pass reads what the layout before the key found. A key seldom moves
//! a heading or a page number, so that pass already reads nothing that
//! changed and is the last. The test for the last pass is Typst's own: every
//! fact the pass read must hold in the document it made. When a key does
//! move something (a new page, a heading pushed over), the next pass reads
//! the new facts, exactly as Typst's second pass would. A layout that does
//! not settle within [`WARM_PASSES`] is made again from nothing with
//! [`typst::compile`], so the result is never one Typst would not give.

use typst::World;
use typst::comemo::{Constraint, Track as _};
use typst::diag::{SourceDiagnostic, SourceResult};
use typst::engine::{Engine, Route, Sink, Traced};
use typst::foundations::{Output, StyleChain, TargetElem};
use typst::introspection::Introspector;
use typst::utils::Protected;
use typst_layout::PagedDocument;

/// Most passes started from the layout before; past this the document is
/// laid out from nothing. Typst itself stops at five.
pub(super) const WARM_PASSES: usize = 3;

/// A laid-out document and how it was made.
pub(super) struct Warm {
    pub document: PagedDocument,
    /// Passes started from the layout before; 0 when the document was
    /// laid out from nothing (Typst does not say how many passes that
    /// took).
    pub passes: usize,
}

/// Lays the world's document out, starting from `before` when there is
/// one.
pub(super) fn compile(
    world: &dyn World,
    before: Option<&PagedDocument>,
) -> Result<Warm, Vec<SourceDiagnostic>> {
    if let Some(before) = before {
        match warm(world, before) {
            Ok(Some(warm)) => return Ok(warm),
            Ok(None) => {}
            Err(errors) => return Err(errors.into_iter().collect()),
        }
    }
    cold(world)
}

/// Typst's own compile, from nothing.
fn cold(world: &dyn World) -> Result<Warm, Vec<SourceDiagnostic>> {
    typst::compile::<PagedDocument>(world)
        .output
        .map(|document| Warm {
            document,
            passes: 0,
        })
        .map_err(|errors| errors.into_iter().collect())
}

/// Passes started from `before`; `Ok(None)` when they do not settle.
fn warm(world: &dyn World, before: &PagedDocument) -> SourceResult<Option<Warm>> {
    let world = world.track();
    let traced = Traced::default();
    let traced = traced.track();
    let library = world.library();
    let target = TargetElem::target.set(PagedDocument::target()).wrap();
    let base = StyleChain::new(&library.styles);
    let styles = base.chain(&target);
    let main = world.source(world.main()).map_err(|e| {
        typst::ecow::eco_vec![SourceDiagnostic::error(
            typst::syntax::Span::detached(),
            e.to_string()
        )]
    })?;

    let mut sink = Sink::new();
    let content = typst_eval::eval(
        world,
        library,
        traced,
        sink.track_mut(),
        Route::default().track(),
        &main,
    )?
    .content();

    let mut last: Option<PagedDocument> = None;
    for pass in 1..=WARM_PASSES {
        let read: &dyn Introspector = match &last {
            Some(document) => Output::introspector(document),
            None => Output::introspector(before),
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
        let document = PagedDocument::create(&mut engine, &content, styles)?;
        if constraint.validate(Output::introspector(&document)) {
            sink.extend_from_sink(subsink);
            let delayed = sink.delayed();
            if !delayed.is_empty() {
                return Err(delayed);
            }
            return Ok(Some(Warm {
                document,
                passes: pass,
            }));
        }
        last = Some(document);
    }
    Ok(None)
}
