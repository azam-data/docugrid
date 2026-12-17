//! The DocuGrid render worker (Phase 6).
//!
//! Laying a document out with Typst, and writing its PDF or preview pages,
//! is the heaviest work DocuGrid does, and the one a hostile or huge
//! document could make run for ever or use all the memory of the PC. Since
//! Phase 6 that work runs in `docugrid-renderworker(.exe)`, a separate
//! process in the same kind of sandbox as the data worker
//! ([`dgd_sandbox`]): on Windows its own AppContainer
//! (`DocuGrid.RenderWorker`, no network, no access to your files) inside a
//! Job Object with a memory cap. When a layout runs past its time limit,
//! DocuGrid **kills the process**, so the layout stops at once and every
//! byte it used is given back; the next layout starts a fresh worker.
//!
//! The document is still compiled to Typst markup in DocuGrid itself
//! ([`docugrid_typeset::prepare`]); the worker gets only that markup, the
//! prepared pictures and charts, and the fonts, and answers with the PDF,
//! the preview pages, the page map or the fonts used. It never opens a
//! file. [`client::RenderPool`] is the app side; it implements
//! [`docugrid_typeset::Runner`].

pub mod client;
pub mod protocol;
pub mod worker;
