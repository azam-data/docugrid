//! Phase 3 exit gate: a 200-page multilingual report, built from the AST
//! with charts, images, tables, equations and data pills, exported as
//! PDF/A-2a + PDF/UA-1 and kept under 5 MB.
//!
//! `cargo run --release -p docugrid-typeset --example phase3_gate -- out.pdf`
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../tests/support/report.rs"]
mod report;

use std::time::{Duration, Instant};

use docugrid_typeset::{
    Conformance, DocumentOptions, ExportPreset, Input, PdfDate, RenderOptions, extract_tagged_text,
    render_document,
};

const MIN_PAGES: usize = 200;
const MAX_BYTES: usize = 5 * 1024 * 1024;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "phase3-gate.pdf".into());
    let chapters: usize = std::env::var("DOCUGRID_GATE_CHAPTERS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(56);
    let started = Instant::now();
    let (assets, names) = report::assets();
    let data = report::fixture();
    let charts = report::charts();
    let theme = docugrid_typeset::Theme::default();
    let document = report::report(chapters, &names);
    let options = DocumentOptions {
        pdf: RenderOptions {
            conformance: Conformance::PdfA2aAndUa1,
            created: PdfDate {
                year: 2026,
                month: 12,
                day: 12,
                hour: 0,
                minute: 0,
                second: 0,
            },
        },
        timeout: Duration::from_secs(600),
        layers: docugrid_typeset::LayerOptions::default(),
    };
    let input = Input {
        document: &document,
        theme: &theme,
        data: &data,
        charts: &charts,
        assets: &assets,
        preset: ExportPreset::Print,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    };
    let rendered = render_document(input, &options)?;
    let took = started.elapsed();
    std::fs::write(&out, &rendered.pdf)?;
    let blocks = extract_tagged_text(&rendered.pdf)?;
    let bangla = blocks
        .iter()
        .filter(|b| b.lang.as_deref() == Some("bn"))
        .count();
    let arabic = blocks
        .iter()
        .filter(|b| b.lang.as_deref() == Some("ar"))
        .count();
    let all: String = blocks
        .iter()
        .map(|b| b.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let size = rendered.pdf.len();
    println!(
        "wrote {out}: {} pages, {:.2} MB, {} tagged blocks ({bangla} Bangla, {arabic} Arabic), {:.1} s",
        rendered.pages,
        size as f64 / (1024.0 * 1024.0),
        blocks.len(),
        took.as_secs_f64()
    );
    for w in &rendered.warnings {
        println!("warning: {w}");
    }
    let mut failed = Vec::new();
    if rendered.pages < MIN_PAGES {
        failed.push(format!("only {} pages (need {MIN_PAGES})", rendered.pages));
    }
    if size >= MAX_BYTES {
        failed.push(format!("{size} bytes (limit {MAX_BYTES})"));
    }
    if bangla == 0 || arabic == 0 {
        failed.push("Bangla or Arabic text missing from the tagged PDF".into());
    }
    for needle in ["148.2%", "৳ 52,310 crore"] {
        if !all.contains(needle) {
            failed.push(format!("data pill value {needle:?} missing"));
        }
    }
    if failed.is_empty() {
        println!("Phase 3 exit gate: PASS");
        Ok(())
    } else {
        Err(format!("Phase 3 exit gate: FAIL: {}", failed.join("; ")).into())
    }
}
