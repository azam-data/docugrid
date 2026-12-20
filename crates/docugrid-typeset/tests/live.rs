//! Live layout for typing on the pages (Phase 7 part 1). Placing the caret
//! and selecting are in `caret.rs`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::collections::BTreeMap;

use docugrid_ast::BlockContent;
use docugrid_typeset::compile::{compile_live, compile_marked};
use docugrid_typeset::job::{Prepared, STACK_SIZE};
use docugrid_typeset::{
    ExportPreset, FigureCache, Input, LiveLayout, TextMap, Theme, TypesetError,
};
use support::report::{assets, charts, fixture, report};

/// Three small pages, one paragraph each, in DocuGrid's style of markup
/// (text as string literals).
fn markup(second: &str) -> String {
    format!(
        "#set page(width: 200pt, height: 100pt, margin: 10pt)\n\
         #set text(size: 10pt)\n\
         #\"First page\";\n#pagebreak()\n\
         #{second};\n#pagebreak()\n\
         #\"Third page\";\n"
    )
}

fn live(markup: &str) -> LiveLayout {
    LiveLayout::new(Prepared {
        markup: markup.to_string(),
        files: BTreeMap::new(),
        fonts: Vec::new(),
        figures: Vec::new(),
        chunks: None,
    })
}

/// Runs `f` on a thread with the stack a layout needs.
fn on_layout_thread<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(STACK_SIZE)
        .spawn(f)
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn an_edit_changes_only_its_page_and_matches_a_fresh_layout() {
    on_layout_thread(|| {
        let before = markup("\"Hello world\"");
        let after = markup("\"Hello world!\"");
        let mut layout = live(&before);
        let first = layout.update(&before, TextMap::default()).unwrap();
        assert_eq!(first.pages, 3);
        assert_eq!(first.changed, vec![0, 1, 2], "everything is new at first");

        let edit = layout.update(&after, TextMap::default()).unwrap();
        assert_eq!(edit.pages, 3);
        assert_eq!(edit.changed, vec![1], "only the typed-on page changed");

        let mut fresh = live(&after);
        fresh.update(&after, TextMap::default()).unwrap();
        for page in 0..3 {
            assert_eq!(layout.page_svg(page), fresh.page_svg(page), "page {page}");
        }
        assert!(layout.page_svg(3).is_none());

        let same = layout.update(&after, TextMap::default()).unwrap();
        assert!(same.changed.is_empty(), "no edit, no changed page");
    });
}

#[test]
fn a_click_finds_the_text_and_the_caret_place() {
    on_layout_thread(|| {
        let text = markup("\"Hello world\"");
        let mut layout = live(&text);
        layout.update(&text, TextMap::default()).unwrap();
        let literal = text.find("\"Hello world\"").unwrap();
        let node = literal..literal + "\"Hello world\"".len();

        // Left of the first letter, on its line: before "H".
        let start = layout.hit(1, 2.0, 15.0).unwrap();
        assert_eq!(start.node, node);
        assert_eq!(start.offset, 0);
        assert!(start.distance > 0.0);

        // Far right of the line: after the last letter.
        let end = layout.hit(1, 190.0, 15.0).unwrap();
        assert_eq!(end.node, node);
        assert_eq!(end.offset, "Hello world".len());

        // On the first letter's near half: before it, distance 0.
        let on = layout.hit(1, 11.0, 15.0).unwrap();
        assert_eq!((on.offset, on.distance), (0, 0.0));

        // Another page finds its own text.
        let other = layout.hit(2, 12.0, 15.0).unwrap();
        assert_eq!(&text[other.node.clone()], "\"Third page\"");

        assert!(layout.hit(3, 10.0, 10.0).is_none(), "no such page");
    });
}

#[test]
fn bangla_offsets_land_on_letter_boundaries() {
    on_layout_thread(|| {
        let word = "তারল্য";
        let text = markup(&format!("\"{word}\""));
        let mut layout = live(&text);
        layout.update(&text, TextMap::default()).unwrap();
        for x in (0..60).map(|i| 10.0 + f64::from(i)) {
            let hit = layout.hit(1, x, 15.0).unwrap();
            assert!(
                word.is_char_boundary(hit.offset) && hit.offset <= word.len(),
                "offset {} at x {x}",
                hit.offset
            );
        }
        let end = layout.hit(1, 190.0, 15.0).unwrap();
        assert_eq!(end.offset, word.len());
    });
}

#[test]
fn markup_that_does_not_compile_keeps_the_last_layout() {
    on_layout_thread(|| {
        let good = markup("\"Hello\"");
        let mut layout = live(&good);
        layout.update(&good, TextMap::default()).unwrap();
        let svg = layout.page_svg(1);
        let err = layout
            .update(&markup("#nope("), TextMap::default())
            .unwrap_err();
        assert!(matches!(err, TypesetError::Compile(_)), "{err:?}");
        assert_eq!(layout.page_svg(1), svg);
        assert_eq!(layout.document().unwrap().pages().len(), 3);
    });
}

#[test]
fn cached_charts_and_pictures_compile_the_same_and_unused_ones_go() {
    let (assets, names) = assets();
    let data = fixture();
    let charts = charts();
    let theme = Theme::default();
    let document = report(1, &names);
    let fonts = docugrid_typeset::pcfonts::DocFonts::none();
    let input = Input {
        document: &document,
        theme: &theme,
        data: &data,
        charts: &charts,
        assets: &assets,
        preset: ExportPreset::Digital,
        fonts,
    };
    let marked = |document| compile_marked(Input { document, ..input }).unwrap();
    let live = |document, cache: &mut FigureCache| {
        compile_live(Input { document, ..input }, cache).unwrap()
    };

    let plain = marked(&document);
    let mut cache = FigureCache::new();
    let first = live(&document, &mut cache);
    let kept = cache.len();
    assert!(kept >= 4, "charts and pictures are kept ({kept})");
    let again = live(&document, &mut cache);
    for compiled in [&first, &again] {
        assert_eq!(compiled.markup, plain.markup);
        assert_eq!(compiled.files, plain.files);
    }
    assert_eq!(cache.len(), kept, "nothing new is made the second time");

    // Take the charts out: their files leave the cache.
    let mut fewer_charts = document.clone();
    for section in &mut fewer_charts.sections {
        section
            .blocks
            .retain(|b| !matches!(b.content, BlockContent::Chart { .. }));
    }
    let fewer = live(&fewer_charts, &mut cache);
    assert_eq!(fewer.files, marked(&fewer_charts).files);
    assert!(cache.len() < kept, "{} of {kept} kept", cache.len());
    assert!(!cache.is_empty(), "the pictures stay");
}
