//! Phase 6 part 2b check: speed and memory for long reports.
//!
//! Builds the Phase 3 sample report (English, Bangla and Arabic text,
//! tables, charts, pictures, equations, footnotes) at about 200 and about
//! 1,000 pages, and lays each out in a fresh sandboxed render worker exactly
//! as the app does: a first preview, then a PDF export. For each it prints
//! the time each step took and the peak memory of the app side and the
//! render worker, against the blueprint's target for a 1,000-page report
//! (300–520 MB).
//!
//! The workers here may use up to 4 GB so that the real peak shows. The
//! check fails when a report cannot be laid out, comes out short, or the
//! 1,000-page report goes over the target (long reports are laid out in
//! pieces since Phase 6 part 2c).
//!
//! Run from the test build (it finds `docugrid-renderworker(.exe)` next to
//! itself or one folder up):
//!
//! ```text
//! benchcheck.exe [--chapters N]
//! ```

#![allow(clippy::print_stdout, clippy::unwrap_used, clippy::expect_used)]

#[path = "../../docugrid-typeset/tests/support/report.rs"]
mod report;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use docugrid_renderworker::client::{PoolOptions, RenderPool, WORKER_FILE_NAME};
use docugrid_typeset::{
    Conformance, DocumentOptions, ExportPreset, Input, LayerOptions, PdfDate, RenderOptions,
    render_document_with, render_preview_layers_with,
};

/// Blueprint §8: a 1,000-page report should stay within 300–520 MB.
const TARGET_MB: u64 = 520;
const TIMEOUT: Duration = Duration::from_secs(900);
const MEASURE_CAP: u64 = 4 * 1024 * 1024 * 1024;

fn worker() -> Option<PathBuf> {
    let me = std::env::current_exe().ok()?;
    let here = me.parent()?;
    [
        here.join(WORKER_FILE_NAME),
        here.parent()?.join(WORKER_FILE_NAME),
    ]
    .into_iter()
    .find(|p| p.exists())
}

fn mb(bytes: u64) -> u64 {
    bytes / 1_000_000
}

struct Measured {
    pages: usize,
    preview: Duration,
    export: Duration,
    worker_peak: u64,
}

/// One report of `chapters` chapters (about 3.6 pages each) in a fresh
/// worker.
fn measure(exe: &Path, chapters: usize) -> Result<Measured, String> {
    let mut opts = PoolOptions::new(exe.to_path_buf());
    opts.limits.memory_bytes = MEASURE_CAP;
    opts.max_workers = 1;
    let pool = RenderPool::new(opts).map_err(|e| format!("render worker: {e}"))?;
    let (assets, names) = report::assets();
    let data = report::fixture();
    let charts = report::charts();
    let theme = docugrid_typeset::Theme::default();
    let document = report::report(chapters, &names);
    let input = || Input {
        document: &document,
        theme: &theme,
        data: &data,
        charts: &charts,
        assets: &assets,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    };
    let t = Instant::now();
    let preview = render_preview_layers_with(&pool, input(), TIMEOUT, 3, &BTreeSet::new())
        .map_err(|e| format!("first preview: {e}"))?;
    let preview_took = t.elapsed();
    let options = DocumentOptions {
        pdf: RenderOptions {
            conformance: Conformance::PdfA2aAndUa1,
            created: PdfDate {
                year: 2026,
                month: 12,
                day: 18,
                hour: 0,
                minute: 0,
                second: 0,
            },
        },
        timeout: TIMEOUT,
        layers: LayerOptions::default(),
    };
    let t = Instant::now();
    let pdf =
        render_document_with(&pool, input(), &options).map_err(|e| format!("PDF export: {e}"))?;
    let export_took = t.elapsed();
    if pdf.pages != preview.page_count {
        return Err(format!(
            "preview counted {} pages, the PDF has {}",
            preview.page_count, pdf.pages
        ));
    }
    Ok(Measured {
        pages: pdf.pages,
        preview: preview_took,
        export: export_took,
        worker_peak: pool.peak_memory_bytes().unwrap_or(0),
    })
}

fn main() -> ExitCode {
    let Some(exe) = worker() else {
        println!("FAIL  {WORKER_FILE_NAME} not found next to benchcheck or one folder up");
        return ExitCode::FAILURE;
    };
    let sizes: Vec<(usize, usize)> = match std::env::args()
        .skip_while(|a| a != "--chapters")
        .nth(1)
        .and_then(|v| v.parse().ok())
    {
        Some(n) => vec![(n, 1)],
        None => vec![(56, 200), (280, 1_000)],
    };
    let mut failed = 0;
    for (chapters, want) in sizes {
        match measure(&exe, chapters) {
            Ok(m) => {
                // This process holds the document, the prepared markup and
                // the finished PDF, as the app does; its peak only grows.
                let app = dgd_sandbox::own_peak_memory_bytes().unwrap_or(0);
                let total = mb(app + m.worker_peak);
                let verdict = if total <= TARGET_MB { "within" } else { "OVER" };
                println!(
                    "PASS  {} pages laid out: first preview {:.1} s, PDF export {:.1} s",
                    m.pages,
                    m.preview.as_secs_f64(),
                    m.export.as_secs_f64()
                );
                println!(
                    "      peak memory {total} MB (app side {} MB + render worker {} MB, {:.1} MB a page): {verdict} the 1,000-page target of {TARGET_MB} MB",
                    mb(app),
                    mb(m.worker_peak),
                    m.worker_peak as f64 / 1_000_000.0 / m.pages as f64
                );
                if want >= 1_000 && total > TARGET_MB {
                    failed += 1;
                    println!("FAIL  the 1,000-page report went over {TARGET_MB} MB");
                }
                if m.pages < want {
                    failed += 1;
                    println!("FAIL  only {} pages (wanted at least {want})", m.pages);
                }
            }
            Err(e) => {
                failed += 1;
                println!("FAIL  report of {chapters} chapters: {e}");
            }
        }
    }
    if failed == 0 {
        println!("PASS: long reports laid out, the 1,000-page one within {TARGET_MB} MB");
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
