//! Phase WP session 9: table borders, text colour and vertical alignment.
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "support/report.rs"]
mod report;

use std::time::Duration;

use docugrid_ast::{Document, TableLines};
use docugrid_typeset::{
    CellLine, Conformance, DocumentData, DocumentOptions, ExportPreset, FigureCache, Input,
    LayerOptions, PdfDate, RenderOptions, Theme, pcfonts::DocFonts, render_document,
};
use serde_json::json;

/// The table with each kind of lines, then in an Arabic block.
fn document() -> Document {
    let table = |n: usize, lines: &str, lang: Option<&str>| {
        let mut b = json!({"id": format!("t{n}"), "content": {"type": "table", "table": "Looks",
            "lines": lines, "caption": [{"type": "text", "text": format!("Lines: {lines}")}]}});
        if let Some(lang) = lang {
            b["lang"] = json!(lang);
        }
        b
    };
    serde_json::from_value(json!({
        "format_version": 1, "title": "Tables", "default_lang": "en",
        "sections": [{"id": "s", "master_page": "report-body", "title": "Tables", "blocks": [
            table(0, "all", None), table(1, "rows", None), table(2, "header", None),
            table(3, "none", None), table(4, "none", Some("ar")),
        ]}],
    }))
    .unwrap()
}

fn input<'a>(
    document: &'a Document,
    theme: &'a Theme,
    data: &'a dyn DocumentData,
    charts: &'a docugrid_charts::ChartSet,
    assets: &'a docugrid_media::AssetStore,
) -> Input<'a> {
    Input {
        document,
        theme,
        data,
        charts,
        assets,
        preset: ExportPreset::Digital,
        fonts: DocFonts::none(),
    }
}

#[test]
fn an_edge_is_drawn_once_by_the_heavier_line() {
    let data = report::fixture().table("Looks").unwrap();
    let line = |row, col, lines| {
        let e = data.edges(row, col, lines);
        [e.top, e.bottom, e.left, e.right].map(|e| e.map(|e| e.line))
    };
    // The thin line over the total is the bottom of the row above it.
    assert_eq!(
        line(2, 1, TableLines::All),
        [None, Some(CellLine::Thin), None, None]
    );
    assert_eq!(
        line(1, 1, TableLines::None),
        [
            Some(CellLine::Medium),
            None,
            Some(CellLine::Dotted),
            Some(CellLine::Double)
        ]
    );
    // Lines at the header and the end give way to the cells' own.
    assert_eq!(
        line(0, 0, TableLines::Header),
        [Some(CellLine::Thin), Some(CellLine::Medium), None, None]
    );
    assert_eq!(
        line(3, 0, TableLines::Header)[1],
        Some(CellLine::Double)
    );
}

#[test]
fn table_looks_reach_the_pdf() {
    let document = document();
    let round: Document =
        serde_json::from_str(&serde_json::to_string(&document).unwrap()).unwrap();
    assert_eq!(round, document);
    assert!(!serde_json::to_string(&document).unwrap().contains("\"lines\":\"all\""));
    let (assets, _) = report::assets();
    let (theme, data, charts) = (Theme::default(), report::fixture(), report::charts());
    let input = || input(&document, &theme, &data, &charts, &assets);
    let markup = docugrid_typeset::prepare_live(input(), &mut FigureCache::new())
        .unwrap()
        .prepared
        .markup;
    for want in [
        "stroke: (x: none, y: 0.5pt",
        "stroke: none, table.header",
        "thickness: 1.5pt",
        "dash: \"dotted\"",
        "align: horizon",
        "align: bottom",
        "pdf.artifact(line(",
    ] {
        assert!(markup.contains(want), "{want}\n{markup}");
    }
    // Tagged and checked by Typst as PDF/A and PDF/UA.
    let out = render_document(
        input(),
        &DocumentOptions {
            pdf: RenderOptions {
                conformance: Conformance::PdfA2aAndUa1,
                created: PdfDate {
                    year: 2026,
                    month: 12,
                    day: 25,
                    hour: 9,
                    minute: 0,
                    second: 0,
                },
            },
            timeout: Duration::from_secs(300),
            layers: LayerOptions::default(),
        },
    )
    .unwrap();
    // To look at: LOOK_DIR=/tmp/look cargo test ...
    if let Ok(dir) = std::env::var("LOOK_DIR") {
        std::fs::write(format!("{dir}/tables.pdf"), &out.pdf).unwrap();
    }
}
