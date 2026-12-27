//! Phase WP sessions 4 to 6: space around paragraphs, line spacing,
//! indents, tab stops, page flow, borders, line numbers and hyphenation.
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
    /// Each piece of text on the line: where it starts and ends, and what.
    parts: Vec<(f64, f64, String)>,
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
                        l.parts.push((at.0, right, t.text.to_string()));
                    }
                    _ => out.push(Line {
                        page,
                        x: at.0,
                        right,
                        y: at.1,
                        text: t.text.to_string(),
                        parts: vec![(at.0, right, t.text.to_string())],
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
    lines_in(document, Theme::default(), budget)
}

/// The same with a theme of its own.
fn lines_in(document: Document, theme: Theme, budget: usize) -> Vec<Line> {
    with_stack(move || {
        let (assets, _) = report::assets();
        let charts = docugrid_charts::ChartSet::default();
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
                other => panic!("no pages: {:?}", other.err()),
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
    assert!(near(at("Zz"), LEFT_MM + 30.0), "{found:?}");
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

fn text_para(id: &str, text: &str, format: &Value) -> Value {
    json!({"id": id, "format": format, "content": {"type": "paragraph",
        "inlines": [{"type": "text", "text": text}]}})
}

/// The part of `line` whose text is `text`.
fn part<'a>(line: &'a Line, text: &str) -> &'a (f64, f64, String) {
    line.parts
        .iter()
        .find(|p| p.2 == text)
        .unwrap_or_else(|| panic!("{text} in {:?}", line.parts))
}

#[test]
fn tabs_go_to_their_stops() {
    let stops = json!({"tabs": [
        {"at_tenths_mm": 400},
        {"at_tenths_mm": 800, "align": "center"},
        {"at_tenths_mm": 1200, "align": "end", "leader": "dots"},
        {"at_tenths_mm": 1500, "align": "decimal"},
    ], "indent_start_tenths_mm": 100});
    let found = lines(
        document(
            &[
                text_para("Aa", "Aa\tLeft\tMid\tRight\t1234.5", &stops),
                text_para("Bb", "Bb\tWord\tstops", &json!({})),
                text_para("Cc", "Cc\tLeft\tMid", &stops),
            ],
            Value::Null,
        ),
        0,
    );
    let a = &of(&found, "Aa", "Bb")[0];
    assert!(near(a.x, LEFT_MM + 10.0), "the indent: {a:?}");
    // Measured from the column, not the indent.
    assert!(near(part(a, "Left").0, LEFT_MM + 40.0), "{a:?}");
    let mid = part(a, "Mid");
    assert!(near(f64::midpoint(mid.0, mid.1), LEFT_MM + 80.0), "{a:?}");
    assert!(near(part(a, "Right").1, LEFT_MM + 120.0), "{a:?}");
    let dots = a
        .parts
        .iter()
        .filter(|p| p.2 == "." && p.0 > LEFT_MM + 80.0)
        .count();
    assert!(dots > 10, "dots up to the right stop: {a:?}");
    assert!(near(part(a, ".5").0, LEFT_MM + 150.0), "{a:?}");
    // With no stops of its own, Word's every 12.7 mm.
    let b = &of(&found, "Bb", "Cc")[0];
    assert!(near(part(b, "Word").0, LEFT_MM + 12.7), "{b:?}");
    let stops_x = part(b, "stops").0;
    assert!(near(stops_x, LEFT_MM + 25.4), "{b:?}");
    let c = &of(&found, "Cc", "-")[0];
    assert!(near(part(c, "Left").0, LEFT_MM + 40.0), "{c:?}");
}

#[test]
fn a_click_after_a_tab_lands_in_its_text() {
    use docugrid_typeset::{Caret, Slot, TextPlace};
    let text = "Name\tAmount";
    let doc = document(
        &[text_para(
            "pa",
            text,
            &json!({"tabs": [{"at_tenths_mm": 900, "align": "end"}]}),
        )],
        Value::Null,
    );
    with_stack(move || {
        let (assets, _) = report::assets();
        let (theme, charts) = (Theme::default(), docugrid_charts::ChartSet::default());
        let input = Input {
            document: &doc,
            theme: &theme,
            data: &NoData,
            charts: &charts,
            assets: &assets,
            preset: ExportPreset::Digital,
            fonts: DocFonts::none(),
        };
        let first = docugrid_typeset::prepare_live(input, &mut FigureCache::new()).unwrap();
        let mut live = LiveLayout::new(first.prepared.clone());
        live.update(&first.prepared.markup, first.text).unwrap();
        let place = TextPlace {
            block: docugrid_ast::BlockId::new("pa").unwrap(),
            slot: Slot::Body,
            inlines: vec![0],
        };
        let mut xs = Vec::new();
        for offset in [0, 2, 5, 8, text.len()] {
            let caret = Caret {
                place: place.clone(),
                offset,
            };
            let pos = live.text_map().pos(&caret).unwrap();
            let b = live
                .caret_box(pos)
                .unwrap_or_else(|| panic!("caret box at {offset}"));
            xs.push(b.x);
            if offset < text.len() && offset != 4 {
                let hit = live
                    .caret_at(b.page, b.x + 0.3, f64::midpoint(b.top, b.bottom))
                    .unwrap();
                assert_eq!(hit.caret.offset, offset, "a click at {offset}");
            }
        }
        // The room up to the stop: "Amount" ends 90 mm in.
        assert!(xs[2] - xs[1] > 30.0, "the tab's room is wide: {xs:?}");
        assert!(xs.windows(2).all(|w| w[0] < w[1]), "{xs:?}");
    });
}

#[test]
fn page_flow_keeps_blocks_and_lines_together() {
    let p = |id: &str, n: usize, format: Value| {
        json!({"id": id, "format": format, "content": {"type": "paragraph",
            "inlines": [{"type": "text", "text": words(id, n)}]}})
    };
    // About 60 lines fill a page: the kept paragraph falls across its foot.
    let mut blocks: Vec<Value> = (0..7).map(|i| p(&format!("F{i}"), 8, json!({}))).collect();
    blocks.push(p("Kk", 6, json!({"keep_together": true})));
    blocks.push(p("Nn", 2, json!({"page_break_before": true})));
    blocks.push(p("Hh", 1, json!({"keep_with_next": true})));
    blocks.push(p("Ll", 2, json!({"allow_lone_lines": true})));
    let found = lines(document(&blocks, Value::Null), 0);
    let kept = of(&found, "Kk", "Nn");
    assert!(kept.len() > 4, "{kept:?}");
    assert!(
        kept.iter().all(|l| l.page == kept[0].page),
        "kept together: {kept:?}"
    );
    let n = &of(&found, "Nn", "Hh")[0];
    assert!(n.page > kept[0].page, "a new page: {n:?}");
    assert!(of(&found, "Hh", "Ll")[0].page == of(&found, "Ll", "-")[0].page);
}

#[test]
fn borders_and_shading_keep_the_text_inside() {
    let border = json!({"top": true, "bottom": true, "start": true, "end": true,
        "style": "double", "width_tenths_pt": 10, "padding_tenths_mm": 30});
    let blocks = [
        paragraph("Bb", &json!({"border": border}), json!({})),
        // A divider line: an empty paragraph with a bottom edge.
        json!({"id": "dv", "format": {"border": {"bottom": true}},
            "content": {"type": "paragraph", "inlines": []}}),
        paragraph("Ss", &json!({"shading": "#EEF3F8"}), json!({})),
        paragraph("Pp", &json!({}), json!({})),
    ];
    let found = lines(document(&blocks, Value::Null), 0);
    let boxed = of(&found, "Bb", "\u{a0}");
    // Inside the padding and a double line of 1 pt (two lines, a gap).
    let inset = 3.0 + 2.0 * PT;
    assert!(
        boxed.iter().all(|l| near(l.x, LEFT_MM + inset)),
        "{boxed:?}"
    );
    assert!(
        boxed
            .iter()
            .all(|l| l.right < LEFT_MM + WIDTH_MM - inset + 0.05)
    );
    assert!(
        near(of(&found, "Ss", "Pp")[0].x, LEFT_MM + 1.0),
        "shading's room"
    );
    assert!(near(of(&found, "Pp", "-")[0].x, LEFT_MM));
}

/// The line numbers on the pages, by page, as they read.
fn numbers(found: &[Line]) -> Vec<(usize, String)> {
    found
        .iter()
        .filter(|l| l.x < LEFT_MM - 1.0)
        .map(|l| (l.page, l.text.clone()))
        .collect()
}

fn numbered(restart: &str, every: u8) -> Theme {
    let mut theme = Theme::default();
    let body = theme.master_pages.get_mut("report-body").unwrap();
    body.line_numbers =
        Some(serde_json::from_value(json!({"restart": restart, "every": every})).unwrap());
    theme
}

fn two_sections(first: &[Value], second: &[Value]) -> Document {
    let v = json!({"schema_version": 1, "title": "Lines", "sections": [
        {"id": "s1", "master_page": "report-body", "blocks": first},
        {"id": "s2", "master_page": "report-body", "blocks": second}]});
    Document::from_json(&serde_json::to_vec(&v).unwrap()).unwrap()
}

#[test]
fn line_numbers_start_again_by_page_or_section() {
    let p = |id: &str, n: usize, format: Value| {
        json!({"id": id, "format": format, "content": {"type": "paragraph",
            "inlines": [{"type": "text", "text": words(id, n)}]}})
    };
    let first: Vec<Value> = (0..9).map(|i| p(&format!("F{i}"), 8, json!({}))).collect();
    let second = [
        p("Aa", 4, json!({})),
        p("Nn", 2, json!({"no_line_numbers": true})),
        p("Zz", 2, json!({})),
    ];
    let doc = || two_sections(&first, &second);

    let found = lines_in(doc(), numbered("page", 1), 0);
    let by_page = numbers(&found);
    let pages = found.last().unwrap().page + 1;
    let starts = by_page.iter().filter(|(_, n)| n == "1").count();
    assert_eq!(starts, pages, "1 on each page: {by_page:?}");
    // On the last page, a number for each line but those of Nn.
    let text: Vec<Line> = found
        .iter()
        .filter(|l| l.x >= LEFT_MM - 1.0)
        .cloned()
        .collect();
    let last = pages - 1;
    let counted = text.iter().filter(|l| l.page == last).count() - of(&text, "Nn", "Zz").len();
    assert_eq!(
        by_page.iter().filter(|(page, _)| *page == last).count(),
        counted
    );

    let found = lines_in(doc(), numbered("section", 5), 0);
    let by_section = numbers(&found);
    let read = |n: &String| n.parse::<u32>().unwrap();
    assert!(
        by_section.iter().all(|(_, n)| read(n) % 5 == 0),
        "{by_section:?}"
    );
    // The first section runs on over its pages; the second starts again.
    assert!(
        by_section
            .iter()
            .any(|(page, n)| *page < last && read(n) > 60)
    );
    let second: Vec<u32> = by_section
        .iter()
        .filter(|(page, _)| *page == last)
        .map(|(_, n)| read(n))
        .collect();
    assert!(
        !second.is_empty() && second.iter().all(|n| *n <= 10),
        "{by_section:?}"
    );
}

#[test]
fn long_words_break_with_a_hyphen_unless_a_paragraph_says_not() {
    let long = "accountability internationalisation responsibilities \
        notwithstanding counterbalancing extraordinarily "
        .repeat(4);
    let narrow = |id: &str, no: bool| {
        json!({"id": id, "format": {"indent_end_tenths_mm": 1000, "no_hyphenation": no},
            "content": {"type": "paragraph", "inlines": [{"type": "text",
                "text": format!("{id} {long}")}]}})
    };
    let blocks = [narrow("Hy", false), narrow("No", true), narrow("Zz", false)];
    let mut theme = Theme::default();
    theme.typography.hyphenate = true;
    let found = lines_in(document(&blocks, Value::Null), theme, 0);
    // A line that ends inside a word was hyphenated.
    let whole: Vec<&str> = long.split_whitespace().collect();
    let cut = |l: &Line| {
        let last = l.text.split_whitespace().last().unwrap_or("");
        let word = last.trim_end_matches(['-', '\u{2010}']);
        word.len() > 2 && !whole.contains(&word) && !["Hy", "No", "Zz"].contains(&word)
    };
    let broken = |found: &[Line], id: &str, next: &str| {
        of(found, id, next).iter().filter(|l| cut(l)).count()
    };
    assert!(broken(&found, "Hy", "No") > 0, "hyphenated: {found:?}");
    assert_eq!(broken(&found, "No", "Zz"), 0);
    let plain = lines(document(&blocks, Value::Null), 0);
    assert_eq!(broken(&plain, "Hy", "No"), 0, "off by default");
}

#[test]
fn a_style_looks_as_its_parts_set_one_by_one() {
    // Phase 12 session 3. The same lines whether a paragraph's look comes
    // from a style or is set on it and its words.
    let format = json!({"space_before_pt": 20, "space_after_pt": 14, "line_percent": 150,
        "indent_start_tenths_mm": 100, "first_line_tenths_mm": 50,
        "border": {"start": true, "padding_tenths_mm": 20}});
    let look = json!({"bold": true, "color": "#7A1F3D"});
    let theme: Theme = {
        let mut v = serde_json::to_value(Theme::default()).unwrap();
        v["styles"] = json!({
            "key": {"name": "Key", "align": "end", "format": format, "text": look},
            "big": {"name": "Big", "text": {"size_half_pt": 42}},
            "term": {"name": "Term", "kind": "character", "text": {"size_half_pt": 30}},
        });
        Theme::from_json(&serde_json::to_vec(&v).unwrap()).unwrap()
    };
    let text =
        |id: &str, marks: Value| json!({"type": "text", "text": words(id, 2), "marks": marks});
    let block = |id: &str, format: Value, align: &str, inlines: Value| {
        json!({"id": id, "format": format, "content":
            {"type": "paragraph", "align": align, "inlines": inlines}})
    };
    let page = |key: Value, align: &str, plain: Value, term: Value| {
        document(
            &[
                paragraph("Aa", &json!({}), json!({})),
                block(
                    "Bb",
                    key,
                    align,
                    json!([text("Bb", plain), text("Term", term)]),
                ),
                paragraph("Cc", &json!({}), json!({})),
            ],
            Value::Null,
        )
    };
    let styled = page(
        json!({"style": "key"}),
        "start",
        json!({}),
        json!({"style": "term"}),
    );
    let direct = page(
        format.clone(),
        "end",
        look.clone(),
        json!({"bold": true, "color": "#7A1F3D", "size_half_pt": 30}),
    );
    let shape = |lines: Vec<Line>| -> Vec<(i64, i64, String)> {
        let round = |v: f64| (v * 100.0).round() as i64;
        lines
            .into_iter()
            .map(|l| (round(l.x), round(l.y), l.text))
            .collect()
    };
    let (theme_a, theme_b) = (theme.clone(), theme.clone());
    let a = shape(lines_in(styled, theme_a, 0));
    let b = shape(lines_in(direct, theme_b, 0));
    assert!(a.len() > 6, "{a:?}");
    assert_eq!(a, b);

    // The lines of large text are as far apart, by its size, as the report's.
    let big = document(
        &[paragraph("Dd", &json!({"style": "big"}), json!({}))],
        Value::Null,
    );
    let lines = lines_in(big, theme, 0);
    assert!(near(lines[1].y - lines[0].y, 2.0 * LINE_MM), "{lines:?}");
}

/// A numbered list of `items`, each its text and those under it.
fn list(id: &str, ordered: bool, look: Value, items: Value) -> Value {
    json!({"id": id, "content": {"type": "list", "ordered": ordered, "look": look, "items": items}})
}

fn item(text: &str, under: Value) -> Value {
    json!({"inlines": [{"type": "text", "text": text}], "children": under})
}

/// What stands before each item, whose texts are `Aa` and so on, and how
/// wide it is, in mm.
fn markers(lines: &[Line]) -> Vec<(String, f64)> {
    let word = |s: &str| s.len() == 2 && s.chars().next().is_some_and(char::is_uppercase);
    let mut out = Vec::new();
    let mut before: Option<(String, f64)> = None;
    for (from, to, text) in lines.iter().flat_map(|l| &l.parts) {
        if word(text) {
            out.push(before.take().unwrap_or_default());
        } else {
            let (mark, width) = before.get_or_insert_default();
            mark.push_str(text);
            *width += to - from;
        }
    }
    out
}

#[test]
fn lists_are_marked_as_they_say() {
    // Phase 12 session 4.
    let deep =
        |a: &str, b: &str, c: &str| json!([item(a, json!([item(b, json!([item(c, json!([]))]))]))]);
    let two = |a: &str, b: &str| json!([item(a, json!([])), item(b, json!([]))]);
    let blocks = [
        list("plain", true, json!({}), deep("Aa", "Ab", "Ac")),
        list("dots", false, json!({}), deep("Ba", "Bb", "Bc")),
        list(
            "outline",
            true,
            json!({"markers": ["1.1"]}),
            deep("Ca", "Cb", "Cc"),
        ),
        list(
            "mixed",
            true,
            json!({"markers": ["(A)", "i)", "–"], "start": 3}),
            deep("Da", "Db", "Dc"),
        ),
        list("one", true, json!({"markers": ["a)"]}), two("Ea", "Eb")),
        // A long report is cut into pieces there.
        json!({"id": "break", "content": {"type": "page_break"}}),
        list("other", true, json!({}), two("Fa", "Fb")),
        list(
            "on",
            true,
            json!({"markers": ["a)"], "continues": true}),
            two("Ga", "Gb"),
        ),
    ];
    let marks: Vec<_> = markers(&lines(document(&blocks, Value::Null), 200))
        .into_iter()
        .map(|(mark, _)| mark)
        .collect();
    let want = [
        "1.", "1.", "1.", "•", "‣", "–", "1", "1.1", "1.1.1", "(C)", "i)", "–", "a)", "b)", "1.",
        "2.", "c)", "d)",
    ];
    assert_eq!(marks, want);
}

#[test]
fn numbers_and_bullets_take_the_style_of_their_block() {
    // Phase 12 session 4.
    let theme: Theme = {
        let mut v = serde_json::to_value(Theme::default()).unwrap();
        v["styles"] =
            json!({"big": {"name": "Big", "text": {"size_half_pt": 42, "color": "#7A1F3D"}}});
        Theme::from_json(&serde_json::to_vec(&v).unwrap()).unwrap()
    };
    let page = |style: Value| {
        let mut blocks = vec![
            json!({"id": "h", "content": {"type": "heading", "level": 1, "inlines": [{"type": "text", "text": "Aa"}]}}),
            list("l", true, json!({}), json!([item("Ba", json!([]))])),
            list("m", false, json!({}), json!([item("Ca", json!([]))])),
        ];
        for b in &mut blocks {
            b["format"] = style.clone();
        }
        markers(&lines_in(document(&blocks, Value::Null), theme.clone(), 0))
    };
    let (own, styled) = (page(json!({})), page(json!({"style": "big"})));
    let texts = |m: &[(String, f64)]| m.iter().map(|(t, _)| t.clone()).collect::<Vec<_>>();
    assert_eq!(texts(&own), ["1", "1.", "•"]);
    assert_eq!(texts(&own), texts(&styled));
    // Twice the body text; the heading is 17 pt by itself.
    for (n, times) in [(0, 21.0 / 17.0), (1, 2.0), (2, 2.0)] {
        assert!(near(styled[n].1, own[n].1 * times), "{own:?} {styled:?}");
    }
}

#[test]
fn headings_stand_where_they_are_aligned() {
    // Phase 12 session 5. The last takes it from its style.
    let mut blocks: Vec<Value> = ["start", "center", "end", "justify"]
        .iter()
        .map(|align| {
            json!({"id": align, "content": {"type": "heading", "level": 1, "align": align,
                "inlines": [{"type": "text", "text": align}]}})
        })
        .collect();
    let mut styled = blocks[0].clone();
    styled["id"] = json!("styled");
    styled["format"] = json!({"style": "middle"});
    styled["content"]["inlines"][0]["text"] = json!("styled");
    blocks.push(styled);
    let mut theme = serde_json::to_value(Theme::default()).unwrap();
    theme["styles"] = json!({"middle": {"name": "Middle", "align": "center"}});
    let theme: Theme = serde_json::from_value(theme).unwrap();
    let found = lines_in(document(&blocks, Value::Null), theme, 0);
    let line = |text: &str| found.iter().find(|l| l.text.contains(text)).unwrap();
    let middle = |l: &Line| f64::midpoint(l.x, l.right);
    assert!(near(line("start").x, LEFT_MM) && near(line("justify").x, LEFT_MM));
    assert!(near(line("end").right, LEFT_MM + WIDTH_MM), "{found:?}");
    for text in ["center", "styled"] {
        assert!(
            near(middle(line(text)), LEFT_MM + WIDTH_MM / 2.0),
            "{found:?}"
        );
    }
}

#[test]
fn headings_have_six_levels() {
    // Phase 12 session 4.
    let blocks: Vec<Value> = (1..=6)
        .map(|level| {
            let text = format!("{}a", char::from(b'@' + level));
            json!({"id": format!("h{level}"), "content": {"type": "heading", "level": level,
                "inlines": [{"type": "text", "text": text}]}})
        })
        .collect();
    let marks = markers(&lines(document(&blocks, Value::Null), 0));
    let numbers: Vec<_> = marks.iter().map(|(m, _)| m.as_str()).collect();
    assert_eq!(
        numbers,
        ["1", "1.1", "1.1.1", "1.1.1.1", "1.1.1.1.1", "1.1.1.1.1.1"]
    );

    // A theme of before has three sizes, and stays so in the file.
    let mut v = serde_json::to_value(Theme::default()).unwrap();
    assert_eq!(
        v["typography"]["heading_size_pt"],
        json!([17.0, 13.5, 11.5])
    );
    let sizes = |v: &Value| {
        let theme = Theme::from_json(&serde_json::to_vec(v).unwrap()).ok()?;
        Some(*theme.typography.heading_size_pt.all())
    };
    v["typography"]["heading_size_pt"] = json!([14, 12, 10.5]);
    assert_eq!(sizes(&v), Some([14.0, 12.0, 10.5, 10.5, 10.5, 10.0]));
    v["typography"]["heading_size_pt"] = json!([14, 12, 11, 10, 9, 8]);
    assert_eq!(sizes(&v), Some([14.0, 12.0, 11.0, 10.0, 9.0, 8.0]));
    v["typography"]["heading_size_pt"] = json!([14, 12]);
    assert_eq!(sizes(&v), None);
}
