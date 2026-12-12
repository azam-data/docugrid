//! Renders the multilingual test fixture to a PDF file for manual inspection:
//! `cargo run -p docugrid-typeset --example render_fixture -- out.pdf`
use docugrid_typeset::{Conformance, PdfDate, RenderOptions, extract_tagged_text, render_pdf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "multilingual.pdf".into());
    let markup = include_str!("../tests/fixtures/multilingual.typ");
    let created = PdfDate {
        year: 2026,
        month: 12,
        day: 12,
        hour: 0,
        minute: 0,
        second: 0,
    };
    let pdf = render_pdf(
        markup,
        &RenderOptions {
            conformance: Conformance::PdfA2aAndUa1,
            created,
        },
    )?;
    std::fs::write(&out, &pdf)?;
    for block in extract_tagged_text(&pdf)? {
        println!("[{} {:?}] {}", block.role, block.lang, block.text);
    }
    println!("wrote {out} ({} bytes)", pdf.len());
    Ok(())
}
