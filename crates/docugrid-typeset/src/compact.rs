//! Packs a finished PDF's small objects into compressed object streams.
//!
//! Typst writes every structure element (one per tagged paragraph, span,
//! link, table cell, ...) as a plain uncompressed object. In a long tagged
//! report these alone come to about 14 KB per page. PDF/A-2 and PDF/UA-1
//! allow object streams and cross-reference streams (PDF 1.5+), so the
//! objects are rewritten into Flate-compressed object streams. Page
//! content, fonts and images are copied unchanged; the trailer (document
//! ID, catalogue, info) is kept.

use crate::TypesetError;

/// Rewrites `pdf` with object streams and a cross-reference stream, after
/// `edit` has changed the loaded document (the layer pass).
pub fn compact(
    pdf: &[u8],
    edit: impl FnOnce(&mut lopdf::Document) -> Result<(), TypesetError>,
) -> Result<Vec<u8>, TypesetError> {
    let fail =
        |e: &dyn std::fmt::Display| TypesetError::Export(vec![format!("could not pack PDF: {e}")]);
    let mut document = lopdf::Document::load_mem(pdf).map_err(|e| fail(&e))?;
    edit(&mut document)?;
    let options = lopdf::SaveOptions::builder()
        .use_object_streams(true)
        .use_xref_streams(true)
        .max_objects_per_stream(200)
        .compression_level(9)
        .build();
    let mut out = Vec::with_capacity(pdf.len() / 2);
    document
        .save_with_options(&mut out, options)
        .map_err(|e| fail(&e))?;
    Ok(out)
}
