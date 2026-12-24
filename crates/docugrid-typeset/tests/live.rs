//! Live layout for typing on the pages (Phase 7 part 1). Placing the caret
//! and selecting are in `caret.rs`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::collections::BTreeMap;

use docugrid_ast::BlockContent;
use docugrid_typeset::compile::{compile_live, compile_marked};
use docugrid_typeset::job::{Prepared, STACK_SIZE};
use docugrid_typeset::{
    ExportPreset, FigureCache, Input, LiveLayout, TextMap, Theme, TypesetError, trim_cache,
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

/// A contents list over three headings, with page numbers, and `first` as
/// the text under the first heading.
fn contents_markup(first: &str) -> String {
    format!(
        "#set page(width: 200pt, height: 150pt, margin: 15pt, numbering: \"1\")\n\
         #set text(size: 9pt)\n\
         #outline()\n#pagebreak()\n\
         = One\n#\"{first}\";\n\
         = Two\n#\"Text two.\";\n\
         = Three\n#\"Text three.\";\n"
    )
}

/// Every page of `layout` is drawn the same as a layout of `markup` from
/// nothing.
fn assert_same_as_fresh(layout: &LiveLayout, markup: &str) {
    let mut fresh = live(markup);
    let made = fresh.update(markup, TextMap::default()).unwrap();
    assert_eq!(made.passes, 0, "a first layout starts from nothing");
    assert_eq!(layout.page_sizes().len(), made.pages);
    for page in 0..made.pages {
        assert_eq!(layout.page_svg(page), fresh.page_svg(page), "page {page}");
    }
}

#[test]
fn a_key_is_laid_out_in_one_pass_from_the_layout_before() {
    on_layout_thread(|| {
        let before = contents_markup("Some words");
        let mut layout = live(&before);
        assert_eq!(
            layout.update(&before, TextMap::default()).unwrap().passes,
            0
        );

        // A key that moves nothing: one pass, the same pages as from
        // nothing.
        let after = contents_markup("Some words.");
        let key = layout.update(&after, TextMap::default()).unwrap();
        assert_eq!(key.passes, 1);
        assert_same_as_fresh(&layout, &after);

        // A long paste pushes the later headings onto new pages, so the
        // contents list's page numbers change: more passes, and still the
        // same pages as from nothing.
        let long = contents_markup(&"Many more words here. ".repeat(60));
        let paste = layout.update(&long, TextMap::default()).unwrap();
        assert!(paste.passes >= 2, "{} passes", paste.passes);
        assert!(paste.pages > key.pages, "{} pages", paste.pages);
        assert_same_as_fresh(&layout, &long);

        // And back: the headings return to their pages.
        let back = layout.update(&after, TextMap::default()).unwrap();
        assert_eq!(back.pages, key.pages);
        assert_same_as_fresh(&layout, &after);
    });
}

#[test]
fn a_recheck_from_nothing_keeps_right_pages_and_a_dropped_cache_still_lays_out() {
    on_layout_thread(|| {
        let before = contents_markup("Some words");
        let mut layout = live(&before);
        assert!(layout.recheck().is_err(), "nothing laid out yet");
        layout.update(&before, TextMap::default()).unwrap();
        let long = contents_markup(&"Many more words here. ".repeat(60));
        layout.update(&long, TextMap::default()).unwrap();
        let after = contents_markup("Some words.");
        let key = layout.update(&after, TextMap::default()).unwrap();

        // Typing pauses: laid out from nothing, nothing differs.
        let check = layout.recheck().unwrap();
        assert_eq!(check.passes, 0, "laid out from nothing");
        assert_eq!(check.pages, key.pages);
        assert!(check.changed.is_empty(), "{:?}", check.changed);
        assert_same_as_fresh(&layout, &after);

        // A key during a check stops it: the check is dropped, and the key's
        // layout is shown.
        layout.start_check().unwrap();
        let typed = contents_markup("Some words?");
        layout.update(&typed, TextMap::default()).unwrap();
        assert!(layout.finish_check(true).is_none(), "the check was dropped");
        assert_same_as_fresh(&layout, &typed);

        // The memory limit drops Typst's whole cache only past the limit;
        // the kept layout still takes the next key in one pass.
        assert!(!trim_cache(None, 0), "unknown memory drops nothing");
        assert!(!trim_cache(Some(1), 1));
        assert!(trim_cache(Some(2), 1));
        let more = contents_markup("Some words!");
        let next = layout.update(&more, TextMap::default()).unwrap();
        assert_eq!(next.passes, 1);
        assert_same_as_fresh(&layout, &more);
    });
}

#[test]
fn keys_in_the_sample_report_match_a_fresh_layout() {
    on_layout_thread(|| {
        let (assets, names) = assets();
        let (data, charts, theme) = (fixture(), charts(), Theme::default());
        let mut document = report(2, &names);
        // Phase 11: an index in a section of its own gives the pages of
        // words marked in the others.
        for (n, id) in ["c0-p1", "c1-p5"].iter().enumerate() {
            let mut blocks = document.sections.iter_mut().flat_map(|s| &mut s.blocks);
            let block = blocks.find(|b| b.id.as_str() == *id).unwrap();
            let BlockContent::Paragraph { inlines, .. } = &mut block.content else {
                panic!("{id} is a paragraph");
            };
            let word = serde_json::json!({"type": "text", "text": "Marked ",
                "marks": {"index": {"term": format!("Term {n}")}}});
            inlines.insert(0, serde_json::from_value(word).unwrap());
        }
        let index = serde_json::json!({"id": "ix-s", "master_page": "report-body",
            "blocks": [{"id": "ix", "content": {"type": "index"}}]});
        document
            .sections
            .push(serde_json::from_value(index).unwrap());
        let mut cache = FigureCache::new();
        let mut prepare = |document: &docugrid_ast::Document| {
            let input = Input {
                document,
                theme: &theme,
                data: &data,
                charts: &charts,
                assets: &assets,
                preset: ExportPreset::Digital,
                fonts: docugrid_typeset::pcfonts::DocFonts::none(),
            };
            docugrid_typeset::prepare_live(input, &mut cache).unwrap()
        };
        let first = prepare(&document);
        let mut layout = LiveLayout::new(first.prepared.clone());
        layout.update(&first.prepared.markup, first.text).unwrap();
        // Type into the last run of text of the second chapter's paragraph.
        for c in " and more".chars() {
            let block = document
                .sections
                .iter_mut()
                .flat_map(|s| s.blocks.iter_mut())
                .find(|b| b.id.as_str() == "c1-p5")
                .unwrap();
            let BlockContent::Paragraph { inlines, .. } = &mut block.content else {
                panic!("c1-p5 is a paragraph");
            };
            let Some(docugrid_ast::Inline::Text { text, .. }) = inlines
                .iter_mut()
                .rev()
                .find(|i| matches!(i, docugrid_ast::Inline::Text { .. }))
            else {
                panic!("c1-p5 has text");
            };
            text.push(c);
            let next = prepare(&document);
            let key = layout.update(&next.prepared.markup, next.text).unwrap();
            assert_eq!(key.passes, 1, "a key moves no page number here");
            // Each section is a piece of its own (part 8-3): only the
            // typed-in section is laid out again.
            assert_eq!(key.pieces_laid_out, 1, "only the typed-in section");
        }
        let last = prepare(&document);
        let mut fresh = LiveLayout::new(last.prepared.clone());
        let made = fresh
            .update(&last.prepared.markup, last.text.clone())
            .unwrap();
        assert_eq!(made.pieces_laid_out, last.text.section_starts().len());
        // The live layout keeps each section in a file of its own (part
        // 8-2) and lays each one out as a piece of its own (part 8-3); the
        // export lays the same markup out as one file. A map with no
        // sections keeps the markup one file.
        assert!(last.text.section_starts().len() > 2);
        let mut one_file = LiveLayout::new(last.prepared.clone());
        one_file
            .update(&last.prepared.markup, TextMap::default())
            .unwrap();
        for page in 0..made.pages {
            assert_eq!(layout.page_svg(page), fresh.page_svg(page), "page {page}");
            assert_eq!(
                layout.page_svg(page),
                one_file.page_svg(page),
                "page {page}"
            );
        }
        // Clicks still find their place in the one markup string, in a
        // later section too.
        let page = made.pages - 3;
        let (width, height) = layout.page_sizes()[page];
        let hit = layout.hit(page, width / 2.0, height / 3.0).unwrap();
        assert!(hit.node.start > last.text.section_starts()[1]);
        assert!(last.prepared.markup[hit.node.clone()].starts_with('"'));
        let caret = layout.caret_at(page, width / 2.0, height / 3.0).unwrap();
        assert_eq!(last.text.pos(&caret.caret), Some(caret.pos));
        assert!(layout.caret_box(caret.pos).is_some_and(|b| b.page == page));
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
