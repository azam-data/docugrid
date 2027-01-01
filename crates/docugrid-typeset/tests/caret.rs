//! Placing the caret and selecting on the laid-out pages (Phase 7 part 2).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use docugrid_ast::Document;
use docugrid_charts::ChartSet;
use docugrid_media::AssetStore;
use docugrid_typeset::job::STACK_SIZE;
use docugrid_typeset::{
    CaretBox, CaretHit, CaretMove, ColumnAlign, DocumentData, ExportPreset, FigureCache, HiddenAt,
    HiddenCall, HiddenEnd, HiddenKind, Input, LiveLayout, Merges, Moved, NoData, Slot, TableColumn,
    TableData, TextPlace, TextPos, Theme, prepare_live,
};
use serde_json::{Value, json};

const LONG: &str = "Funding stayed stable and well spread across the year, \
    with deposits growing in every quarter and borrowing kept to a minimum.";
const BANGLA: &str = "তারল্য পরিস্থিতি স্থিতিশীল রয়েছে";
const ARABIC: &str = "السيولة مستقرة";
/// Long paragraphs, enough to fill more than one page.
const PARAS: usize = 30;

fn t(s: &str) -> Value {
    json!({"type": "text", "text": s})
}

fn para(id: &str, inlines: Value) -> Value {
    json!({"id": id, "content": {"type": "paragraph", "inlines": inlines}})
}

/// A heading, a paragraph with a bold word and a footnote, a nested list,
/// Bangla and Arabic paragraphs, enough text to fill the first page, then
/// a page break and one more paragraph.
fn document() -> Document {
    document_with(false)
}

/// As [`document`], after a contents page when `contents`.
fn document_with(contents: bool) -> Document {
    let mut blocks = vec![
        json!({"id": "h1", "content": {"type": "heading", "level": 1, "inlines": [t("Quarterly report")]}}),
        para(
            "p1",
            json!([
                t("Hello "),
                {"type": "text", "text": "world", "marks": {"bold": true}},
                {"type": "footnote", "inlines": [t("Footnote text")]},
                t(" and more."),
            ]),
        ),
        json!({"id": "l1", "content": {"type": "list", "ordered": false, "items": [
            {"inlines": [t("First item")], "children": [{"inlines": [t("Nested item")]}]},
        ]}}),
        json!({"id": "bn", "lang": "bn", "content": {"type": "paragraph", "inlines": [t(BANGLA)]}}),
        json!({"id": "ar", "lang": "ar", "dir": "rtl", "content": {"type": "paragraph", "inlines": [t(ARABIC)]}}),
    ];
    for i in 0..PARAS {
        blocks.push(para(&format!("long{i}"), json!([t(LONG), t(" "), t(LONG)])));
    }
    blocks.push(json!({"id": "pb", "content": {"type": "page_break"}}));
    blocks.push(para("after", json!([t("After the break")])));
    let mut sections =
        vec![json!({"id": "s1", "master_page": "report-body", "title": "Body", "blocks": blocks})];
    if contents {
        sections.insert(
            0,
            json!({"id": "front", "master_page": "front-matter", "title": "Contents", "blocks": []}),
        );
    }
    let v = json!({"schema_version": 1, "title": "Test", "comments": [], "sections": sections});
    Document::from_json(&serde_json::to_vec(&v).unwrap()).expect("valid document")
}

/// Runs `f` with `document()` laid out live, on a thread with the stack a
/// layout needs.
fn with_layout<T: Send + 'static>(f: impl FnOnce(&LiveLayout) -> T + Send + 'static) -> T {
    with_layout_of(document, f)
}

/// As [`with_layout`], for the document `make` makes.
fn with_layout_of<T: Send + 'static>(
    make: impl FnOnce() -> Document + Send + 'static,
    f: impl FnOnce(&LiveLayout) -> T + Send + 'static,
) -> T {
    with_layout_using(make, NoData, f)
}

/// As [`with_layout_of`], with Calc's tables and values from `data`.
fn with_layout_using<T: Send + 'static>(
    make: impl FnOnce() -> Document + Send + 'static,
    data: impl DocumentData + Send + 'static,
    f: impl FnOnce(&LiveLayout) -> T + Send + 'static,
) -> T {
    with_layout_and_assets(make, data, AssetStore::new(), f)
}

/// As [`with_layout_using`], with pictures from `assets`.
fn with_layout_and_assets<T: Send + 'static>(
    make: impl FnOnce() -> Document + Send + 'static,
    data: impl DocumentData + Send + 'static,
    assets: AssetStore,
    f: impl FnOnce(&LiveLayout) -> T + Send + 'static,
) -> T {
    std::thread::Builder::new()
        .stack_size(STACK_SIZE)
        .spawn(move || {
            let document = make();
            let theme = Theme::default();
            let input = Input {
                document: &document,
                theme: &theme,
                data: &data,
                charts: &ChartSet::default(),
                assets: &assets,
                preset: ExportPreset::Digital,
                fonts: docugrid_typeset::pcfonts::DocFonts::none(),
            };
            let live = prepare_live(input, &mut FigureCache::new()).unwrap();
            assert!(!live.prepared.markup.contains('\u{1}'), "no run marks left");
            let markup = live.prepared.markup.clone();
            let mut layout = LiveLayout::new(live.prepared);
            layout.update(&markup, live.text).unwrap();
            f(&layout)
        })
        .unwrap()
        .join()
        .unwrap()
}

fn place(block: &str, slot: Slot, inlines: &[usize]) -> TextPlace {
    TextPlace {
        block: docugrid_ast::BlockId::new(block).unwrap(),
        slot,
        inlines: inlines.to_vec(),
    }
}

/// The run of `place` in `layout`.
fn run_of(layout: &LiveLayout, place: &TextPlace) -> usize {
    let caret = docugrid_typeset::Caret {
        place: place.clone(),
        offset: 0,
    };
    layout.text_map().pos(&caret).expect("text is laid out").run
}

/// Clicks just inside the letter that starts at `pos` (LTR text).
fn click_at(layout: &LiveLayout, pos: TextPos) -> CaretHit {
    let b = layout.caret_box(pos).expect("caret box");
    layout
        .caret_at(b.page, b.x + 0.5, f64::midpoint(b.top, b.bottom))
        .expect("a caret")
}

#[test]
fn every_text_of_the_document_becomes_a_run() {
    with_layout(|layout| {
        // h1, p1 (3 texts + footnote), l1 (2), bn, ar, the long paragraphs
        // (3 each), after.
        assert_eq!(layout.text_map().len(), 1 + 4 + 2 + 2 + PARAS * 3 + 1);
        for (block, slot, inlines) in [
            ("h1", Slot::Body, vec![0]),
            ("p1", Slot::Body, vec![1]),
            ("p1", Slot::Body, vec![2, 0]),
            ("l1", Slot::Item(vec![0]), vec![0]),
            ("l1", Slot::Item(vec![0, 0]), vec![0]),
            ("after", Slot::Body, vec![0]),
        ] {
            run_of(layout, &place(block, slot, &inlines));
        }
    });
}

#[test]
fn a_click_puts_the_caret_in_the_right_block_and_letter() {
    with_layout(|layout| {
        for (place, offsets) in [
            (place("h1", Slot::Body, &[0]), vec![0, 4, 9]),
            (place("p1", Slot::Body, &[1]), vec![0, 3]),
            (place("p1", Slot::Body, &[2, 0]), vec![0, 9]),
            (place("l1", Slot::Item(vec![0, 0]), &[0]), vec![0, 7]),
            (place("after", Slot::Body, &[0]), vec![0, 6]),
        ] {
            let run = run_of(layout, &place);
            for offset in offsets {
                let pos = TextPos { run, offset };
                let hit = click_at(layout, pos);
                assert_eq!(hit.pos, pos, "{place:?} at {offset}");
                assert_eq!(hit.caret.place, place);
                assert_eq!(hit.caret.offset, offset);
                assert!(hit.distance.abs() < f64::EPSILON, "on the letter");
            }
        }
        // The far half of the last letter puts the caret after it.
        let run = run_of(layout, &place("after", Slot::Body, &[0]));
        let end = "After the break".len();
        let b = layout.caret_box(TextPos { run, offset: end }).unwrap();
        let hit = layout.caret_at(b.page, b.x - 0.5, b.top + 1.0).unwrap();
        assert_eq!(hit.pos, TextPos { run, offset: end });
        // Right of the line's end: the caret goes to the end of the line.
        let hit = layout.caret_at(b.page, b.x + 200.0, b.top + 1.0).unwrap();
        assert_eq!(hit.pos, TextPos { run, offset: end });
        assert!(hit.distance > 100.0);
    });
}

#[test]
fn a_click_on_page_furniture_lands_on_document_text() {
    with_layout(|layout| {
        let page = layout.document().unwrap().pages()[0].frame.size();
        // The bottom edge, where the page number is.
        let hit = layout
            .caret_at(0, page.x.to_pt() / 2.0, page.y.to_pt() - 20.0)
            .unwrap();
        assert!(layout.text_map().caret(hit.pos).is_some());
        // The nearest line of the document's own text: since Phase 9 part 2
        // a click goes to the nearest line first, here the footnote at the
        // page's foot.
        assert_eq!(hit.caret.place.block.as_str(), "p1", "{hit:?}");
        assert_eq!(hit.caret.place.inlines, vec![2, 0], "the footnote");
        assert!(layout.caret_at(99, 10.0, 10.0).is_none(), "no such page");
    });
}

#[test]
fn bangla_and_arabic_carets_fall_between_letters() {
    with_layout(|layout| {
        let bn = run_of(layout, &place("bn", Slot::Body, &[0]));
        let start = layout.caret_box(TextPos { run: bn, offset: 0 }).unwrap();
        let end = layout
            .caret_box(TextPos {
                run: bn,
                offset: BANGLA.len(),
            })
            .unwrap();
        assert!(start.x < end.x, "Bangla runs left to right");
        let y = f64::midpoint(start.top, start.bottom);
        let mut x = start.x - 2.0;
        while x < end.x + 2.0 {
            let hit = layout.caret_at(start.page, x, y).unwrap();
            assert_eq!(hit.pos.run, bn);
            assert!(
                BANGLA.is_char_boundary(hit.pos.offset),
                "{} at {x}",
                hit.pos.offset
            );
            assert!(
                layout.caret_box(hit.pos).is_some(),
                "a clicked place can be drawn ({})",
                hit.pos.offset
            );
            x += 0.7;
        }

        let ar = run_of(layout, &place("ar", Slot::Body, &[0]));
        let first = layout.caret_box(TextPos { run: ar, offset: 0 }).unwrap();
        let last = layout
            .caret_box(TextPos {
                run: ar,
                offset: ARABIC.len(),
            })
            .unwrap();
        assert!(first.x > last.x, "Arabic starts on the right");
        let y = f64::midpoint(first.top, first.bottom);
        let hit = layout.caret_at(first.page, first.x - 0.3, y).unwrap();
        assert_eq!(
            hit.pos,
            TextPos { run: ar, offset: 0 },
            "right edge: before the first letter"
        );
        let hit = layout.caret_at(first.page, last.x + 0.3, y).unwrap();
        assert_eq!(
            hit.pos,
            TextPos {
                run: ar,
                offset: ARABIC.len()
            }
        );
    });
}

#[test]
fn a_selection_runs_across_pages() {
    with_layout(|layout| {
        let pages = layout.document().unwrap().pages().len();
        assert!(pages >= 3, "{pages} pages");
        let from = TextPos {
            run: run_of(layout, &place("p1", Slot::Body, &[1])),
            offset: 2,
        };
        let to = TextPos {
            run: run_of(layout, &place("after", Slot::Body, &[0])),
            offset: 5,
        };
        let boxes = layout.selection(from, to);
        assert_eq!(boxes, layout.selection(to, from), "either order");
        let on: Vec<usize> = boxes.iter().map(|b| b.page).collect();
        assert_eq!(on.first(), Some(&0));
        assert_eq!(on.last(), Some(&(pages - 1)));
        assert!(on.windows(2).all(|w| w[0] <= w[1]), "in page order");
        // One box a line: lines of the long paragraphs are joined.
        let first_page = boxes.iter().filter(|b| b.page == 0).count();
        assert!(first_page < 80, "{first_page} boxes on page 1");
        for b in &boxes {
            assert!(b.left < b.right && b.top < b.bottom, "{b:?}");
        }

        // The selection starts at the caret's place and ends at the other.
        let start = layout.caret_box(from).unwrap();
        let first = boxes[0];
        assert!((first.left - start.x).abs() < 0.01 && first.top <= start.top);
        let end = layout.caret_box(to).unwrap();
        let last = boxes[boxes.len() - 1];
        assert!((last.right - end.x).abs() < 0.01, "{last:?} vs {end:?}");

        // "After" only: one box on the last page.
        let word = layout.selection(TextPos { offset: 0, ..to }, to);
        assert_eq!(word.len(), 1);
        assert!(
            (word[0].left - layout.caret_box(TextPos { offset: 0, ..to }).unwrap().x).abs() < 0.01
        );
        assert!(layout.selection(to, to).is_empty());
    });
}

#[test]
fn the_contents_page_copy_of_a_heading_is_not_its_text() {
    with_layout_of(
        || document_with(true),
        |layout| {
            let heading = run_of(layout, &place("h1", Slot::Body, &[0]));
            let pos = TextPos {
                run: heading,
                offset: 0,
            };
            let caret = layout.caret_box(pos).unwrap();
            assert!(
                caret.page >= 1,
                "the heading itself, not its contents entry"
            );
            assert_eq!(click_at(layout, pos).pos, pos);
            // The contents page shows only copies: no caret there, though
            // the heading's entry is on it.
            let contents = &layout.document().unwrap().pages()[0].frame;
            let (w, h) = (contents.width().to_pt(), contents.height().to_pt());
            let literal = "\"Quarterly report\"".len();
            let mut entry = false;
            for row in 0..(h / 6.0) as usize {
                for x in [w * 0.2, w * 0.4] {
                    let y = row as f64 * 6.0;
                    entry |= layout
                        .hit(0, x, y)
                        .is_some_and(|hit| hit.distance < 0.01 && hit.node.len() == literal);
                    assert!(layout.caret_at(0, x, y).is_none(), "at {x}, {y}");
                }
            }
            assert!(entry, "the contents page lists the heading");
            let whole = layout.selection(
                pos,
                TextPos {
                    run: heading,
                    offset: 9,
                },
            );
            assert!(whole.iter().all(|b| b.page == caret.page), "{whole:?}");
        },
    );
}

// ---------------------------------------------------------------- keys (part 4)

/// Where `step` moves the caret from `pos`, with no box shown yet.
fn key(layout: &LiveLayout, pos: TextPos, step: CaretMove) -> Moved {
    layout
        .move_caret(pos, None, step, None)
        .unwrap_or_else(|| panic!("{step:?} from {pos:?} moved nowhere"))
}

#[test]
fn right_and_left_step_one_letter_and_on_into_the_next_text() {
    with_layout(|layout| {
        let hello = run_of(layout, &place("p1", Slot::Body, &[0]));
        let world = run_of(layout, &place("p1", Slot::Body, &[1]));
        let more = run_of(layout, &place("p1", Slot::Body, &[3]));
        let at = |run, offset| TextPos { run, offset };

        assert_eq!(
            key(layout, at(hello, 0), CaretMove::Right).pos,
            at(hello, 1)
        );
        // "Hello " ends where the bold "world" starts: one press goes past
        // its first letter, not to the same place again.
        let past = key(layout, at(hello, 6), CaretMove::Right);
        assert_eq!(past.pos, at(world, 1));
        assert!(past.at.is_some(), "drawn on the page");
        assert_eq!(key(layout, at(world, 0), CaretMove::Left).pos, at(hello, 5));
        // The footnote's text after "world" is skipped.
        assert_eq!(key(layout, at(world, 5), CaretMove::Right).pos, at(more, 1));

        // From the paragraph's end into the list's first item.
        let item = run_of(layout, &place("l1", Slot::Item(vec![0]), &[0]));
        let end = at(more, " and more.".len());
        assert_eq!(key(layout, end, CaretMove::Right).pos, at(item, 0));
        assert_eq!(key(layout, at(item, 0), CaretMove::Left).pos, end);
    });
}

#[test]
fn bangla_and_arabic_keys_step_over_whole_letters() {
    with_layout(|layout| {
        let bn = run_of(layout, &place("bn", Slot::Body, &[0]));
        let mut pos = TextPos { run: bn, offset: 0 };
        let mut presses = 0;
        while pos.run == bn && pos.offset < BANGLA.len() {
            let moved = key(layout, pos, CaretMove::Right);
            assert!(moved.pos > pos, "always forward");
            if moved.pos.run == bn {
                assert!(BANGLA.is_char_boundary(moved.pos.offset));
                assert!(moved.at.is_some(), "every stop is drawn");
            }
            pos = moved.pos;
            presses += 1;
        }
        // Conjuncts and vowel signs are one step each, so fewer presses
        // than characters.
        assert!(presses < BANGLA.chars().count(), "{presses} presses");

        // In Arabic, Right moves the caret right on the page, which is
        // back in the text.
        let ar = run_of(layout, &place("ar", Slot::Body, &[0]));
        let end = TextPos {
            run: ar,
            offset: ARABIC.len(),
        };
        let from = layout.caret_box(end).unwrap();
        let moved = key(layout, end, CaretMove::Right);
        assert_eq!(moved.pos.run, ar);
        assert!(moved.pos.offset < ARABIC.len());
        assert!(ARABIC.is_char_boundary(moved.pos.offset));
        assert!(
            moved.at.unwrap().x > from.x,
            "{:?} after {from:?}",
            moved.at
        );
        assert_eq!(key(layout, moved.pos, CaretMove::Left).pos, end);
    });
}

#[test]
fn a_place_inside_joined_letters_is_drawn_after_them() {
    with_layout(|layout| {
        let bn = run_of(layout, &place("bn", Slot::Body, &[0]));
        // The caret's stops: every edge Right steps to.
        let mut stops = vec![0];
        let mut pos = TextPos { run: bn, offset: 0 };
        while pos.offset < BANGLA.len() {
            pos = key(layout, pos, CaretMove::Right).pos;
            assert_eq!(pos.run, bn);
            stops.push(pos.offset);
        }
        let mut inside = 0;
        for (offset, _) in BANGLA.char_indices() {
            if stops.contains(&offset) {
                continue;
            }
            inside += 1;
            let next = *stops.iter().find(|s| **s > offset).unwrap();
            let at = layout
                .caret_box(TextPos { run: bn, offset })
                .expect("drawn inside a conjunct");
            let after = layout
                .caret_box(TextPos {
                    run: bn,
                    offset: next,
                })
                .unwrap();
            assert!(
                (at.x - after.x).abs() < 0.01,
                "{offset}: {at:?} vs {after:?}"
            );
            let moved = key(layout, TextPos { run: bn, offset }, CaretMove::Right);
            assert_eq!(
                moved.pos.offset, next,
                "Right from inside goes past the letter"
            );
        }
        assert!(inside > 0, "the text has joined letters");
    });
}

#[test]
fn up_and_down_keep_to_the_column_and_cross_pages() {
    with_layout(|layout| {
        let h1 = run_of(layout, &place("h1", Slot::Body, &[0]));
        let hello = run_of(layout, &place("p1", Slot::Body, &[0]));
        let start = TextPos { run: h1, offset: 0 };
        // Down from the heading's start lands at the start of the line
        // below (the heading's number may push its text a little right).
        let down = key(layout, start, CaretMove::Down);
        assert_eq!(down.pos.run, hello);
        assert!(down.pos.offset <= 2, "{down:?}");
        assert_eq!(key(layout, down.pos, CaretMove::Up).pos.run, h1);
        // Up on the first line goes to its start; Down on the last to its
        // end.
        let mid = TextPos { run: h1, offset: 4 };
        assert_eq!(key(layout, mid, CaretMove::Up).pos, start);

        // Down line by line through the long paragraphs, keeping near the
        // same distance across, until the next page.
        let long = run_of(layout, &place("long0", Slot::Body, &[0]));
        let mut pos = TextPos {
            run: long,
            offset: 20,
        };
        let first = layout.caret_box(pos).unwrap();
        let mut shown = first;
        let mut lines = 0;
        while shown.page == first.page {
            let moved = layout
                .move_caret(pos, Some(shown), CaretMove::Down, Some(first.x))
                .expect("a line below");
            let at = moved.at.unwrap();
            assert!(at.page > shown.page || at.top > shown.top, "moves down");
            assert!((at.x - first.x).abs() < 12.0, "{at:?} vs {first:?}");
            assert!(moved.pos > pos, "on in the text");
            pos = moved.pos;
            shown = at;
            lines += 1;
            assert!(lines < 200, "reached the next page");
        }
        assert_eq!(shown.page, first.page + 1);
    });
}

#[test]
fn home_end_and_the_document_ends() {
    with_layout(|layout| {
        let long = run_of(layout, &place("long3", Slot::Body, &[0]));
        let pos = TextPos {
            run: long,
            offset: 60,
        };
        let shown = layout.caret_box(pos).unwrap();
        let home = key(layout, pos, CaretMove::LineStart);
        let end = key(layout, pos, CaretMove::LineEnd);
        let (h, e) = (home.at.unwrap(), end.at.unwrap());
        assert!(home.pos < pos && pos < end.pos, "{home:?} {end:?}");
        assert!((h.top - shown.top).abs() < 0.01 && (e.top - shown.top).abs() < 0.01);
        assert!(h.x < shown.x && shown.x < e.x);
        // End shows the caret at the line's end even where the next line
        // starts at the same place in the text; Home from there stays on
        // that line.
        let again = layout
            .move_caret(end.pos, end.at, CaretMove::LineStart, None)
            .unwrap();
        assert_eq!(again.pos, home.pos);

        let first = run_of(layout, &place("h1", Slot::Body, &[0]));
        let last = run_of(layout, &place("after", Slot::Body, &[0]));
        assert_eq!(
            key(layout, pos, CaretMove::DocStart).pos,
            TextPos {
                run: first,
                offset: 0
            }
        );
        assert_eq!(
            key(layout, pos, CaretMove::DocEnd).pos,
            TextPos {
                run: last,
                offset: "After the break".len()
            }
        );
        let end = TextPos {
            run: last,
            offset: "After the break".len(),
        };
        assert!(
            layout
                .move_caret(end, None, CaretMove::Right, None)
                .is_none()
        );
    });
}

#[test]
fn a_selection_copies_as_plain_text() {
    with_layout(|layout| {
        let h1 = run_of(layout, &place("h1", Slot::Body, &[0]));
        let hello = run_of(layout, &place("p1", Slot::Body, &[0]));
        let more = run_of(layout, &place("p1", Slot::Body, &[3]));
        let item = run_of(layout, &place("l1", Slot::Item(vec![0]), &[0]));
        let at = |run, offset| TextPos { run, offset };
        // The footnote's text is left out; blocks go on lines of their own.
        assert_eq!(
            layout.text_between(at(h1, 10), at(more, " and more.".len())),
            "report\nHello world and more."
        );
        // Either order.
        assert_eq!(
            layout.text_between(at(item, 5), at(hello, 0)),
            "Hello world and more.\nFirst"
        );
        assert_eq!(layout.text_between(at(hello, 2), at(hello, 2)), "");
    });
}

// ---------------------------------------------------- loose ends (part 5)

#[test]
fn ctrl_arrows_step_a_word() {
    with_layout(|layout| {
        let hello = run_of(layout, &place("p1", Slot::Body, &[0]));
        let world = run_of(layout, &place("p1", Slot::Body, &[1]));
        let more = run_of(layout, &place("p1", Slot::Body, &[3]));
        let at = |run, offset| TextPos { run, offset };
        // "Hello |world| and more.": the bold "world" is a word of its own
        // (the end of "Hello " is the same place as the start of "world").
        assert_eq!(
            key(layout, at(hello, 0), CaretMove::WordRight).pos,
            at(hello, 6)
        );
        // From inside "world", past the footnote, to "and".
        assert_eq!(
            key(layout, at(world, 2), CaretMove::WordRight).pos,
            at(more, 1)
        );
        // Then "more.", then the paragraph's end, then the list's first
        // item.
        let more_word = key(layout, at(more, 1), CaretMove::WordRight).pos;
        assert_eq!(more_word, at(more, 5));
        let end = key(layout, more_word, CaretMove::WordRight).pos;
        assert_eq!(end, at(more, " and more.".len()));
        let item = run_of(layout, &place("l1", Slot::Item(vec![0]), &[0]));
        assert_eq!(key(layout, end, CaretMove::WordRight).pos, at(item, 0));

        // Left: to the start of the word, then the one before.
        assert_eq!(
            key(layout, at(more, 3), CaretMove::WordLeft).pos,
            at(more, 1)
        );
        assert_eq!(
            key(layout, at(more, 1), CaretMove::WordLeft).pos,
            at(world, 0)
        );
        assert_eq!(
            key(layout, at(world, 0), CaretMove::WordLeft).pos,
            at(hello, 0)
        );

        // Bangla: every stop is a word's start, between whole letters.
        let bn = run_of(layout, &place("bn", Slot::Body, &[0]));
        let words: Vec<usize> = BANGLA.match_indices(' ').map(|(i, _)| i + 1).collect();
        let mut pos = at(bn, 0);
        for want in &words {
            pos = key(layout, pos, CaretMove::WordRight).pos;
            assert_eq!(pos, at(bn, *want));
        }
        // Arabic: Ctrl+Left moves left on the page, which is on in the
        // text.
        let ar = run_of(layout, &place("ar", Slot::Body, &[0]));
        let next = key(layout, at(ar, 0), CaretMove::WordLeft).pos;
        assert_eq!(next, at(ar, ARABIC.find(' ').unwrap() + 1));
    });
}

#[test]
fn page_keys_go_a_page_at_the_same_height() {
    with_layout(|layout| {
        let long = run_of(layout, &place("long2", Slot::Body, &[0]));
        let pos = TextPos {
            run: long,
            offset: 30,
        };
        let shown = layout.caret_box(pos).unwrap();
        let down = key(layout, pos, CaretMove::PageDown);
        let at = down.at.unwrap();
        assert_eq!(at.page, shown.page + 1);
        assert!(down.pos > pos);
        assert!((at.top - shown.top).abs() < 30.0, "{at:?} vs {shown:?}");
        assert!((at.x - shown.x).abs() < 12.0, "{at:?} vs {shown:?}");
        let up = layout
            .move_caret(down.pos, down.at, CaretMove::PageUp, Some(shown.x))
            .unwrap();
        assert_eq!(up.at.unwrap().page, shown.page);
        // On the first page, Page Up goes to the document's start; on the
        // last, Page Down to its end.
        let h1 = run_of(layout, &place("h1", Slot::Body, &[0]));
        assert_eq!(
            key(layout, up.pos, CaretMove::PageUp).pos,
            TextPos { run: h1, offset: 0 }
        );
        let last = run_of(layout, &place("after", Slot::Body, &[0]));
        let start = TextPos {
            run: last,
            offset: 0,
        };
        assert_eq!(
            key(layout, start, CaretMove::PageDown).pos,
            TextPos {
                run: last,
                offset: "After the break".len()
            }
        );
    });
}

/// Two columns of paragraphs, then a heading across both.
fn columns_document() -> Document {
    let mut blocks = Vec::new();
    for i in 0..6 {
        blocks.push(para(&format!("c{i}"), json!([t(LONG)])));
    }
    blocks.push(json!({"id": "cb", "content": {"type": "column_break"}}));
    for i in 6..10 {
        blocks.push(para(&format!("c{i}"), json!([t(LONG)])));
    }
    blocks.push(json!({"id": "wide", "span": true, "content": {"type": "heading", "level": 2, "inlines": [t("Wide heading")]}}));
    let v = json!({"schema_version": 1, "title": "Test", "comments": [], "sections": [{
        "id": "s1", "master_page": "report-body", "title": "Body",
        "columns": {"count": 2, "gap_mm": 8},
        "blocks": blocks
    }]});
    Document::from_json(&serde_json::to_vec(&v).unwrap()).expect("valid document")
}

#[test]
fn down_at_a_columns_bottom_goes_to_the_next_columns_top() {
    with_layout_of(columns_document, |layout| {
        // The last letter of the left column's last paragraph.
        let c5 = run_of(layout, &place("c5", Slot::Body, &[0]));
        let end = TextPos {
            run: c5,
            offset: LONG.len(),
        };
        let bottom = layout.caret_box(end).unwrap();
        let down = layout
            .move_caret(end, Some(bottom), CaretMove::Down, None)
            .expect("moves");
        let c6 = run_of(layout, &place("c6", Slot::Body, &[0]));
        assert_eq!(down.pos, TextPos { run: c6, offset: 0 });
        let top = down.at.unwrap();
        assert_eq!(top.page, bottom.page);
        assert!(
            top.top < bottom.top && top.x > bottom.x,
            "{top:?} {bottom:?}"
        );
        // Up from there goes back to the left column's bottom.
        let up = layout
            .move_caret(down.pos, down.at, CaretMove::Up, None)
            .unwrap();
        assert_eq!(up.pos, end);
        assert!((up.at.unwrap().top - bottom.top).abs() < 0.01);

        // Down inside the right column stays in it, though the left
        // column's lines are at the same heights.
        let mid = TextPos {
            run: c6,
            offset: 20,
        };
        let next = key(layout, mid, CaretMove::Down);
        assert_eq!(next.pos.run, c6);
        assert!(next.at.unwrap().x > bottom.x, "{next:?}");

        // Down at the right column's bottom goes to the wide heading.
        let c9 = run_of(layout, &place("c9", Slot::Body, &[0]));
        let end9 = TextPos {
            run: c9,
            offset: LONG.len(),
        };
        let wide = run_of(layout, &place("wide", Slot::Body, &[0]));
        let below = layout
            .move_caret(end9, layout.caret_box(end9), CaretMove::Down, None)
            .unwrap();
        assert_eq!(below.pos.run, wide);
    });
}

const MIXED_LTR: &str = "Liquidity ratio السيولة مستقرة today";
const MIXED_RTL: &str = "نسبة LCR بلغت 135 في المئة";

/// An English paragraph with an Arabic phrase, an Arabic paragraph with an
/// English word and a number, and a paragraph after them (Phase 9 part 5).
fn mixed_document() -> Document {
    let blocks = vec![
        para("ltr", json!([t(MIXED_LTR)])),
        json!({"id": "rtl", "lang": "ar", "dir": "rtl", "content": {"type": "paragraph", "inlines": [t(MIXED_RTL)]}}),
        para("after", json!([t("After them")])),
    ];
    let v = json!({"schema_version": 1, "title": "Test", "comments": [],
        "sections": [{"id": "s1", "master_page": "report-body", "title": "Body", "blocks": blocks}]});
    Document::from_json(&serde_json::to_vec(&v).unwrap()).expect("valid document")
}

/// Presses `step` from `pos` (shown where the caret box puts it) until the
/// caret leaves the line; the places on the line, with where each is drawn.
fn walk_line(layout: &LiveLayout, pos: TextPos, step: CaretMove) -> Vec<(TextPos, f64)> {
    let start = layout.caret_box(pos).unwrap();
    let (mut pos, mut at) = (pos, start);
    let mut out = vec![(pos, at.x)];
    for _ in 0..200 {
        let moved = layout.move_caret(pos, Some(at), step, None).unwrap();
        let next = moved.at.unwrap();
        if (next.top - start.top).abs() > 0.01 || moved.pos.run != pos.run {
            return out;
        }
        (pos, at) = (moved.pos, next);
        out.push((pos, at.x));
    }
    panic!("never left the line");
}

#[test]
fn a_number_or_english_word_in_arabic_runs_left_to_right() {
    with_layout_of(mixed_document, |layout| {
        let rtl = run_of(layout, &place("rtl", Slot::Body, &[0]));
        let x = |offset| layout.caret_box(TextPos { run: rtl, offset }).unwrap().x;
        let lcr = MIXED_RTL.find("LCR").unwrap();
        let num = MIXED_RTL.find("135").unwrap();
        assert!(x(lcr) < x(lcr + 2), "LCR starts on its left");
        assert!(x(num) < x(num + 2), "135 starts on its left");
        assert!(x(0) > x("نسبة".len()), "Arabic starts on the right");
        // And an Arabic phrase in English text runs right to left.
        let ltr = run_of(layout, &place("ltr", Slot::Body, &[0]));
        let ar = MIXED_LTR.find('ا').unwrap();
        let b = |offset| layout.caret_box(TextPos { run: ltr, offset }).unwrap().x;
        assert!(
            b(ar) > b(ar + 'ا'.len_utf8()),
            "Arabic in English starts on the right"
        );
    });
}

#[test]
fn arrows_in_mixed_lines_move_the_way_they_point() {
    with_layout_of(mixed_document, |layout| {
        for (block, text, step) in [
            ("ltr", MIXED_LTR, CaretMove::Right),
            ("rtl", MIXED_RTL, CaretMove::Left),
        ] {
            let run = run_of(layout, &place(block, Slot::Body, &[0]));
            let line = walk_line(layout, TextPos { run, offset: 0 }, step);
            for pair in line.windows(2) {
                let ((_, a), (pos, b)) = (pair[0], pair[1]);
                assert!(text.is_char_boundary(pos.offset), "{block}: {pos:?}");
                if step == CaretMove::Right {
                    assert!(b > a + 0.01, "{block}: {b} after {a}");
                } else {
                    assert!(b < a - 0.01, "{block}: {b} after {a}");
                }
            }
            let letters = text.chars().filter(|c| !c.is_whitespace()).count();
            assert!(line.len() > letters / 2, "{block}: {} stops", line.len());
            // Back the other way retraces the same places on the page.
            let back = if step == CaretMove::Right {
                CaretMove::Left
            } else {
                CaretMove::Right
            };
            let (last, x) = *line.last().unwrap();
            let shown = layout.caret_box(last).unwrap();
            let moved = layout
                .move_caret(last, Some(CaretBox { x, ..shown }), back, None)
                .unwrap();
            let (_, before) = line[line.len() - 2];
            assert!((moved.at.unwrap().x - before).abs() < 0.01, "{block}: back");
        }
        // Past the line's end the caret goes on into the next paragraph:
        // past the left end of the Arabic line, Left goes on to "After".
        let rtl = run_of(layout, &place("rtl", Slot::Body, &[0]));
        let after = run_of(layout, &place("after", Slot::Body, &[0]));
        let line = walk_line(
            layout,
            TextPos {
                run: rtl,
                offset: 0,
            },
            CaretMove::Left,
        );
        let (last, x) = *line.last().unwrap();
        let shown = layout.caret_box(last).unwrap();
        let moved = layout
            .move_caret(last, Some(CaretBox { x, ..shown }), CaretMove::Left, None)
            .unwrap();
        assert_eq!(moved.pos.run, after);
    });
}

#[test]
fn a_click_where_directions_meet_draws_the_caret_where_clicked() {
    with_layout_of(mixed_document, |layout| {
        let ltr = run_of(layout, &place("ltr", Slot::Body, &[0]));
        let space = "Liquidity ratio".len();
        // The caret just right of the space before the Arabic phrase.
        let from = TextPos {
            run: ltr,
            offset: space,
        };
        let moved = layout
            .move_caret(from, None, CaretMove::Right, None)
            .unwrap();
        assert_eq!(moved.pos.offset, space + 1);
        let at = moved.at.unwrap();
        let hit = layout
            .caret_at(at.page, at.x - 0.3, f64::midpoint(at.top, at.bottom))
            .unwrap();
        assert_eq!(hit.pos, moved.pos);
        assert!((hit.at.unwrap().x - at.x).abs() < 0.01, "{hit:?} {at:?}");
        // The same place in the text is also the Arabic phrase's start, on
        // its right: drawn there when not clicked, as the next word starts.
        let drawn = layout.caret_box(hit.pos).unwrap();
        assert!(drawn.x > at.x + 20.0, "{drawn:?}");

        // After the phrase's last letter, before " today", the caret is
        // drawn by that letter (on the phrase's left), where the next
        // Arabic letter typed goes.
        let end = MIXED_LTR.find(" today").unwrap();
        let drawn = layout
            .caret_box(TextPos {
                run: ltr,
                offset: end,
            })
            .unwrap();
        assert!((drawn.x - at.x).abs() < 1.0, "{drawn:?} {at:?}");
    });
}

/// One Calc table, "Sales", with a quarter and a profit column.
struct SalesData;

impl DocumentData for SalesData {
    fn pill(&self, _reference: &str) -> Option<String> {
        None
    }

    fn table(&self, name: &str) -> Option<TableData> {
        (name == "Sales").then(|| TableData {
            columns: vec![
                TableColumn {
                    header: "Quarter".into(),
                    align: ColumnAlign::Start,
                },
                TableColumn {
                    header: "Profit".into(),
                    align: ColumnAlign::End,
                },
            ],
            rows: vec![
                vec!["Q1".into(), "1,250".into()],
                vec!["Q2".into(), String::new()],
            ],
            styles: Vec::new(),
            header_styles: Vec::new(),
            merges: Merges::default(),
            places: None,
        })
    }
}

/// Phase 10 part 1: a click on a table cell's text names the cell (row 0
/// the header row), so the pages can edit it in Calc; an empty cell too.
#[test]
fn a_click_on_a_table_cell_names_the_cell() {
    let make = || {
        let v = json!({"schema_version": 1, "title": "Test", "comments": [], "sections": [
            {"id": "s1", "master_page": "report-body", "title": "Body", "blocks": [
                para("p1", json!([t("Before the table")])),
                {"id": "tb", "content": {"type": "table", "table": "Sales"}},
            ]},
        ]});
        Document::from_json(&serde_json::to_vec(&v).unwrap()).expect("valid document")
    };
    with_layout_using(make, SalesData, |layout| {
        for (row, col) in [(0, 0), (0, 1), (1, 0), (1, 1), (2, 0), (2, 1)] {
            let place = place("tb", Slot::Cell { row, col }, &[0]);
            let run = run_of(layout, &place);
            let hit = click_at(layout, TextPos { run, offset: 0 });
            assert_eq!(hit.caret.place, place, "cell {row},{col}");
        }
        // The paragraph before keeps its own text.
        let run = run_of(layout, &place("p1", Slot::Body, &[0]));
        let hit = click_at(layout, TextPos { run, offset: 0 });
        assert_eq!(hit.caret.place.slot, Slot::Body);
    });
}

/// A photo for the pictures tests: 1200 by 600 pixels, wider than the
/// column at its own size.
fn photo_assets() -> (AssetStore, String) {
    use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
    let img = RgbImage::from_fn(1200, 600, |x, y| {
        Rgb([(x % 256) as u8, (y % 256) as u8, 90])
    });
    let mut bytes = Vec::new();
    DynamicImage::ImageRgb8(img)
        .write_to(&mut std::io::Cursor::new(&mut bytes), ImageFormat::Png)
        .unwrap();
    let imported =
        docugrid_media::import(&bytes, &docugrid_media::ImportOptions::default()).unwrap();
    let mut store = AssetStore::new();
    let name = store.insert(imported);
    (store, name)
}

/// The picture's box on the pages, laid out with `width` (percent of the
/// column, or none).
fn picture_box(width: Option<u8>) -> Vec<docugrid_typeset::FigureBox> {
    let (assets, name) = photo_assets();
    let make = move || {
        let mut image = json!({"type": "image", "asset": name, "alt": "Branches", "caption": [t("Branch network")]});
        if let Some(w) = width {
            image["width"] = json!(w);
        }
        let v = json!({"schema_version": 1, "title": "Test", "comments": [], "sections": [
            {"id": "s1", "master_page": "report-body", "title": "Body", "blocks": [
                para("p1", json!([t("Before the picture")])),
                {"id": "pic", "content": image},
                para("p2", json!([t("After the picture")])),
            ]},
        ]});
        Document::from_json(&serde_json::to_vec(&v).unwrap()).expect("valid document")
    };
    with_layout_and_assets(make, NoData, assets, |layout| {
        (0..layout.page_sizes().len())
            .flat_map(|p| layout.figures(p))
            .collect()
    })
}

#[test]
fn a_picture_on_the_pages_is_found_with_its_box_and_width() {
    let full = picture_box(None);
    assert_eq!(full.len(), 1, "one picture: {full:?}");
    let f = &full[0];
    assert_eq!(f.block, "pic");
    assert!(f.right > f.left && f.bottom > f.top, "{f:?}");
    // Twice as wide as tall, as the photo is.
    let (w, h) = (f.right - f.left, f.bottom - f.top);
    assert!((w / h - 2.0).abs() < 0.05, "{w} x {h}");
    // At half the column's width it is half as wide (it was the column's
    // width at its own size), and still centred.
    let half = picture_box(Some(50));
    let g = &half[0];
    let gw = g.right - g.left;
    assert!((gw / w - 0.5).abs() < 0.02, "{gw} vs {w}");
    let (mid, gmid) = ((f.left + f.right) / 2.0, (g.left + g.right) / 2.0);
    assert!((mid - gmid).abs() < 1.0, "centred: {mid} vs {gmid}");
}

/// Phase TC: where a comment on a whole block points.
#[test]
fn a_block_is_found_with_its_box() {
    let (assets, name) = photo_assets();
    let make = move || {
        let image = json!({"type": "image", "asset": name, "alt": "Branches", "caption": [t("Branch network")]});
        let v = json!({"schema_version": 1, "title": "Test", "comments": [], "sections": [
            {"id": "s1", "master_page": "report-body", "title": "Body", "blocks": [
                para("p1", json!([t("Before the picture")])),
                {"id": "pic", "content": image},
                {"id": "eq", "content": {"type": "equation", "latex": "x^2"}},
                {"id": "br", "content": {"type": "page_break"}},
                para("p2", json!([t("On the next page")])),
            ]},
        ]});
        Document::from_json(&serde_json::to_vec(&v).unwrap()).expect("valid document")
    };
    let (boxes, pictures) = with_layout_and_assets(make, NoData, assets, |layout| {
        let ids = ["p2", "pic", "eq", "p1", "br", "gone"];
        let ids = ids.map(|id| docugrid_ast::BlockId::new(id).unwrap());
        (layout.block_boxes(&ids), layout.figures(0))
    });
    let found: Vec<_> = boxes.iter().map(|b| (b.block.as_str(), b.page)).collect();
    assert_eq!(found, [("p2", 1), ("pic", 0), ("eq", 0), ("p1", 0)]);
    // The picture itself, not its caption.
    assert_eq!(boxes[1], pictures[0]);
    let p1 = &boxes[3];
    assert!(p1.right > p1.left && p1.bottom <= boxes[1].top, "{p1:?}");
}

/// A comment cuts a text in runs of its own; the page stays as it was.
#[test]
fn a_comment_does_not_move_the_words() {
    let end = |parts: &'static [(&'static str, bool)]| {
        let make = move || {
            let runs: Vec<_> = parts
                .iter()
                .map(|(text, on)| {
                    let on: &[&str] = if *on { &["c1"] } else { &[] };
                    json!({"type": "text", "text": text, "marks": {"comments": on}})
                })
                .collect();
            let v = json!({"schema_version": 1, "title": "Test", "sections": [
                {"id": "s1", "master_page": "report-body", "title": "Body", "blocks": [para("p1", json!(runs))]},
            ]});
            Document::from_json(&serde_json::to_vec(&v).unwrap()).expect("valid document")
        };
        with_layout_and_assets(make, NoData, Default::default(), |layout| {
            layout.block_boxes(&[docugrid_ast::BlockId::new("p1").unwrap()])
        })
    };
    let whole = end(&[("AVAVA To Wolfe, ঋণ শ্রেণীকরণ", false)]);
    assert_eq!(whole.len(), 1);
    let cut = end(&[
        ("AV", false),
        ("AVA T", true),
        ("o Wolfe, ঋণ ", false),
        ("শ্রেণীকরণ", true),
    ]);
    assert_eq!(whole, cut);
}

/// Phase 10 part 5: a display equation's box on the pages (its top from
/// its label, its bottom from the mark after it), so a double-click there
/// opens its editor. It sits between the paragraphs around it and is not
/// taken for a picture.
#[test]
fn a_display_equation_on_the_pages_is_found_between_its_paragraphs() {
    let make = || {
        let v = json!({"schema_version": 1, "title": "Test", "comments": [], "sections": [
            {"id": "s1", "master_page": "report-body", "title": "Body", "blocks": [
                para("p1", json!([t("Before the equation")])),
                {"id": "eq", "content": {"type": "equation", "latex": "\\frac{a}{b} = c"}},
                para("p2", json!([t("After the equation")])),
            ]},
        ]});
        Document::from_json(&serde_json::to_vec(&v).unwrap()).expect("valid document")
    };
    let (figures, before, after) = with_layout_of(make, |layout| {
        let at = |block: &str| {
            let run = run_of(layout, &place(block, Slot::Body, &[0]));
            layout
                .caret_box(TextPos { run, offset: 0 })
                .expect("caret box")
        };
        (layout.figures(0), at("p1"), at("p2"))
    });
    assert_eq!(figures.len(), 1, "{figures:?}");
    let e = &figures[0];
    assert!(e.equation && e.block == "eq", "{e:?}");
    assert!(e.top >= before.bottom - 1.0, "{e:?} below {before:?}");
    assert!(e.bottom > e.top + 5.0, "{e:?} has height");
    assert!(e.bottom < after.bottom, "{e:?} above {after:?}");
}

/// Phase 10 part 5: an Arabic run of columns is balanced too. Its last
/// page used to fill the right column (the first, right to left) to the
/// bottom and leave the left one empty; now both columns hold text, the
/// run starts in the right one, and the heading after it stays on that
/// page.
#[test]
fn right_to_left_columns_are_balanced() {
    const COUNT: usize = 40;
    let make = || {
        let mut blocks = vec![
            json!({"id": "h1", "content": {"type": "heading", "level": 1, "inlines": [t("Overview")]}}),
        ];
        for n in 1..=COUNT {
            blocks.push(json!({"id": format!("p{n}"), "lang": "ar", "content": {"type": "paragraph", "inlines": [t(&format!(
                "الفقرة {n}. نمت الودائع بينما ظلت القروض ثابتة خلال الربع، وحافظ البنك على السيولة فوق الحد الذي وضعه المنظم بكثير."
            ))]}}));
        }
        blocks.push(json!({"id": "h2", "span": true, "content": {"type": "heading", "level": 2, "inlines": [t("Wide note")]}}));
        let v = json!({"schema_version": 1, "title": "Test", "comments": [], "sections": [
            {"id": "s1", "master_page": "report-body", "title": "Body",
             "columns": {"count": 2, "gap_mm": 8, "line": false}, "blocks": blocks},
        ]});
        Document::from_json(&serde_json::to_vec(&v).unwrap()).expect("valid document")
    };
    let boxes = with_layout_of(make, |layout| {
        (1..=COUNT)
            .map(|n| format!("p{n}"))
            .chain(["h2".to_string()])
            .map(|id| {
                let run = run_of(layout, &place(&id, Slot::Body, &[0]));
                layout
                    .caret_box(TextPos { run, offset: 0 })
                    .expect("caret box")
            })
            .collect::<Vec<_>>()
    });
    let (last, heading) = (boxes[COUNT - 1], boxes[COUNT]);
    assert!(last.page >= 1, "the run must cross a page");
    assert_eq!(
        heading.page, last.page,
        "the heading stays on the run's last page"
    );
    let on_last: Vec<f64> = boxes[..COUNT]
        .iter()
        .filter(|b| b.page == last.page)
        .map(|b| b.x)
        .collect();
    let (min, max) = on_last
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), &x| (a.min(x), b.max(x)));
    assert!(max - min > 100.0, "both columns hold text: {on_last:?}");
    assert!(
        on_last[0] > min + 100.0,
        "the run starts in the right column: {on_last:?}"
    );
}

/// Phase 11: every match of a search is marked at once, each with its own
/// number: across formatting, in a footnote, in Bangla and on a later page.
#[test]
fn many_stretches_are_marked_at_once() {
    let marks = with_layout(|layout| {
        let caret = |block: &str, slot: Slot, inlines: &[usize], offset| docugrid_typeset::Caret {
            place: place(block, slot, inlines),
            offset,
        };
        let within = |n: usize, block: &str, slot: Slot, inlines: &[usize], from, to| {
            (
                n,
                caret(block, slot.clone(), inlines, from),
                caret(block, slot, inlines, to),
            )
        };
        layout.marks(&[
            within(0, "after", Slot::Body, &[0], 0, 5),
            // "lo wor": from plain text into the bold word.
            (
                1,
                caret("p1", Slot::Body, &[0], 3),
                caret("p1", Slot::Body, &[1], 3),
            ),
            within(2, "p1", Slot::Body, &[2, 0], 0, 8),
            within(3, "gone", Slot::Body, &[0], 0, 1),
            within(4, "bn", Slot::Body, &[0], 0, "তারল্য".len()),
        ])
    });
    let of = |n: usize| marks.iter().filter(|m| m.mark == n).collect::<Vec<_>>();
    assert_eq!(of(0).len(), 1);
    assert!(of(0)[0].at.page > 0, "after the page break");
    assert!(!of(1).is_empty() && of(1).iter().all(|m| m.at.page == 0));
    assert_eq!(of(2).len(), 1, "in the footnote");
    assert!(of(2)[0].at.top > of(1)[0].at.top, "at the foot of the page");
    assert!(of(3).is_empty(), "no such text");
    assert_eq!(of(4).len(), 1);
    assert!(marks.windows(2).all(|m| m[0].at.page <= m[1].at.page));
}

/// Phase 11: spaces, the ends of paragraphs and lines, and page breaks have
/// their places on the pages.
#[test]
fn what_does_not_print_is_found() {
    let make = || {
        let mut doc = document();
        let extra: Vec<docugrid_ast::Block> = serde_json::from_value(json!([
            para("empty", json!([])),
            para(
                "note",
                json!([t("See this "), {"type": "footnote", "inlines": [t("A note")]}])
            ),
        ]))
        .unwrap();
        doc.sections[0].blocks.splice(0..0, extra);
        doc
    };
    let (marks, letters, breaks) = with_layout_of(make, |layout| {
        let end = |block: &str, inline: usize, offset, followed| HiddenEnd {
            kind: HiddenKind::Paragraph,
            text: docugrid_typeset::Caret {
                place: place(block, Slot::Body, &[inline]),
                offset,
            },
            followed,
        };
        let block = |id: &str| docugrid_ast::BlockId::new(id).unwrap();
        let ends = vec![
            end("empty", 0, 0, false),
            end("note", 0, "See this ".len(), true),
            end("h1", 0, "Quarterly report".len(), false),
            end("ar", 0, ARABIC.len(), false),
            end("after", 0, "After the break".len(), false),
        ];
        let edge = |e: &HiddenEnd| layout.caret_box(layout.text_map().pos(&e.text)?);
        let letters: Vec<_> = ends.iter().map(edge).collect();
        let marks = |pages, ends, breaks| {
            layout.hidden(&HiddenCall {
                pages,
                ends,
                breaks,
            })
        };
        let at = vec![(HiddenKind::PageBreak, HiddenAt::Start(block("pb")))];
        let pages = layout.page_sizes().len();
        let breaks = marks((0..pages).collect(), vec![], at);
        (marks(vec![0], ends, vec![]), letters, breaks)
    });
    let of = |k| marks.iter().filter(|m| m.kind == k).collect::<Vec<_>>();
    assert!(of(HiddenKind::Space).len() > 100);
    assert!(marks.iter().all(|m| m.page == 0));
    let ends = of(HiddenKind::Paragraph);
    assert_eq!(ends.len(), 4, "the last one is on another page: {ends:?}");
    let line = |i: usize| {
        let at = letters[i].expect("on a page");
        let found = ends.iter().find(|m| (m.top - at.top).abs() < 0.01);
        (*found.expect("a mark on its line"), at.x)
    };
    let (empty, x) = line(0);
    assert!((empty.x - x).abs() < 0.01, "at the start of the empty line");
    let (heading, x) = line(2);
    assert!((heading.x - x).abs() < 0.01, "right after the last letter");
    let (arabic, x) = line(3);
    assert!(arabic.rtl && (arabic.x - x).abs() < 0.01);
    let note = ends.iter().find(|m| {
        let others = [empty, heading, arabic];
        !others.iter().any(|o| (o.top - m.top).abs() < 0.01)
    });
    let spaces = of(HiddenKind::Space);
    let note = note.expect("the one before a footnote");
    let after = spaces.iter().filter(|s| (s.top - note.top).abs() < 0.01);
    let space = after.map(|s| s.x).fold(0.0, f64::max);
    assert!(
        note.x > space + 4.0,
        "past the footnote's sign: {note:?} {space}"
    );

    let breaks: Vec<_> = breaks
        .iter()
        .filter(|m| m.kind == HiddenKind::PageBreak)
        .collect();
    assert_eq!(breaks.len(), 1);
    assert!(breaks[0].page > 0 && breaks[0].top > 50.0, "{breaks:?}");
}
