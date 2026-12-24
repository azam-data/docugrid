//! Where documents are laid out: in the sandboxed render worker, or in
//! this process when the worker is missing.
//!
//! The layout engine is most of a program's size. A program that names
//! [`layout_in_app`] in its [`crate::SessionConfig`] carries it; one that
//! doesn't (`dgd`) lays out in the worker only, and is much smaller.

use std::sync::Arc;
use std::time::Duration;

use docugrid_typeset::{
    Job, JobOutput, LiveCall, LiveReply, LiveRunner, LocalLive, LocalRunner, Prepared, Runner,
    TypesetError,
};

/// Runs layouts: one job at a time, and the live pages.
pub(crate) type Runners = (Arc<dyn Runner>, Arc<dyn LiveRunner>);

/// Layout in this process, for when the render worker is missing.
#[derive(Debug, Clone, Copy)]
pub struct LayoutInApp(fn() -> Runners);

/// Carries the layout engine in this program (see the module's notes).
#[must_use]
pub fn layout_in_app() -> LayoutInApp {
    LayoutInApp(|| (Arc::new(LocalRunner), Arc::new(LocalLive::default())))
}

/// The runners for a session without a render worker.
pub(crate) fn without_worker(in_app: Option<LayoutInApp>) -> Runners {
    in_app.map_or_else(
        || (Arc::new(NoWorker) as _, Arc::new(NoWorker) as _),
        |LayoutInApp(make)| make(),
    )
}

/// Refuses every layout.
struct NoWorker;

impl NoWorker {
    fn refuse<T>() -> Result<T, TypesetError> {
        Err(TypesetError::Compile(vec![
            "the pages can't be laid out: docugrid-renderworker is missing from DocuGrid's folder"
                .into(),
        ]))
    }
}

impl Runner for NoWorker {
    fn run(&self, _: Prepared, _: &Job, _: Duration) -> Result<JobOutput, TypesetError> {
        Self::refuse()
    }
}

impl LiveRunner for NoWorker {
    fn live(
        &self,
        _: Option<Prepared>,
        _: LiveCall,
        _: Duration,
    ) -> Result<LiveReply, TypesetError> {
        Self::refuse()
    }

    fn end_live(&self) {}
}
