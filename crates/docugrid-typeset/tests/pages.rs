//! Page view part 2: the page map (where each block lands in the PDF) and
//! the balanced last page of a run of page columns.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use docugrid_ast::Document;
use docugrid_charts::ChartSet;
use docugrid_media::AssetStore;
use docugrid_typeset::{
    ExportPreset, Input, NoData, PageMap, Theme, extract_tagged_text, page_map, render_preview,
    render_preview_marked,
};
use serde_json::{Value, json};

const LONG: Duration = Duration::from_secs(600);

fn doc(sections: Value) -> Document {
    let v = json!({"schema_version": 1, "title": "Test", "sections": sections, "comments": []});
    Document::from_json(&serde_json::to_vec(&v).unwrap()).expect("valid document")
}

fn para(id: &str, text: &str) -> Value {
    json!({"id": id, "content": {"type": "paragraph", "inlines": [{"type": "text", "text": text}]}})
}

fn heading(id: &str, text: &str, span: bool) -> Value {
    let level = if id == "h1" { 1 } else { 2 };
    json!({"id": id, "span": span, "content": {"type": "heading", "level": level, "inlines": [{"type": "text", "text": text}]}})
}

fn filler(n: usize) -> String {
    format!(
        "Paragraph {n}. Deposits grew while loans held steady through the quarter, and the bank kept its liquidity well above the floor set by the regulator."
    )
}

fn with<T>(document: &Document, f: impl FnOnce(Input<'_>) -> T) -> T {
    let theme = Theme::default();
    let (charts, store) = (ChartSet::default(), AssetStore::new());
    f(Input {
        document,
        theme: &theme,
        data: &NoData,
        charts: &charts,
        assets: &store,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
}

fn page_of(map: &PageMap, id: &str) -> usize {
    map.blocks
        .iter()
        .find(|b| b.id == id)
        .unwrap_or_else(|| panic!("{id} not in the page map"))
        .page
}

fn end_of(map: &PageMap, id: &str) -> usize {
    map.blocks.iter().find(|b| b.id == id).unwrap().end
}

/// The marks change nothing on the page, and the map lists every section
/// and block on the page where the PDF puts it, with the PDF's page
/// numbers (roman in the front matter, restarting in the body).
#[test]
fn page_map_follows_the_pdf_pages() {
    let mut body = vec![heading("h1", "Overview", false)];
    for n in 1..=40 {
        body.push(para(&format!("p{n}"), &filler(n)));
    }
    let document = doc(json!([
        {"id": "front", "master_page": "front-matter", "title": "Front", "blocks": [para("f1", "Foreword.")]},
        {"id": "s1", "master_page": "report-body", "title": "Body", "blocks": body},
    ]));
    let plain = with(&document, |i| render_preview(i, LONG, 20)).expect("preview");
    let marked = with(&document, |i| render_preview_marked(i, LONG, 20)).expect("preview");
    assert_eq!(plain.page_count, marked.page_count, "same pages");
    assert_eq!(
        plain.pages, marked.pages,
        "marks change nothing on the page"
    );

    let map = with(&document, |i| page_map(i, LONG)).expect("page map");
    assert!(map.layout_warnings.is_empty(), "{:?}", map.layout_warnings);
    assert_eq!(map.numbers.len(), plain.page_count);
    assert!(plain.page_count >= 3, "the body must cross a page");
    assert_eq!(map.numbers.first(), Some(&1), "front matter starts at i");
    let ids: Vec<_> = map.sections.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["front", "s1"]);
    assert_eq!(map.sections[0].page, 1);
    assert_eq!(map.sections[1].page, 2, "each section starts a page");
    assert_eq!(map.blocks.len(), 42, "every block is mapped");
    let mut last = 0;
    for b in &map.blocks {
        assert!(b.page >= last && b.end >= b.page, "{b:?}");
        assert!(b.end <= plain.page_count);
        last = b.page;
    }
    assert_eq!(page_of(&map, "h1"), 2);
    assert_eq!(page_of(&map, "p40"), plain.page_count);
    // Body numbering does not restart: it goes on from the front matter.
    assert_eq!(map.numbers[1], 2);
}

/// A long run of columns used to fill the first column of its last page to
/// the bottom, so the full-width heading after it moved to a new page and
/// left the rest of the page empty. Now the last page is balanced and the
/// heading follows on the same page, in reading order.
#[test]
fn long_columns_are_balanced_and_the_heading_stays() {
    for count in [56, 60, 62] {
        let mut blocks = vec![heading("h1", "Overview", false)];
        for n in 1..=count {
            blocks.push(para(&format!("p{n}"), &filler(n)));
        }
        blocks.push(heading("h2", "Wide note", true));
        blocks.push(para("after", "After the columns."));
        let document = doc(json!([{
            "id": "s1", "master_page": "report-body", "title": "Body",
            "columns": {"count": 2, "gap_mm": 8, "line": true},
            "blocks": blocks
        }]));
        let map = with(&document, |i| page_map(i, LONG)).expect("page map");
        assert!(map.layout_warnings.is_empty(), "{:?}", map.layout_warnings);
        let last = end_of(&map, &format!("p{count}"));
        assert!(last >= 2, "the run must cross a page");
        let h2 = page_of(&map, "h2");
        // Unbalanced, each of these put the heading on the next page.
        assert_eq!(h2, last, "{count} paragraphs: the heading moved on");
        let preview = with(&document, |i| render_preview(i, LONG, 20)).expect("preview");
        assert_eq!(preview.page_count, map.numbers.len());

        let pdf = with(&document, |i| {
            docugrid_typeset::render_document(
                i,
                &docugrid_typeset::DocumentOptions {
                    pdf: docugrid_typeset::RenderOptions {
                        conformance: docugrid_typeset::Conformance::PdfA2aAndUa1,
                        created: docugrid_typeset::PdfDate {
                            year: 2026,
                            month: 12,
                            day: 17,
                            hour: 0,
                            minute: 0,
                            second: 0,
                        },
                    },
                    timeout: LONG,
                    layers: docugrid_typeset::LayerOptions::default(),
                },
            )
        })
        .expect("renders");
        let text: String = extract_tagged_text(&pdf.pdf)
            .expect("read back")
            .iter()
            .map(|b| b.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let mut at = 0;
        for needle in (1..=count)
            .map(|n| format!("Paragraph {n}."))
            .chain(["Wide note".to_string(), "After the columns.".to_string()])
        {
            let found = text[at..]
                .find(&needle)
                .unwrap_or_else(|| panic!("{needle:?} out of order"));
            at += found + needle.len();
        }
    }
}
