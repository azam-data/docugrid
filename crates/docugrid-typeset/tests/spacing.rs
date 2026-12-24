//! Phase WP session 4: space around paragraphs, line spacing and indents.
//! What the pages show is measured from the laid-out text.
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "support/report.rs"]
mod report;

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use docugrid_ast::Document;
use docugrid_typeset::figcache::FigureCache;
use docugrid_typeset::live::LiveLayout;
use docugrid_typeset::{
    ExportPreset, Input, Job, JobOutput, LocalRunner, NoData, Runner, Theme, chunks,
    pcfonts::DocFonts, prepare,
};
use serde_json::{Value, json};
use typst::layout::{Frame, FrameItem};

const PT: f64 = 25.4 / 72.0;
/// Body text of 10.5 pt, 0.714 + 0.65 em from line to line.
const LINE_MM: f64 = 10.5 * 1.364 * PT;
/// The report's own space between two paragraphs.
const OWN_MM: f64 = 10.5 * 0.55 * PT;
/// The left margin of Report Body, and the width of its text.
const LEFT_MM: f64 = 22.0;
const WIDTH_MM: f64 = 166.0;

/// About `n` lines, each paragraph's first word its own.
fn words(first: &str, n: usize) -> String {
    format!("{first} {}", "deposits rose in the quarter ".repeat(n * 3))
}

fn paragraph(id: &str, format: &Value, more: Value) -> Value {
    let mut content = json!({"type": "paragraph",
        "inlines": [{"type": "text", "text": words(id, 3)}]});
    content
        .as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    json!({"id": id, "format": format, "content": content})
}

fn document(blocks: &[Value], columns: Value) -> Document {
    let v = json!({"schema_version": 1, "title": "Spacing", "sections": [
        {"id": "s", "master_page": "report-body", "columns": columns, "blocks": blocks}]});
    Document::from_json(&serde_json::to_vec(&v).unwrap()).unwrap()
}

/// A line of text on the pages: where it starts and its baseline, in mm.
#[derive(Debug, Clone)]
struct Line {
    page: usize,
    x: f64,
    right: f64,
    y: f64,
    text: String,
}

fn read(frame: &Frame, page: usize, (x, y): (f64, f64), out: &mut Vec<Line>) {
    for (pos, item) in frame.items() {
        let at = (x + pos.x.to_mm(), y + pos.y.to_mm());
        match item {
            FrameItem::Group(g) => {
                let by = (at.0 + g.transform.tx.to_mm(), at.1 + g.transform.ty.to_mm());
                read(&g.frame, page, by, out);
            }
            FrameItem::Text(t) => {
                let right = at.0 + t.width().to_mm();
                match out.last_mut() {
                    Some(l) if l.page == page && (l.y - at.1).abs() < 0.01 && at.0 > l.x => {
                        l.right = right;
                        l.text.push_str(&t.text);
                    }
                    _ => out.push(Line {
                        page,
                        x: at.0,
                        right,
                        y: at.1,
                        text: t.text.to_string(),
                    }),
                }
            }
            _ => {}
        }
    }
}

fn with_stack<T: Send + 'static>(run: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(docugrid_typeset::job::STACK_SIZE)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap()
}

static BUDGET: Mutex<()> = Mutex::new(());

/// The body's lines on the pages of `document`, which come out the same laid
/// out whole, in pieces of `budget` bytes and live.
fn lines(document: Document, budget: usize) -> Vec<Line> {
    with_stack(move || {
        let (assets, _) = report::assets();
        let (theme, charts) = (Theme::default(), docugrid_charts::ChartSet::default());
        let input = Input {
            document: &document,
            theme: &theme,
            data: &NoData,
            charts: &charts,
            assets: &assets,
            preset: ExportPreset::Digital,
            fonts: DocFonts::none(),
        };
        let pages = |budget: usize| {
            let _alone = BUDGET.lock().unwrap_or_else(PoisonError::into_inner);
            chunks::set_piece_bytes(budget);
            let (prepared, _) = prepare(input, None, false).unwrap();
            chunks::set_piece_bytes(0);
            assert_eq!(prepared.chunks.is_some(), budget > 0);
            let job = Job::Preview { max_pages: 50 };
            match LocalRunner.run(prepared, &job, Duration::from_secs(120)) {
                Ok(JobOutput::Preview { pages, .. }) => pages,
                _ => panic!("no pages"),
            }
        };
        let whole = pages(0);
        let first = docugrid_typeset::prepare_live(input, &mut FigureCache::new()).unwrap();
        let mut live = LiveLayout::new(first.prepared.clone());
        live.update(&first.prepared.markup, first.text).unwrap();
        for (n, page) in whole.iter().enumerate() {
            assert!(live.page_svg(n).as_ref() == Some(page), "live page {n}");
        }
        if budget > 0 {
            assert!(pages(budget) == whole, "in pieces");
        }
        let mut out = Vec::new();
        for (n, page) in live.document().unwrap().pages().iter().enumerate() {
            read(&page.frame, n, (0.0, 0.0), &mut out);
        }
        // Without the header and the footer.
        out.retain(|l| l.y > 25.0 && l.y < 297.0 - 22.0);
        out
    })
}

/// The lines of the block whose text starts with `id`, up to the next one's.
fn of<'a>(lines: &'a [Line], id: &str, next: &str) -> &'a [Line] {
    let at = |id: &str| lines.iter().position(|l| l.text.starts_with(id));
    let start = at(id).unwrap_or_else(|| panic!("{id} in {lines:?}"));
    &lines[start..at(next).unwrap_or(lines.len())]
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.05
}

/// The distance from the last line of `a` to the first of `b`.
fn between(lines: &[Line], a: &str, b: &str) -> f64 {
    of(lines, b, "-")[0].y - of(lines, a, b).last().unwrap().y
}

#[test]
fn space_between_blocks_counts_from_line_to_line() {
    let p = |id: &str, format: Value| paragraph(id, &format, json!({}));
    let found = lines(
        document(
            &[
                p("Aa", json!({})),
                p("Bb", json!({"space_after_pt": 0})),
                p("Cc", json!({"space_after_pt": 24})),
                p("Dd", json!({"space_before_pt": 12})),
                p("Ee", json!({"space_before_pt": 30})),
                p("Ff", json!({"line_percent": 200, "space_after_pt": 0})),
                p("Gg", json!({"line_percent": 200})),
                p("Hh", json!({})),
            ],
            Value::Null,
        ),
        0,
    );
    let gap = |a, b| between(&found, a, b);
    assert!(
        near(gap("Aa", "Bb"), LINE_MM + OWN_MM),
        "{}",
        gap("Aa", "Bb")
    );
    // No space: as far apart as the lines of one paragraph.
    let bb = of(&found, "Bb", "Cc");
    assert!(near(bb[1].y - bb[0].y, LINE_MM));
    assert!(near(gap("Bb", "Cc"), LINE_MM), "{}", gap("Bb", "Cc"));
    // The larger of the two, not their sum.
    assert!(near(gap("Cc", "Dd"), LINE_MM + 24.0 * PT));
    assert!(near(gap("Dd", "Ee"), LINE_MM + 30.0 * PT));
    // Double spacing goes on from paragraph to paragraph.
    let ff = of(&found, "Ff", "Gg");
    assert!(near(ff[1].y - ff[0].y, LINE_MM * 2.0));
    assert!(near(gap("Ff", "Gg"), LINE_MM * 2.0), "{}", gap("Ff", "Gg"));
    assert!(near(gap("Gg", "Hh"), LINE_MM + OWN_MM));
}

#[test]
fn indents_go_by_the_direction_of_the_text() {
    let p = |id: &str, format: Value, more: Value| paragraph(id, &format, more);
    let both = json!({"indent_start_tenths_mm": 200, "indent_end_tenths_mm": 100});
    let mut rtl = p("Dd", both.clone(), json!({}));
    rtl["dir"] = json!("rtl");
    let found = lines(
        document(
            &[
                p("Aa", both.clone(), json!({"align": "justify"})),
                p("Bb", json!({"first_line_tenths_mm": 80}), json!({})),
                p(
                    "Cc",
                    json!({"indent_start_tenths_mm": 50, "first_line_tenths_mm": -80}),
                    json!({}),
                ),
                rtl,
                json!({"id": "l", "format": {"indent_start_tenths_mm": 300}, "content":
                    {"type": "list", "ordered": true, "items": [{"inlines": [{"type": "text", "text": "Ee"}]}]}}),
                json!({"id": "h", "format": {"indent_start_tenths_mm": 300, "first_line_tenths_mm": 50}, "content":
                    {"type": "heading", "level": 1, "inlines": [{"type": "text", "text": "Zz"}]}}),
            ],
            Value::Null,
        ),
        0,
    );
    let aa = of(&found, "Aa", "Bb");
    assert!(aa.iter().all(|l| near(l.x, LEFT_MM + 20.0)), "{aa:?}");
    assert!(near(aa[0].right, LEFT_MM + WIDTH_MM - 10.0), "{aa:?}");
    let bb = of(&found, "Bb", "Cc");
    assert!(
        near(bb[0].x, LEFT_MM + 8.0) && near(bb[1].x, LEFT_MM),
        "{bb:?}"
    );
    // Justifying ends with its paragraph.
    assert!(bb[0].right < LEFT_MM + WIDTH_MM - 0.2, "{bb:?}");
    let cc = of(&found, "Cc", "Dd");
    assert!(
        near(cc[0].x, LEFT_MM + 5.0) && near(cc[1].x, LEFT_MM + 13.0),
        "{cc:?}"
    );
    // From the right, the start is at the right.
    let dd: Vec<_> = found
        .iter()
        .filter(|l| near(l.right, LEFT_MM + WIDTH_MM - 20.0))
        .collect();
    assert!(dd.len() >= 3, "{found:?}");
    let at = |text: &str| found.iter().find(|l| l.text.contains(text)).unwrap().x;
    assert!(near(at("1."), LEFT_MM + 30.0), "{found:?}");
    assert!(
        near(at("Zz"), LEFT_MM + 30.0)
            || found
                .iter()
                .any(|l| l.text.ends_with("Zz") && near(l.x, LEFT_MM + 30.0))
    );
}

#[test]
fn space_above_holds_after_a_page_break_only() {
    let p = |id: &str, format: Value| paragraph(id, &format, json!({}));
    let before = json!({"space_before_pt": 40});
    let mut blocks = vec![p("Aa", before.clone())];
    // Fills the page, so that one of them starts the next.
    blocks.extend((0..30).map(|n| p(&format!("n{n}"), before.clone())));
    blocks.push(json!({"id": "br", "content": {"type": "page_break"}}));
    blocks.push(p("Bb", before));
    blocks.push(p("Cc", json!({})));
    let found = lines(document(&blocks, Value::Null), 3 * 1024);
    let first = |page: usize| found.iter().find(|l| l.page == page).unwrap().y;
    let top = 25.0 + 10.5 * 0.714 * PT;
    let last = found.last().unwrap().page;
    assert!(last >= 3);
    assert!(near(first(0), top + 40.0 * PT), "{}", first(0));
    assert!(near(first(last), top + 40.0 * PT), "{}", first(last));
    for page in 1..last {
        assert!(near(first(page), top), "page {page}: {}", first(page));
    }
}

#[test]
fn indents_leave_room_in_narrow_columns() {
    let wide = json!({"indent_start_tenths_mm": 900, "indent_end_tenths_mm": 900,
        "space_after_pt": 0, "line_percent": 70});
    let blocks: Vec<_> = (0..4)
        .map(|n| paragraph(&format!("n{n}"), &wide, json!({})))
        .collect();
    let found = lines(document(&blocks, json!({"count": 4, "gap_mm": 6})), 0);
    // 37 mm a column, of which 15 are kept for the text.
    assert!(near(found[0].x, LEFT_MM + 11.0), "{:?}", found[0]);
    assert!(found.iter().all(|l| l.right - l.x < 15.5));
}
