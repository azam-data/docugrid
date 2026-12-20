//! Phase 7 part 1: the speed test for typing on the pages.
//!
//! Can the PDF's own page layout keep up with typing on this PC? The check
//! builds the Phase 3 sample report (English, Bangla and Arabic text,
//! tables, charts, pictures, equations, footnotes) and types into it one
//! key at a time, as the page editor will:
//!
//! 1. **markup:** the changed document is turned into Typst markup again,
//!    with the page-map marks, reusing the charts and pictures made for
//!    the key before;
//! 2. **layout:** the markup is laid out by a live layout that is kept
//!    between keys, so only what the key changed is laid out again;
//! 3. **draw:** the pages the key changed are drawn as SVG.
//!
//! It also times clicks on the pages (finding the letter under the mouse,
//! for placing the caret) and, for comparison, one layout from nothing (the
//! way the app lays a report out today).
//!
//! The target is a key shown within 100 ms (95 keys in 100) on a report of
//! about 30 pages, and a click answered within 10 ms. A 100-page report is
//! measured too, to show how the time grows with length.
//!
//! This runs the layout in this process, not in the sandboxed render
//! worker; the trip to the worker and back is a small extra cost on top.
//!
//! ```text
//! typingcheck.exe [--chapters N] [--keys N]
//! ```

#![allow(clippy::print_stdout, clippy::unwrap_used, clippy::expect_used)]

#[path = "../../docugrid-typeset/tests/support/report.rs"]
mod report;

use std::process::ExitCode;
use std::time::{Duration, Instant};

use docugrid_ast::{BlockContent, Document, Inline};
use docugrid_typeset::job::STACK_SIZE;
use docugrid_typeset::{ExportPreset, FigureCache, Input, LiveLayout};

/// A key shown within this long (95 keys in 100) keeps up with typing.
const KEY_TARGET: Duration = Duration::from_millis(100);
/// A click answered within this long feels instant.
const CLICK_TARGET: Duration = Duration::from_millis(10);
/// Chapters for a report of about 30 and about 100 pages.
const SIZES: [usize; 2] = [8, 28];
/// Typed into an English paragraph, then into a Bangla one.
const ENGLISH: &str = " Funding stayed stable and well spread across the year.";
const BANGLA: &str = " তারল্য পরিস্থিতি স্থিতিশীল রয়েছে।";

struct Report {
    chapters: usize,
    pages: usize,
    cold: Duration,
    markup: Vec<Duration>,
    layout: Vec<Duration>,
    draw: Vec<Duration>,
    total: Vec<Duration>,
    pages_drawn: Vec<usize>,
    clicks: Vec<Duration>,
    clicks_found: usize,
    peak_mb: u64,
}

/// Adds `c` to the end of the last run of text in paragraph `block`.
fn type_char(document: &mut Document, block: &str, c: char) {
    let found = document
        .sections
        .iter_mut()
        .flat_map(|s| s.blocks.iter_mut())
        .find(|b| b.id.as_str() == block)
        .expect("block in the sample report");
    let BlockContent::Paragraph { inlines, .. } = &mut found.content else {
        panic!("{block} is not a paragraph");
    };
    let Some(Inline::Text { text, .. }) = inlines
        .iter_mut()
        .rev()
        .find(|i| matches!(i, Inline::Text { .. }))
    else {
        panic!("{block} has no text");
    };
    text.push(c);
}

fn measure(chapters: usize, keys: usize) -> Result<Report, String> {
    let (assets, names) = report::assets();
    let data = report::fixture();
    let charts = report::charts();
    let theme = docugrid_typeset::Theme::default();
    let mut document = report::report(chapters, &names);
    let fonts = docugrid_typeset::pcfonts::DocFonts::none();
    let mut cache = FigureCache::new();
    let mut prepare = |document: &Document| {
        let input = Input {
            document,
            theme: &theme,
            data: &data,
            charts: &charts,
            assets: &assets,
            preset: ExportPreset::Digital,
            fonts,
        };
        docugrid_typeset::prepare_live(input, &mut cache)
            .map(|(p, _)| p)
            .map_err(|e| e.to_string())
    };

    // One layout from nothing, as the app lays a report out today.
    let started = Instant::now();
    let first = prepare(&document)?;
    let markup = first.markup.clone();
    let mut live = LiveLayout::new(first);
    let pages = live.update(&markup).map_err(|e| e.to_string())?.pages;
    let cold = started.elapsed();

    // Type in the middle of the report: an English paragraph, then a
    // Bangla one.
    let middle = chapters / 2;
    let english = format!("c{middle}-p5");
    let bangla = format!("c{middle}-p6");
    let keystrokes = ENGLISH
        .chars()
        .map(|c| (english.as_str(), c))
        .chain(BANGLA.chars().map(|c| (bangla.as_str(), c)))
        .cycle()
        .take(keys);
    let mut r = Report {
        chapters,
        pages,
        cold,
        markup: Vec::new(),
        layout: Vec::new(),
        draw: Vec::new(),
        total: Vec::new(),
        pages_drawn: Vec::new(),
        clicks: Vec::new(),
        clicks_found: 0,
        peak_mb: 0,
    };
    for (block, c) in keystrokes {
        let key = Instant::now();
        type_char(&mut document, block, c);
        let markup = prepare(&document)?.markup;
        let after_markup = Instant::now();
        let update = live.update(&markup).map_err(|e| e.to_string())?;
        let after_layout = Instant::now();
        for page in &update.changed {
            let svg = live.page_svg(*page).ok_or("a changed page is missing")?;
            std::hint::black_box(svg);
        }
        let done = Instant::now();
        r.markup.push(after_markup - key);
        r.layout.push(after_layout - after_markup);
        r.draw.push(done - after_layout);
        r.total.push(done - key);
        r.pages_drawn.push(update.changed.len());
        r.pages = update.pages;
    }

    // Clicks in a grid over every page.
    let doc = live.document().ok_or("nothing laid out")?;
    let sizes: Vec<(f64, f64)> = doc
        .pages()
        .iter()
        .map(|p| (p.frame.width().to_pt(), p.frame.height().to_pt()))
        .collect();
    for (page, (w, h)) in sizes.iter().enumerate() {
        for row in 0..8 {
            for col in 0..4 {
                let x = w * (f64::from(col) + 0.5) / 4.0;
                let y = h * (f64::from(row) + 0.5) / 8.0;
                let t = Instant::now();
                let hit = live.hit(page, x, y);
                r.clicks.push(t.elapsed());
                r.clicks_found += usize::from(hit.is_some());
            }
        }
    }
    r.peak_mb = dgd_sandbox::own_peak_memory_bytes().unwrap_or(0) / 1_000_000;
    Ok(r)
}

/// The value that `share` of the samples (0 to 1) are at or under.
fn percentile(samples: &[Duration], share: f64) -> Duration {
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    let Some(last) = sorted.len().checked_sub(1) else {
        return Duration::ZERO;
    };
    let i = ((last as f64) * share).round() as usize;
    sorted[i.min(last)]
}

fn ms(d: Duration) -> String {
    format!("{:.1} ms", d.as_secs_f64() * 1000.0)
}

fn line(name: &str, samples: &[Duration]) {
    println!(
        "      {name:<7} middle {:>9}, 95 in 100 within {:>9}, slowest {:>9}",
        ms(percentile(samples, 0.5)),
        ms(percentile(samples, 0.95)),
        ms(percentile(samples, 1.0)),
    );
}

fn arg(name: &str) -> Option<usize> {
    std::env::args()
        .skip_while(|a| a != name)
        .nth(1)
        .and_then(|v| v.parse().ok())
}

fn main() -> ExitCode {
    let keys = arg("--keys").unwrap_or(60).max(1);
    let sizes: Vec<usize> = arg("--chapters").map_or(SIZES.to_vec(), |n| vec![n.max(1)]);
    println!(
        "DocuGrid typing speed test: {keys} keys typed into each report, a key should show within {} and a click within {}",
        ms(KEY_TARGET),
        ms(CLICK_TARGET)
    );
    let mut failed = 0;
    for (i, chapters) in sizes.iter().copied().enumerate() {
        let run = std::thread::Builder::new()
            .name("typingcheck".into())
            .stack_size(STACK_SIZE)
            .spawn(move || measure(chapters, keys))
            .expect("thread");
        match run
            .join()
            .unwrap_or_else(|_| Err("the layout crashed".into()))
        {
            Ok(r) => {
                let key95 = percentile(&r.total, 0.95);
                let click95 = percentile(&r.clicks, 0.95);
                // The first size is the one the target is for.
                let judged = i == 0;
                let keeps_up = key95 <= KEY_TARGET && click95 <= CLICK_TARGET;
                let tag = match (judged, keeps_up) {
                    (true, true) => "PASS",
                    (true, false) => "FAIL",
                    (false, true) => "INFO  keeps up:",
                    (false, false) => "INFO  too slow:",
                };
                println!(
                    "{tag}  {} pages ({} chapters): one layout from nothing {}",
                    r.pages,
                    r.chapters,
                    ms(r.cold)
                );
                line("key", &r.total);
                line("markup", &r.markup);
                line("layout", &r.layout);
                line("draw", &r.draw);
                line("click", &r.clicks);
                let drawn: usize = r.pages_drawn.iter().sum();
                println!(
                    "      pages drawn after a key: {:.1} on average; clicks that found text: {} of {}; peak memory {} MB",
                    drawn as f64 / r.pages_drawn.len() as f64,
                    r.clicks_found,
                    r.clicks.len(),
                    r.peak_mb
                );
                if judged && !keeps_up {
                    failed += 1;
                }
            }
            Err(e) => {
                failed += 1;
                println!("FAIL  report of {chapters} chapters: {e}");
            }
        }
    }
    if failed == 0 {
        println!("PASS: the page layout keeps up with typing on this PC");
        ExitCode::SUCCESS
    } else {
        println!("FAIL: typing on the pages would lag on this PC (see the lines above)");
        ExitCode::FAILURE
    }
}
