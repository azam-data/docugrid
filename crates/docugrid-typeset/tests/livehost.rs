//! The live layout behind the page editor, asked through [`LocalLive`]
//! (Phase 7 part 3). The render worker answers the same calls.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use docugrid_ast::Document;
use docugrid_charts::ChartSet;
use docugrid_media::AssetStore;
use docugrid_typeset::job::STACK_SIZE;
use docugrid_typeset::livehost::NOT_LAID_OUT;
use docugrid_typeset::{
    CaretMove, ExportPreset, FigureCache, Input, LiveCall, LiveDocument, LivePrepared, LiveReply,
    LiveRunner, LocalLive, NoData, Slot, TextPos, Theme, TypesetError, prepare_live,
};
use serde_json::json;

const TIMEOUT: Duration = Duration::from_secs(120);

fn prepared(words: &str) -> LivePrepared {
    let words = words.to_owned();
    std::thread::Builder::new()
        .stack_size(STACK_SIZE)
        .spawn(move || {
            let v = json!({"schema_version": 1, "title": "Test", "comments": [], "sections": [
            {"id": "s1", "master_page": "report-body", "title": "Body", "blocks": [
                {"id": "h1", "content": {"type": "heading", "level": 1,
                    "inlines": [{"type": "text", "text": "Quarterly report"}]}},
                {"id": "p1", "content": {"type": "paragraph",
                    "inlines": [{"type": "text", "text": words}]}},
                {"id": "pb", "content": {"type": "page_break"}},
                {"id": "p2", "content": {"type": "paragraph",
                    "inlines": [{"type": "text", "text": "Second page"}]}},
            ]}]});
            let document = Document::from_json(&serde_json::to_vec(&v).unwrap()).unwrap();
            let theme = Theme::default();
            let input = Input {
                document: &document,
                theme: &theme,
                data: &NoData,
                charts: &ChartSet::default(),
                assets: &AssetStore::new(),
                preset: ExportPreset::Digital,
                fonts: docugrid_typeset::pcfonts::DocFonts::none(),
            };
            prepare_live(input, &mut FigureCache::new()).unwrap()
        })
        .unwrap()
        .join()
        .unwrap()
}

fn update(live: &LocalLive, words: &str) -> (usize, Vec<usize>, Vec<(f64, f64)>) {
    update_of(live, LiveDocument::default(), words)
}

fn update_of(
    live: &LocalLive,
    document: LiveDocument,
    words: &str,
) -> (usize, Vec<usize>, Vec<(f64, f64)>) {
    let p = prepared(words);
    let call = LiveCall::Update {
        document,
        text: p.text,
    };
    match live.live(Some(p.prepared), call, TIMEOUT).unwrap() {
        LiveReply::Laid {
            pages,
            changed,
            sizes,
            ..
        } => (pages, changed, sizes),
        other => panic!("not a layout: {other:?}"),
    }
}

#[test]
fn questions_before_the_first_layout_are_refused() {
    let live = LocalLive::default();
    let r = live.live(None, LiveCall::Svgs(vec![0]), TIMEOUT);
    assert!(
        matches!(&r, Err(TypesetError::Compile(m)) if m == &[NOT_LAID_OUT.to_owned()]),
        "{r:?}"
    );
    let r = live.live(
        None,
        LiveCall::Update {
            document: LiveDocument::default(),
            text: docugrid_typeset::TextMap::default(),
        },
        TIMEOUT,
    );
    assert!(r.is_err(), "an update needs its document");
    let r = live.live(None, LiveCall::Recheck, TIMEOUT);
    assert!(
        matches!(&r, Err(TypesetError::Compile(m)) if m == &[NOT_LAID_OUT.to_owned()]),
        "{r:?}"
    );
}

/// Each document of a file has a layout of its own: another one on show has
/// all its pages drawn, and a file opened next starts afresh.
#[test]
fn every_document_is_drawn_whole_when_it_comes_on_show() {
    let live = LocalLive::default();
    let of = |file, id: &str| LiveDocument {
        file,
        id: id.into(),
    };
    let (pages, changed, _) = update_of(&live, of(1, "a"), "October");
    let all: Vec<usize> = (0..pages).collect();
    assert_eq!(changed, all);
    assert!(update_of(&live, of(1, "a"), "October").1.is_empty());
    assert_eq!(update_of(&live, of(1, "b"), "October").1, all);
    // Back again: the layout is the one left, the pages are drawn again.
    assert_eq!(update_of(&live, of(1, "a"), "October").1, all);
    assert!(update_of(&live, of(1, "a"), "October").1.is_empty());
    assert_eq!(update_of(&live, of(2, "a"), "October").1, all);
}

#[test]
fn pages_caret_and_selection_come_back_through_the_calls() {
    let live = LocalLive::default();
    let (pages, changed, sizes) = update(&live, "Hello world");
    assert_eq!(pages, 2);
    assert_eq!(changed, vec![0, 1], "everything is new the first time");
    assert_eq!(sizes.len(), 2);
    assert!(
        sizes[0].0 > 500.0 && sizes[0].1 > 800.0,
        "A4 in points: {sizes:?}"
    );

    // The same document again changes nothing; one word more changes only
    // the first page.
    assert_eq!(update(&live, "Hello world").1, Vec::<usize>::new());
    assert_eq!(update(&live, "Hello there world").1, vec![0]);
    // When typing pauses, the pages laid out from nothing (on a thread of
    // their own; asked again while that runs) are the same.
    let r = loop {
        match live.live(None, LiveCall::Recheck, TIMEOUT).unwrap() {
            LiveReply::Checking => std::thread::sleep(std::time::Duration::from_millis(20)),
            other => break other,
        }
    };
    assert!(
        matches!(&r, LiveReply::Laid { pages: 2, changed, .. } if changed.is_empty()),
        "{r:?}"
    );

    let LiveReply::Svgs(svgs) = live
        .live(None, LiveCall::Svgs(vec![1, 7]), TIMEOUT)
        .unwrap()
    else {
        panic!("not pages");
    };
    assert!(svgs[0].starts_with("<svg"), "page 2 drawn");
    assert!(svgs[1].is_empty(), "no page 8");

    // A click in the middle of the second page lands in "Second page".
    let LiveReply::Caret(Some(second)) = live
        .live(
            None,
            LiveCall::Caret {
                page: 1,
                x: 300.0,
                y: 100.0,
                blocks: Vec::new(),
                area: None,
            },
            TIMEOUT,
        )
        .unwrap()
    else {
        panic!("no caret on page 2");
    };
    assert_eq!(second.caret.place.block.as_str(), "p2");
    assert_eq!(second.caret.place.slot, Slot::Body);
    assert_eq!(second.at.unwrap().page, 1, "drawn on page 2");

    // A click near the top of page 1 lands in the heading.
    let LiveReply::Caret(Some(first)) = live
        .live(
            None,
            LiveCall::Caret {
                page: 0,
                x: 0.0,
                y: 0.0,
                blocks: Vec::new(),
                area: None,
            },
            TIMEOUT,
        )
        .unwrap()
    else {
        panic!("no caret on page 1");
    };
    assert_eq!(first.caret.place.block.as_str(), "h1");

    // From there to the second page: shaded on both pages, in order.
    let LiveReply::Selection(boxes) = live
        .live(
            None,
            LiveCall::Select {
                from: second.pos,
                to: first.pos,
            },
            TIMEOUT,
        )
        .unwrap()
    else {
        panic!("not a selection");
    };

    // Part 4: Ctrl+End from the heading goes to the end of "Second page",
    // and the text from the heading's start to there copies.
    let LiveReply::Caret(Some(last)) = live
        .live(
            None,
            LiveCall::Move {
                pos: first.pos,
                at: first.at,
                step: CaretMove::DocEnd,
                goal: None,
            },
            TIMEOUT,
        )
        .unwrap()
    else {
        panic!("the caret did not move");
    };
    assert_eq!(last.caret.place.block.as_str(), "p2");
    assert_eq!(last.caret.offset, "Second page".len());
    assert_eq!(last.at.unwrap().page, 1);
    let start = TextPos {
        run: first.pos.run,
        offset: 0,
    };
    let LiveReply::Text(text) = live
        .live(
            None,
            LiveCall::Text {
                from: last.pos,
                to: start,
            },
            TIMEOUT,
        )
        .unwrap()
    else {
        panic!("no text");
    };
    assert_eq!(text, "Quarterly report\nHello there world\nSecond page");

    // Phase 9 part 1: a place in the document (as after typing) is found
    // on the pages again, and a place with no laid-out text is not.
    let LiveReply::Caret(Some(back)) = live
        .live(
            None,
            LiveCall::Place {
                caret: last.caret.clone(),
            },
            TIMEOUT,
        )
        .unwrap()
    else {
        panic!("the place was not found");
    };
    assert_eq!(back.pos, last.pos);
    assert_eq!(back.at, last.at);
    let mut gone = last.caret.clone();
    gone.place.inlines = vec![9];
    let r = live
        .live(None, LiveCall::Place { caret: gone }, TIMEOUT)
        .unwrap();
    assert_eq!(r, LiveReply::Caret(None));
    live.end_live();
    let r = live.live(None, LiveCall::Svgs(vec![0]), TIMEOUT);
    assert!(r.is_err(), "nothing kept after the editor closed");
    assert!(boxes.first().is_some_and(|b| b.page == 0));
    assert!(boxes.last().is_some_and(|b| b.page == 1));
    assert!(boxes.windows(2).all(|w| w[0].page <= w[1].page));
}

#[test]
fn calls_and_replies_travel_as_json() {
    let call = LiveCall::Caret {
        page: 2,
        x: 10.5,
        y: 20.0,
        blocks: Vec::new(),
        area: None,
    };
    let back: LiveCall = serde_json::from_str(&serde_json::to_string(&call).unwrap()).unwrap();
    assert_eq!(back, call);
    let call = LiveCall::Move {
        pos: TextPos { run: 1, offset: 3 },
        at: None,
        step: CaretMove::LineEnd,
        goal: Some(72.0),
    };
    let json = serde_json::to_string(&call).unwrap();
    assert!(json.contains("\"line_end\""), "{json}");
    assert_eq!(serde_json::from_str::<LiveCall>(&json).unwrap(), call);
    let p = prepared("Hi");
    let call = LiveCall::Update {
        document: LiveDocument::default(),
        text: p.text,
    };
    let back: LiveCall = serde_json::from_str(&serde_json::to_string(&call).unwrap()).unwrap();
    assert_eq!(back, call);
}

/// A live layout of `blocks` in one section.
fn laid_out(blocks: serde_json::Value) -> LocalLive {
    let p = std::thread::Builder::new()
        .stack_size(STACK_SIZE)
        .spawn(move || {
            let v = json!({"schema_version": 1, "title": "Test", "comments": [], "sections": [
                {"id": "s1", "master_page": "report-body", "title": "Body", "blocks": blocks}]});
            let document = Document::from_json(&serde_json::to_vec(&v).unwrap()).unwrap();
            let theme = Theme::default();
            let input = Input {
                document: &document,
                theme: &theme,
                data: &NoData,
                charts: &ChartSet::default(),
                assets: &AssetStore::new(),
                preset: ExportPreset::Digital,
                fonts: docugrid_typeset::pcfonts::DocFonts::none(),
            };
            prepare_live(input, &mut FigureCache::new()).unwrap()
        })
        .unwrap()
        .join()
        .unwrap();
    let live = LocalLive::default();
    let call = LiveCall::Update {
        document: LiveDocument::default(),
        text: p.text,
    };
    assert!(matches!(
        live.live(Some(p.prepared), call, TIMEOUT).unwrap(),
        LiveReply::Laid { .. }
    ));
    live
}

fn place(live: &LocalLive, block: &str, inline: usize) -> Option<docugrid_typeset::LiveCaret> {
    let caret = docugrid_typeset::Caret {
        place: docugrid_typeset::TextPlace {
            block: docugrid_ast::BlockId::new(block).unwrap(),
            slot: Slot::Body,
            inlines: vec![inline],
        },
        offset: 0,
    };
    match live.live(None, LiveCall::Place { caret }, TIMEOUT).unwrap() {
        LiveReply::Caret(c) => c,
        other => panic!("not a caret: {other:?}"),
    }
}

#[test]
fn empty_lines_take_a_line_and_hold_the_caret() {
    // Phase 9 part 2: an empty paragraph, and a paragraph's last line after
    // a line break, are lines on the page with a place for the caret.
    let live = laid_out(json!([
        {"id": "p1", "content": {"type": "paragraph",
            "inlines": [{"type": "text", "text": "Before"}]}},
        {"id": "e1", "content": {"type": "paragraph", "inlines": []}},
        {"id": "p2", "content": {"type": "paragraph",
            "inlines": [{"type": "text", "text": "After"}, {"type": "line_break"}]}},
        {"id": "p3", "content": {"type": "paragraph",
            "inlines": [{"type": "text", "text": "End"}]}},
    ]));
    let top = |c: &docugrid_typeset::LiveCaret| c.at.unwrap().top;
    let before = place(&live, "p1", 0).expect("p1 laid out");
    let empty = place(&live, "e1", 0).expect("the empty line holds the caret");
    let after = place(&live, "p2", 0).expect("p2 laid out");
    let broken = place(&live, "p2", 2).expect("the line after the break");
    let end = place(&live, "p3", 0).expect("p3 laid out");
    assert_eq!(empty.caret.offset, 0);
    assert!(top(&before) < top(&empty) && top(&empty) < top(&after));
    assert!(top(&after) < top(&broken) && top(&broken) < top(&end));
    // A line's height apart, about: the empty line is not squeezed.
    let line = top(&after) - top(&empty);
    assert!(line > 8.0, "empty line {line} pt high");

    // A click on the empty line puts the caret there.
    let at = empty.at.unwrap();
    let LiveReply::Caret(Some(hit)) = live
        .live(
            None,
            LiveCall::Caret {
                page: at.page,
                x: at.x + 40.0,
                y: f64::midpoint(at.top, at.bottom),
                blocks: Vec::new(),
                area: None,
            },
            TIMEOUT,
        )
        .unwrap()
    else {
        panic!("no caret");
    };
    assert_eq!(hit.caret, empty.caret);

    // Right from the end of "Before" goes onto the empty line, and on into
    // "After"; the empty line copies as an empty line.
    let mut pos = TextPos {
        run: before.pos.run,
        offset: "Before".len(),
    };
    for want in ["e1", "p2"] {
        let LiveReply::Caret(Some(next)) = live
            .live(
                None,
                LiveCall::Move {
                    pos,
                    at: None,
                    step: CaretMove::Right,
                    goal: None,
                },
                TIMEOUT,
            )
            .unwrap()
        else {
            panic!("did not move");
        };
        assert_eq!(next.caret.place.block.as_str(), want);
        pos = next.pos;
    }
    let LiveReply::Text(text) = live
        .live(
            None,
            LiveCall::Text {
                from: TextPos {
                    run: before.pos.run,
                    offset: 0,
                },
                to: end.pos,
            },
            TIMEOUT,
        )
        .unwrap()
    else {
        panic!("no text");
    };
    // A line break inside a paragraph copies as nothing (as before).
    assert_eq!(text, "Before\n\nAfter\n");
}

#[test]
fn an_empty_list_item_holds_the_caret() {
    // Phase 9 part 3: typing in list items; an empty item, like an empty
    // paragraph, is a line with a place for the caret.
    let live = laid_out(json!([
        {"id": "l1", "content": {"type": "list", "ordered": false, "items": [
            {"inlines": [{"type": "text", "text": "First"}]},
            {"inlines": []},
            {"inlines": [{"type": "text", "text": "Third"}]}]}},
    ]));
    let item = |path: Vec<usize>, inline| {
        let caret = docugrid_typeset::Caret {
            place: docugrid_typeset::TextPlace {
                block: docugrid_ast::BlockId::new("l1").unwrap(),
                slot: Slot::Item(path),
                inlines: vec![inline],
            },
            offset: 0,
        };
        match live.live(None, LiveCall::Place { caret }, TIMEOUT).unwrap() {
            LiveReply::Caret(c) => c.and_then(|c| c.at).map(|at| at.top),
            other => panic!("not a caret: {other:?}"),
        }
    };
    let first = item(vec![0], 0).expect("first item laid out");
    let empty = item(vec![1], 0).expect("the empty item holds the caret");
    let third = item(vec![2], 0).expect("third item laid out");
    assert!(first < empty && empty < third);
}
