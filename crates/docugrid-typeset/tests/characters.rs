//! Phase WP session 7: superscript, subscript, small capitals, letter
//! spacing and a paragraph's large first letter, measured from the laid-out
//! text; and that the bundled fonts have the symbols of the picker.
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "support/report.rs"]
mod report;

use docugrid_ast::{BlockId, Document};
use docugrid_typeset::figcache::FigureCache;
use docugrid_typeset::live::LiveLayout;
use docugrid_typeset::{
    Caret, CaretMove, ExportPreset, Input, NoData, Slot, TextPlace, TextPos, Theme,
    pcfonts::DocFonts,
};
use serde_json::{Value, json};
use typst::layout::{Frame, FrameItem};

const PT: f64 = 25.4 / 72.0;
const BODY_PT: f64 = 10.5;
const LINE_MM: f64 = BODY_PT * 1.364 * PT;
const LEFT_MM: f64 = 22.0;

/// A piece of text on the pages, in mm; its size in points.
#[derive(Debug, Clone)]
struct Piece {
    page: usize,
    x: f64,
    right: f64,
    y: f64,
    size: f64,
    text: String,
}

fn read(frame: &Frame, page: usize, (x, y): (f64, f64), out: &mut Vec<Piece>) {
    for (pos, item) in frame.items() {
        let at = (x + pos.x.to_mm(), y + pos.y.to_mm());
        match item {
            FrameItem::Group(g) => {
                let by = (at.0 + g.transform.tx.to_mm(), at.1 + g.transform.ty.to_mm());
                read(&g.frame, page, by, out);
            }
            FrameItem::Text(t) => out.push(Piece {
                page,
                x: at.0,
                right: at.0 + t.width().to_mm(),
                y: at.1
                    - t.glyphs
                        .first()
                        .map_or(0.0, |g| g.y_offset.at(t.size).to_mm()),
                size: t.size.to_pt(),
                text: t.text.to_string(),
            }),
            _ => {}
        }
    }
}

/// Lays `blocks` out live and hands the layout to `look`.
fn with_layout<T: Send + 'static>(
    blocks: &Value,
    look: impl FnOnce(&LiveLayout, Vec<Piece>) -> T + Send + 'static,
) -> T {
    let v = json!({"schema_version": 1, "title": "Characters", "sections": [
        {"id": "s", "master_page": "report-body", "blocks": blocks}]});
    let document = Document::from_json(&serde_json::to_vec(&v).unwrap()).unwrap();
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
            live.update(&first.prepared.markup, first.text).unwrap();
            if let Ok(dir) = std::env::var("LOOK_DIR") {
                let name = document.sections[0].blocks[0].id.as_str().to_owned();
                for page in 0..live.document().unwrap().pages().len() {
                    let svg = live.page_svg(page).unwrap();
                    std::fs::write(format!("{dir}/{name}-{page}.svg"), svg).unwrap();
                }
            }
            let mut out = Vec::new();
            for (n, page) in live.document().unwrap().pages().iter().enumerate() {
                read(&page.frame, n, (0.0, 0.0), &mut out);
            }
            out.retain(|l| l.y > 25.0 && l.y < 297.0 - 22.0);
            look(&live, out)
        })
        .unwrap()
        .join()
        .unwrap()
}

fn piece<'a>(pieces: &'a [Piece], text: &str) -> &'a Piece {
    pieces
        .iter()
        .find(|p| p.text == text)
        .unwrap_or_else(|| panic!("{text} in {pieces:?}"))
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.05
}

/// Right goes on through `text`, the document's first, place by place, and
/// Left back to its start.
fn check_steps(live: &LiveLayout, text: &str) {
    let start = TextPos { run: 0, offset: 0 };
    let mut pos = start;
    let mut steps = 0;
    while live.text_between(start, pos) != text {
        let next = live.move_caret(pos, None, CaretMove::Right, None).unwrap();
        assert!(
            next.pos >= pos && next.at.is_some(),
            "{pos:?} {next:?} {:?}",
            live.text_between(start, pos)
        );
        pos = next.pos;
        steps += 1;
        // Between two texts, or where a line breaks, one place is two steps.
        assert!(steps < text.chars().count() + 9, "{pos:?}");
    }
    for _ in 0..steps + 9 {
        let Some(back) = live.move_caret(pos, None, CaretMove::Left, None) else {
            break;
        };
        pos = back.pos;
    }
    assert_eq!(pos, start);
}

/// Each place of a text of `block` has a caret, and a click there finds it.
fn check_carets(live: &LiveLayout, block: &str, inline: usize, text: &str) {
    for (offset, c) in text.char_indices() {
        let caret = Caret {
            place: TextPlace {
                block: BlockId::new(block).unwrap(),
                slot: Slot::Body,
                inlines: vec![inline],
            },
            offset,
        };
        let pos = live.text_map().pos(&caret).unwrap();
        let b = live
            .caret_box(pos)
            .unwrap_or_else(|| panic!("no caret at {offset}"));
        let hit = live
            .caret_at(b.page, b.x + 0.3, f64::midpoint(b.top, b.bottom))
            .unwrap();
        assert_eq!(hit.caret.offset, offset, "a click at {c} ({offset})");
    }
}

#[test]
fn raised_lowered_spaced_and_small_capitals() {
    let t = |text: &str, marks: Value| json!({"type": "text", "text": text, "marks": marks});
    let blocks = json!([{"id": "p", "content": {"type": "paragraph", "inlines": [
        t("base", json!({})),
        t("up", json!({"script": "super"})),
        t("down", json!({"script": "sub"})),
        t(" plain ", json!({})),
        t("spaced", json!({"letter_spacing_tenths_pt": 20})),
        t(" spaced ", json!({})),
        t("Net été", json!({"small_caps": true, "bold": true})),
        t("بنك", json!({"letter_spacing_tenths_pt": 20})),
    ]}}]);
    with_layout(&blocks, |live, found| {
        let base = piece(&found, "base");
        for (text, up) in [("up", true), ("down", false)] {
            let p = piece(&found, text);
            assert!(p.size < 0.8 * base.size, "{p:?}");
            assert!(
                if up {
                    p.y < base.y - 0.5
                } else {
                    p.y > base.y + 0.2
                },
                "{p:?} {base:?}"
            );
        }
        let wide = piece(&found, "spaced");
        let plain = piece(&found, " spaced ");
        // Two points more for each of the six letters.
        assert!(
            wide.right - wide.x
                > plain.right - plain.x + 5.0 * 2.0 * PT - 2.0 * 0.27 * BODY_PT * PT,
            "{wide:?} {plain:?}"
        );
        let (n, et) = (piece(&found, "N"), piece(&found, "ET"));
        assert!(
            near(n.size, BODY_PT) && near(et.size, 0.8 * BODY_PT),
            "{n:?} {et:?}"
        );
        assert!(near(n.y, et.y));
        assert_eq!(piece(&found, "ÉTÉ").size, et.size);
        check_steps(live, "baseupdown plain spaced spaced Net");
        check_carets(live, "p", 6, "Net été");
        check_carets(live, "p", 1, "up");
    });
}

#[test]
fn a_large_first_letter_stands_beside_its_lines() {
    let text = format!("“The {}", "deposits rose in the quarter ".repeat(24));
    let para = |id: &str, text: &str, format: Value, align: &str| {
        json!({"id": id, "format": format,
        "content": {"type": "paragraph", "align": align, "inlines": [{"type": "text", "text": text}]}})
    };
    let blocks = json!([
        para("drop", &text, json!({"drop_cap_lines": 3}), "justify"),
        para("short", "Short one.", json!({"drop_cap_lines": 3}), "start"),
        para("after", "After it.", json!({}), "start"),
        para("bn", "ক্ষুদ্র ঋণের হার।", json!({"drop_cap_lines": 2}), "start"),
        json!({"id": "none", "format": {"drop_cap_lines": 2},
            "content": {"type": "paragraph", "inlines": []}}),
    ]);
    let first = text.clone();
    with_layout(&blocks, move |live, found| {
        let letter = piece(&found, "“T");
        let lines: Vec<&Piece> = found
            .iter()
            .skip_while(|p| p.text != "“T")
            .skip(1)
            .take_while(|p| p.text != "S")
            .collect();
        // Its foot is on the third line, its top at the first one's.
        assert!(near(letter.x, LEFT_MM), "{letter:?}");
        let mut starts: Vec<(f64, f64)> = Vec::new();
        for p in &lines {
            match starts.last_mut() {
                Some((_, y)) if near(*y, p.y) => {}
                _ => starts.push((p.x, p.y)),
            }
        }
        assert!(starts.len() > 4, "{starts:?}");
        assert!(near(starts[2].1, letter.y), "{letter:?} {starts:?}");
        assert!(near(starts[1].1 - starts[0].1, LINE_MM), "{starts:?}");
        assert!(
            starts[..3]
                .iter()
                .all(|s| near(s.0, starts[0].0) && s.0 > letter.right)
        );
        assert!(starts[3..].iter().all(|s| near(s.0, LEFT_MM)), "{starts:?}");
        check_steps(live, &first[..260]);
        // Down goes from the line beside the letter to the one below.
        let line = |offset| {
            let pos = live.text_map().pos(&Caret {
                place: TextPlace {
                    block: BlockId::new("drop").unwrap(),
                    slot: Slot::Body,
                    inlines: vec![0],
                },
                offset,
            });
            (pos.unwrap(), live.caret_box(pos.unwrap()).unwrap())
        };
        let (mut pos, mut shown) = line(12);
        for _ in 0..4 {
            let down = live
                .move_caret(pos, Some(shown), CaretMove::Down, None)
                .unwrap();
            let at = down.at.unwrap();
            assert!(near((at.top - shown.top) * PT, LINE_MM), "{shown:?} {at:?}");
            (pos, shown) = (down.pos, at);
        }
        check_carets(live, "drop", 0, &first[..first.len() - 1]);
        // A short paragraph goes on to its letter's foot.
        let (s, after) = (piece(&found, "S"), piece(&found, "After it."));
        assert!(after.y > s.y + LINE_MM, "{s:?} {after:?}");
        // A whole Bangla cluster is the letter.
        let bn = found.iter().find(|p| p.text.starts_with('ক')).unwrap();
        assert_eq!(bn.text, "ক্ষু");
        assert!(bn.size > 2.0 * BODY_PT, "{bn:?}");
    });
}

#[test]
fn a_large_first_letter_keeps_its_lines_on_its_page() {
    // Lines enough to leave room for two more on the first page.
    let line = |n: usize| {
        json!({"id": format!("l{n}"), "format": {"space_after_pt": 0, "space_before_pt": 0},
        "content": {"type": "paragraph", "inlines": [{"type": "text", "text": format!("line {n}")}]}})
    };
    for before in 40..56 {
        let mut blocks: Vec<Value> = (0..before).map(line).collect();
        blocks.push(json!({"id": "drop", "format": {"drop_cap_lines": 4}, "content": {"type": "paragraph",
            "inlines": [{"type": "text", "text": format!("Quarter {}", "of growth ".repeat(80))}]}}));
        with_layout(&Value::from(blocks), move |_, found| {
            let at = found.iter().position(|p| p.text == "Q").unwrap();
            let q = &found[at];
            assert!(
                found[at..]
                    .iter()
                    .any(|p| p.page == q.page && near(p.y, q.y) && p.text != "Q"),
                "after {before} lines, the fourth line is beside the letter"
            );
        });
    }
}

#[test]
fn the_bundled_fonts_have_every_symbol() {
    let model = include_str!("../../../apps/desktop/frontend/src/symbolmodel.js");
    let fonts: Vec<_> = docugrid_typeset::fonts::bundled_fonts();
    let missing: String = model
        .chars()
        .filter(|c| !c.is_ascii())
        .filter(|c| {
            !fonts
                .iter()
                .any(|f| f.info().coverage.contains(u32::from(*c)))
        })
        .collect();
    assert_eq!(missing, "");
}

#[test]
fn tracked_changes_stay_in_the_text() {
    let by = json!({"author": "Rana", "at": "2026-12-26T21:30:00+06:00"});
    let blocks = json!([{"id": "p", "content": {"type": "paragraph", "inlines": [
        {"type": "text", "text": "Net "},
        {"type": "text", "text": "loss", "marks": {"bold": true, "track": {"deleted": by}}},
        {"type": "text", "text": "gain", "marks": {"track": {"inserted": by}}},
        {"type": "math", "latex": "x^2", "track": {"deleted": by}},
        {"type": "line_break", "track": {"inserted": by}},
        {"type": "text", "text": "rose"},
    ]}}]);
    with_layout(&blocks, |live, pieces| {
        piece(&pieces, "loss");
        piece(&pieces, "gain");
        let svg = live.page_svg(0).unwrap().to_lowercase();
        // One author, one colour; more lines than the text has.
        assert!(svg.contains("#1d4ed8"));
        assert!(!svg.contains("#c2410c"));
        // The caret goes through both.
        check_steps(live, "Net lossgainrose");
    });
}

#[test]
fn each_author_has_a_colour_and_a_new_look_has_dots() {
    let by = |author: &str, day| json!({"author": author, "at": format!("2026-12-{day}T21:30:00+06:00")});
    let mut look = by("Rana", 27);
    look["was"] = json!({});
    let blocks = json!([{"id": "p", "content": {"type": "paragraph", "inlines": [
        {"type": "text", "text": "later ", "marks": {"track": {"inserted": by("Asha", 26)}}},
        {"type": "text", "text": "first ", "marks": {"track": {"inserted": by("Rana", 25)}}},
        {"type": "text", "text": "strong", "marks": {"bold": true, "formatted": look}},
    ]}}]);
    with_layout(&blocks, |live, _| {
        let svg = live.page_svg(0).unwrap().to_lowercase();
        // Rana's are older, so Asha has the second colour.
        for sign in ["#1d4ed8", "#c2410c", "stroke-dasharray"] {
            assert!(svg.contains(sign), "{sign}");
        }
        check_steps(live, "later first strong");
    });
}

#[test]
fn what_was_taken_out_is_not_numbered() {
    let by = json!({"author": "Rana", "at": "2026-12-26T21:30:00+06:00"});
    let out = json!({"deleted": by});
    let text = |t: &str| json!({"type": "text", "text": t});
    let gone = |t: &str| json!({"type": "text", "text": t, "marks": {"track": out}});
    let heading = |id: &str, inline: Value, track: Option<&Value>| {
        let mut b =
            json!({"id": id, "content": {"type": "heading", "level": 1, "inlines": [inline]}});
        if let Some(t) = track {
            b["track"] = t.clone();
        }
        b
    };
    let note = |t: &str| json!({"type": "footnote", "inlines": [text(t)]});
    let mut old_note = note("oldnote");
    old_note["track"] = out.clone();
    let equation = |id: &str| json!({"id": id, "content": {"type": "equation", "latex": "a=b"}});
    let mut old_equation = equation("e1");
    old_equation["track"] = out.clone();
    let blocks = json!([
        {"id": "c", "content": {"type": "contents"}},
        heading("h1", text("Alpha"), None),
        heading("h2", gone("Beta"), Some(&out)),
        heading("h3", text("Gamma"), None),
        old_equation,
        equation("e2"),
        {"id": "p", "content": {"type": "paragraph", "inlines": [
            text("See "), {"type": "cross_ref", "target": "h3"},
            text(" and "), {"type": "cross_ref", "target": "h2"}, old_note, note("newnote"),
        ]}},
    ]);
    with_layout(&blocks, |_, pieces| {
        let all: String = pieces
            .iter()
            .map(|p| p.text.as_str())
            .collect::<Vec<_>>()
            .join("|");
        let count = |t: &str| pieces.iter().filter(|p| p.text.contains(t)).count();
        assert_eq!((count("Gamma"), count("Beta")), (2, 1), "{all}");
        assert_eq!(count("oldnote"), 0, "{all}");
        assert!(all.ends_with("†|1"), "the new note is the first: {all}");
        assert!(all.contains("missing reference"), "{all}");
        assert!(!all.contains("(2)"), "{all}");
    });
}

#[test]
fn an_equation_that_was_taken_out_is_still_drawn() {
    let by = json!({"author": "Rana", "at": "2026-12-26T21:30:00+06:00"});
    let blocks = json!([{"id": "e", "track": {"deleted": by},
        "content": {"type": "equation", "latex": "a=b"}}]);
    with_layout(&blocks, |_, pieces| {
        let all: String = pieces.iter().map(|p| p.text.as_str()).collect();
        assert_eq!(all, "𝑎=𝑏");
    });
}
