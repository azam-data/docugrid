//! Page view part 3: fonts installed on the PC. Fonts from typst-assets
//! stand in for a Windows font folder; their embedding permission is
//! patched to test each case.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::time::Duration;

use docugrid_ast::Document;
use docugrid_charts::ChartSet;
use docugrid_media::AssetStore;
use docugrid_typeset::pcfonts::{DocFonts, Embedding, scan, wanted_families};
use docugrid_typeset::{
    Conformance, DocumentOptions, ExportPreset, Input, LayerOptions, NoData, PdfDate,
    RenderOptions, Theme, render_document,
};
use serde_json::json;

fn asset_font(family: &str) -> Vec<u8> {
    typst_assets::fonts()
        .find(|data| {
            docugrid_typeset::pcfonts::families_in(data)
                .iter()
                .any(|f| f == family)
                && typst::text::FontInfo::new(data, 0).is_some_and(|i| {
                    i.variant.weight.to_number() == 400
                        && i.variant.style == typst::text::FontStyle::Normal
                })
        })
        .unwrap_or_else(|| panic!("no test font {family}"))
        .to_vec()
}

/// Sets the font's `fsType` (OS/2 table, byte 8).
fn with_fs_type(mut data: Vec<u8>, fs_type: u16) -> Vec<u8> {
    let n = usize::from(u16::from_be_bytes([data[4], data[5]]));
    for i in 0..n {
        let rec = 12 + 16 * i;
        if &data[rec..rec + 4] == b"OS/2" {
            let at = u32::from_be_bytes(data[rec + 8..rec + 12].try_into().unwrap()) as usize;
            data[at + 8..at + 10].copy_from_slice(&fs_type.to_be_bytes());
            return data;
        }
    }
    panic!("no OS/2 table");
}

fn font_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dg-pc-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("libertinus.otf"), asset_font("Libertinus Serif")).unwrap();
    std::fs::write(
        dir.join("DEJAVU.TTF"),
        with_fs_type(asset_font("DejaVu Sans Mono"), 0x0002),
    )
    .unwrap();
    std::fs::write(
        dir.join("newcm.otf"),
        with_fs_type(asset_font("New Computer Modern"), 0x0004),
    )
    .unwrap();
    std::fs::write(dir.join("notes.txt"), b"not a font").unwrap();
    dir
}

fn doc_with(font: Option<&str>) -> (Document, Theme) {
    let v = json!({"schema_version": 1, "title": "Fonts", "comments": [], "sections": [
        {"id": "s1", "master_page": "report-body", "title": "Body", "blocks": [
            {"id": "h1", "content": {"type": "heading", "level": 1, "inlines": [{"type": "text", "text": "Liquidity"}]}},
            {"id": "p1", "content": {"type": "paragraph", "inlines": [
                {"type": "text", "text": "Deposits grew. আমানত বেড়েছে।"}
            ]}}
        ]}
    ]});
    let doc = Document::from_json(&serde_json::to_vec(&v).unwrap()).unwrap();
    let mut theme = Theme::default();
    theme.typography.font = font.map(str::to_owned);
    theme.validate().unwrap();
    (doc, theme)
}

fn pdf_fonts(pdf: &[u8]) -> Vec<String> {
    let doc = lopdf::Document::load_mem(pdf).unwrap();
    let mut out = Vec::new();
    for obj in doc.objects.values() {
        if let Ok(dict) = obj.as_dict()
            && let Ok(name) = dict.get(b"BaseFont").and_then(lopdf::Object::as_name)
        {
            out.push(String::from_utf8_lossy(name).into_owned());
        }
    }
    out
}

fn render(doc: &Document, theme: &Theme, fonts: &DocFonts) -> (Vec<String>, Vec<String>) {
    let (charts, store) = (ChartSet::default(), AssetStore::new());
    let options = DocumentOptions {
        pdf: RenderOptions {
            conformance: Conformance::PdfA2aAndUa1,
            created: PdfDate {
                year: 2026,
                month: 12,
                day: 17,
                hour: 0,
                minute: 0,
                second: 0,
            },
        },
        timeout: Duration::from_secs(600),
        layers: LayerOptions::default(),
    };
    let out = render_document(
        Input {
            document: doc,
            theme,
            data: &NoData,
            charts: &charts,
            assets: &store,
            preset: ExportPreset::Print,
            fonts,
        },
        &options,
    )
    .expect("renders");
    (pdf_fonts(&out.pdf), out.warnings)
}

fn fonts_for(dir: &Path, doc: &Document, theme: &Theme) -> DocFonts {
    let installed = scan(&[dir.to_path_buf()]);
    let mut fonts = DocFonts::default();
    for family in wanted_families(doc, theme) {
        let files = installed
            .iter()
            .find(|f| f.family == family)
            .map(|f| f.files.clone())
            .unwrap_or_default();
        let bytes: Vec<Vec<u8>> = files.iter().map(|p| std::fs::read(p).unwrap()).collect();
        fonts.add(&family, &bytes);
    }
    fonts
}

#[test]
fn installed_fonts_are_listed_with_their_permission() {
    let dir = font_dir("list");
    let list = scan(std::slice::from_ref(&dir));
    let got: Vec<(&str, Embedding, bool)> = list
        .iter()
        .map(|f| (f.family.as_str(), f.embedding, f.bangla))
        .collect();
    assert_eq!(
        got,
        [
            ("DejaVu Sans Mono", Embedding::Never, false),
            ("Libertinus Serif", Embedding::Free, false),
            ("New Computer Modern", Embedding::PdfOnly, false),
        ]
    );
    // Only names and flags reach the editor, never the paths.
    let json = serde_json::to_string(&list).unwrap();
    assert!(!json.contains("dg-pc-"), "{json}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_pc_font_goes_in_the_pdf_and_bangla_falls_back_to_noto() {
    let dir = font_dir("use");
    let (doc, theme) = doc_with(Some("Libertinus Serif"));
    let fonts = fonts_for(&dir, &doc, &theme);
    let (names, warnings) = render(&doc, &theme, &fonts);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(
        names.iter().any(|n| n.contains("LibertinusSerif")),
        "{names:?}"
    );
    assert!(
        names.iter().any(|n| n.contains("NotoSansBengali")),
        "{names:?}"
    );
    assert!(!names.iter().any(|n| n.contains("NotoSans-")), "{names:?}");

    // Preview & print only: still allowed in a PDF.
    let (doc, theme) = doc_with(Some("New Computer Modern"));
    let fonts = fonts_for(&dir, &doc, &theme);
    let (names, warnings) = render(&doc, &theme, &fonts);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(names.iter().any(|n| n.contains("NewCM")), "{names:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn restricted_or_missing_fonts_fall_back_to_noto_with_a_warning() {
    let dir = font_dir("refuse");
    let (doc, theme) = doc_with(Some("DejaVu Sans Mono"));
    let fonts = fonts_for(&dir, &doc, &theme);
    let (names, warnings) = render(&doc, &theme, &fonts);
    assert_eq!(
        warnings,
        ["font \"DejaVu Sans Mono\" does not allow putting it in a PDF; using Noto Sans"]
    );
    assert!(!names.iter().any(|n| n.contains("DejaVu")), "{names:?}");
    assert!(names.iter().any(|n| n.contains("NotoSans-")), "{names:?}");

    let (doc, theme) = doc_with(Some("Calibri"));
    let fonts = fonts_for(&dir, &doc, &theme);
    let (names, warnings) = render(&doc, &theme, &fonts);
    assert_eq!(
        warnings,
        ["font \"Calibri\" is not installed on this PC; using Noto Sans"]
    );
    assert!(names.iter().any(|n| n.contains("NotoSans-")), "{names:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}
