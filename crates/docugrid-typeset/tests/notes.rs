//! Phase WP session 8: endnotes at the end of the report or of a section,
//! and contents lists among the text. A page comes out the same laid out
//! whole, in pieces (long reports) and live (a section at a time).
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "support/report.rs"]
mod report;

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use docugrid_ast::{BlockId, Document};
use docugrid_typeset::figcache::FigureCache;
use docugrid_typeset::live::LiveLayout;
use docugrid_typeset::{
    Caret, CaretMove, ExportPreset, Input, Job, JobOutput, LocalRunner, NoData, Runner, Slot,
    TextPlace, Theme, chunks, pcfonts::DocFonts, prepare,
};
use serde_json::{Value, json};
use typst::layout::{Frame, FrameItem};

static BUDGET: Mutex<()> = Mutex::new(());

fn t(s: &str) -> Value {
    json!({"type": "text", "text": s})
}

fn note(s: &str) -> Value {
    json!({"type": "footnote", "endnote": true, "inlines": [t(s)]})
}

fn block(id: &str, content: Value) -> Value {
    json!({"id": id, "content": content})
}

fn para(id: &str, inlines: Value) -> Value {
    block(id, json!({"type": "paragraph", "inlines": inlines}))
}

/// Two sections, five notes (one in a heading, one in a list), and lists
/// of headings before the first note and in the middle of a section.
fn document(at: &str) -> Document {
    let filler = "The committee reviewed the position and noted the change. ".repeat(9);
    let mut one = vec![
        block("c1", json!({"type": "contents", "title": "What is here"})),
        block(
            "h0",
            json!({"type": "heading", "level": 1, "inlines": [t("Capital"), note("Heading note")]}),
        ),
        para(
            "p0",
            json!([t("First"), note("Alpha note"), t(" and on"), {"type": "footnote", "inlines": [t("Foot note")]}]),
        ),
        block(
            "l0",
            json!({"type": "list", "ordered": false, "items": [{"inlines": [t("Item"), note("Beta note")]}]}),
        ),
    ];
    for i in 1..12 {
        // A long report is cut here without moving anything.
        if i % 3 == 0 {
            one.push(block(&format!("b{i}"), json!({"type": "page_break"})));
        }
        one.push(block(
            &format!("h{i}"),
            json!({"type": "heading", "level": 1 + i % 2, "inlines": [t(&format!("Part {i}"))]}),
        ));
        one.push(para(&format!("f{i}"), json!([t(&filler)])));
        one.push(para(&format!("g{i}"), json!([t(&filler)])));
    }
    one.push(block(
        "c2",
        json!({"type": "contents", "title": "", "levels": 1}),
    ));
    one.push(para("p1", json!([t("Later"), note("Gamma note")])));
    let two = vec![
        para("q0", json!([t("Second"), note("Delta note")])),
        para("q1", json!([t("The end")])),
    ];
    let v = json!({"schema_version": 1, "title": "Notes", "endnotes_at": at, "sections": [
        {"id": "s1", "master_page": "report-body", "blocks": one},
        {"id": "s2", "master_page": "report-body", "blocks": two}]});
    Document::from_json(&serde_json::to_vec(&v).unwrap()).unwrap()
}

/// The pages as SVG and how many pieces they were laid out in.
fn pages(input: Input<'_>, budget: usize) -> (Vec<String>, usize) {
    let _alone = BUDGET.lock().unwrap_or_else(PoisonError::into_inner);
    chunks::set_piece_bytes(budget);
    let (prepared, _) = prepare(input, None, false).unwrap();
    chunks::set_piece_bytes(0);
    let pieces = prepared.chunks.as_ref().map_or(1, |c| c.pieces.len());
    let job = Job::Preview { max_pages: 50 };
    let out = LocalRunner
        .run(prepared, &job, Duration::from_secs(120))
        .unwrap();
    let JobOutput::Preview { pages, .. } = out else {
        panic!("not a preview")
    };
    (pages, pieces)
}

fn read(frame: &Frame, y: f64, out: &mut Vec<(f64, String)>) {
    for (pos, item) in frame.items() {
        let at = y + pos.y.to_mm();
        match item {
            FrameItem::Group(g) => read(&g.frame, at + g.transform.ty.to_mm(), out),
            FrameItem::Text(t) => out.push((at, t.text.to_string())),
            _ => {}
        }
    }
}

/// Lays `document` out live and hands the layout and each page's text over.
fn live<T: Send + 'static>(
    document: Document,
    look: impl FnOnce(&LiveLayout, Vec<String>, Input<'_>) -> T + Send + 'static,
) -> T {
    std::thread::Builder::new()
        .stack_size(docugrid_typeset::job::STACK_SIZE)
        .spawn(move || {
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
            let first = docugrid_typeset::prepare_live(input, &mut FigureCache::new()).unwrap();
            let mut live = LiveLayout::new(first.prepared.clone());
            live.update(&first.prepared.markup, first.text.clone())
                .unwrap();
            let again = live.update(&first.prepared.markup, first.text).unwrap();
            assert_eq!(again.passes, 1, "settled");
            let mut text = Vec::new();
            for (n, page) in live.document().unwrap().pages().iter().enumerate() {
                let mut out = Vec::new();
                read(&page.frame, 0.0, &mut out);
                text.push(
                    out.into_iter()
                        .map(|(_, s)| s)
                        .collect::<Vec<_>>()
                        .join("|"),
                );
                if let Ok(dir) = std::env::var("LOOK_DIR") {
                    let svg = live.page_svg(n).unwrap();
                    std::fs::write(format!("{dir}/notes-{n}.svg"), svg).unwrap();
                }
            }
            look(&live, text, input)
        })
        .unwrap()
        .join()
        .unwrap()
}

/// A page without where its links go and without what takes no room: in
/// pieces, a link to another piece is written otherwise until the pieces
/// are joined.
fn as_seen(svg: &str) -> String {
    let kept = svg.split('<').filter_map(|tag| {
        if tag.starts_with("a ") || tag.starts_with("a>") {
            return Some("a>");
        }
        (!(tag.starts_with("g ") && tag.trim_end().ends_with("/>"))).then_some(tag)
    });
    kept.collect::<Vec<_>>().join("<")
}

fn check(at: &'static str) {
    live(document(at), move |live, text, input| {
        let (whole, one) = pages(input, 0);
        assert_eq!(one, 1);
        let (pieced, many) = pages(input, 5 * 1024);
        assert!(many >= 3, "{many} pieces");
        assert_eq!(whole.len(), text.len());
        assert_eq!(pieced.len(), whole.len());
        for (n, page) in whole.iter().enumerate() {
            assert!(
                live.page_svg(n).as_ref() == Some(page),
                "live page {}",
                n + 1
            );
            assert!(
                as_seen(&pieced[n]) == as_seen(page),
                "page {} in pieces",
                n + 1
            );
        }
        let on = |s: &str| {
            let found: Vec<usize> = (0..text.len()).filter(|&n| text[n].contains(s)).collect();
            assert_eq!(found.len(), 1, "{s} in {text:?}");
            found[0]
        };
        let last = text.len() - 1;
        let first_notes = if at == "section" { last - 1 } else { last };
        for note in ["Heading note", "Alpha note", "Beta note", "Gamma note"] {
            assert_eq!(on(note), first_notes, "{note}");
        }
        assert_eq!(on("Delta note"), last);
        assert_eq!(on("Foot note"), 0);
        // Numbered in the order of the text, whatever their place.
        for (number, note) in ["i", "ii", "iii", "iv", "v"].iter().zip([
            "Heading note",
            "Alpha note",
            "Beta note",
            "Gamma note",
            "Delta note",
        ]) {
            let page = &text[on(note)];
            assert!(page.contains(&format!("|{number}|{note}")), "{page}");
        }
        // Both lists have the headings, without the note's number; the second
        // has no title and only the first level.
        let list = &text[0];
        assert!(list.contains("What is here|1|Capital|"), "{list}");
        assert!(!list.contains("What is here|1|Capital|i|"), "{list}");
        assert_eq!(text.iter().filter(|p| p.contains("Contents")).count(), 0);
        let listed = |s: &str| -> usize {
            let entry = format!("|{s} |.|");
            text.iter().map(|p| p.matches(&entry).count()).sum()
        };
        assert_eq!((listed("Part 1"), listed("Part 2")), (1, 2), "{text:?}");
    });
}

#[test]
fn endnotes_and_lists_are_the_same_whole_in_pieces_and_live() {
    check("report");
    check("section");
}

#[test]
fn a_click_on_an_endnote_finds_its_text_and_keys_pass_its_number() {
    live(document("report"), |live, _, _| {
        let caret = |inlines: &[usize], offset| Caret {
            place: TextPlace {
                block: BlockId::new("p0").unwrap(),
                slot: Slot::Body,
                inlines: inlines.to_vec(),
            },
            offset,
        };
        let map = live.text_map();
        let pos = map.pos(&caret(&[1, 0], 3)).unwrap();
        let at = live.caret_box(pos).unwrap();
        let hit = live
            .caret_at(at.page, at.x, (at.top + at.bottom) / 2.0)
            .unwrap();
        assert_eq!(hit.caret, caret(&[1, 0], 3));
        let end = map.pos(&caret(&[0], "First".len())).unwrap();
        let next = live.move_caret(end, None, CaretMove::Right, None).unwrap();
        let place = map.caret(next.pos).unwrap();
        assert_eq!(place.place, caret(&[2], 0).place, "on in the text");
    });
}

#[test]
fn the_pages_say_that_a_reference_is_missing_and_an_export_stops() {
    let v = json!({"schema_version": 1, "title": "Gone", "sections": [
        {"id": "s", "master_page": "report-body", "blocks": [
            para("p", json!([t("See "), {"type": "cross_ref", "target": "gone"}, t(" and "),
                {"type": "text", "text": "this", "marks": {"link": "#gone"}}]))]}]});
    let document = Document::from_json(&serde_json::to_vec(&v).unwrap()).unwrap();
    live(document, |_, text, input| {
        assert!(text[0].contains("[missing reference]"), "{text:?}");
        assert!(text[0].contains("this"), "{text:?}");
        assert!(prepare(input, None, false).is_err());
    });
}
