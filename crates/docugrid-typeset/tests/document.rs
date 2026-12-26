//! Phase 3: documents compiled from the AST, in the archive-only world.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::collections::BTreeMap;
use std::time::Duration;

use docugrid_ast::Document;
use docugrid_charts::ChartSet;
use docugrid_media::AssetStore;
use docugrid_typeset::world::{Cancel, SandboxWorld, is_served_path};
use docugrid_typeset::{
    CompileError, Conformance, DocumentOptions, ExportPreset, Input, Layer, LayerOptions, NoData,
    PdfDate, RenderOptions, Theme, TypesetError, compile, extract_tagged_text, read_layers,
    render_document, render_preview, render_preview_layers,
};
use serde_json::json;
use support::report::{assets, charts, fixture, report};
use typst::World;
use typst::syntax::{FileId, RootedPath, VirtualPath, VirtualRoot};

fn options(timeout: Duration) -> DocumentOptions {
    DocumentOptions {
        pdf: RenderOptions {
            conformance: Conformance::PdfA2aAndUa1,
            created: PdfDate {
                year: 2026,
                month: 12,
                day: 12,
                hour: 0,
                minute: 0,
                second: 0,
            },
        },
        timeout,
        layers: LayerOptions::default(),
    }
}

fn doc(sections: serde_json::Value) -> Document {
    let v = json!({"schema_version": 1, "title": "Test", "sections": sections, "comments": []});
    Document::from_json(&serde_json::to_vec(&v).unwrap()).expect("valid document")
}

fn body(blocks: serde_json::Value) -> Document {
    doc(json!([{"id": "s1", "master_page": "report-body", "title": "Body", "blocks": blocks}]))
}

#[test]
fn multilingual_report_exports_as_pdf_a_and_ua() {
    let (store, names) = assets();
    let data = fixture();
    let charts = charts();
    let theme = Theme::default();
    let document = report(2, &names);
    let input = Input {
        document: &document,
        theme: &theme,
        data: &data,
        charts: &charts,
        assets: &store,
        preset: ExportPreset::Print,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    };
    let out = render_document(input, &options(Duration::from_secs(600))).expect("renders");
    assert!(out.pages >= 8, "pages: {}", out.pages);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let blocks = extract_tagged_text(&out.pdf).expect("read back");
    let all: String = blocks
        .iter()
        .map(|b| b.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    for needle in [
        "148.2%",
        "৳ 52,310 crore",
        "ব্যাংকের তারল্য অবস্থান",
        "السيولة",
        "Balance sheet summary",
        "Contents",
        "List of Tables",
    ] {
        assert!(all.contains(needle), "missing {needle:?}");
    }
    // Copying text (contents lists included) gives no zero-width or format
    // characters, which plain-text editors show as boxes.
    let copied = support::glyph_text::glyph_text(&out.pdf);
    let hidden = support::glyph_text::hidden_characters(&copied);
    assert!(
        hidden.is_empty(),
        "hidden characters in copied text: {hidden:?}"
    );
    // Viewers that read /ActualText copy the Bangla paragraph word for word.
    let exact = support::glyph_text::actual_text(&out.pdf);
    for word in [
        "ত্রৈমাসিক",
        "শক্তিশালী",
        "শৃঙ্খলাবদ্ধ",
        "প্রবৃদ্ধি",
        "দ্বারা",
        "অনুমোদিত",
        "ঝুঁকি",
        "পর্যবেক্ষণ",
        "আমানত ৳",
    ] {
        assert!(exact.contains(word), "{word} not copied exactly");
    }
    // Bangla and Arabic paragraphs carry their language.
    assert!(blocks.iter().any(|b| b.lang.as_deref() == Some("bn")));
    assert!(blocks.iter().any(|b| b.lang.as_deref() == Some("ar")));
}

#[test]
fn document_text_cannot_become_typst_code() {
    let hostile = [
        r#"#read("/etc/passwd")"#,
        "] #panic(\"x\") [",
        "$x^2$ <script>alert(1)</script>",
        "#import \"@preview/x:1.0.0\": *",
        "\\\" ); #exit",
        "= Not a heading",
        "*not bold* _not italic_ `not code` @not-a-ref <not-a-label>",
    ];
    let inlines: Vec<_> = hostile
        .iter()
        .map(|s| json!({"type": "text", "text": s}))
        .collect();
    let document = body(json!([
        {"id": "p1", "content": {"type": "paragraph", "inlines": inlines}},
        {"id": "h1", "content": {"type": "heading", "level": 1, "inlines": [{"type": "text", "text": "#eval(\"1\")"}]}}
    ]));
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
    let out = render_document(input, &options(Duration::from_secs(300))).expect("renders");
    let text: String = extract_tagged_text(&out.pdf)
        .unwrap()
        .into_iter()
        .map(|b| b.text)
        .collect::<Vec<_>>()
        .join("\n");
    let squash = |s: &str| s.split_whitespace().collect::<String>();
    for s in hostile {
        assert!(
            squash(&text).contains(&squash(s)),
            "{s:?} not printed literally in {text:?}"
        );
    }
}

#[test]
fn broken_references_block_export() {
    let document = doc(json!([
        {"id": "s1", "master_page": "no-such-master", "blocks": []},
        {"id": "s2", "master_page": "report-body", "blocks": [
            {"id": "p1", "content": {"type": "paragraph", "inlines": [
                {"type": "data_pill", "reference": "Missing[X]"},
                {"type": "cross_ref", "target": "nowhere"}
            ]}},
            {"id": "t1", "content": {"type": "table", "table": "NoTable"}},
            {"id": "c1", "content": {"type": "chart", "chart": "nochart"}},
            {"id": "i1", "content": {"type": "image", "asset": format!("{}.png", "a".repeat(64)), "alt": "x"}}
        ]}
    ]));
    let theme = Theme::default();
    let err = compile(Input {
        document: &document,
        theme: &theme,
        data: &NoData,
        charts: &ChartSet::default(),
        assets: &AssetStore::new(),
        preset: ExportPreset::Print,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .expect_err("broken");
    let CompileError::BrokenReferences(list) = err else {
        panic!("{err:?}")
    };
    for needle in [
        "master page no-such-master",
        "data pill Missing[X]",
        "#nowhere",
        "table NoTable",
        "chart nochart",
        "image ",
    ] {
        assert!(
            list.iter().any(|b| b.contains(needle)),
            "{needle} not in {list:?}"
        );
    }
}

fn fid(path: &str) -> FileId {
    FileId::new(RootedPath::new(
        VirtualRoot::Project,
        VirtualPath::new(path).unwrap(),
    ))
}

#[test]
fn virtual_file_system_serves_only_prepared_archive_files() {
    let asset = format!("assets/{}.png", "b".repeat(64));
    let mut files = BTreeMap::new();
    files.insert(asset.clone(), vec![1, 2, 3]);
    files.insert("charts/c0.svg".to_string(), b"<svg/>".to_vec());
    // Paths the compiler never makes are dropped, even if handed in.
    files.insert("secret.txt".to_string(), b"secret".to_vec());
    files.insert("assets/../secret.txt".to_string(), b"secret".to_vec());
    files.insert("C:/Windows/win.ini".to_string(), b"secret".to_vec());
    let world = SandboxWorld::for_document("hello", files, Vec::new(), Cancel::default());
    assert!(world.file(fid(&asset)).is_ok());
    assert!(world.file(fid("charts/c0.svg")).is_ok());
    assert!(world.source(fid("mitex/specs/mod.typ")).is_ok());
    for denied in [
        "secret.txt",
        "/etc/passwd",
        "../Cargo.toml",
        "assets/../secret.txt",
        "C:/Windows/win.ini",
        "main.typ.bak",
        "mitex/specs/mod.typ.bak",
    ] {
        if let Ok(path) = VirtualPath::new(denied) {
            let id = FileId::new(RootedPath::new(VirtualRoot::Project, path));
            assert!(world.file(id).is_err(), "{denied} was served");
        }
    }
    // The MiTeX sources are code, not files: `read` cannot fetch them.
    assert!(world.file(fid("mitex/specs/mod.typ")).is_err());
    for p in [
        "assets/x.png",
        "assets/../x",
        "charts/../a.svg",
        "charts/a b.svg",
        "fonts/x.ttf",
    ] {
        assert!(!is_served_path(p), "{p}");
    }
    // A cancelled world answers nothing.
    let cancel = Cancel::default();
    let world = SandboxWorld::for_document("hello", BTreeMap::new(), Vec::new(), cancel.clone());
    cancel.cancel();
    assert!(world.source(world.main()).is_err());
    assert!(world.font(0).is_none());
}

#[test]
fn hostile_latex_is_refused() {
    let theme = Theme::default();
    for latex in [
        r"\includegraphics{/etc/passwd}",
        r"\input{C:/Windows/win.ini}",
        r"\hspace{read('/etc/passwd')}",
        r"\def\x{\x}\x",
    ] {
        let document = body(json!([{"id": "e1", "content": {"type": "equation", "latex": latex}}]));
        let err = compile(Input {
            document: &document,
            theme: &theme,
            data: &NoData,
            charts: &ChartSet::default(),
            assets: &AssetStore::new(),
            preset: ExportPreset::Print,
            fonts: docugrid_typeset::pcfonts::DocFonts::none(),
        })
        .expect_err(latex);
        assert!(matches!(err, CompileError::Math { .. }), "{latex}: {err:?}");
    }
}

#[test]
fn malicious_svg_is_stripped_before_typesetting() {
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 100 50" onload="alert(1)"><script>fetch('https://evil.example/x')</script><image href="file:///C:/Windows/win.ini" width="10" height="10"/><a href="javascript:alert(1)"><rect width="100" height="50" fill="#0B3D6B"/></a><use xlink:href="https://evil.example/s.svg#x"/><foreignObject><p>hi</p></foreignObject></svg>"##;
    let name = docugrid_media::asset_name(svg, docugrid_media::Format::Svg);
    let mut store = AssetStore::new();
    assert!(store.insert_verified(&name, svg.to_vec()));
    let document =
        body(json!([{"id": "i1", "content": {"type": "image", "asset": name, "alt": "Logo"}}]));
    let theme = Theme::default();
    let input = Input {
        document: &document,
        theme: &theme,
        data: &NoData,
        charts: &ChartSet::default(),
        assets: &store,
        preset: ExportPreset::Print,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    };
    let compiled = compile(input).expect("compiles");
    let served: Vec<_> = compiled.files.values().collect();
    assert_eq!(served.len(), 1);
    let clean = String::from_utf8(served[0].clone()).unwrap();
    let body = clean.replace("http://www.w3.org/2000/svg", "");
    for bad in [
        "script",
        "onload",
        "javascript",
        "file:",
        "http",
        "foreignObject",
        "evil",
    ] {
        assert!(!body.contains(bad), "{bad} survived: {clean}");
    }
    assert!(clean.contains("<rect"));
    render_document(input, &options(Duration::from_secs(300))).expect("renders");
}

#[test]
fn master_pages_and_auto_landscape() {
    let mut theme = Theme::default();
    let body_page = theme.master_pages.get_mut("report-body").unwrap();
    body_page.watermark = Some(docugrid_typeset::theme::Watermark {
        text: "DRAFT খসড়া".into(),
        opacity_percent: 20,
        ..docugrid_typeset::theme::Watermark::default()
    });
    // theme.json round-trips and is validated.
    let json = theme.to_json().unwrap();
    assert_eq!(Theme::from_json(&json).unwrap(), theme);
    let mut bad = theme.clone();
    bad.master_pages.get_mut("cover").unwrap().margins.top = 500.0;
    assert!(bad.validate().is_err());
    assert!(Theme::from_json(br#"{"master_pages": {}, "script": "x"}"#).is_err());

    let data = fixture();
    let document = doc(json!([
        {"id": "s1", "master_page": "report-body", "title": "Body", "blocks": [
            {"id": "p1", "content": {"type": "paragraph", "inlines": [{"type": "text", "text": "Before the wide table."}]}},
            {"id": "t1", "content": {"type": "table", "table": "Monthly", "layout": "auto_landscape", "caption": [{"type": "text", "text": "Wide"}]}},
            {"id": "t2", "content": {"type": "table", "table": "Balances", "layout": "auto_landscape", "caption": [{"type": "text", "text": "Narrow"}]}}
        ]},
        {"id": "s2", "master_page": "wide-landscape", "title": "Annex", "blocks": [
            {"id": "p2", "content": {"type": "paragraph", "inlines": [{"type": "text", "text": "Landscape annex."}]}}
        ]}
    ]));
    let input = Input {
        document: &document,
        theme: &theme,
        data: &data,
        charts: &ChartSet::default(),
        assets: &AssetStore::new(),
        preset: ExportPreset::Print,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    };
    let compiled = compile(input).unwrap();
    // The 14-column table is turned; the 4-column one is not.
    assert_eq!(compiled.markup.matches("#page(flipped: true)").count(), 1);
    let out = render_document(input, &options(Duration::from_secs(300))).expect("renders");
    let pdf = lopdf::Document::load_mem(&out.pdf).unwrap();
    let mut landscape = 0;
    let mut portrait = 0;
    for (_, id) in pdf.get_pages() {
        let page = pdf.get_dictionary(id).unwrap();
        let mb = page.get(b"MediaBox").unwrap().as_array().unwrap();
        let w = mb[2].as_float().unwrap();
        let h = mb[3].as_float().unwrap();
        if w > h { landscape += 1 } else { portrait += 1 }
    }
    // The 30-row wide table does not fit one turned page, so it must flow onto
    // a second one (a figure that cannot break drew its last rows on top of
    // each other instead), plus the landscape annex.
    assert!(landscape >= 3, "landscape pages: {landscape}");
    assert!(portrait >= 1);
}

#[test]
fn custom_paper_and_a_binding_margin() {
    use docugrid_typeset::theme::{Binding, BindingSide, Orientation, Paper};
    let mut theme = Theme::default();
    let page = theme.master_pages.get_mut("report-body").unwrap();
    page.paper = Paper::Custom {
        width_mm: 176.0,
        height_mm: 250.0,
    };
    page.orientation = Orientation::Landscape;
    page.binding = Binding {
        width_mm: 12.0,
        side: BindingSide::Top,
    };
    assert_eq!(page.page_size_mm(), (250.0, 176.0));
    assert!((page.page_margins().top - 37.0).abs() < 1e-9);
    assert!((page.text_width_mm() - 206.0).abs() < 1e-9);
    // theme.json round-trips; a theme without a binding margin has no word of it.
    let json = theme.to_json().unwrap();
    assert_eq!(Theme::from_json(&json).unwrap(), theme);
    assert!(
        !String::from_utf8(Theme::default().to_json().unwrap())
            .unwrap()
            .contains("binding")
    );

    let refused = |change: &dyn Fn(&mut docugrid_typeset::MasterPage)| {
        let mut t = theme.clone();
        change(t.master_pages.get_mut("report-body").unwrap());
        t.validate().is_err()
    };
    let custom = |width_mm, height_mm| Paper::Custom {
        width_mm,
        height_mm,
    };
    assert!(refused(&|p| p.paper = custom(300.0, 200.0)), "not upright");
    assert!(refused(&|p| p.paper = custom(200.0, 900.0)));
    assert!(refused(&|p| p.paper = custom(f64::NAN, 200.0)));
    assert!(refused(&|p| p.binding.width_mm = 60.0));
    assert!(
        refused(&|p| p.paper = custom(60.0, 200.0)),
        "no room for text"
    );

    let data = fixture();
    let document = doc(json!([
        {"id": "s1", "master_page": "report-body", "title": "Body", "blocks": [
            {"id": "p1", "content": {"type": "paragraph", "inlines": [{"type": "text", "text": "A page of its own size."}]}}
        ]},
        {"id": "s2", "master_page": "wide-landscape", "title": "Annex", "blocks": [
            {"id": "p2", "content": {"type": "paragraph", "inlines": [{"type": "text", "text": "Back on A4."}]}}
        ]}
    ]));
    let input = Input {
        document: &document,
        theme: &theme,
        data: &data,
        charts: &ChartSet::default(),
        assets: &AssetStore::new(),
        preset: ExportPreset::Print,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    };
    let out = render_document(input, &options(Duration::from_secs(300))).expect("renders");
    let pdf = lopdf::Document::load_mem(&out.pdf).unwrap();
    let sizes: Vec<(f32, f32)> = pdf
        .get_pages()
        .values()
        .map(|id| {
            let mb = pdf.get_dictionary(*id).unwrap().get(b"MediaBox").unwrap();
            let mb = mb.as_array().unwrap();
            (mb[2].as_float().unwrap(), mb[3].as_float().unwrap())
        })
        .collect();
    let near = |(w, h): (f32, f32), (mm_w, mm_h): (f32, f32)| {
        (w - mm_w * 72.0 / 25.4).abs() < 0.5 && (h - mm_h * 72.0 / 25.4).abs() < 0.5
    };
    assert_eq!(sizes.len(), 2, "{sizes:?}");
    assert!(
        near(sizes[0], (250.0, 176.0)) && near(sizes[1], (297.0, 210.0)),
        "{sizes:?}"
    );
}

#[test]
fn compile_time_limit_is_enforced() {
    let (store, names) = assets();
    let data = fixture();
    let charts = charts();
    let theme = Theme::default();
    let document = report(3, &names);
    let input = Input {
        document: &document,
        theme: &theme,
        data: &data,
        charts: &charts,
        assets: &store,
        preset: ExportPreset::Print,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    };
    let err = render_document(input, &options(Duration::from_millis(1))).expect_err("too slow");
    assert!(matches!(err, TypesetError::Timeout(_)), "{err:?}");
}

#[test]
fn split_preview_renders_self_contained_svg_pages() {
    let document = body(json!([
        {"id": "h1", "content": {"type": "heading", "level": 1, "inlines": [{"type": "text", "text": "Liquidity / তারল্য"}]}},
        {"id": "p1", "content": {"type": "paragraph", "inlines": [{"type": "text", "text": "Preview text."}]}},
        {"id": "b1", "content": {"type": "page_break"}},
        {"id": "p2", "content": {"type": "paragraph", "inlines": [{"type": "text", "text": "Page two."}]}}
    ]));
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
    let out = render_preview(input, Duration::from_secs(300), 1).expect("preview");
    assert_eq!(out.page_count, 2);
    assert_eq!(out.pages.len(), 1, "only the requested pages are drawn");
    let svg = &out.pages[0];
    assert!(svg.starts_with("<svg"));
    for banned in ["<script", "<foreignObject", "http://", "https://"] {
        let allowed_ns = svg.replace("http://www.w3.org/", "");
        assert!(!allowed_ns.contains(banned), "preview SVG holds {banned}");
    }
}

/// Phase 5: the export splits the page content into PDF layers.
#[test]
fn export_puts_content_on_pdf_layers() {
    let (store, names) = assets();
    let data = fixture();
    let charts = charts();
    let theme = Theme::default();
    let document = report(1, &names);
    let input = Input {
        document: &document,
        theme: &theme,
        data: &data,
        charts: &charts,
        assets: &store,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    };
    let mut opts = options(Duration::from_secs(300));
    opts.layers.hidden.insert(Layer::MasterChrome);
    let out = render_document(input, &opts).expect("export");
    assert!(
        !out.warnings
            .iter()
            .any(|w| w.contains("layer") || w.contains("told apart")),
        "{:?}",
        out.warnings
    );
    assert_eq!(out.layers.len(), 5, "{:?}", out.layers);
    let summary = read_layers(&out.pdf).expect("read layers");
    assert_eq!(
        summary.names,
        [
            "Text",
            "Tables",
            "Charts",
            "Images",
            "Master Pages (headers, footers, watermark)"
        ]
    );
    assert_eq!(summary.off, ["Master Pages (headers, footers, watermark)"]);
    assert_eq!(summary.unlayered, 0, "every tagged piece is on a layer");
    let roles = |l: Layer| summary.tagged.get(&l).cloned().unwrap_or_default();
    let text = roles(Layer::Text);
    let tables = roles(Layer::Tables);
    assert!(
        text.contains_key("P") && text.contains_key("H1"),
        "{text:?}"
    );
    assert!(
        tables.contains_key("TD") && tables.contains_key("TH"),
        "{tables:?}"
    );
    for role in ["TD", "TH", "Figure"] {
        assert!(
            !text.contains_key(role),
            "{role} on the Text layer: {text:?}"
        );
    }
    assert!(roles(Layer::Charts).contains_key("Figure"));
    assert!(roles(Layer::Images).contains_key("Figure"));
    assert!(!tables.contains_key("Figure"));
    assert!(
        summary
            .artifacts
            .get(&Layer::MasterChrome)
            .copied()
            .unwrap_or(0)
            > 0
    );
    // Still PDF/A-2a + PDF/UA-1 tagged text after the layer pass.
    let blocks = extract_tagged_text(&out.pdf).expect("read back");
    assert!(blocks.iter().any(|b| b.text.contains("প্রতিবেদন")));
}

#[test]
fn layers_can_be_left_out() {
    let document = body(json!([
        {"id": "p1", "content": {"type": "paragraph", "inlines": [{"type": "text", "text": "Plain"}]}}
    ]));
    let theme = Theme::default();
    let charts = ChartSet::default();
    let store = AssetStore::new();
    let input = Input {
        document: &document,
        theme: &theme,
        data: &NoData,
        charts: &charts,
        assets: &store,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    };
    let mut opts = options(Duration::from_secs(120));
    opts.layers.enabled = false;
    let out = render_document(input, &opts).expect("export");
    let summary = read_layers(&out.pdf).expect("read");
    assert!(summary.names.is_empty());
    assert!(out.layers.is_empty());
}

#[test]
fn preview_hides_layers_like_the_pdf_viewer() {
    let (store, names) = assets();
    let data = fixture();
    let charts = charts();
    let theme = Theme::default();
    let document = report(1, &names);
    let input = Input {
        document: &document,
        theme: &theme,
        data: &data,
        charts: &charts,
        assets: &store,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    };
    let full = render_preview(input, Duration::from_secs(300), 1).expect("preview");
    assert!(full.pages[0].contains("<image"), "the cover logo is drawn");
    let hidden = Layer::ALL.into_iter().collect();
    let bare = render_preview_layers(input, Duration::from_secs(300), 1, &hidden).expect("preview");
    assert_eq!(
        bare.page_count, full.page_count,
        "hidden content keeps its space"
    );
    assert!(!bare.pages[0].contains("<image"), "the logo is hidden");
    assert!(bare.pages[0].len() < full.pages[0].len() / 2);
}

#[test]
fn calc_cell_formats_reach_the_markup() {
    let (store, names) = assets();
    let data = fixture();
    let charts = charts();
    let theme = Theme::default();
    let document = report(1, &names);
    let c = compile(Input {
        document: &document,
        theme: &theme,
        data: &data,
        charts: &charts,
        assets: &store,
        preset: ExportPreset::Print,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .unwrap();
    let m = &c.markup;
    // Header fill, a bold filled first row, an italic centred second row.
    assert!(
        m.contains(r##"table.cell(fill: rgb("#FCE7F3"))[#"Item";]"##),
        "{m}"
    );
    assert!(
        m.contains(r##"table.cell(fill: rgb("#DDEBF7"))[#strong[#"Cash 1";]]"##),
        "{m}"
    );
    assert!(
        m.contains(r##"table.cell(align: center)[#emph[#"Loans 2";]]"##),
        "{m}"
    );
    // Plain rows stay plain.
    assert!(m.contains(r##"[#"Deposits 3";]"##), "{m}");
}

/// Phase 4b part 5b: a section with columns keeps its reading order, and a
/// block that spans the columns sits between two runs of columns.
#[test]
fn section_columns_keep_reading_order() {
    let para = |id: &str, t: &str| json!({"id": id, "content": {"type": "paragraph", "inlines": [{"type": "text", "text": t}]}});
    let mut blocks = vec![
        json!({"id": "h1", "content": {"type": "heading", "level": 1, "inlines": [{"type": "text", "text": "Overview"}]}}),
    ];
    for n in 1..=8 {
        blocks.push(para(
            &format!("p{n}"),
            &format!(
                "Column paragraph {n}. Deposits grew while loans held steady through the quarter."
            ),
        ));
    }
    blocks.push(json!({"id": "cb", "content": {"type": "column_break"}}));
    blocks.push(para("p9", "After the column break."));
    blocks.push(json!({"id": "h2", "span": true, "content": {"type": "heading", "level": 2, "inlines": [{"type": "text", "text": "Wide note"}]}}));
    blocks.push(para("p10", "Second run of columns."));
    blocks.push(json!({"id": "ar", "lang": "ar", "content": {"type": "paragraph", "inlines": [{"type": "text", "text": "السيولة قوية"}]}}));
    let document = doc(json!([{
        "id": "s1", "master_page": "report-body", "title": "Body",
        "columns": {"count": 2, "gap_mm": 8},
        "blocks": blocks
    }]));
    let theme = Theme::default();
    let (charts, store) = (ChartSet::default(), AssetStore::new());
    let input = || Input {
        document: &document,
        theme: &theme,
        data: &NoData,
        charts: &charts,
        assets: &store,
        preset: ExportPreset::Print,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    };
    let markup = compile(input()).expect("compiles").markup;
    assert_eq!(markup.matches("#dg-run(\"s1/").count(), 2, "two runs");
    assert!(markup.contains("([], true)"), "the column break");
    let h2 = markup.find("Wide note").unwrap();
    let runs: Vec<_> = markup
        .match_indices("#dg-run(\"s1/")
        .map(|(i, _)| i)
        .collect();
    assert!(
        runs[0] < h2 && h2 < runs[1],
        "the spanning heading sits between the runs"
    );

    let out = render_document(input(), &options(Duration::from_secs(600))).expect("renders");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let text: String = extract_tagged_text(&out.pdf)
        .expect("read back")
        .iter()
        .map(|b| b.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let order = [
        "Overview",
        "Column paragraph 1.",
        "Column paragraph 8.",
        "After the column break.",
        "Wide note",
        "Second run of columns.",
        "السيولة",
    ];
    let mut at = 0;
    for needle in order {
        let found = text[at..]
            .find(needle)
            .unwrap_or_else(|| panic!("{needle:?} out of order in {text}"));
        at += found + needle.len();
    }
}

#[test]
fn column_break_without_columns_is_left_out() {
    let document = doc(json!([{
        "id": "s1", "master_page": "report-body", "title": "Body",
        "blocks": [
            {"id": "p1", "content": {"type": "paragraph", "inlines": [{"type": "text", "text": "One"}]}},
            {"id": "cb", "content": {"type": "column_break"}},
            {"id": "p2", "content": {"type": "paragraph", "inlines": [{"type": "text", "text": "Two"}]}}
        ]
    }]));
    let theme = Theme::default();
    let (charts, store) = (ChartSet::default(), AssetStore::new());
    let markup = compile(Input {
        document: &document,
        theme: &theme,
        data: &NoData,
        charts: &charts,
        assets: &store,
        preset: ExportPreset::Print,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .expect("compiles")
    .markup;
    assert!(
        !markup.contains("#colbreak()"),
        "a one-column page would start a new page"
    );
}

/// Page view part 1: the line between page columns is drawn down each gap,
/// on every page a run of columns covers, and nowhere when it is off. It
/// changes nothing else: same pages, same reading order, still PDF/A + UA.
#[test]
fn column_line_is_drawn_on_every_page_of_the_run() {
    let make = |line: bool| {
        let mut blocks = vec![
            json!({"id": "h1", "content": {"type": "heading", "level": 1, "inlines": [{"type": "text", "text": "Overview"}]}}),
        ];
        for n in 1..=70 {
            blocks.push(json!({"id": format!("p{n}"), "content": {"type": "paragraph", "inlines": [{"type": "text", "text": format!("Column paragraph {n}. Deposits grew while loans held steady through the quarter, and the bank kept its liquidity well above the floor.")}]}}));
        }
        blocks.push(json!({"id": "h2", "span": true, "content": {"type": "heading", "level": 2, "inlines": [{"type": "text", "text": "Wide note"}]}}));
        blocks.push(json!({"id": "last", "content": {"type": "paragraph", "inlines": [{"type": "text", "text": "Second run of columns."}]}}));
        doc(json!([{
            "id": "s1", "master_page": "report-body", "title": "Body",
            "columns": {"count": 3, "gap_mm": 8, "line": line},
            "blocks": blocks
        }]))
    };
    let theme = Theme::default();
    let (charts, store) = (ChartSet::default(), AssetStore::new());
    let (lined, plain) = (make(true), make(false));
    let input = |d| Input {
        document: d,
        theme: &theme,
        data: &NoData,
        charts: &charts,
        assets: &store,
        preset: ExportPreset::Print,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    };
    let markup = compile(input(&lined)).expect("compiles").markup;
    assert_eq!(markup.matches(") <dg-col-start>").count(), 2, "two runs");
    assert_eq!(markup.matches(") <dg-col-end>").count(), 2);
    assert!(
        !compile(input(&plain))
            .unwrap()
            .markup
            .contains("dg-col-rules")
    );

    let colour = docugrid_typeset::compile::COLUMN_RULE_COLOR.to_ascii_lowercase();
    let with = render_preview(input(&lined), Duration::from_secs(600), 20).expect("preview");
    let without = render_preview(input(&plain), Duration::from_secs(600), 20).expect("preview");
    assert!(with.page_count >= 2, "the run must cross a page");
    assert_eq!(with.page_count, without.page_count, "same pages");
    for (i, page) in with.pages.iter().enumerate() {
        // Three columns: two gaps, so at least two lines on each page (the
        // last page also holds the short second run: two more).
        let lines = page.to_ascii_lowercase().matches(&colour).count();
        assert!(lines >= 2, "page {} has {lines} column lines", i + 1);
    }
    for page in &without.pages {
        assert!(!page.to_ascii_lowercase().contains(&colour));
    }

    let out = render_document(input(&lined), &options(Duration::from_secs(600))).expect("renders");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let text: String = extract_tagged_text(&out.pdf)
        .expect("read back")
        .iter()
        .map(|b| b.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let (a, b, c) = (
        text.find("Column paragraph 70.").unwrap(),
        text.find("Wide note").unwrap(),
        text.find("Second run of columns.").unwrap(),
    );
    assert!(a < b && b < c, "{text}");
}

/// Phase 11 part 7: a sparkline is a tagged picture in its line. It stays
/// on the Text layer wherever it stands, and the charts and pictures of the
/// report keep theirs.
#[test]
fn sparklines_stand_in_the_line() {
    let (store, names) = assets();
    let data = fixture();
    let charts = charts();
    let theme = Theme::default();
    let mut document = report(1, &names);
    let line = |id: &str| {
        json!([
            {"type": "text", "text": format!("Capital {id} rose ")},
            {"type": "sparkline", "reference": "Capital[Quarters]", "style": "bars", "color": "#B91C1C"},
            {"type": "text", "text": " over the year."}
        ])
    };
    let extra = body(json!([
        {"id": "sp1", "content": {"type": "heading", "level": 1, "inlines": line("one")}},
        {"id": "sp2", "content": {"type": "paragraph", "inlines": line("two")}},
        {"id": "sp3", "content": {"type": "list", "ordered": false, "items": [{"inlines": line("three")}]}},
        {"id": "sp4", "content": {"type": "table", "table": "Balances", "caption": line("four")}},
        {"id": "sp5", "content": {"type": "paragraph", "inlines": [
            {"type": "text", "text": "A note"}, {"type": "footnote", "inlines": line("five")}
        ]}},
        {"id": "sp6", "content": {"type": "paragraph", "inlines": [
            {"type": "sparkline", "reference": "Capital[Quarters]"}
        ]}}
    ]));
    // First in the report, so a miscount would shift every chart's layer.
    let blocks = extra.sections[0].blocks.clone();
    let last = document.sections.len() - 1;
    document.sections[last].blocks.splice(0..0, blocks);
    let input = Input {
        document: &document,
        theme: &theme,
        data: &data,
        charts: &charts,
        assets: &store,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    };
    let out = render_document(input, &options(Duration::from_secs(300))).expect("export");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let summary = read_layers(&out.pdf).expect("read layers");
    let figures = |l: Layer| {
        let roles = summary.tagged.get(&l).cloned().unwrap_or_default();
        roles.get("Figure").copied().unwrap_or(0)
    };
    assert!(figures(Layer::Text) >= 5, "{:?}", summary.tagged);
    assert!(figures(Layer::Charts) > 0 && figures(Layer::Images) > 0);

    let mut broken = document.clone();
    broken.sections[last].blocks = body(json!([
        {"id": "sp1", "content": {"type": "paragraph", "inlines": [
            {"type": "sparkline", "reference": "Nope[Column]"}
        ]}}
    ]))
    .sections[0]
        .blocks
        .clone();
    match compile(Input {
        document: &broken,
        ..input
    }) {
        Err(CompileError::BrokenReferences(list)) => {
            assert!(
                list.iter().any(|b| b == "sparkline Nope[Column]"),
                "{list:?}"
            );
        }
        other => panic!("{:?}", other.map(|_| ())),
    }
}

#[test]
fn citations_and_the_reference_list_are_typeset() {
    let (store, names) = assets();
    let data = fixture();
    let charts = charts();
    let theme = Theme::default();
    let mut document = report(1, &names);
    let extra = body(json!([
        {"id": "ci1", "content": {"type": "paragraph", "inlines": [
            {"type": "text", "text": "Liquidity held up "},
            {"type": "citation", "source": "bb", "pages": "4"},
            {"type": "text", "text": ", as others found "},
            {"type": "footnote", "inlines": [{"type": "citation", "source": "ra"}]}
        ]}},
        {"id": "ci2", "content": {"type": "bibliography"}}
    ]));
    let last = document.sections.len() - 1;
    document.sections[last]
        .blocks
        .extend(extra.sections[0].blocks.clone());
    document.sources = serde_json::from_value(json!([
        {"id": "bb", "authors": ["Bangladesh Bank"], "title": "Monetary Policy Statement", "year": 2023},
        {"id": "ra", "kind": "article", "authors": ["Rahman, Azam"], "title": "Liquidity in Dhaka",
         "year": 2021, "container": "Journal of Banking", "url": "https://example.org/a"},
        {"id": "unused", "title": "Not cited"}
    ]))
    .unwrap();
    let input = Input {
        document: &document,
        theme: &theme,
        data: &data,
        charts: &charts,
        assets: &store,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    };
    let markup = compile(input).expect("compile").markup;
    assert!(markup.contains("(Bangladesh Bank, 2023, p. 4)"));
    assert!(markup.contains("(Rahman, 2021)"));
    assert!(
        markup.contains("#emph[#\"Journal of Banking.\";]"),
        "the journal is in italics"
    );
    assert!(!markup.contains("Not cited"));
    assert!(
        !markup.contains("#bibliography"),
        "never Typst's own bibliography"
    );
    let out = render_document(input, &options(Duration::from_secs(300))).expect("export");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);

    let mut broken = document.clone();
    broken.sources.remove(0);
    match compile(Input {
        document: &broken,
        ..input
    }) {
        Err(CompileError::BrokenReferences(list)) => {
            assert!(
                list.iter().any(|b| b == "citation of source bb"),
                "{list:?}"
            );
        }
        other => panic!("{:?}", other.map(|_| ())),
    }
}

/// A report with changes of every kind, by two people.
fn changed_report() -> Document {
    let by = |who: &str| json!({"author": who, "at": "2026-12-26T21:30:00+06:00"});
    let (azam, mina) = (by("Azam"), by("Mina & co"));
    let text = |t: &str| json!({"type": "text", "text": t});
    let put_in =
        |t: &str| json!({"type": "text", "text": t, "marks": {"track": {"inserted": azam}}});
    let out = |t: &str| json!({"type": "text", "text": t, "marks": {"track": {"deleted": mina}}});
    let long = "Deposits grew in every quarter of the year. ".repeat(60);
    let v = json!({"schema_version": 1, "title": "Changed", "sections": [
    {"id": "s", "master_page": "report-body", "blocks": [
        {"id": "c", "content": {"type": "contents"}},
        {"id": "h1", "track": {"inserted": azam}, "content": {"type": "heading", "level": 1, "inlines": [put_in("Results")]}},
        {"id": "p1", "content": {"type": "paragraph", "inlines": [
            text("Net income "), out("fell"), put_in("rose"), text(" in 2026. "), text(&long)]}},
        {"id": "p2", "track": {"deleted": mina}, "content": {"type": "paragraph", "inlines": [out("All of this goes.")]}},
        {"id": "p3", "content": {"type": "paragraph", "inlines": [text("Untouched.")]}},
        {"id": "t1", "track": {"deleted": mina}, "content": {"type": "table", "table": "Looks", "caption": [text("Old ratios")]}},
        {"id": "l1", "content": {"type": "list", "ordered": true, "items": [
            {"inlines": [text("One")]}, {"inlines": [put_in("Two")], "track": {"inserted": azam}}]}},
        {"id": "p4", "track": {"formatted": {"author": "Azam", "at": "soon", "was": {"as": {"type": "paragraph"}}}},
         "content": {"type": "paragraph", "align": "center", "inlines": [text("Centred now.")]}},
        {"id": "p5", "content": {"type": "paragraph", "style": "callout", "inlines": [text("A callout "), put_in("with more"), text(&long)]}},
        {"id": "b1", "track": {"inserted": azam}, "content": {"type": "page_break"}},
        {"id": "e1", "track": {"inserted": azam}, "content": {"type": "equation", "latex": "a = b"}},
        {"id": "p6", "content": {"type": "paragraph", "inlines": [text("The end.")]}}
    ]},
    {"id": "s2", "master_page": "report-body", "columns": {"count": 2, "gap_mm": 8}, "blocks": [
        {"id": "q1", "content": {"type": "paragraph", "inlines": [put_in("Column one. "), text(&long)]}},
        {"id": "q2", "content": {"type": "paragraph", "inlines": [text(&long), out("Column two.")]}}
    ]}]});
    Document::from_json(v.to_string().as_bytes()).unwrap()
}

#[test]
fn a_pdf_can_show_the_tracked_changes() {
    let changed = changed_report();
    let accepted = changed.accepted();
    let theme = Theme::default();
    let (store, _) = assets();
    let (data, charts) = (fixture(), charts());
    let input = |document| Input {
        document,
        theme: &theme,
        data: &data,
        charts: &charts,
        assets: &store,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    };
    let options = options(Duration::from_secs(300));
    let shown = render_document(input(&changed), &options).expect("a PDF with the changes");
    let last = render_document(input(&accepted), &options).expect("the final PDF");
    if let Ok(dir) = std::env::var("LOOK_DIR") {
        std::fs::write(format!("{dir}/changes.pdf"), &shown.pdf).unwrap();
        std::fs::write(format!("{dir}/final.pdf"), &last.pdf).unwrap();
    }
    let markup = compile(input(&changed)).unwrap().markup;
    // Every block with a change but the break has its two marks.
    assert_eq!(markup.matches("<dg-cb>\n").count(), 10, "{markup}");
    assert!(markup.contains("Page break put in"));
    assert!(markup.contains(r#"("Mina & co", "#));
    assert_eq!(markup.matches("[¶]").count(), 3);
    let text = |pdf: &[u8]| format!("{:?}", extract_tagged_text(pdf).unwrap());
    assert!(text(&shown.pdf).contains("All of this goes."));
    for gone in ["All of this goes.", "¶", "Old ratios"] {
        assert!(!text(&last.pdf).contains(gone), "{gone}");
    }
    let markup = compile(input(&accepted)).unwrap().markup;
    assert!(!markup.contains("dg-changes") && !markup.contains("dg-cb"));
}
