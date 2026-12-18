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

fn fail(e: &dyn std::fmt::Display) -> TypesetError {
    TypesetError::Export(vec![format!("could not pack PDF: {e}")])
}

/// Loads a PDF for editing.
pub fn load(pdf: &[u8]) -> Result<lopdf::Document, TypesetError> {
    lopdf::Document::load_mem(pdf).map_err(|e| fail(&e))
}

/// Writes `document` with object streams and a cross-reference stream.
pub fn save(mut document: lopdf::Document) -> Result<Vec<u8>, TypesetError> {
    let options = lopdf::SaveOptions::builder()
        .use_object_streams(true)
        .use_xref_streams(true)
        .max_objects_per_stream(200)
        .compression_level(9)
        .build();
    let mut out = Vec::new();
    document
        .save_with_options(&mut out, options)
        .map_err(|e| fail(&e))?;
    Ok(out)
}
