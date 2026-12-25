//! Phase WP session 3: what a page draws behind its text (watermark,
//! background, border), and the print shop's bleed and crop marks.
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "support/report.rs"]
mod report;

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use docugrid_ast::Document;
use docugrid_typeset::theme::{
    BackgroundPicture, Band, Edge, LineStyle, PageBackground, PageBorder, Watermark,
    WatermarkPicture,
};
use docugrid_typeset::{
    Conformance, DocumentOptions, ExportPreset, Input, Layer, LayerOptions, PdfDate, RenderOptions,
    RenderedDocument, Theme, chunks, pcfonts::DocFonts, read_layers, render_document,
};
use lopdf::Object;
use serde_json::json;

static BUDGET: Mutex<()> = Mutex::new(());

/// The PDF of `document`, laid out in pieces of `budget` bytes (0: whole).
fn export(
    theme: &Theme,
    document: &Document,
    preset: ExportPreset,
    budget: usize,
) -> RenderedDocument {
    let _alone = BUDGET.lock().unwrap_or_else(PoisonError::into_inner);
    let (assets, _) = report::assets();
    let input = Input {
        document,
        theme,
        data: &report::fixture(),
        charts: &report::charts(),
        assets: &assets,
        preset,
        fonts: DocFonts::none(),
    };
    let options = DocumentOptions {
        pdf: RenderOptions {
            conformance: Conformance::PdfA2aAndUa1,
            created: PdfDate {
                year: 2026,
                month: 12,
                day: 24,
                hour: 9,
                minute: 0,
                second: 0,
            },
        },
        timeout: Duration::from_secs(300),
        layers: LayerOptions {
            signback_marks: false,
            ..LayerOptions::default()
        },
    };
    chunks::set_piece_bytes(budget);
    let out = render_document(input, &options);
    chunks::set_piece_bytes(0);
    let out = out.expect("the PDF");
    // To look at: LOOK_DIR=/tmp/look cargo test ...
    if let Ok(dir) = std::env::var("LOOK_DIR") {
        std::fs::write(format!("{dir}/{preset:?}-{budget}.pdf"), &out.pdf).unwrap();
    }
    out
}

/// A cover with a photo and a band, then report pages with a colour, a
/// watermark and a border, and columns with a line.
fn theme() -> Theme {
    let (_, names) = report::assets();
    let asset = |n: usize| serde_json::from_value(json!(names[n])).unwrap();
    let mut theme = Theme::default();
    let cover = theme.master_pages.get_mut("cover").unwrap();
    cover.background = PageBackground {
        color: Some("#FFF4D6".into()),
        picture: Some(BackgroundPicture {
            asset: asset(1),
            opacity_percent: 40,
        }),
        band: Some(Band {
            edge: Edge::Left,
            width_mm: 18.0,
            color: "#0B3D6B".into(),
        }),
    };
    cover.watermark = Some(Watermark {
        picture: Some(WatermarkPicture {
            asset: asset(0),
            width_percent: 60,
        }),
        ..Watermark::default()
    });
    let body = theme.master_pages.get_mut("report-body").unwrap();
    body.background.color = Some("#F4F7FA".into());
    body.watermark = Some(Watermark {
        text: "CONFIDENTIAL".into(),
        ..Watermark::default()
    });
    body.border = Some(PageBorder {
        style: LineStyle::Double,
        ..PageBorder::default()
    });
    theme.validate().unwrap();
    assert_eq!(Theme::from_json(&theme.to_json().unwrap()).unwrap(), theme);
    theme
}

fn document() -> Document {
    let text = "Deposits rose in the quarter while the loan book held steady. ".repeat(9);
    let blocks = |s: &str| {
        (0..14)
            .map(|n| {
                json!({"id": format!("{s}-p{n}"), "content": {"type": "paragraph",
                    "inlines": [{"type": "text", "text": text}]}})
            })
            .collect::<Vec<_>>()
    };
    let v = json!({"schema_version": 1, "title": "Look", "comments": [], "sections": [
        {"id": "cover", "master_page": "cover", "blocks": [
            {"id": "c", "content": {"type": "paragraph", "inlines": [{"type": "text", "text": "Cover"}]}}]},
        {"id": "a", "master_page": "report-body", "blocks": blocks("a")},
        {"id": "b", "master_page": "report-body",
            "columns": {"count": 2, "gap_mm": 8, "line": true}, "blocks": blocks("b")}
    ]});
    Document::from_json(&serde_json::to_vec(&v).unwrap()).unwrap()
}

/// The size of a page's box in millimetres, for every page.
fn sizes(pdf: &[u8], name: &[u8]) -> Vec<Option<(f64, f64)>> {
    let doc = lopdf::Document::load_mem(pdf).unwrap();
    let mm = |v: f32| f64::from(v) * 25.4 / 72.0;
    doc.get_pages()
        .values()
        .map(|&id| {
            let list = doc.get_dictionary(id).unwrap().get(name).ok()?;
            let n: Vec<f32> = list
                .as_array()
                .unwrap()
                .iter()
                .map(|v: &Object| v.as_float().unwrap())
                .collect();
            Some((mm(n[2] - n[0]), mm(n[3] - n[1])))
        })
        .collect()
}

fn is_size(found: Option<(f64, f64)>, w: f64, h: f64) -> bool {
    found.is_some_and(|(x, y)| (x - w).abs() < 0.05 && (y - h).abs() < 0.05)
}

#[test]
fn the_look_is_on_the_layer_of_the_master_pages() {
    let out = export(&theme(), &document(), ExportPreset::Digital, 0);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let summary = read_layers(&out.pdf).unwrap();
    assert_eq!(summary.unlayered, 0);
    // A background on every page, a header and a footer on all but the
    // cover; nothing of them with the text.
    let chrome = summary.artifacts[&Layer::MasterChrome];
    assert_eq!(chrome, out.pages + 2 * (out.pages - 1));
    assert_eq!(summary.artifacts.get(&Layer::Text), None);
    assert!(
        sizes(&out.pdf, b"MediaBox")
            .iter()
            .all(|s| is_size(*s, 210.0, 297.0))
    );
    assert!(sizes(&out.pdf, b"TrimBox").iter().all(Option::is_none));
}

#[test]
fn a_print_shop_gets_bleed_and_crop_marks() {
    let (theme, document) = (theme(), document());
    let whole = export(&theme, &document, ExportPreset::PrintShop, 0);
    let pieces = export(&theme, &document, ExportPreset::PrintShop, 6 * 1024);
    for out in [&whole, &pieces] {
        assert_eq!(out.pages, whole.pages);
        assert_eq!(sizes(&out.pdf, b"TrimBox").len(), out.pages);
        // The paper, 3 mm of bleed, then 6 mm for the marks.
        for (name, more) in [
            (&b"TrimBox"[..], 0.0),
            (&b"BleedBox"[..], 6.0),
            (&b"MediaBox"[..], 18.0),
        ] {
            for size in sizes(&out.pdf, name) {
                assert!(is_size(size, 210.0 + more, 297.0 + more), "{size:?}");
            }
        }
        assert_eq!(read_layers(&out.pdf).unwrap().unlayered, 0);
    }
    // The text is where it is in the office copy.
    let office = export(&theme, &document, ExportPreset::Print, 0);
    assert_eq!(office.pages, whole.pages);
}

#[test]
fn values_that_cannot_be_drawn_are_refused() {
    type Change = fn(&mut docugrid_typeset::MasterPage);
    let refused = |change: Change| {
        let mut t = theme();
        change(t.master_pages.get_mut("report-body").unwrap());
        t.validate().unwrap_err().to_string()
    };
    let cases: [(Change, &str); 7] = [
        (|p| p.watermark = Some(Watermark::default()), "either words"),
        (|p| p.watermark.as_mut().unwrap().size_pt = 5, "12 to 300"),
        (|p| p.background.color = Some("red".into()), "#RRGGBB"),
        (
            |p| {
                p.background.band = Some(Band {
                    edge: Edge::Right,
                    width_mm: 250.0,
                    color: "#000000".into(),
                });
            },
            "no wider than the page",
        ),
        (|p| p.border.as_mut().unwrap().width_pt = 9.0, "0.25 to 6"),
        (|p| p.border.as_mut().unwrap().distance_mm = 1.0, "3 to 40"),
        (
            |p| p.border.as_mut().unwrap().distance_mm = 24.0,
            "in the margins",
        ),
    ];
    for (change, words) in cases {
        let e = refused(change);
        assert!(e.contains(words), "{e}");
    }
}

#[test]
fn a_faded_picture_can_be_seen_through_unless_it_is_a_photo() {
    use docugrid_media::Format;
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 10"><rect width="10" height="10" fill="#0B3D6B"/></svg>"##;
    let fade = |bytes: &[u8], percent, over| {
        docugrid_typeset::faded_picture(bytes, 20.0, percent, over, ExportPreset::Digital, true)
            .unwrap()
    };
    assert_eq!(fade(svg, 100, None).format, Format::Svg);
    let logo = fade(svg, 20, None);
    assert_eq!(logo.format, Format::Png);
    let pixels = image::load_from_memory(&logo.bytes).unwrap().to_rgba8();
    let (w, h) = pixels.dimensions();
    assert_eq!(pixels.get_pixel(w / 4, h / 2).0[3], 51, "a fifth of 255");
    assert_eq!(pixels.get_pixel(3 * w / 4, h / 2).0[3], 0, "still empty");

    let (assets, names) = report::assets();
    let photo = names.iter().find(|n| n.ends_with(".jpg")).unwrap();
    let paler = fade(assets.get(photo).unwrap(), 0, Some("#FF0000"));
    assert_eq!(paler.format, Format::Jpeg);
    let red = image::load_from_memory(&paler.bytes).unwrap().to_rgb8();
    let [r, g, b] = red.get_pixel(5, 5).0;
    assert!(
        r > 245 && g < 10 && b < 10,
        "the page's colour: {r} {g} {b}"
    );
}
