//! The Word copy of the multilingual test report: a valid package whose
//! parts parse, with the report's text, tables, charts, pictures,
//! equations, footnotes and page setup in it.
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../../docugrid-typeset/tests/support/report.rs"]
mod report;

use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use docugrid_docx::{DocxError, export};
use docugrid_typeset::{ExportPreset, Input, NoData, Theme};
use report::{assets, charts, fixture, report};

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

fn unzip(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("a ZIP");
    let mut out = BTreeMap::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).unwrap();
        out.insert(f.name().unwrap().into_owned(), buf);
    }
    out
}

/// One table, moved in as a compact pivot table is.
struct Compact;

impl docugrid_typeset::DocumentData for Compact {
    fn pill(&self, _: &str) -> Option<String> {
        None
    }
    fn series(&self, _: &str) -> Option<Vec<f64>> {
        None
    }
    fn table(&self, _: &str) -> Option<docugrid_typeset::TableData> {
        let style = docugrid_typeset::CellStyle {
            indent: 1,
            ..Default::default()
        };
        Some(docugrid_typeset::TableData {
            columns: vec![docugrid_typeset::TableColumn {
                header: "Region / Branch".into(),
                align: docugrid_typeset::ColumnAlign::Start,
            }],
            rows: vec![vec!["East".into()], vec!["Gulshan".into()]],
            styles: vec![vec![Default::default()], vec![style]],
            places: Some(vec![vec![Some((1, 0))], vec![None]]),
            ..Default::default()
        })
    }
}

#[test]
fn a_cell_is_moved_in_on_paper_and_in_word() {
    let document = serde_json::from_value(serde_json::json!({
        "schema_version": 1, "title": "T",
        "sections": [{"id": "s", "master_page": "report-body", "blocks": [
            {"id": "t1", "content": {"type": "table", "table": "P"}}
        ]}],
    }))
    .unwrap();
    let (store, _) = assets();
    let (theme, charts) = (Theme::default(), docugrid_charts::ChartSet::default());
    let input = Input {
        document: &document,
        theme: &theme,
        data: &Compact,
        charts: &charts,
        assets: &store,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    };
    let parts = unzip(&export(input).unwrap().bytes);
    let word = String::from_utf8(parts["word/document.xml"].clone()).unwrap();
    assert_eq!(word.matches("<w:ind w:left=\"227\"/>").count(), 1, "{word}");
}

#[test]
fn report_becomes_a_word_file() {
    let (store, names) = assets();
    let data = fixture();
    let charts = charts();
    let theme = Theme::default();
    let document = report(2, &names);
    let out = export(Input {
        document: &document,
        theme: &theme,
        data: &data,
        charts: &charts,
        assets: &store,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .expect("exports");
    if let Ok(dir) = std::env::var("DOCUGRID_DOCX_OUT") {
        std::fs::write(std::path::Path::new(&dir).join("report.docx"), &out.bytes).unwrap();
    }
    let files = unzip(&out.bytes);
    for part in [
        "[Content_Types].xml",
        "_rels/.rels",
        "word/document.xml",
        "word/_rels/document.xml.rels",
        "word/styles.xml",
        "word/numbering.xml",
        "word/footnotes.xml",
        "word/settings.xml",
        "docProps/core.xml",
    ] {
        assert!(files.contains_key(part), "missing {part}");
    }
    // Every XML part is well-formed.
    for (name, bytes) in &files {
        if name.ends_with(".xml") || name.ends_with(".rels") {
            let text = std::str::from_utf8(bytes).unwrap();
            roxmltree::Document::parse(text).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }
    let doc = std::str::from_utf8(&files["word/document.xml"]).unwrap();
    for needle in [
        "Balance sheet summary",
        "ব্যাংকের তারল্য অবস্থান",
        "السيولة",
        "148.2%",
        "<w:pStyle w:val=\"Heading1\"/>",
        "<w:tblHeader/>",
        "<m:oMath>",
        "<m:f>",
        "<w:footnoteReference",
        "asvg:svgBlip",
        "SEQ Table",
        "TOC \\o",
        "<w:pgSz",
        "w:orient=\"landscape\"",
        "<w:hyperlink w:anchor=\"dg",
        "<w:bidi/>",
    ] {
        assert!(doc.contains(needle), "document.xml lacks {needle}");
    }
    // Every picture the document points at is in the package.
    let rels = std::str::from_utf8(&files["word/_rels/document.xml.rels"]).unwrap();
    let rels = roxmltree::Document::parse(rels).unwrap();
    let mut images = 0;
    for r in rels
        .descendants()
        .filter(|n| n.has_tag_name("Relationship"))
    {
        let target = r.attribute("Target").unwrap();
        if r.attribute("TargetMode") == Some("External") {
            assert!(target.starts_with("https://") || target.starts_with("mailto:"));
            continue;
        }
        assert!(files.contains_key(&format!("word/{target}")), "{target}");
        if target.starts_with("media/") {
            images += 1;
        }
        let id = r.attribute("Id").unwrap();
        if ["rId1", "rId2", "rId3", "rId4", "rId5"].contains(&id) {
            continue; // styles, numbering, footnotes, settings, endnotes
        }
        assert!(doc.contains(&format!("\"{id}\"")), "{id} is never used");
    }
    assert!(images >= 4, "{images} media files");
    let footnotes = std::str::from_utf8(&files["word/footnotes.xml"]).unwrap();
    assert!(footnotes.contains("Bangladesh Bank guidelines"));
    // The test report has a watermark-free theme and only equations the
    // converter knows, so nothing should need a look except the lists.
    for w in &out.warnings {
        assert!(w.contains("Update Field"), "unexpected warning: {w}");
    }
}

#[test]
fn broken_references_stop_the_export() {
    let (store, names) = assets();
    let charts = charts();
    let theme = Theme::default();
    let document = report(1, &names);
    let err = export(Input {
        document: &document,
        theme: &theme,
        data: &NoData,
        charts: &charts,
        assets: &store,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .unwrap_err();
    let DocxError::Broken(list) = err else {
        panic!("{err}");
    };
    assert!(list.iter().any(|p| p.starts_with("data pill")), "{list:?}");
}

#[test]
fn sparklines_are_pictures_in_the_line() {
    let doc = serde_json::json!({"schema_version": 1, "title": "Test", "sections": [
        {"id": "s1", "master_page": "report-body", "blocks": [
            {"id": "b1", "content": {"type": "paragraph", "inlines": [
                {"type": "text", "text": "Capital "},
                {"type": "sparkline", "reference": "Capital[Quarters]"},
                {"type": "text", "text": " and again "},
                {"type": "sparkline", "reference": "Capital[Quarters]"}
            ]}}
        ]}
    ]});
    let document = docugrid_ast::Document::from_json(&serde_json::to_vec(&doc).unwrap()).unwrap();
    let (store, _) = assets();
    let out = export(Input {
        document: &document,
        theme: &Theme::default(),
        data: &fixture(),
        charts: &charts(),
        assets: &store,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .expect("export");
    let parts = unzip(&out.bytes);
    let xml = String::from_utf8(parts["word/document.xml"].clone()).unwrap();
    assert_eq!(xml.matches("<wp:inline").count(), 2);
    assert!(xml.contains("descr=\"Sparkline of Capital[Quarters]: 6 values"));
    let svgs = parts.keys().filter(|k| k.ends_with(".svg")).count();
    assert_eq!(svgs, 1, "one file for both");
}

/// Text goes around a picture in one of Word's frames, with its caption; in
/// columns, or beside one too wide, it doesn't.
#[test]
fn text_wraps_around_a_picture_in_word() {
    let (store, names) = assets();
    let picture = |id: &str, width: u8| {
        serde_json::json!({"id": id, "content": {"type": "image", "asset": names[0], "alt": "Logo",
            "width": width, "place": "right", "wrap": true, "caption": [{"type": "text", "text": id}]}})
    };
    let doc = serde_json::json!({"schema_version": 1, "title": "Test", "sections": [
        {"id": "s1", "master_page": "report-body", "blocks": [picture("small", 40), picture("wide", 95)]},
        {"id": "s2", "master_page": "report-body", "columns": {"count": 2, "gap_mm": 8},
         "blocks": [picture("column", 40)]}
    ]});
    let document = docugrid_ast::Document::from_json(&serde_json::to_vec(&doc).unwrap()).unwrap();
    let out = export(Input {
        document: &document,
        theme: &Theme::default(),
        data: &fixture(),
        charts: &charts(),
        assets: &store,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .expect("export");
    let parts = unzip(&out.bytes);
    let xml = String::from_utf8(parts["word/document.xml"].clone()).unwrap();
    let frames: Vec<&str> = xml
        .split("<w:framePr ")
        .skip(1)
        .map(|f| &f[..f.find("/>").unwrap()])
        .collect();
    assert_eq!(frames.len(), 2, "the picture and its caption: {frames:?}");
    assert_eq!(frames[0], frames[1], "in one frame");
    assert!(frames[0].contains("w:wrap=\"around\"") && frames[0].contains("w:xAlign=\"right\""));
}

/// A picture turned by a quarter goes to Word turned, and the rest of its
/// turn, its border and the room they take are Word's own.
#[test]
fn turned_and_bordered_pictures_in_word() {
    let (store, names) = assets();
    let picture = |id: &str, rotate: u16, border: serde_json::Value| {
        let mut v = serde_json::json!({"id": id, "content": {"type": "image", "asset": names[0],
            "alt": "Logo", "width": 50, "rotate": rotate}});
        if !border.is_null() {
            v["content"]["border"] = border;
        }
        v
    };
    let line = serde_json::json!({"color": "#123456", "width": 10});
    let doc = serde_json::json!({"schema_version": 1, "title": "Test", "sections": [
        {"id": "s1", "master_page": "report-body", "blocks": [
            picture("quarter", 90, serde_json::Value::Null), picture("askew", 100, line)]}
    ]});
    let document = docugrid_ast::Document::from_json(&serde_json::to_vec(&doc).unwrap()).unwrap();
    let out = export(Input {
        document: &document,
        theme: &Theme::default(),
        data: &fixture(),
        charts: &charts(),
        assets: &store,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .expect("export");
    let parts = unzip(&out.bytes);
    let xml = String::from_utf8(parts["word/document.xml"].clone()).unwrap();
    let drawings: Vec<&str> = xml.split("<wp:inline").skip(1).collect();
    let number = |xml: &str, key: &str| -> f64 {
        let rest = &xml[xml.find(key).unwrap() + key.len()..];
        rest[..rest.find('"').unwrap()].parse().unwrap()
    };
    let [quarter, askew] = drawings[..] else {
        panic!("{}", drawings.len())
    };
    // Twice as high as wide.
    let ratio = number(quarter, " cy=\"") / number(quarter, " cx=\"");
    assert!((ratio - 2.0).abs() < 0.05, "{ratio}");
    assert!(!quarter.contains(" rot=") && !quarter.contains("effectExtent"));
    assert!(askew.contains("<a:xfrm rot=\"600000\">") && askew.contains("<a:ln w=\"36000\">"));
    assert!(askew.contains("<a:srgbClr val=\"123456\"/>"));
    assert!(number(askew, "effectExtent l=\"") > 36_000.0);
}

/// Sidebars, pull quotes and key figures are text boxes, anchored in the
/// paragraph they stand beside.
#[test]
fn sidebars_are_words_text_boxes() {
    let para = |id: &str, sidebar: serde_json::Value, inlines: serde_json::Value| {
        let mut v =
            serde_json::json!({"id": id, "content": {"type": "paragraph", "inlines": inlines}});
        if !sidebar.is_null() {
            v["sidebar"] = sidebar;
        }
        v
    };
    let text = |t: &str| serde_json::json!([{"type": "text", "text": t}]);
    let none = serde_json::Value::Null;
    let sidebar = serde_json::json!({"width": 600, "fill": "#EEF3F8", "inset": 40});
    let figure = serde_json::json!({"side": "left", "width": 500, "text": "key_figure", "line": {"color": "#123456", "width": 5}});
    let note = serde_json::json!([
        {"type": "text", "text": "In the box"},
        {"type": "footnote", "inlines": [{"type": "text", "text": "as noted"}]}
    ]);
    let doc = serde_json::json!({"schema_version": 1, "title": "Test", "sections": [
        {"id": "s1", "master_page": "report-body", "blocks": [
            para("p1", none.clone(), text("Beside it.")),
            para("b1", sidebar.clone(), text("First.")),
            para("b2", sidebar.clone(), note),
            para("p2", none.clone(), text("After it.")),
            para("k1", figure.clone(), text("42%")),
            para("k2", figure, text("of deposits")),
        ]},
        {"id": "s2", "master_page": "report-body", "columns": {"count": 2, "gap_mm": 8},
         "blocks": [para("c1", none, text("Column.")), para("c2", sidebar, text("In a column."))]}
    ]});
    let document = docugrid_ast::Document::from_json(&serde_json::to_vec(&doc).unwrap()).unwrap();
    let theme = Theme::default();
    let out = export(Input {
        document: &document,
        theme: &theme,
        data: &fixture(),
        charts: &charts(),
        assets: &assets().0,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .expect("export");
    if let Ok(dir) = std::env::var("DOCX_OUT") {
        std::fs::write(format!("{dir}/sidebars.docx"), &out.bytes).unwrap();
    }
    let xml = String::from_utf8(unzip(&out.bytes)["word/document.xml"].clone()).unwrap();
    let boxes: Vec<&str> = xml
        .split("<wp:anchor ")
        .skip(1)
        .map(|b| &b[..b.find("</wp:anchor>").unwrap()])
        .collect();
    assert_eq!(boxes.len(), 3);

    // In the paragraph beside it, after its text.
    let (beside, first) = (xml.find("Beside it.").unwrap(), xml.find("First.").unwrap());
    assert!(beside < first && !xml[beside..first].contains("</w:p>"));
    assert!(first < xml.find("After it.").unwrap());
    assert!(boxes[0].contains("<wp:align>right</wp:align>") && boxes[0].contains("<wp:wrapSquare"));
    assert!(boxes[0].contains("<a:srgbClr val=\"EEF3F8\"/>") && boxes[0].contains("In the box"));
    // Word has no notes in a text box.
    assert!(boxes[0].contains("as noted") && !boxes[0].contains("footnoteReference"));
    assert!(out.warnings.iter().any(|w| w.contains("sidebar")));

    // The figure is large and bold, what it is as usual; lines above and below.
    let size = (theme.typography.body_size_pt * 2.4 * 2.0).round();
    let (figure, what) = boxes[1].split_once("42%").unwrap();
    assert!(figure.contains(&format!("<w:sz w:val=\"{size}\"/>")) && figure.contains("<w:b/>"));
    assert!(!what.contains("<w:sz ") && what.contains("of deposits"));
    assert!(figure.contains("<w:top ") && what.contains("<w:bottom "));
    assert!(boxes[1].contains("<wp:align>left</wp:align>"));

    assert!(boxes[2].contains("<wp:wrapTopAndBottom/>") && boxes[2].contains("In a column."));
}

#[test]
fn first_and_even_pages_a_date_a_logo_and_a_picture_at_the_left() {
    use docugrid_typeset::theme::{DateStyle, Running, RunningPair, RunningPart};
    let (store, names) = assets();
    let para = |id: &str| {
        serde_json::json!({"id": id, "content": {"type": "paragraph",
            "inlines": [{"type": "text", "text": "Body"}]}})
    };
    let doc = serde_json::json!({"schema_version": 1, "title": "Test", "sections": [
        {"id": "s1", "master_page": "report-body", "blocks": [para("b1"),
            {"id": "pic", "content": {"type": "image", "asset": names[0], "alt": "Logo",
                "width": 30, "place": "left"}}]},
        {"id": "s2", "master_page": "cover", "blocks": [para("b2")]}
    ]});
    let document = docugrid_ast::Document::from_json(&serde_json::to_vec(&doc).unwrap()).unwrap();
    let mut theme = Theme::default();
    let page = theme.master_pages.get_mut("report-body").unwrap();
    page.mirror_margins = true;
    page.header.end = vec![RunningPart::Date {
        style: DateStyle::Iso,
    }];
    let logo = || Running {
        start: vec![RunningPart::Picture {
            asset: serde_json::from_value(serde_json::json!(names[0])).unwrap(),
            height_mm: 15,
        }],
        ..Running::default()
    };
    page.first_page = Some(RunningPair {
        header: logo(),
        footer: Running::default(),
    });
    page.even_pages = Some(RunningPair {
        header: logo(),
        footer: page.footer.clone(),
    });
    let out = export(Input {
        document: &document,
        theme: &theme,
        data: &fixture(),
        charts: &charts(),
        assets: &store,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .expect("export");
    let files = unzip(&out.bytes);
    let text = |name: &str| String::from_utf8(files[name].clone()).unwrap();
    let settings = text("word/settings.xml");
    assert!(settings.contains("<w:mirrorMargins/>"), "{settings}");
    assert!(settings.contains("<w:evenAndOddHeaders/>"));

    let body = text("word/document.xml");
    let first = &body[..body.find("</w:sectPr>").unwrap()];
    for kind in ["default", "even", "first"] {
        assert!(
            first.contains(&format!("<w:headerReference w:type=\"{kind}\"")),
            "{first}"
        );
    }
    assert!(first.ends_with("<w:titlePg/>"), "{first}");
    assert!(first.contains("<w:jc w:val=\"left\"/>"));
    // The cover has none: Word would show the section before's, so it gets
    // empty ones, but no first page of its own.
    let cover = &body[body.find("</w:sectPr>").unwrap() + 11..];
    assert_eq!(cover.matches("<w:headerReference").count(), 2, "{cover}");
    assert!(!cover.contains("titlePg"));

    // The logo is one file, which each header names in its own relations.
    let headers: Vec<&String> = files
        .keys()
        .filter(|n| n.starts_with("word/header"))
        .collect();
    let with_logo: Vec<_> = headers
        .iter()
        .filter(|n| text(n).contains("<w:drawing>"))
        .collect();
    assert_eq!(with_logo.len(), 2);
    let target = |n: &str| {
        let rels = text(
            &n.replace("word/", "word/_rels/")
                .replace(".xml", ".xml.rels"),
        );
        let from = rels.find("Target=\"").unwrap() + 8;
        rels[from..from + rels[from..].find('"').unwrap()].to_owned()
    };
    assert_eq!(target(with_logo[0]), target(with_logo[1]));
    assert!(files.contains_key(&format!("word/{}", target(with_logo[0]))));
    assert!(
        headers
            .iter()
            .any(|n| text(n).contains("DATE \\@ \"yyyy-MM-dd\""))
    );
}

#[test]
fn a_custom_page_with_a_binding_margin() {
    use docugrid_typeset::theme::{Binding, BindingSide, Margins, Paper};
    let doc = serde_json::json!({"schema_version": 1, "title": "Test", "sections": [
        {"id": "s1", "master_page": "report-body", "blocks": [
            {"id": "b1", "content": {"type": "paragraph", "inlines": [{"type": "text", "text": "Body"}]}}
        ]}
    ]});
    let document = docugrid_ast::Document::from_json(&serde_json::to_vec(&doc).unwrap()).unwrap();
    let (store, _) = assets();
    let page_with = |side: BindingSide| {
        let mut theme = Theme::default();
        let page = theme.master_pages.get_mut("report-body").unwrap();
        page.paper = Paper::Custom {
            width_mm: 176.0,
            height_mm: 250.0,
        };
        page.margins = Margins {
            top: 20.0,
            bottom: 20.0,
            left: 15.0,
            right: 15.0,
        };
        page.binding = Binding {
            width_mm: 10.0,
            side,
        };
        theme.validate().unwrap();
        let out = export(Input {
            document: &document,
            theme: &theme,
            data: &fixture(),
            charts: &charts(),
            assets: &store,
            preset: ExportPreset::Digital,
            fonts: docugrid_typeset::pcfonts::DocFonts::none(),
        })
        .expect("export");
        String::from_utf8(unzip(&out.bytes)["word/document.xml"].clone()).unwrap()
    };
    let left = page_with(BindingSide::Left);
    assert!(
        left.contains("<w:pgSz w:w=\"9978\" w:h=\"14173\"/>"),
        "{left}"
    );
    assert!(left.contains("w:left=\"850\"") && left.contains("w:gutter=\"567\""));
    assert!(!left.contains("rtlGutter"));
    let right = page_with(BindingSide::Right);
    assert!(right.contains("w:gutter=\"567\"") && right.contains("<w:rtlGutter/></w:sectPr>"));
    // At the top it is part of the margin.
    let top = page_with(BindingSide::Top);
    assert!(top.contains("w:top=\"1701\"") && top.contains("w:gutter=\"0\""));
}

#[test]
fn citations_and_the_reference_list_are_text() {
    let doc = serde_json::json!({"schema_version": 1, "title": "Test", "citation_style": "numbered",
        "sources": [
            {"id": "bb", "kind": "book", "authors": ["Bangladesh Bank"], "title": "Annual Report", "year": 2023}
        ],
        "sections": [
        {"id": "s1", "master_page": "report-body", "blocks": [
            {"id": "b1", "content": {"type": "paragraph", "inlines": [
                {"type": "text", "text": "As reported "},
                {"type": "citation", "source": "bb", "pages": "12-14"}
            ]}},
            {"id": "b2", "content": {"type": "bibliography"}}
        ]}
    ]});
    let document = docugrid_ast::Document::from_json(&serde_json::to_vec(&doc).unwrap()).unwrap();
    let (store, _) = assets();
    let out = export(Input {
        document: &document,
        theme: &Theme::default(),
        data: &fixture(),
        charts: &charts(),
        assets: &store,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .expect("export");
    let xml = String::from_utf8(unzip(&out.bytes)["word/document.xml"].clone()).unwrap();
    assert!(xml.contains(">[1, pp. 12-14]</w:t>"));
    assert!(xml.contains("<w:ind w:left=\"567\" w:hanging=\"567\"/>"));
    assert!(xml.contains("<w:i/>"), "the book's title is in italics");
    assert!(xml.contains(">, 2023.</w:t>"));
}

#[test]
fn the_index_is_words_own() {
    let doc = serde_json::json!({"schema_version": 1, "title": "Test", "sections": [
        {"id": "s1", "master_page": "report-body", "blocks": [
            {"id": "b1", "content": {"type": "paragraph", "inlines": [
                {"type": "text", "text": "The "},
                {"type": "text", "text": "LCR", "marks": {"index": {"term": "Ratios: \"A&B\"", "sub": "LCR"}}},
                {"type": "text", "text": " rose", "marks": {"bold": true, "index": {"term": "Ratios: \"A&B\"", "sub": "LCR"}}}
            ]}},
            {"id": "b2", "content": {"type": "index"}}
        ]}
    ]});
    let document = docugrid_ast::Document::from_json(&serde_json::to_vec(&doc).unwrap()).unwrap();
    let (store, _) = assets();
    let out = export(Input {
        document: &document,
        theme: &Theme::default(),
        data: &fixture(),
        charts: &charts(),
        assets: &store,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .expect("export");
    let xml = String::from_utf8(unzip(&out.bytes)["word/document.xml"].clone()).unwrap();
    let mark = r#" XE "Ratios\: \&quot;A&amp;B\&quot;:LCR" "#;
    assert_eq!(xml.matches(mark).count(), 1, "marked once: {xml}");
    assert!(
        xml.contains(r#"w:dirty="true"/></w:r><w:r><w:instrText xml:space="preserve"> INDEX "#)
    );
    assert!(
        out.warnings.iter().any(|w| w.contains("the index")),
        "{:?}",
        out.warnings
    );
}

#[test]
fn spacing_and_indents_are_words_own() {
    let text = |t: &str| serde_json::json!([{"type": "text", "text": t}]);
    let doc = serde_json::json!({"schema_version": 1, "title": "Test", "sections": [
        {"id": "s1", "master_page": "report-body", "blocks": [
            {"id": "p1", "content": {"type": "paragraph", "inlines": text("Plain")}},
            {"id": "p2", "format": {"space_before_pt": 12, "space_after_pt": 0, "line_percent": 150,
                "indent_start_tenths_mm": 100, "indent_end_tenths_mm": 50, "first_line_tenths_mm": 100},
             "content": {"type": "paragraph", "align": "justify", "inlines": text("First")}},
            {"id": "p3", "dir": "rtl", "format": {"first_line_tenths_mm": -100},
             "content": {"type": "paragraph", "style": "quote", "inlines": text("Hanging")}},
            {"id": "l1", "format": {"space_before_pt": 6, "space_after_pt": 18, "indent_start_tenths_mm": 100},
             "content": {"type": "list", "ordered": false, "items": [
                {"inlines": text("One"), "children": [{"inlines": text("Under")}]},
                {"inlines": text("Two"), "children": [{"inlines": text("Last")}]}]}}
        ]}
    ]});
    let document = docugrid_ast::Document::from_json(&serde_json::to_vec(&doc).unwrap()).unwrap();
    let out = export(Input {
        document: &document,
        theme: &Theme::default(),
        data: &NoData,
        charts: &charts(),
        assets: &assets().0,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .expect("export");
    // To look at: LOOK_DIR=/tmp/look cargo test ...
    if let Ok(dir) = std::env::var("LOOK_DIR") {
        std::fs::write(format!("{dir}/spacing.docx"), &out.bytes).unwrap();
    }
    let files = unzip(&out.bytes);
    let part = |name: &str| String::from_utf8(files[name].clone()).unwrap();
    let xml = part("word/document.xml");
    // The properties of the paragraph with `text`.
    let props = |text: &str| {
        let end = xml.find(&format!(">{text}</w:t>")).expect("the text");
        let start = xml[..end].rfind("<w:p>").unwrap();
        let p = &xml[start..end];
        p[..p.find("</w:pPr>").unwrap_or(0)].to_owned()
    };
    assert_eq!(props("Plain"), "");
    assert_eq!(
        props("First"),
        "<w:p><w:pPr><w:spacing w:before=\"240\" w:after=\"0\" w:line=\"361\" w:lineRule=\"auto\"/><w:ind w:left=\"567\" w:right=\"283\" w:firstLine=\"567\"/><w:jc w:val=\"both\"/>"
    );
    // The quote's own indent stays, and Word counts the hanging one in.
    assert_eq!(
        props("Hanging"),
        "<w:p><w:pPr><w:pStyle w:val=\"Quote\"/><w:bidi/><w:ind w:left=\"1134\" w:right=\"567\" w:hanging=\"567\"/>"
    );
    // The space goes around the list, not between its items.
    assert!(props("One").ends_with(
        "<w:spacing w:before=\"120\"/><w:ind w:left=\"927\" w:right=\"0\" w:hanging=\"360\"/>"
    ));
    assert!(props("Under").ends_with("<w:ind w:left=\"1287\" w:right=\"0\" w:hanging=\"360\"/>"));
    assert!(!props("Under").contains("w:spacing") && !props("Two").contains("w:spacing"));
    assert!(props("Last").contains("<w:spacing w:after=\"360\"/>"));
    // The report's own line spacing is single, as in the PDF.
    assert!(part("word/styles.xml").contains("w:after=\"120\" w:line=\"240\""));
}

#[test]
fn tab_stops_and_page_flow_are_words_own() {
    let text = |t: &str| serde_json::json!([{"type": "text", "text": t}]);
    let doc = serde_json::json!({"schema_version": 1, "title": "Test", "sections": [
        {"id": "s1", "master_page": "report-body", "blocks": [
            {"id": "p1", "format": {"tabs": [{"at_tenths_mm": 400},
                {"at_tenths_mm": 1200, "align": "end", "leader": "dots"},
                {"at_tenths_mm": 1500, "align": "decimal"}],
                "keep_with_next": true, "page_break_before": true, "allow_lone_lines": true},
             "content": {"type": "paragraph", "inlines": text("Name\tLeft\tRight")}},
            {"id": "l1", "format": {"keep_together": true},
             "content": {"type": "list", "ordered": false, "items": [
                {"inlines": text("One")}, {"inlines": text("Two")}]}}
        ]}
    ]});
    let document = docugrid_ast::Document::from_json(&serde_json::to_vec(&doc).unwrap()).unwrap();
    let out = export(Input {
        document: &document,
        theme: &Theme::default(),
        data: &NoData,
        charts: &charts(),
        assets: &assets().0,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .expect("export");
    if let Ok(dir) = std::env::var("LOOK_DIR") {
        std::fs::write(format!("{dir}/tabs.docx"), &out.bytes).unwrap();
    }
    let files = unzip(&out.bytes);
    let xml = String::from_utf8(files["word/document.xml"].clone()).unwrap();
    assert!(xml.contains(
        "<w:pPr><w:keepNext/><w:pageBreakBefore/><w:widowControl w:val=\"0\"/><w:tabs><w:tab w:val=\"left\" w:pos=\"2268\"/><w:tab w:val=\"right\" w:leader=\"dot\" w:pos=\"6803\"/><w:tab w:val=\"decimal\" w:pos=\"8504\"/></w:tabs></w:pPr>"
    ), "{xml}");
    assert!(xml.contains("<w:t xml:space=\"preserve\">Name</w:t><w:tab/><w:t xml:space=\"preserve\">Left</w:t><w:tab/>"));
    // A list kept together: each item with the next, all its lines too.
    let one = xml.find(">One<").unwrap();
    let two = xml.find(">Two<").unwrap();
    assert!(
        xml[..one]
            .rfind("<w:p>")
            .map(|p| &xml[p..one])
            .unwrap()
            .contains("<w:keepNext/><w:keepLines/>")
    );
    let last = &xml[xml[..two].rfind("<w:p>").unwrap()..two];
    assert!(
        !last.contains("keepNext") && last.contains("<w:keepLines/>"),
        "{last}"
    );
    let styles = String::from_utf8(files["word/styles.xml"].clone()).unwrap();
    assert!(styles.contains("<w:pPr><w:widowControl/><w:spacing"));
}

#[test]
fn text_is_escaped() {
    assert_eq!(
        docugrid_docx::esc("a<b & \"c\"\u{1}"),
        "a&lt;b &amp; &quot;c&quot;"
    );
}

/// Phase 4b part 5b: a section with columns becomes Word sections with
/// `w:cols`, joined by continuous breaks around a spanning block.
#[test]
fn section_columns_become_word_columns() {
    let v = serde_json::json!({"schema_version": 1, "title": "Cols", "comments": [], "sections": [{
    "id": "s1", "master_page": "report-body", "columns": {"count": 3, "gap_mm": 10},
    "blocks": [
        {"id": "a", "content": {"type": "paragraph", "inlines": [{"type": "text", "text": "In columns"}]}},
        {"id": "b", "content": {"type": "column_break"}},
        {"id": "c", "content": {"type": "heading", "level": 1, "inlines": [{"type": "text", "text": "Wide"}]}},
        {"id": "d", "content": {"type": "paragraph", "inlines": [{"type": "text", "text": "Columns again"}]}}
    ]}]});
    let document = docugrid_ast::Document::from_json(&serde_json::to_vec(&v).unwrap()).unwrap();
    let theme = Theme::default();
    let (store, charts) = (
        docugrid_media::AssetStore::new(),
        docugrid_charts::ChartSet::default(),
    );
    let out = export(Input {
        document: &document,
        theme: &theme,
        data: &NoData,
        charts: &charts,
        assets: &store,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .expect("exports");
    let files = unzip(&out.bytes);
    let xml = String::from_utf8(files["word/document.xml"].clone()).unwrap();
    assert_eq!(
        xml.matches("<w:cols w:num=\"3\" w:space=\"567\"/>").count(),
        2,
        "{xml}"
    );
    assert_eq!(xml.matches("w:val=\"continuous\"").count(), 2);
    assert_eq!(xml.matches("w:val=\"nextPage\"").count(), 1);
    assert!(xml.contains("<w:br w:type=\"column\"/>"));
    let (a, c, d) = (
        xml.find("In columns").unwrap(),
        xml.find("Wide").unwrap(),
        xml.find("Columns again").unwrap(),
    );
    assert!(a < c && c < d);
    assert!(!xml.contains("w:sep"));
}

/// Page view part 1: the line between columns becomes Word's `w:sep`.
#[test]
fn column_line_becomes_word_separator() {
    let v = serde_json::json!({"schema_version": 1, "title": "Cols", "comments": [], "sections": [{
    "id": "s1", "master_page": "report-body", "columns": {"count": 2, "gap_mm": 10, "line": true},
    "blocks": [
        {"id": "a", "content": {"type": "paragraph", "inlines": [{"type": "text", "text": "In columns"}]}}
    ]}]});
    let document = docugrid_ast::Document::from_json(&serde_json::to_vec(&v).unwrap()).unwrap();
    let theme = Theme::default();
    let (store, charts) = (
        docugrid_media::AssetStore::new(),
        docugrid_charts::ChartSet::default(),
    );
    let out = export(Input {
        document: &document,
        theme: &theme,
        data: &NoData,
        charts: &charts,
        assets: &store,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .expect("exports");
    let files = unzip(&out.bytes);
    let xml = String::from_utf8(files["word/document.xml"].clone()).unwrap();
    assert!(
        xml.contains("<w:cols w:num=\"2\" w:space=\"567\" w:sep=\"1\"/>"),
        "{xml}"
    );
}

#[test]
fn the_watermark_background_and_border_are_in_the_word_copy() {
    use docugrid_typeset::theme::{
        BackgroundPicture, Band, Edge, PageBorder, Watermark, WatermarkPicture,
    };
    let paragraph = |id: &str| {
        serde_json::json!({"id": id, "content": {"type": "paragraph",
            "inlines": [{"type": "text", "text": "Body"}]}})
    };
    let doc = serde_json::json!({"schema_version": 1, "title": "Test", "sections": [
        {"id": "s1", "master_page": "cover", "blocks": [paragraph("b1")]},
        {"id": "s2", "master_page": "report-body", "blocks": [paragraph("b2")]},
        {"id": "s3", "master_page": "front-matter", "blocks": [paragraph("b3")]}
    ]});
    let document = docugrid_ast::Document::from_json(&serde_json::to_vec(&doc).unwrap()).unwrap();
    let (store, names) = assets();
    let asset = |n: usize| serde_json::from_value(serde_json::json!(names[n])).unwrap();
    let mut theme = Theme::default();
    let cover = theme.master_pages.get_mut("cover").unwrap();
    cover.background.color = Some("#FFF4D6".into());
    cover.background.picture = Some(BackgroundPicture {
        asset: asset(1),
        opacity_percent: 40,
    });
    cover.watermark = Some(Watermark {
        picture: Some(WatermarkPicture {
            asset: asset(0),
            width_percent: 60,
        }),
        ..Watermark::default()
    });
    let body = theme.master_pages.get_mut("report-body").unwrap();
    body.watermark = Some(Watermark {
        text: "R&D খসড়া".into(),
        ..Watermark::default()
    });
    body.border = Some(PageBorder::default());
    body.background.band = Some(Band {
        edge: Edge::Left,
        width_mm: 10.0,
        color: "#0B3D6B".into(),
    });
    body.mirror_margins = true;
    let out = export(Input {
        document: &document,
        theme: &theme,
        data: &fixture(),
        charts: &charts(),
        assets: &store,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .expect("export");
    if let Ok(dir) = std::env::var("LOOK_DIR") {
        std::fs::write(format!("{dir}/look.docx"), &out.bytes).unwrap();
    }
    let files = unzip(&out.bytes);
    let part = |name: &str| std::str::from_utf8(&files[name]).unwrap();
    for name in files.keys().filter(|n| n.ends_with(".xml")) {
        roxmltree::Document::parse(part(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    let headers: Vec<&str> = files
        .keys()
        .filter(|n| n.starts_with("word/header"))
        .map(|n| part(n))
        .collect();
    let with = |words: &str| headers.iter().filter(|h| h.contains(words)).count();
    // The cover: its colour, photo and logo, on odd and even pages.
    assert_eq!(with("fillcolor=\"#FFF4D6\""), 2);
    assert_eq!(with("<v:imagedata"), 2);
    let photos = files
        .keys()
        .filter(|n| n.starts_with("word/media/"))
        .count();
    assert_eq!(photos, 2, "each picture is in the file once");
    // The report's pages: the words, and a band that changes sides.
    assert_eq!(with("string=\"R&amp;D খসড়া\""), 2);
    assert_eq!(
        with(
            "margin-left:0.00pt;margin-top:0.00pt;mso-position-horizontal-relative:page;mso-position-vertical-relative:page\" o:allowincell=\"f\" fillcolor=\"#0B3D6B\""
        ),
        1
    );
    // The last section has nothing behind its text: it says so itself.
    let doc = part("word/document.xml");
    assert_eq!(doc.matches("<w:headerReference").count(), 6);
    assert_eq!(doc.matches("<w:pgBorders").count(), 1);
    assert!(
        doc.contains("<w:pgBorders w:offsetFrom=\"page\"><w:top w:val=\"single\" w:sz=\"8\" w:space=\"28\" w:color=\"0B3D6B\"/>"),
        "{doc}"
    );
    assert!(part("word/settings.xml").contains("<w:bordersDoNotSurroundHeader/>"));
}

#[test]
fn borders_shading_line_numbers_and_hyphens_are_words_own() {
    let text = |t: &str| serde_json::json!([{"type": "text", "text": t}]);
    let doc = serde_json::json!({"schema_version": 1, "title": "Test", "sections": [
        {"id": "s1", "master_page": "report-body", "blocks": [
            {"id": "p1", "format": {"border": {"top": true, "start": true, "style": "dashed",
                "width_tenths_pt": 10, "color": "#0B3D6B", "padding_tenths_mm": 20},
                "shading": "#EEF3F8", "no_line_numbers": true, "no_hyphenation": true},
             "content": {"type": "paragraph", "inlines": text("Boxed")}},
            {"id": "p2", "format": {"border": {"bottom": true}},
             "content": {"type": "paragraph", "inlines": []}}
        ]}
    ]});
    let document = docugrid_ast::Document::from_json(&serde_json::to_vec(&doc).unwrap()).unwrap();
    let mut theme = Theme::default();
    theme.typography.hyphenate = true;
    theme
        .master_pages
        .get_mut("report-body")
        .unwrap()
        .line_numbers = Some(
        serde_json::from_value(serde_json::json!({"restart": "section", "every": 5})).unwrap(),
    );
    let out = export(Input {
        document: &document,
        theme: &theme,
        data: &NoData,
        charts: &charts(),
        assets: &assets().0,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .expect("export");
    if let Ok(dir) = std::env::var("LOOK_DIR") {
        std::fs::write(format!("{dir}/boxes.docx"), &out.bytes).unwrap();
    }
    let files = unzip(&out.bytes);
    let xml = String::from_utf8(files["word/document.xml"].clone()).unwrap();
    assert!(xml.contains(
        "<w:suppressLineNumbers/><w:pBdr><w:top w:val=\"dashed\" w:sz=\"8\" w:space=\"6\" w:color=\"0B3D6B\"/><w:left w:val=\"dashed\" w:sz=\"8\" w:space=\"6\" w:color=\"0B3D6B\"/></w:pBdr><w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"EEF3F8\"/><w:suppressAutoHyphens/>"
    ), "{xml}");
    assert!(xml.contains(
        "<w:pBdr><w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/></w:pBdr>"
    ));
    assert!(xml.contains("<w:lnNumType w:countBy=\"5\" w:restart=\"newSection\"/><w:pgNumType"));
    let settings = String::from_utf8(files["word/settings.xml"].clone()).unwrap();
    assert!(settings.contains("<w:defaultTabStop w:val=\"720\"/><w:autoHyphenation/>"));
}

#[test]
fn characters_and_a_large_first_letter_are_words_own() {
    let doc = serde_json::json!({"schema_version": 1, "title": "Test", "sections": [
        {"id": "s1", "master_page": "report-body", "blocks": [
            {"id": "p1", "content": {"type": "paragraph", "inlines": [
                {"type": "text", "text": "a", "marks": {"script": "super", "underline": true, "highlight": "#FFFF00"}},
                {"type": "text", "text": "b", "marks": {"script": "sub"}},
                {"type": "text", "text": "c", "marks": {"small_caps": true, "letter_spacing_tenths_pt": -5, "size_half_pt": 24}}]}},
            {"id": "p2", "format": {"drop_cap_lines": 3, "space_after_pt": 6},
             "content": {"type": "paragraph", "inlines": [
                {"type": "text", "text": "The rate rose. ".repeat(30), "marks": {"bold": true}}]}}
        ]}
    ]});
    let document = docugrid_ast::Document::from_json(&serde_json::to_vec(&doc).unwrap()).unwrap();
    let out = export(Input {
        document: &document,
        theme: &Theme::default(),
        data: &NoData,
        charts: &charts(),
        assets: &assets().0,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .expect("export");
    if let Ok(dir) = std::env::var("LOOK_DIR") {
        std::fs::write(format!("{dir}/characters.docx"), &out.bytes).unwrap();
    }
    let xml = String::from_utf8(unzip(&out.bytes)["word/document.xml"].clone()).unwrap();
    for part in [
        // In the order the schema asks for.
        "<w:rPr><w:u w:val=\"single\"/><w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"FFFF00\"/><w:vertAlign w:val=\"superscript\"/></w:rPr>",
        "<w:rPr><w:vertAlign w:val=\"subscript\"/></w:rPr>",
        "<w:rPr><w:smallCaps/><w:spacing w:val=\"-10\"/><w:sz w:val=\"24\"/>",
        "<w:framePr w:dropCap=\"drop\" w:lines=\"3\" w:wrap=\"around\" w:vAnchor=\"text\" w:hAnchor=\"text\"/>",
        ">T</w:t></w:r></w:p>",
        ">he rate rose. The rate",
    ] {
        assert!(xml.contains(part), "{part} in {xml}");
    }
}

#[test]
fn document_details_are_word_properties() {
    let core = |details: serde_json::Value| {
        let doc = serde_json::json!({"schema_version": 1, "title": "Test", "details": details, "sections": [
            {"id": "s1", "master_page": "report-body", "blocks": []}]});
        let document =
            docugrid_ast::Document::from_json(&serde_json::to_vec(&doc).unwrap()).unwrap();
        let (store, _) = assets();
        let out = export(Input {
            document: &document,
            theme: &Theme::default(),
            data: &fixture(),
            charts: &charts(),
            assets: &store,
            preset: ExportPreset::Digital,
            fonts: docugrid_typeset::pcfonts::DocFonts::none(),
        })
        .expect("export");
        String::from_utf8(unzip(&out.bytes)["docProps/core.xml"].clone()).unwrap()
    };
    let xml = core(
        serde_json::json!({"author": "A & B", "subject": "Liquidity", "keywords": ["LCR", "NSFR"]}),
    );
    for part in [
        "<dc:creator>A &amp; B</dc:creator>",
        "<dc:subject>Liquidity</dc:subject>",
        "<cp:keywords>LCR, NSFR</cp:keywords>",
    ] {
        assert!(xml.contains(part), "{part} in {xml}");
    }
    let xml = core(serde_json::json!({}));
    assert!(
        xml.contains("<dc:creator>DocuGrid</dc:creator></cp:"),
        "{xml}"
    );
}

#[test]
fn endnotes_and_contents_lists_are_words_own() {
    let text = |t: &str| serde_json::json!({"type": "text", "text": t});
    let doc = serde_json::json!({"schema_version": 1, "title": "Test", "endnotes_at": "section", "sections": [
        {"id": "s1", "master_page": "report-body", "columns": {"count": 2, "gap_mm": 6}, "blocks": [
            {"id": "b1", "content": {"type": "contents", "levels": 2}},
            {"id": "h", "content": {"type": "heading", "level": 1, "inlines": [text("Head")]}},
            {"id": "b2", "content": {"type": "contents", "list": "figures", "title": ""}},
            {"id": "b3", "content": {"type": "paragraph", "inlines": [
                text("A"),
                {"type": "footnote", "inlines": [text("Foot")]},
                {"type": "footnote", "endnote": true, "inlines": [
                    {"type": "text", "text": "End", "marks": {"link": "https://example.com/"}}]}
            ]}}
        ]}
    ]});
    let document = docugrid_ast::Document::from_json(&serde_json::to_vec(&doc).unwrap()).unwrap();
    let (store, _) = assets();
    let out = export(Input {
        document: &document,
        theme: &Theme::default(),
        data: &fixture(),
        charts: &charts(),
        assets: &store,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .expect("export");
    if let Ok(dir) = std::env::var("LOOK_DIR") {
        std::fs::write(format!("{dir}/notes.docx"), &out.bytes).unwrap();
    }
    let files = unzip(&out.bytes);
    let part = |name: &str| String::from_utf8(files[name].clone()).unwrap();
    let xml = part("word/document.xml");
    assert_eq!(xml.matches("<w:endnoteReference w:id=\"1\"/>").count(), 1);
    assert_eq!(xml.matches("<w:footnoteReference w:id=\"1\"/>").count(), 1);
    assert!(xml.contains(" TOC \\o \"1-2\" \\h \\z \\u "), "{xml}");
    assert!(xml.contains(" TOC \\h \\z \\c \"Figure\" "));
    assert_eq!(xml.matches("TOCHeading").count(), 1, "one has no title");
    // Only the section's last part prints its notes.
    let parts = xml.matches("<w:sectPr>").count();
    assert_eq!(xml.matches("<w:noEndnote/>").count(), parts - 1);
    assert!(!xml[xml.rfind("<w:sectPr>").unwrap()..].contains("noEndnote"));
    let notes = part("word/endnotes.xml");
    assert!(notes.contains("<w:endnoteRef/>") && notes.contains(">End</w:t>"));
    let rels = part("word/_rels/endnotes.xml.rels");
    assert!(rels.contains("https://example.com/"));
    assert_eq!(rels.matches("<Relationship ").count(), 1);
    assert!(!files.contains_key("word/_rels/footnotes.xml.rels"));
    assert!(
        part("word/settings.xml")
            .contains("<w:pos w:val=\"sectEnd\"/><w:numFmt w:val=\"lowerRoman\"/>")
    );
    assert!(part("[Content_Types].xml").contains("/word/endnotes.xml"));
}

#[test]
fn table_looks_are_words_own() {
    let (store, _) = assets();
    let (theme, data, charts) = (Theme::default(), fixture(), charts());
    let document = serde_json::from_value(serde_json::json!({
        "schema_version": 1, "title": "Tables",
        "sections": [{"id": "s", "master_page": "report-body", "title": "Tables", "blocks": [
            {"id": "a", "content": {"type": "table", "table": "Looks"}},
            {"id": "b", "content": {"type": "table", "table": "Looks", "lines": "none"}},
            {"id": "c", "content": {"type": "table", "table": "Merged", "lines": "none"}},
        ]}],
    }))
    .unwrap();
    let out = export(Input {
        document: &document,
        theme: &theme,
        data: &data,
        charts: &charts,
        assets: &store,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .unwrap();
    if let Ok(dir) = std::env::var("LOOK_DIR") {
        std::fs::write(format!("{dir}/tables.docx"), &out.bytes).unwrap();
    }
    let xml = String::from_utf8(unzip(&out.bytes)["word/document.xml"].clone()).unwrap();
    roxmltree::Document::parse(&xml).unwrap();
    for want in [
        "<w:insideV w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"C9CED6\"/>",
        "<w:insideV w:val=\"nil\"/>",
        "<w:tcBorders><w:bottom w:val=\"single\" w:sz=\"12\" w:space=\"0\" w:color=\"0B3D6B\"/></w:tcBorders><w:shd",
        "<w:bottom w:val=\"double\" w:sz=\"6\" w:space=\"0\" w:color=\"auto\"/>",
        "<w:vAlign w:val=\"center\"/>",
        "<w:color w:val=\"C00000\"/>",
        // Merged cells: across, and down with a cell in each row.
        "<w:tcPr><w:gridSpan w:val=\"3\"/>",
        "<w:tcPr><w:vMerge w:val=\"restart\"/>",
        "<w:tcPr><w:vMerge/>",
    ] {
        assert!(xml.contains(want), "{want}");
    }
    let merged = xml.rfind("<w:tbl>").unwrap();
    let cells: Vec<usize> = xml[merged..]
        .split("<w:tr>")
        .skip(1)
        .map(|row| row.matches("<w:tc>").count())
        .collect();
    assert_eq!(cells, [2, 1, 3, 3, 2]);
}

#[test]
fn comments_are_words_own() {
    let text = |t: &str, on: &[&str]| serde_json::json!({"type": "text", "text": t, "marks": {"comments": on}});
    let v = serde_json::json!({"schema_version": 1, "title": "Reviewed", "sections": [{
    "id": "s", "master_page": "report-body", "blocks": [
        {"id": "p1", "content": {"type": "paragraph", "inlines": [
            text("Net ", &[]), text("income", &["a"]), text(" fell", &["a", "b"])]}},
        {"id": "p2", "content": {"type": "list", "ordered": false, "items": [
            {"inlines": [text("in March", &["b"])]}, {"inlines": [text("not here", &["gone"])]}]}},
        {"id": "p3", "format": {"drop_cap_lines": 3}, "content": {"type": "paragraph", "inlines": [
            text("T", &["c"]), text("he end", &[])]}},
        {"id": "e1", "content": {"type": "equation", "latex": "x"}}
    ]}],
    "comments": [
        {"id": "a", "block": "p1", "author": "Human Azam", "text": "Which year?\nSay so.", "created": "2026-12-26T21:05:09+06:00",
         "replies": [{"author": "Boss & co", "text": "2026", "created": "soon"}]},
        {"id": "b", "block": "p1", "author": "Human", "text": "Check", "created": "2026-12-26T21:06:00+06:00", "resolved": true},
        {"id": "c", "block": "p3", "author": "Human", "text": "Large", "created": "2026-12-26T21:06:00+06:00"},
        {"id": "d", "block": "e1", "author": "Human", "text": "Explain x", "created": "2026-12-26T21:06:00+06:00"}
    ]});
    let document = docugrid_ast::Document::from_json(v.to_string().as_bytes()).unwrap();
    let out = export(Input {
        document: &document,
        theme: &Theme::default(),
        data: &NoData,
        charts: &docugrid_charts::ChartSet::default(),
        assets: &docugrid_media::AssetStore::new(),
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .expect("exports");
    if let Ok(dir) = std::env::var("DOCUGRID_DOCX_OUT") {
        std::fs::write(std::path::Path::new(&dir).join("comments.docx"), &out.bytes).unwrap();
    }
    assert!(out.warnings.iter().any(|w| w.contains("comments in it")));
    let files = unzip(&out.bytes);
    let part = |name: &str| {
        let text = std::str::from_utf8(&files[name]).unwrap().to_owned();
        roxmltree::Document::parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        text
    };
    let doc = part("word/document.xml");
    // The comment and its answer are 0 and 1, then 2, 3 and 4, each started,
    // ended and shown once.
    for n in 0..5 {
        let at = |what: &str| {
            let tag = format!("<w:{what} w:id=\"{n}\"/>");
            assert_eq!(doc.matches(&tag).count(), 1, "{tag}");
            doc.find(&tag).unwrap()
        };
        let (from, to) = (at("commentRangeStart"), at("commentRangeEnd"));
        assert!(from < to && to < at("commentReference"));
        let words: String = roxmltree::Document::parse(&doc)
            .unwrap()
            .descendants()
            .filter(|d| d.has_tag_name((W, "t")) && (from..to).contains(&d.range().start))
            .filter_map(|d| d.text())
            .collect();
        let want = ["income fell", "income fell", " fellin March", "he end", ""][n];
        assert!(
            words.starts_with(want) && (n == 4 || words == want),
            "{n}: {words}"
        );
    }
    assert!(!doc.contains("w:id=\"5\"/>"));
    let said = part("word/comments.xml");
    for needle in [
        "w:author=\"Human Azam\" w:initials=\"HA\" w:date=\"2026-12-26T21:05:09Z\"",
        "w:author=\"Boss &amp; co\" w:initials=\"B&amp;c\">",
        ">Which year?</w:t></w:r></w:p><w:p w14:paraId=\"0D0C0000\">",
    ] {
        assert!(said.contains(needle), "{needle}: {said}");
    }
    let extended = part("word/commentsExtended.xml");
    assert!(
        extended.contains("w15:paraId=\"0D0C0001\" w15:paraIdParent=\"0D0C0000\" w15:done=\"0\"")
    );
    assert!(extended.contains("w15:paraId=\"0D0C0002\" w15:done=\"1\""));
    assert!(part("[Content_Types].xml").contains("/word/commentsExtended.xml"));
    assert_eq!(
        part("word/_rels/document.xml.rels")
            .matches("omments")
            .count(),
        4
    );
}

#[test]
fn tracked_changes_are_words_own() {
    let by = |who: &str| serde_json::json!({"author": who, "at": "2026-12-26T21:05:09+06:00"});
    let text = |t: &str, marks: serde_json::Value| serde_json::json!({"type": "text", "text": t, "marks": marks});
    let put_in = || serde_json::json!({"track": {"inserted": by("Azam")}});
    let v = serde_json::json!({"schema_version": 1, "title": "Changed", "track_changes": true, "sections": [{
    "id": "s", "master_page": "report-body", "blocks": [
        {"id": "p1", "track": {"inserted": by("Azam")}, "content": {"type": "paragraph", "inlines": [
            text("Stays ", serde_json::json!({})),
            text("new", put_in()),
            text("old", serde_json::json!({"track": {"deleted": by("Boss & co")}})),
            text("both", serde_json::json!({"track": {"inserted": by("Azam"), "deleted": by("Mina")}})),
            text("bold", serde_json::json!({"bold": true, "formatted": {
                "author": "Azam", "at": "soon", "was": {"italic": true}}})),
            text("site", serde_json::json!({"link": "https://example.com", "track": {"inserted": by("Azam")}})),
            {"type": "math", "latex": "x", "track": {"inserted": by("Azam")}},
            {"type": "footnote", "inlines": [text("note", serde_json::json!({}))], "track": {"deleted": by("Azam")}}
        ]}},
        {"id": "p2", "track": {"formatted": {"author": "Azam", "at": "2026-12-26T21:06:00+06:00",
            "was": {"as": {"type": "heading", "level": 2}}}},
         "content": {"type": "paragraph", "align": "center", "inlines": [text("Was a heading", serde_json::json!({}))]}},
        {"id": "l1", "track": {"formatted": {"author": "Azam", "at": "2026-12-26T21:06:00+06:00",
            "was": {"as": {"type": "list", "ordered": true}}}},
         "content": {"type": "list", "ordered": false, "items": [
            {"inlines": [text("gone", serde_json::json!({"track": {"deleted": by("Azam")}}))],
             "track": {"deleted": by("Azam")}}, {"inlines": [text("item", serde_json::json!({}))]}]}},
        {"id": "p3", "format": {"drop_cap_lines": 3}, "track": {"formatted": {"author": "Azam",
            "at": "2026-12-26T21:06:00+06:00", "was": {"as": {"type": "paragraph"}}}},
         "content": {"type": "paragraph", "inlines": [text("The end", serde_json::json!({}))]}},
        {"id": "b1", "track": {"inserted": by("Azam")}, "content": {"type": "page_break"}},
        {"id": "e1", "track": {"deleted": by("Azam")}, "content": {"type": "equation", "latex": "y"}},
        {"id": "i1", "track": {"deleted": by("Azam")}, "content": {"type": "contents", "list": "headings"}}
    ]}]});
    let document = docugrid_ast::Document::from_json(v.to_string().as_bytes()).unwrap();
    let word = |document: &docugrid_ast::Document| {
        export(Input {
            document,
            theme: &Theme::default(),
            data: &NoData,
            charts: &docugrid_charts::ChartSet::default(),
            assets: &docugrid_media::AssetStore::new(),
            preset: ExportPreset::Digital,
            fonts: docugrid_typeset::pcfonts::DocFonts::none(),
        })
        .expect("exports")
    };
    let out = word(&document);
    if let Ok(dir) = std::env::var("DOCUGRID_DOCX_OUT") {
        std::fs::write(std::path::Path::new(&dir).join("changes.docx"), &out.bytes).unwrap();
    }
    assert!(
        out.warnings
            .iter()
            .any(|w| w.contains("tracked changes in it"))
    );
    let files = unzip(&out.bytes);
    let doc = std::str::from_utf8(&files["word/document.xml"]).unwrap();
    // The numbers differ; the rest is as written here.
    let mut plain = String::new();
    for (n, piece) in doc.split(" w:id=\"1000").enumerate() {
        plain.push_str(if n == 0 {
            piece
        } else {
            &piece[piece.find('"').unwrap() + 1..]
        });
    }
    let azam = "w:author=\"Azam\" w:date=\"2026-12-26T21:05:09Z\"";
    let boss = "w:author=\"Boss &amp; co\" w:date=\"2026-12-26T21:05:09Z\"";
    let later = "w:author=\"Azam\" w:date=\"2026-12-26T21:06:00Z\"";
    let run = "<w:r><w:t xml:space=\"preserve\">";
    let gone = "<w:r><w:delText xml:space=\"preserve\">";
    for needle in [
        // The end of the paragraph, and the text.
        format!("<w:p><w:pPr><w:rPr><w:ins {azam}/></w:rPr></w:pPr>"),
        format!("<w:ins {azam}>{run}new</w:t></w:r></w:ins>"),
        format!("<w:del {boss}>{gone}old</w:delText></w:r></w:del>"),
        format!("<w:ins {azam}><w:del w:author=\"Mina\" w:date=\"2026-12-26T21:05:09Z\">{gone}both</w:delText></w:r></w:del></w:ins>"),
        "<w:r><w:rPr><w:b/><w:bCs/><w:rPrChange w:author=\"Azam\"><w:rPr><w:i/><w:iCs/></w:rPr></w:rPrChange></w:rPr>".into(),
        format!("w:history=\"1\"><w:ins {azam}><w:r>"),
        format!("<w:ins {azam}><m:oMath>"),
        // Looks: a heading before, a numbered list before.
        format!("<w:jc w:val=\"center\"/><w:pPrChange {later}><w:pPr><w:pStyle w:val=\"Heading2\"/></w:pPr></w:pPrChange></w:pPr>"),
        format!("<w:numId w:val=\"1\"/></w:numPr><w:rPr><w:del {azam}/></w:rPr><w:pPrChange {later}><w:pPr><w:pStyle w:val=\"ListParagraph\"/><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"2\"/>"),
        // A large first letter goes back into its paragraph.
        format!("w:lineRule=\"exact\"/><w:rPr><w:ins {later}/></w:rPr></w:pPr>"),
        // Whole blocks.
        format!("<w:p><w:pPr><w:rPr><w:ins {azam}/></w:rPr></w:pPr><w:ins {azam}><w:r><w:br w:type=\"page\"/></w:r></w:ins></w:p>"),
        format!("<w:del {azam}><m:oMath>"),
        "<w:delInstrText xml:space=\"preserve\"> TOC".into(),
    ] {
        assert!(plain.contains(&needle), "{needle}\n{plain}");
    }
    let xml = roxmltree::Document::parse(doc).unwrap();
    let mut ids: Vec<_> = xml
        .descendants()
        .filter(|d| ["ins", "del", "rPrChange", "pPrChange"].contains(&d.tag_name().name()))
        .map(|d| d.attribute((W, "id")).unwrap())
        .collect();
    let count = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), count);
    // Nothing is a change in a change of the same kind, and no text taken
    // out is left as plain text.
    for d in xml.descendants().filter(|d| d.has_tag_name((W, "del"))) {
        assert!(!d.descendants().skip(1).any(|c| c.has_tag_name((W, "del"))));
        assert!(!d.descendants().any(|c| c.has_tag_name((W, "t"))));
    }
    let settings = |files: &BTreeMap<String, Vec<u8>>| {
        String::from_utf8(files["word/settings.xml"].clone()).unwrap()
    };
    assert!(settings(&files).contains("<w:trackRevisions/>"));

    // The final text has none of it.
    let out = word(&document.accepted());
    assert!(out.warnings.iter().all(|w| !w.contains("tracked")));
    let files = unzip(&out.bytes);
    let doc = std::str::from_utf8(&files["word/document.xml"]).unwrap();
    for tag in ["<w:ins", "<w:del", "Change ", ">old<", ">gone<"] {
        assert!(!doc.contains(tag), "{tag}");
    }
    assert!(!settings(&files).contains("trackRevisions"));
}

#[test]
fn own_styles_are_words_styles() {
    // Phase 12 session 3.
    let text = |t: &str, marks: serde_json::Value| serde_json::json!({"type": "text", "text": t, "marks": marks});
    let p = |id: &str, format: serde_json::Value, inlines: serde_json::Value| serde_json::json!({"id": id, "format": format, "content": {"type": "paragraph", "inlines": inlines}});
    let none = serde_json::json!({});
    let doc = serde_json::json!({"schema_version": 1, "title": "Test", "sections": [
        {"id": "s1", "master_page": "report-body", "blocks": [
            p("p1", serde_json::json!({"style": "key"}), serde_json::json!([
                text("Plain", none.clone()),
                text("Turned", serde_json::json!({"bold": true})),
                text("Term", serde_json::json!({"style": "term"})),
                text("Linked", serde_json::json!({"style": "term", "link": "https://example.com"})),
            ])),
            p("p2", serde_json::json!({"style": "key", "space_after_pt": 3}), serde_json::json!([text("Added", none.clone())])),
            p("p3", serde_json::json!({"style": "key", "indent_end_tenths_mm": 100}), serde_json::json!([text("Other", none.clone())])),
            {"id": "h", "format": {"style": "key"}, "content": {"type": "heading", "level": 1, "inlines": [text("Head", none.clone())]}},
            {"id": "h2", "content": {"type": "heading", "level": 2, "align": "end", "inlines": [text("Right", none.clone())]}},
            {"id": "l", "format": {"style": "key"}, "content": {"type": "list", "ordered": false, "items": [{"inlines": [text("Item", none.clone())]}]}},
        ]}
    ]});
    let document = docugrid_ast::Document::from_json(&serde_json::to_vec(&doc).unwrap()).unwrap();
    let mut theme = serde_json::to_value(Theme::default()).unwrap();
    theme["styles"] = serde_json::json!({
        "key": {"name": "Key & <main>", "align": "center",
            "text": {"bold": true, "underline": true, "color": "#7A1F3D", "size_half_pt": 30},
            "format": {"space_before_pt": 12, "indent_start_tenths_mm": 100, "keep_with_next": true}},
        "term": {"name": "Quote", "kind": "character", "text": {"italic": true, "underline": true}},
    });
    let theme = Theme::from_json(&serde_json::to_vec(&theme).unwrap()).unwrap();
    let out = export(Input {
        document: &document,
        theme: &theme,
        data: &NoData,
        charts: &charts(),
        assets: &assets().0,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .expect("export");
    if let Ok(dir) = std::env::var("LOOK_DIR") {
        std::fs::write(format!("{dir}/own-styles.docx"), &out.bytes).unwrap();
    }
    let files = unzip(&out.bytes);
    let part = |name: &str| String::from_utf8(files[name].clone()).unwrap();
    let (xml, styles) = (part("word/document.xml"), part("word/styles.xml"));
    roxmltree::Document::parse(&styles).expect("valid XML");
    let style = |id: &str| {
        let from = styles
            .find(&format!("w:styleId=\"{id}\""))
            .expect("the style");
        styles[from..from + styles[from..].find("</w:style>").unwrap()].to_owned()
    };
    let key = style("Own-key");
    for want in [
        "w:val=\"Key &amp; &lt;main&gt;\"",
        "<w:keepNext/>",
        "w:before=\"240\"",
        "w:left=\"567\"",
        "<w:jc w:val=\"center\"/>",
        "<w:b/><w:bCs/>",
        "<w:sz w:val=\"30\"/>",
        "<w:color w:val=\"7A1F3D\"/>",
    ] {
        assert!(key.contains(want), "{want}: {key}");
    }
    // Word's own Quote keeps its name.
    assert!(style("Own-term").contains("w:val=\"Quote (DocuGrid)\""));

    let around = |text: &str, tag: &str, end: &str| {
        let at = xml.find(&format!(">{text}</w:t>")).expect("the text");
        let start = xml[..at].rfind(tag).unwrap();
        let from = &xml[start..at];
        from[..from.find(end).unwrap_or(0)].to_owned()
    };
    let par = |text: &str| around(text, "<w:p>", "</w:pPr>");
    let run = |text: &str| around(text, "<w:r>", "</w:rPr>");
    assert_eq!(par("Plain"), "<w:p><w:pPr><w:pStyle w:val=\"Own-key\"/>");
    assert_eq!(run("Plain"), "");
    assert_eq!(
        run("Turned"),
        "<w:r><w:rPr><w:b w:val=\"0\"/><w:bCs w:val=\"0\"/>"
    );
    // Underlined twice over is not underlined, which Word needs told.
    assert_eq!(
        run("Term"),
        "<w:r><w:rPr><w:rStyle w:val=\"Own-term\"/><w:u w:val=\"none\"/>"
    );
    assert!(run("Linked").starts_with("<w:r><w:rPr><w:rStyle w:val=\"Hyperlink\"/><w:i/>"));
    let added = par("Added");
    assert!(
        added.contains("Own-key") && added.contains("w:after=\"60\""),
        "{added}"
    );
    // What Word would add to its style is written out in full instead.
    let other = par("Other");
    assert!(
        !other.contains("Own-key") && other.contains("w:left=\"0\" w:right=\"567\""),
        "{other}"
    );
    assert!(run("Other").contains("7A1F3D"));
    let head = par("Head");
    assert!(
        head.contains("Heading1")
            && head.contains("w:before=\"240\"")
            && head.contains("<w:jc w:val=\"center\"/>"),
        "{head}"
    );
    assert!(par("Right").contains("<w:pStyle w:val=\"Heading2\"/>"));
    assert!(par("Right").contains("<w:jc w:val=\"end\"/>"));
    assert!(run("Item").contains("<w:b/>") && par("Item").contains("ListParagraph"));
}

#[test]
fn list_formats_and_small_headings_are_words_own() {
    // Phase 12 session 4.
    let words = |t: &str| serde_json::json!([{"type": "text", "text": t}]);
    let list = |id: &str, format: serde_json::Value, ordered: bool, look: serde_json::Value| {
        serde_json::json!({"id": id, "format": format, "content": {"type": "list", "ordered": ordered, "look": look,
            "items": [{"inlines": words(id), "children": [{"inlines": words("under")}]}, {"inlines": words("more")}]}})
    };
    let none = serde_json::json!({});
    let letters = serde_json::json!({"markers": ["(a)", "1.1", "▪"], "start": 3});
    let doc = serde_json::json!({"schema_version": 1, "title": "Test", "sections": [
        {"id": "s1", "master_page": "report-body", "blocks": [
            {"id": "h", "content": {"type": "heading", "level": 6, "inlines": words("Deep")}},
            list("one", none.clone(), true, letters),
            list("two", none.clone(), true, none.clone()),
            list("three", none.clone(), true, serde_json::json!({"continues": true})),
            list("four", serde_json::json!({"style": "key"}), true, serde_json::json!({"continues": true})),
        ]}
    ]});
    let document = docugrid_ast::Document::from_json(&serde_json::to_vec(&doc).unwrap()).unwrap();
    let mut theme = serde_json::to_value(Theme::default()).unwrap();
    theme["styles"] = serde_json::json!({"key": {"name": "Key", "text": {"bold": true, "underline": true, "color": "#7A1F3D"}}});
    let theme = Theme::from_json(&serde_json::to_vec(&theme).unwrap()).unwrap();
    let out = export(Input {
        document: &document,
        theme: &theme,
        data: &NoData,
        charts: &charts(),
        assets: &assets().0,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .expect("export");
    if let Ok(dir) = std::env::var("LOOK_DIR") {
        std::fs::write(format!("{dir}/lists.docx"), &out.bytes).unwrap();
    }
    let files = unzip(&out.bytes);
    let part = |name: &str| String::from_utf8(files[name].clone()).unwrap();
    let (xml, numbering) = (part("word/document.xml"), part("word/numbering.xml"));
    roxmltree::Document::parse(&numbering).expect("valid XML");
    for want in [
        "<w:numFmt w:val=\"lowerLetter\"/><w:lvlText w:val=\"(%1)\"/>",
        "<w:numFmt w:val=\"decimal\"/><w:isLgl/><w:lvlText w:val=\"%1.%2\"/>",
        "<w:numFmt w:val=\"bullet\"/><w:lvlText w:val=\"▪\"/>",
        "<w:num w:numId=\"1\"><w:abstractNumId w:val=\"1\"/><w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"3\"/>",
        "<w:num w:numId=\"2\"><w:abstractNumId w:val=\"2\"/><w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"1\"/>",
        // The third goes on as the second; the fourth looks different.
        "<w:num w:numId=\"3\"><w:abstractNumId w:val=\"3\"/><w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"5\"/>",
        "<w:rPr><w:b/><w:bCs/><w:color w:val=\"7A1F3D\"/></w:rPr></w:lvl>",
    ] {
        assert!(numbering.contains(want), "{want}: {numbering}");
    }
    assert!(!numbering.contains("w:numId=\"4\""));
    assert!(xml.contains("<w:pStyle w:val=\"Heading6\"/>"));
    assert!(part("word/styles.xml").contains("w:styleId=\"Heading6\""));
}

/// Phase MD: the documents of a group in one Word file, with numbers that
/// start again in each or run on, names of their own, and the styles of a
/// second look.
#[test]
fn a_group_is_one_word_file() {
    use docugrid_typeset::{Group, Member};
    let document = |title: &str| {
        docugrid_ast::Document::from_json(
            &serde_json::to_vec(&serde_json::json!({
                "schema_version": 1, "title": title,
                "comments": [{"id": "c1", "block": "p", "author": "Rahim", "created": "2026-01-01T10:00:00Z", "text": title}],
                "sections": [{"id": "s", "master_page": "report-body", "blocks": [
                {"id": "list", "content": {"type": "contents"}},
                {"id": "h", "content": {"type": "heading", "level": 1, "inlines": [{"type": "text", "text": title}]}},
                {"id": "p", "content": {"type": "paragraph", "inlines": [
                    {"type": "cross_ref", "target": "pic"},
                    {"type": "footnote", "inlines": [{"type": "text", "text": "A note"}]}]}},
                {"id": "l", "content": {"type": "list", "ordered": true, "items": [{"inlines": [{"type": "text", "text": "One"}]}]}},
                {"id": "pic", "content": {"type": "chart", "chart": "deposits", "caption": [{"type": "text", "text": "Trend"}]}}
            ]}]}))
            .unwrap(),
        )
        .unwrap()
    };
    let front = docugrid_ast::Document::from_json(
        br#"{"schema_version": 1, "title": "Pack", "sections": [{"id": "s", "master_page": "report-body", "blocks": [
            {"id": "all", "content": {"type": "contents"}}]}]}"#,
    )
    .unwrap();
    let (a, b) = (document("Dhaka"), document("Khulna"));
    let (store, _) = assets();
    let (data, charts, theme) = (fixture(), charts(), Theme::default());
    let mut large = Theme::default();
    large.typography.body_size_pt += 2.0;
    let input = |document, theme| Input {
        document,
        theme,
        data: &data,
        charts: &charts,
        assets: &store,
        preset: ExportPreset::Print,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    };
    let members = [
        Member {
            title: "Dhaka",
            input: input(&a, &theme),
        },
        Member {
            title: "Khulna",
            input: input(&b, &large),
        },
    ];
    let make = |run_on| {
        let out = docugrid_docx::export_group(&Group {
            title: "Pack",
            front: Some(input(&front, &theme)),
            members: &members,
            run_on,
        })
        .unwrap();
        if let Ok(dir) = std::env::var("DOCUGRID_DOCX_OUT") {
            let name = format!("group-{run_on}.docx");
            std::fs::write(std::path::Path::new(&dir).join(name), &out.bytes).unwrap();
        }
        let files = unzip(&out.bytes);
        for (name, bytes) in &files {
            if name.ends_with(".xml") || name.ends_with(".rels") {
                let text = std::str::from_utf8(bytes).unwrap();
                roxmltree::Document::parse(text).unwrap_or_else(|e| panic!("{name}: {e}"));
            }
        }
        files
    };
    let part = |files: &BTreeMap<String, Vec<u8>>, name: &str| {
        String::from_utf8(files[name].clone()).unwrap()
    };

    let files = make(false);
    let text = part(&files, "word/document.xml");
    // Every bookmark has a name and a number of its own.
    for what in ["<w:bookmarkStart w:id=\"", "w:name=\""] {
        let all: Vec<&str> = text
            .split(what)
            .skip(1)
            .map(|t| t.split('"').next().unwrap())
            .collect();
        let once: std::collections::BTreeSet<&str> = all.iter().copied().collect();
        assert_eq!(all.len(), once.len(), "{all:?}");
    }
    // The group's list names the documents; a document's goes by its own.
    assert!(text.contains("TOC \\f d \\n \\h \\z"));
    assert!(text.contains("TC \"Khulna\" \\f d \\l 1"));
    for n in [1, 2] {
        assert!(text.contains(&format!("TOC \\o \"1-3\" \\h \\z \\u \\b dgdoc{n} ")));
    }
    // Pages, figures and notes start again.
    assert_eq!(text.matches(" w:start=\"1\"/>").count(), 3);
    assert_eq!(text.matches("SEQ Figure \\r 1 ").count(), 2);
    assert_eq!(text.matches("<w:footnotePr>").count(), 2);
    // Each document has its own list, and its own comment.
    assert!(text.contains("<w:numId w:val=\"2\"/>"));
    assert!(text.contains("<w:commentReference w:id=\"1\"/>"));
    assert_eq!(
        part(&files, "word/comments.xml")
            .matches("<w:comment ")
            .count(),
        2
    );
    // The second document's look has styles of its own.
    assert!(text.contains("<w:pStyle w:val=\"Heading1\"/>"));
    assert!(text.contains("<w:pStyle w:val=\"Heading1-look2\"/>"));
    let styles = part(&files, "word/styles.xml");
    assert!(styles.contains("w:styleId=\"Heading1-look2\"><w:name w:val=\"heading 1 (2)\"/>"));
    let notes = part(&files, "word/footnotes.xml");
    assert!(notes.contains("\"FootnoteText\"") && notes.contains("\"FootnoteText-look2\""));

    let files = make(true);
    let text = part(&files, "word/document.xml");
    assert!(text.contains("TOC \\f d \\o \"1-2\" \\h \\z \\u"));
    assert!(!text.contains("w:start=\"1\"") && !text.contains("\\r 1 "));
    assert!(text.contains("<w:t>2</w:t>") && !text.contains("<w:footnotePr>"));
}
