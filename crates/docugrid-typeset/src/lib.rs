//! DocuGrid typesetting core (Phase 0 spike).
//!
//! Phase 0 proves the riskiest part of the blueprint early: that Typst
//! 0.15.1, running in a fully sandboxed in-memory world, can lay out mixed
//! Latin, Bangla and Arabic text and export a tagged PDF/A-2a + PDF/UA-1 file
//! whose text reads back intact.
//!
//! [`render_pdf`] takes Typst markup and is **internal only**. The blueprint
//! forbids storing or accepting raw Typst markup from documents or the UI;
//! from Phase 3 on, markup is generated solely by the AST-to-Typst compiler.

#![forbid(unsafe_code)]

pub mod fonts;
pub mod readback;
pub mod world;

use typst::foundations::Datetime;
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards, Timestamp};

pub use readback::{TaggedBlock, extract_tagged_text};
pub use world::SandboxWorld;

/// PDF conformance level for an export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Conformance {
    /// Tagged PDF without a formal standard.
    Tagged,
    /// PDF/UA-1 (accessibility).
    PdfUa1,
    /// PDF/A-2a (archival, accessible) and PDF/UA-1 at once: the blueprint's
    /// target for every export.
    #[default]
    PdfA2aAndUa1,
}

/// A fixed creation timestamp (UTC). PDF/A requires one; passing it in keeps
/// exports byte-for-byte reproducible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PdfDate {
    /// Year, e.g. 2026.
    pub year: i32,
    /// Month, 1 to 12.
    pub month: u8,
    /// Day, 1 to 31.
    pub day: u8,
    /// Hour, 0 to 23.
    pub hour: u8,
    /// Minute, 0 to 59.
    pub minute: u8,
    /// Second, 0 to 59.
    pub second: u8,
}

/// Options for [`render_pdf`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderOptions {
    /// Standards to enforce.
    pub conformance: Conformance,
    /// Creation timestamp written into the PDF metadata.
    pub created: PdfDate,
}

/// Errors from [`render_pdf`].
#[derive(Debug, thiserror::Error)]
pub enum TypesetError {
    /// Typst could not compile or lay out the document.
    #[error("typesetting failed: {}", .0.join("; "))]
    Compile(Vec<String>),
    /// The laid-out document could not be written as PDF.
    #[error("PDF export failed: {}", .0.join("; "))]
    Export(Vec<String>),
    /// An option was out of range.
    #[error("invalid option: {0}")]
    InvalidOption(&'static str),
}

/// Compiles Typst `markup` in a [`SandboxWorld`] and exports it as PDF.
///
/// Internal API: see the crate documentation.
pub fn render_pdf(markup: &str, options: &RenderOptions) -> Result<Vec<u8>, TypesetError> {
    let world = SandboxWorld::new(markup);
    let document: PagedDocument = typst::compile(&world).output.map_err(|errs| {
        TypesetError::Compile(errs.iter().map(|e| e.message.to_string()).collect())
    })?;

    let list: &[PdfStandard] = match options.conformance {
        Conformance::Tagged => &[],
        Conformance::PdfUa1 => &[PdfStandard::Ua_1],
        Conformance::PdfA2aAndUa1 => &[PdfStandard::A_2a, PdfStandard::Ua_1],
    };
    let standards =
        PdfStandards::new(list).map_err(|e| TypesetError::Export(vec![e.message().to_string()]))?;
    let d = options.created;
    let created = Datetime::from_ymd_hms(d.year, d.month, d.day, d.hour, d.minute, d.second)
        .ok_or(TypesetError::InvalidOption(
            "created is not a valid date and time",
        ))?;

    let pdf_options = PdfOptions {
        timestamp: Some(Timestamp::new_utc(created)),
        standards,
        tagged: true,
        ..PdfOptions::default()
    };
    typst_pdf::pdf(&document, &pdf_options)
        .map_err(|errs| TypesetError::Export(errs.iter().map(|e| e.message.to_string()).collect()))
}
