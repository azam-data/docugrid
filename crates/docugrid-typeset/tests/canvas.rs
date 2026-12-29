//! Free-layout pages (Phase 14): frames placed by hand, drawn in their
//! layers and read in the section's reading order.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use docugrid_ast::Document;
use docugrid_charts::ChartSet;
use docugrid_media::AssetStore;
use docugrid_typeset::{
    ExportPreset, FigureCache, Input, LiveLayout, NoData, Theme, extract_tagged_text, page_map,
    prepare_live, render_preview,
};
use serde_json::{Value, json};

const LONG: Duration = Duration::from_secs(600);

fn doc(sections: Value) -> Document {
    let v = json!({"schema_version": 1, "title": "Test", "sections": sections});
    Document::from_json(&serde_json::to_vec(&v).unwrap()).expect("valid document")
}

fn para(id: &str, text: &str) -> Value {
    json!({"id": id, "content": {"type": "paragraph", "inlines": [{"type": "text", "text": text}]}})
}

fn heading(id: &str, text: &str) -> Value {
    json!({"id": id, "content": {"type": "heading", "level": 1, "inlines": [{"type": "text", "text": text}]}})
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

/// A cover: a coloured band behind the title, a text frame lower down that
/// lies first in layers but is read last, and a second page.
fn cover() -> Document {
    doc(json!([
        {"id": "cover", "master_page": "report-body", "title": "Cover",
         "canvas": {"pages": [
            {"frames": [
                {"id": "blurb-frame", "rect": {"x": 200, "y": 1800, "w": 1700, "h": 400},
                 "content": {"type": "blocks", "blocks": ["blurb"]}},
                {"id": "band", "rect": {"x": 0, "y": 0, "w": 2100, "h": 900}, "fill": "#1F4E79",
                 "content": {"type": "shape", "shape": "rectangle"}},
                {"id": "title-frame", "rect": {"x": 200, "y": 300, "w": 1700, "h": 500},
                 "inset": 30, "line": {"color": "#FFFFFF", "width": 5},
                 "content": {"type": "blocks", "blocks": ["title", "sub"]}}
            ]},
            {"frames": [
                {"id": "back", "rect": {"x": 200, "y": 200, "w": 1700, "h": 300},
                 "content": {"type": "blocks", "blocks": ["back-text"]}},
                {"id": "rule", "rect": {"x": 200, "y": 600, "w": 1700, "h": 0},
                 "content": {"type": "shape", "shape": "line"}}
            ]}
         ]},
         "blocks": [
            heading("title", "Annual Report 2026"),
            para("sub", "Treasury Division"),
            para("blurb", "Prepared for the Board."),
            para("back-text", "Back cover text.")
         ]},
        {"id": "body", "master_page": "report-body", "title": "Body",
         "blocks": [para("p1", "The report begins here.")]}
    ]))
}

#[test]
fn a_canvas_section_has_its_own_pages() {
    let document = cover();
    let map = with(&document, |i| page_map(i, LONG)).expect("page map");
    let page = |id: &str| map.blocks.iter().find(|b| b.id == id).unwrap().page;
    assert_eq!(page("title"), page("blurb"));
    assert_eq!(page("back-text"), page("title") + 1);
    assert_eq!(
        page("p1"),
        page("back-text") + 1,
        "the next section starts a page"
    );
    let preview = with(&document, |i| render_preview(i, LONG, 20)).expect("preview");
    assert_eq!(preview.page_count, 3);
}

/// Writes the PDF to the folder `DOCUGRID_PDF_OUT`, if it is set: CI has
/// veraPDF check it.
fn keep(name: &str, pdf: &[u8]) {
    if let Ok(dir) = std::env::var("DOCUGRID_PDF_OUT") {
        std::fs::write(std::path::Path::new(&dir).join(format!("{name}.pdf")), pdf).unwrap();
    }
}

#[test]
fn the_tagged_pdf_reads_frames_in_reading_order() {
    let document = cover();
    let pdf = with(&document, |i| {
        docugrid_typeset::render_document(
            i,
            &docugrid_typeset::DocumentOptions {
                pdf: docugrid_typeset::RenderOptions {
                    conformance: docugrid_typeset::Conformance::PdfA2aAndUa1,
                    created: docugrid_typeset::PdfDate {
                        year: 2026,
                        month: 12,
                        day: 29,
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
    .expect("renders as PDF/UA");
    keep("canvas-cover", &pdf.pdf);
    let blocks = extract_tagged_text(&pdf.pdf).expect("read back");
    let text: Vec<&str> = blocks.iter().map(|b| b.text.trim()).collect();
    let at = |needle: &str| {
        text.iter()
            .position(|t| t.contains(needle))
            .unwrap_or_else(|| panic!("{needle:?} not tagged: {text:?}"))
    };
    assert!(at("Annual Report 2026") < at("Treasury Division"));
    assert!(at("Treasury Division") < at("Prepared for the Board."));
    assert!(at("Prepared for the Board.") < at("Back cover text."));
    assert!(at("Back cover text.") < at("The report begins here."));
    assert_eq!(
        blocks
            .iter()
            .find(|b| b.text.contains("Annual"))
            .unwrap()
            .role,
        "H1"
    );
}

#[test]
fn a_block_outside_every_frame_is_refused() {
    let v = json!({"schema_version": 1, "title": "Test", "sections": [
        {"id": "c", "master_page": "report-body",
         "canvas": {"pages": [{"frames": []}]},
         "blocks": [para("loose", "Nowhere")]}
    ]});
    let err = Document::from_json(&serde_json::to_vec(&v).unwrap()).unwrap_err();
    assert!(err.to_string().contains("frame"), "{err}");
}

/// On the screen: where the free-layout pages are, a click that stays in the
/// frame it is in, and a new frame's empty line that takes the caret.
#[test]
fn a_click_in_a_frame_stays_in_it() {
    std::thread::Builder::new()
        .stack_size(docugrid_typeset::job::STACK_SIZE)
        .spawn(|| {
            let document = doc(json!([
                {"id": "body", "master_page": "report-body", "blocks": [para("p1", "Text.")]},
                {"id": "cover", "master_page": "report-body",
                 "canvas": {"pages": [{"frames": []}, {"frames": [
                    {"id": "f1", "rect": {"x": 200, "y": 200, "w": 800, "h": 1500},
                     "content": {"type": "blocks", "blocks": ["left"]}},
                    {"id": "f2", "rect": {"x": 1100, "y": 1400, "w": 800, "h": 300},
                     "content": {"type": "blocks", "blocks": ["right"]}},
                    {"id": "f3", "rect": {"x": 200, "y": 2000, "w": 800, "h": 300},
                     "content": {"type": "blocks", "blocks": ["empty"]}}
                 ]}]},
                 "blocks": [para("left", "Left frame"), para("right", "Right frame"),
                    json!({"id": "empty", "content": {"type": "paragraph", "inlines": []}})]}
            ]));
            let live = with(&document, |i| prepare_live(i, &mut FigureCache::new())).unwrap();
            let markup = live.prepared.markup.clone();
            let mut layout = LiveLayout::new(live.prepared);
            layout.update(&markup, live.text).unwrap();
            let places = layout.section_places();
            let page = places.iter().find(|p| p.id == "cover").unwrap().page;
            assert_eq!(page, 2, "{places:?}");
            assert_eq!(layout.page_sizes().len(), 3);
            // The lower part of the left frame, level with the right one's text.
            let id = |s: &str| docugrid_ast::BlockId::new(s).unwrap();
            let (x, y) = (90.0 * 72.0 / 25.4, 143.0 * 72.0 / 25.4);
            let block = |hit: docugrid_typeset::CaretHit| hit.caret.place.block.to_string();
            assert_eq!(block(layout.caret_at(page, x, y).unwrap()), "right");
            let inside = layout.caret_in(page, x, y, &[id("left")]).unwrap();
            assert_eq!(block(inside), "left");
            let empty = layout.caret_in(page, x, 700.0, &[id("empty")]).unwrap();
            assert_eq!(empty.pos.offset, 0);
            assert!(layout.caret_box(empty.pos).is_some(), "drawn");
        })
        .unwrap()
        .join()
        .unwrap();
}

/// A picture's width is a part of its frame, not of the page's text; the
/// chart and table settings that turn a page stay in the frame.
#[test]
fn a_picture_fills_its_frame() {
    std::thread::Builder::new()
        .stack_size(docugrid_typeset::job::STACK_SIZE)
        .spawn(|| {
            let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100"><rect width="200" height="100" fill="#1F4E79"/></svg>"##;
            let mut store = AssetStore::new();
            let picture = docugrid_media::import(svg, &docugrid_media::ImportOptions::default());
            let asset = store.insert(picture.expect("a picture"));
            let document = doc(json!([
                {"id": "c", "master_page": "report-body",
                 "canvas": {"pages": [{"frames": [
                    {"id": "f", "rect": {"x": 1200, "y": 2000, "w": 600, "h": 300},
                     "content": {"type": "blocks", "blocks": ["pic"]}}
                 ]}]},
                 "blocks": [{"id": "pic", "content": {"type": "image", "asset": asset, "alt": "Logo", "width": 100}}]}
            ]));
            let theme = Theme::default();
            let live = prepare_live(
                Input {
                    document: &document,
                    theme: &theme,
                    data: &NoData,
                    charts: &ChartSet::default(),
                    assets: &store,
                    preset: ExportPreset::Digital,
                    fonts: docugrid_typeset::pcfonts::DocFonts::none(),
                },
                &mut FigureCache::new(),
            )
            .unwrap();
            let markup = live.prepared.markup.clone();
            let mut layout = LiveLayout::new(live.prepared);
            layout.update(&markup, live.text).unwrap();
            let mm = |pt: f64| (pt * 25.4 / 72.0).round();
            let at = &layout.figures(0)[0];
            assert_eq!([mm(at.left), mm(at.top), mm(at.right), mm(at.bottom)], [120.0, 200.0, 180.0, 230.0]);
        })
        .unwrap()
        .join()
        .unwrap();
}
