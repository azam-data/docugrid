//! DocuGrid hostile-file corpus (blueprint Phase 6, "red team").
//!
//! [`corpus`] builds booby-trapped `.dgd` files in code: ZIP tricks, zip
//! bombs (also one hidden inside the spreadsheet part), paths that climb
//! out of the package, lying manifests, hostile pictures and fonts, Typst
//! and LaTeX injection, script in chart labels, dangerous links, linked
//! data pointing at private files, dangerous SQL and tampered protected
//! files. [`runner`] opens each one through the application core with the
//! same JSON requests and sandboxed workers as the desktop app, and checks
//! that every one is refused or kept harmless.

pub mod corpus;
pub mod pdfcheck;
pub mod runner;
pub mod zipcraft;

#[path = "../../docugrid-typeset/tests/support/glyph_text.rs"]
#[allow(clippy::all, clippy::pedantic, missing_docs, unreachable_pub)]
mod glyph_text;
