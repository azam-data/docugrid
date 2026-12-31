//! The equation box: whether an equation can be read, and, since Phase 13,
//! its drawing while it is built. The drawing is laid out like a page, in
//! the render worker.

use std::sync::Arc;
use std::time::Duration;

use docugrid_typeset::{EquationDrawing, EquationPlace};

use super::{Session, Step, typeset_message};
use crate::host::Host;
use crate::ipc::Response;

/// One equation takes milliseconds; the rest is for a worker that has to
/// start first.
const DRAWING_TIMEOUT: Duration = Duration::from_secs(20);

fn answer(result: Result<Option<String>, String>) -> Response {
    let (svg, message) = match result {
        Ok(svg) => (svg, None),
        Err(message) => (None, Some(message)),
    };
    Response::Equation {
        ok: message.is_none(),
        message,
        svg,
    }
}

impl<H: Host> Session<H> {
    /// Why `latex` can't be read as an equation of its own line, or `None`.
    pub(super) fn equation_problem(&mut self, latex: &str) -> Option<String> {
        let data = self.doc.resolved();
        let resolve = |r: &str| {
            data.value(r)
                .map(str::to_owned)
                .or_else(|| docugrid_calc::is_pill_reference(r).then(|| "0".to_owned()))
        };
        EquationDrawing::new(latex, EquationPlace::OwnLine, &resolve)
            .err()
            .map(|e| e.to_string())
    }

    /// Reads `latex` and, where `draw` says how, draws it.
    pub(super) fn check_equation(&mut self, latex: &str, draw: Option<EquationPlace>) -> Step {
        let data = self.doc.resolved();
        let resolve = |r: &str| {
            data.value(r)
                .map(str::to_owned)
                .or_else(|| docugrid_calc::is_pill_reference(r).then(|| "0".to_owned()))
        };
        let place = draw.unwrap_or(EquationPlace::OwnLine);
        let drawing = match EquationDrawing::new(latex, place, &resolve) {
            Ok(drawing) if draw.is_some() => drawing,
            read => return Step::Reply(answer(read.map(|_| None).map_err(|e| e.to_string()))),
        };
        let runner = Arc::clone(&self.runner);
        let timeout = self.config.preview_timeout.min(DRAWING_TIMEOUT);
        Step::Later(Box::new(move || {
            let drawn = drawing.svg(&*runner, timeout);
            answer(drawn.map(Some).map_err(|e| typeset_message(&e)))
        }))
    }
}
