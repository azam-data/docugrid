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
//!    between keys, so only what the key changed is laid out again, and
//!    each layout starts from what the last key's found (Phase 8 part 1),
//!    so a key usually takes one layout pass, each section's markup is a
//!    file of its own, so only the section typed in is read again (part 2),
//!    and each section is laid out as a piece of its own, so only the
//!    section typed in is laid out again (part 3);
//! 3. **draw:** the pages the key changed are drawn as SVG.
//!
//! It also times clicks on the pages (finding the block and letter under
//! the mouse and where to draw the caret, part 2), selections that run
//! from the start of the report over many pages (part 2) and, for
//! comparison, one layout from nothing (the way the app lays a report out
//! today).
//!
//! The target is a key shown within 100 ms (95 keys in 100) on a report of
//! about 30 pages, a click answered within 10 ms, and a selection's boxes
//! found within 50 ms (smooth while dragging). A 100-page report is
//! measured too, to show how the time grows with length.
//!
//! By default the layout runs in the sandboxed render worker, as in the
//! app (Phase 8 part 5), on reports of about 30, 100 and 300 pages, and
//! after the keys it times the check made when typing pauses (part 4) and
//! reads the worker's peak memory. `--in-process` lays out in this process
//! instead, as Phases 7 and 8 measured before, and adds the layout passes
//! and sections laid out again a key.
//!
//! ```text
//! typingcheck.exe [--in-process] [--styled] [--beside] [--linked] [--chapters N] [--keys N]
//! ```
//!
//! `--styled` (Phase 12) gives every paragraph a style of the report's own,
//! centres the headings and puts a list of 40 items in two levels in each
//! section, which goes on counting from the one before.
//!
//! `--beside` (Phase 14) puts a picture that the text goes around before each
//! paragraph that is typed in, and a sidebar beside it.
//!
//! `--linked` (Phase 15) adds a free-layout section in the middle: a text of
//! 24 paragraphs that runs through eight linked frames on four pages. The keys
//! are typed at its start and in its middle.

#![allow(clippy::print_stdout, clippy::unwrap_used, clippy::expect_used)]

#[path = "../../docugrid-typeset/tests/support/report.rs"]
mod report;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use docugrid_ast::{Align, BlockContent, Document, Inline, StyleId};
use docugrid_renderworker::client::{PoolOptions, RenderPool, WORKER_FILE_NAME};
use docugrid_typeset::job::STACK_SIZE;
use docugrid_typeset::{
    ExportPreset, FigureCache, Input, LiveCall, LiveLayout, LivePrepared, LiveReply, LiveRunner,
    TextPos, Theme,
};
use serde_json::json;

/// A key shown within this long (95 keys in 100) keeps up with typing.
const KEY_TARGET: Duration = Duration::from_millis(100);
/// A click answered within this long feels instant.
const CLICK_TARGET: Duration = Duration::from_millis(10);
/// A selection's boxes found within this long keep up with dragging.
const SELECT_TARGET: Duration = Duration::from_millis(50);
/// Selections timed: from the start of the report to this many places
/// spread over it.
const SELECTIONS: usize = 20;
/// Chapters for a report of about 30 and about 100 pages.
const SIZES: [usize; 2] = [8, 28];
/// Through the render worker, a report of about 300 pages too.
const WORKER_SIZES: [usize; 3] = [8, 28, 78];
/// How long one call to the worker may take.
const CALL_LIMIT: Duration = Duration::from_secs(120);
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
    /// Layout passes for each key (Phase 8 part 1: usually one).
    passes: Vec<usize>,
    /// Sections laid out again for each key (Phase 8 part 3: usually one).
    pieces: Vec<usize>,
    clicks: Vec<Duration>,
    clicks_found: usize,
    selects: Vec<Duration>,
    select_boxes: usize,
    peak_mb: u64,
    /// Through the worker: how long the check when typing pauses took,
    /// and how many pages it changed.
    check: Option<(Duration, usize)>,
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

fn flag(name: &str) -> bool {
    std::env::args().any(|a| a == name)
}

/// Puts a wrapped picture before each chapter's fifth and sixth paragraphs,
/// the ones typed in, and a sidebar after them.
fn put_beside(document: &mut Document, picture: &str) {
    for section in &mut document.sections {
        let blocks = std::mem::take(&mut section.blocks);
        for block in blocks {
            let id = block.id.to_string();
            if !(id.ends_with("-p5") || id.ends_with("-p6")) {
                section.blocks.push(block);
                continue;
            }
            let image = json!({"id": format!("{id}-picture"), "content": {"type": "image",
                "asset": picture, "alt": "A picture", "width": 40, "place": "right", "wrap": true}});
            let note = json!({"id": format!("{id}-note"),
                "sidebar": {"side": "left", "width": 400, "fill": "#EEF3F8", "inset": 20},
                "content": {"type": "paragraph", "inlines":
                    [{"type": "text", "text": "A note beside the text, a few lines long."}]}});
            section.blocks.push(serde_json::from_value(image).unwrap());
            section.blocks.push(block);
            section.blocks.push(serde_json::from_value(note).unwrap());
        }
    }
}

/// The paragraphs of the text in linked frames, and those typed in.
const LINKED: usize = 24;
const LINKED_TYPED: [&str; 2] = ["linked-0", "linked-12"];

/// Puts a free-layout section before the chapter in the middle: one text
/// through two columns on each of four pages.
fn put_linked(document: &mut Document) {
    let words =
        "This text runs through the columns of a brochure, from one linked frame to the next one. ";
    let blocks: Vec<_> = (0..LINKED)
        .map(|n| {
            json!({"id": format!("linked-{n}"), "content": {"type": "paragraph", "inlines":
                [{"type": "text", "text": words.repeat(6)}]}})
        })
        .collect();
    let ids: Vec<_> = (0..LINKED).map(|n| format!("linked-{n}")).collect();
    let frame = |n: usize| {
        let content = match n {
            0 => json!({"type": "blocks", "blocks": ids}),
            _ => json!({"type": "linked", "from": format!("column-{}", n - 1)}),
        };
        let x = if n.is_multiple_of(2) { 200 } else { 1100 };
        json!({"id": format!("column-{n}"), "content": content,
            "rect": {"x": x, "y": 300, "w": 800, "h": 2300}})
    };
    let pages: Vec<_> = (0..4)
        .map(|p| json!({"frames": [frame(2 * p), frame(2 * p + 1)]}))
        .collect();
    let master = document.sections[0].master_page.clone();
    let section = json!({"id": "linked", "master_page": master, "title": "Linked",
        "canvas": {"pages": pages}, "blocks": blocks});
    let middle = document.sections.len() / 2;
    let section = serde_json::from_value(section).unwrap();
    document.sections.insert(middle, section);
}

/// The paragraphs that the keys are typed in: an English one, then one that
/// gets Bangla.
fn typed_in(chapters: usize) -> [String; 2] {
    if flag("--linked") {
        return LINKED_TYPED.map(str::to_owned);
    }
    let middle = chapters / 2;
    [format!("c{middle}-p5"), format!("c{middle}-p6")]
}

/// The sample report, with what `--styled`, `--beside` and `--linked` add.
fn sample(chapters: usize, names: &[String; 3]) -> (Document, Theme) {
    let mut document = report::report(chapters, names);
    if flag("--beside") {
        put_beside(&mut document, &names[0]);
    }
    if flag("--linked") {
        put_linked(&mut document);
    }
    if !flag("--styled") {
        return (document, Theme::default());
    }
    let mut theme = serde_json::to_value(Theme::default()).unwrap();
    theme["styles"] = json!({"body": {"name": "Body", "align": "justify",
        "text": {"color": "#223344", "size_half_pt": 22},
        "format": {"space_after_pt": 8, "line_percent": 110}}});
    for (n, section) in document.sections.iter_mut().enumerate() {
        for block in &mut section.blocks {
            match &mut block.content {
                BlockContent::Heading { align, .. } => *align = Align::Center,
                BlockContent::Paragraph { .. } => {
                    block.format.style = Some(StyleId::new("body").unwrap());
                }
                _ => {}
            }
        }
        let words = |i: usize| json!([{"type": "text", "text": format!("Item {i} of the list, with a few words")}]);
        let items: Vec<_> = (0..20)
            .map(|i| json!({"inlines": words(i), "children": [{"inlines": words(i)}]}))
            .collect();
        let list = json!({"id": format!("styled-list-{n}"), "content": {"type": "list", "ordered": true,
            "look": {"markers": ["1.", "1.1"], "continues": n > 0}, "items": items}});
        section.blocks.push(serde_json::from_value(list).unwrap());
    }
    (document, serde_json::from_value(theme).unwrap())
}

fn measure(chapters: usize, keys: usize) -> Result<Report, String> {
    let (assets, names) = report::assets();
    let data = report::fixture();
    let charts = report::charts();
    let (mut document, theme) = sample(chapters, &names);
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
        docugrid_typeset::prepare_live(input, &mut cache).map_err(|e| e.to_string())
    };
    let lay_out = |live: &mut LiveLayout, next: LivePrepared| {
        live.update(&next.prepared.markup, next.text)
            .map_err(|e| e.to_string())
    };

    // One layout from nothing, as the app lays a report out today.
    let started = Instant::now();
    let first = prepare(&document)?;
    let mut live = LiveLayout::new(first.prepared.clone());
    let pages = lay_out(&mut live, first)?.pages;
    let cold = started.elapsed();

    // Type in the middle of the report: an English paragraph, then a
    // Bangla one.
    let [english, bangla] = typed_in(chapters);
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
        passes: Vec::new(),
        pieces: Vec::new(),
        clicks: Vec::new(),
        clicks_found: 0,
        selects: Vec::new(),
        select_boxes: 0,
        peak_mb: 0,
        check: None,
    };
    for (block, c) in keystrokes {
        let key = Instant::now();
        type_char(&mut document, block, c);
        let next = prepare(&document)?;
        let after_markup = Instant::now();
        let update = lay_out(&mut live, next)?;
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
        r.passes.push(update.passes);
        r.pieces.push(update.pieces_laid_out);
        r.pages = update.pages;
    }

    // Clicks in a grid over every page: the caret's place and where to
    // draw it.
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
                let drawn = live
                    .caret_at(page, x, y)
                    .and_then(|hit| live.caret_box(hit.pos));
                r.clicks.push(t.elapsed());
                r.clicks_found += usize::from(drawn.is_some());
            }
        }
    }

    // Selections from the start of the report to places spread over it,
    // the last one to the end of the report.
    let runs = live.text_map().len();
    let start = TextPos { run: 0, offset: 0 };
    for i in 1..=SELECTIONS {
        let run = (runs * i / SELECTIONS).saturating_sub(1);
        let end = TextPos {
            run,
            offset: live.text_map().run_len(run).unwrap_or(0),
        };
        let t = Instant::now();
        let boxes = live.selection(start, end);
        r.selects.push(t.elapsed());
        r.select_boxes = r.select_boxes.max(boxes.len());
    }
    r.peak_mb = dgd_sandbox::own_peak_memory_bytes().unwrap_or(0) / 1_000_000;
    Ok(r)
}

/// The render worker: next to this program or one folder up.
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

/// As [`measure`], with the layout kept in the render worker the way the
/// app keeps it (the app's own memory limits), each key's changed pages
/// sent back as SVG, and the check when typing pauses timed at the end.
fn measure_worker(exe: &Path, chapters: usize, keys: usize) -> Result<Report, String> {
    let mut opts = PoolOptions::new(exe.to_path_buf());
    opts.max_workers = 1;
    let pool = RenderPool::new(opts).map_err(|e| format!("render worker: {e}"))?;
    let (assets, names) = report::assets();
    let data = report::fixture();
    let charts = report::charts();
    let (mut document, theme) = sample(chapters, &names);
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
        docugrid_typeset::prepare_live(input, &mut cache).map_err(|e| e.to_string())
    };
    let ask = |prepared, call| {
        pool.live(prepared, call, CALL_LIMIT)
            .map_err(|e| e.to_string())
    };
    let lay_out = |next: LivePrepared| match ask(
        Some(next.prepared),
        LiveCall::Update {
            document: docugrid_typeset::LiveDocument::default(),
            text: next.text,
        },
    )? {
        LiveReply::Laid {
            pages,
            changed,
            sizes,
            ..
        } => Ok((pages, changed, sizes)),
        _ => Err("the worker did not lay the pages out".to_owned()),
    };

    // One layout from nothing, in a worker started for it.
    let started = Instant::now();
    let first = prepare(&document)?;
    let mut text = first.text.clone();
    let (pages, ..) = lay_out(first)?;
    let cold = started.elapsed();

    let [english, bangla] = typed_in(chapters);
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
        passes: Vec::new(),
        pieces: Vec::new(),
        clicks: Vec::new(),
        clicks_found: 0,
        selects: Vec::new(),
        select_boxes: 0,
        peak_mb: 0,
        check: None,
    };
    let mut sizes = Vec::new();
    for (block, c) in keystrokes {
        let key = Instant::now();
        type_char(&mut document, block, c);
        let next = prepare(&document)?;
        text = next.text.clone();
        let after_markup = Instant::now();
        let (pages, changed, now) = lay_out(next)?;
        let after_layout = Instant::now();
        if !changed.is_empty() {
            let LiveReply::Svgs(svgs) = ask(None, LiveCall::Svgs(changed.clone()))? else {
                return Err("the worker did not draw the pages".into());
            };
            if svgs.iter().any(|s| !s.starts_with("<svg")) {
                return Err("a changed page is missing".into());
            }
        }
        let done = Instant::now();
        r.markup.push(after_markup - key);
        r.layout.push(after_layout - after_markup);
        r.draw.push(done - after_layout);
        r.total.push(done - key);
        r.pages_drawn.push(changed.len());
        r.pages = pages;
        sizes = now;
    }

    // Typing pauses: the check lays the report out from nothing on a
    // thread of its own; ask until it has ended, as the page editor does.
    let t = Instant::now();
    let check_changed = loop {
        match ask(None, LiveCall::Recheck)? {
            LiveReply::Laid { changed, .. } => break changed.len(),
            LiveReply::Checking => std::thread::sleep(Duration::from_millis(20)),
            _ => return Err("the worker did not answer the check".into()),
        }
    };
    r.check = Some((t.elapsed(), check_changed));

    for (page, (w, h)) in sizes.iter().enumerate() {
        for row in 0..8 {
            for col in 0..4 {
                let x = w * (f64::from(col) + 0.5) / 4.0;
                let y = h * (f64::from(row) + 0.5) / 8.0;
                let t = Instant::now();
                let LiveReply::Caret(hit) = ask(
                    None,
                    LiveCall::Caret {
                        page,
                        x,
                        y,
                        blocks: Vec::new(),
                        area: None,
                    },
                )?
                else {
                    return Err("the worker did not place the caret".into());
                };
                r.clicks.push(t.elapsed());
                r.clicks_found += usize::from(hit.is_some_and(|h| h.at.is_some()));
            }
        }
    }

    let runs = text.len();
    let from = TextPos { run: 0, offset: 0 };
    for i in 1..=SELECTIONS {
        let run = (runs * i / SELECTIONS).saturating_sub(1);
        let to = TextPos {
            run,
            offset: text.run_len(run).unwrap_or(0),
        };
        let t = Instant::now();
        let LiveReply::Selection(boxes) = ask(None, LiveCall::Select { from, to })? else {
            return Err("the worker did not answer the selection".into());
        };
        r.selects.push(t.elapsed());
        r.select_boxes = r.select_boxes.max(boxes.len());
    }
    r.peak_mb = pool.live_peak_memory_bytes().unwrap_or(0) / 1_000_000;
    pool.end_live();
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
    let in_process = flag("--in-process");
    let exe = if in_process {
        None
    } else if let Some(exe) = worker() {
        Some(exe)
    } else {
        println!("FAIL  {WORKER_FILE_NAME} not found next to typingcheck or one folder up");
        return ExitCode::FAILURE;
    };
    let default = if in_process {
        SIZES.to_vec()
    } else {
        WORKER_SIZES.to_vec()
    };
    let sizes: Vec<usize> = arg("--chapters").map_or(default, |n| vec![n.max(1)]);
    println!(
        "DocuGrid typing speed test ({}): {keys} keys typed into each report, a key should show within {}, a click within {} and a selection within {}",
        if in_process {
            "in this process"
        } else {
            "through the render worker"
        },
        ms(KEY_TARGET),
        ms(CLICK_TARGET),
        ms(SELECT_TARGET)
    );
    let mut failed = 0;
    for (i, chapters) in sizes.iter().copied().enumerate() {
        let run = std::thread::Builder::new()
            .name("typingcheck".into())
            .stack_size(STACK_SIZE)
            .spawn({
                let exe = exe.clone();
                move || match exe {
                    Some(exe) => measure_worker(&exe, chapters, keys),
                    None => measure(chapters, keys),
                }
            })
            .expect("thread");
        match run
            .join()
            .unwrap_or_else(|_| Err("the layout crashed".into()))
        {
            Ok(r) => {
                let key95 = percentile(&r.total, 0.95);
                let click95 = percentile(&r.clicks, 0.95);
                let select95 = percentile(&r.selects, 0.95);
                // The first size is the one the target is for.
                let judged = i == 0;
                let keeps_up =
                    key95 <= KEY_TARGET && click95 <= CLICK_TARGET && select95 <= SELECT_TARGET;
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
                line("select", &r.selects);
                let drawn: usize = r.pages_drawn.iter().sum();
                if !r.passes.is_empty() {
                    let passes: usize = r.passes.iter().sum();
                    println!(
                        "      layout passes a key: {:.1} on average (keys laid out from nothing: {})",
                        passes as f64 / r.passes.len() as f64,
                        r.passes.iter().filter(|&&p| p == 0).count()
                    );
                    println!(
                        "      sections laid out again a key: {:.1} on average",
                        r.pieces.iter().sum::<usize>() as f64 / r.pieces.len() as f64
                    );
                }
                if let Some((took, changed)) = r.check {
                    println!(
                        "      check when typing pauses: {}, pages it changed: {changed}",
                        ms(took)
                    );
                }
                println!(
                    "      pages drawn after a key: {:.1} on average; clicks that placed the caret: {} of {}; boxes in the longest selection: {}; peak memory {} MB{}",
                    drawn as f64 / r.pages_drawn.len() as f64,
                    r.clicks_found,
                    r.clicks.len(),
                    r.select_boxes,
                    r.peak_mb,
                    if r.check.is_some() {
                        " (render worker)"
                    } else {
                        ""
                    }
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
