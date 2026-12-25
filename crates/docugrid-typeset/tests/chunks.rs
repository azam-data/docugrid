//! A long report laid out in pieces (Phase 6 part 2c) gives the same PDF
//! as one laid out whole: text, contents, bookmarks, numbering and links.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "support/report.rs"]
mod report;

use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use docugrid_typeset::{
    Conformance, ExportPreset, Input, Job, JobOutput, LayerOptions, LocalRunner, PdfDate,
    RenderOptions, Runner, Theme, chunks, pcfonts::DocFonts, prepare,
};
use serde_json::json;

fn pdf_job() -> Job {
    Job::Pdf {
        pdf: RenderOptions {
            conformance: Conformance::PdfA2aAndUa1,
            created: PdfDate {
                year: 2026,
                month: 1,
                day: 1,
                hour: 0,
                minute: 0,
                second: 0,
            },
        },
        layers: LayerOptions {
            enabled: true,
            hidden: BTreeSet::new(),
            signback_marks: false,
        },
    }
}

/// The test report, with references from its last chapter to its first.
fn document() -> (docugrid_ast::Document, [String; 3]) {
    let (_, names) = report::assets();
    let doc = report::report(3, &names);
    let mut v = serde_json::to_value(&doc).unwrap();
    let sections = v["sections"].as_array_mut().unwrap();
    let last = sections.last_mut().unwrap();
    last["blocks"].as_array_mut().unwrap().push(json!({
        "id": "far-refs",
        "content": {"type": "paragraph", "inlines": [
            {"type": "text", "text": "Far: "},
            {"type": "cross_ref", "target": "c0-h"},
            {"type": "text", "text": ", "},
            {"type": "cross_ref", "target": "c0-tab"},
            {"type": "text", "text": ", "},
            {"type": "cross_ref", "target": "c0-eq"},
            {"type": "text", "text": ", "},
            {"type": "text", "text": "first paragraph", "marks": {"link": "#c0-p1"}},
            {"type": "text", "text": "."}
        ]}
    }));
    (
        docugrid_ast::Document::from_json(&serde_json::to_vec(&v).unwrap()).unwrap(),
        names,
    )
}

struct Made {
    pdf: Vec<u8>,
    pages: usize,
    pieces: usize,
}

/// The piece size is one setting for all the tests here.
static BUDGET: Mutex<()> = Mutex::new(());

fn make(document: &docugrid_ast::Document, budget: usize) -> Made {
    let _alone = BUDGET.lock().unwrap_or_else(PoisonError::into_inner);
    let (assets, _) = report::assets();
    let data = report::fixture();
    let charts = report::charts();
    let theme = Theme::default();
    chunks::set_piece_bytes(budget);
    let input = Input {
        document,
        theme: &theme,
        data: &data,
        charts: &charts,
        assets: &assets,
        preset: ExportPreset::Digital,
        fonts: DocFonts::none(),
    };
    let (prepared, _) = prepare(input, None, false).unwrap();
    chunks::set_piece_bytes(0);
    let pieces = prepared.chunks.as_ref().map_or(1, |c| c.pieces.len());
    let out = LocalRunner
        .run(prepared, &pdf_job(), Duration::from_secs(300))
        .unwrap();
    let JobOutput::Pdf { pdf, pages, .. } = out else {
        panic!("not a PDF")
    };
    Made { pdf, pages, pieces }
}

/// Every text string in the PDF's objects (after unpacking).
fn strings(pdf: &[u8]) -> Vec<String> {
    let doc = lopdf::Document::load_mem(pdf).unwrap();
    let mut out = Vec::new();
    fn walk(o: &lopdf::Object, out: &mut Vec<String>) {
        match o {
            lopdf::Object::String(s, _) => out.push(String::from_utf8_lossy(s).into_owned()),
            lopdf::Object::Array(a) => a.iter().for_each(|o| walk(o, out)),
            lopdf::Object::Dictionary(d) => d.iter().for_each(|(_, o)| walk(o, out)),
            lopdf::Object::Stream(s) => s.dict.iter().for_each(|(_, o)| walk(o, out)),
            _ => {}
        }
    }
    for o in doc.objects.values() {
        walk(o, &mut out);
    }
    out
}

fn outline(pdf: &[u8]) -> Vec<(usize, Vec<u8>)> {
    let doc = lopdf::Document::load_mem(pdf).unwrap();
    let mut out = Vec::new();
    let root = doc
        .catalog()
        .unwrap()
        .get(b"Outlines")
        .unwrap()
        .as_reference()
        .unwrap();
    fn walk(
        doc: &lopdf::Document,
        id: lopdf::ObjectId,
        depth: usize,
        out: &mut Vec<(usize, Vec<u8>)>,
    ) {
        let mut next = Some(id);
        while let Some(id) = next {
            let d = doc.get_dictionary(id).unwrap();
            let title = d.get(b"Title").unwrap().as_str().unwrap();
            out.push((depth, title.to_vec()));
            if let Ok(first) = d.get(b"First").and_then(lopdf::Object::as_reference) {
                walk(doc, first, depth + 1, out);
            }
            next = d.get(b"Next").and_then(lopdf::Object::as_reference).ok();
        }
    }
    let first = doc
        .get_dictionary(root)
        .unwrap()
        .get(b"First")
        .unwrap()
        .as_reference()
        .unwrap();
    walk(&doc, first, 0, &mut out);
    out
}

#[test]
fn a_report_laid_out_in_pieces_matches_one_laid_out_whole() {
    let (document, _) = document();
    let whole = make(&document, usize::MAX / 4);
    let pieces = make(&document, 20_000);
    assert_eq!(whole.pieces, 1);
    assert!(pieces.pieces >= 3, "{} pieces", pieces.pieces);
    // A piece that starts at a heading starts a new page.
    assert!(pieces.pages >= whole.pages && pieces.pages <= whole.pages + pieces.pieces);

    // Same tagged text, block for block.
    let text = |pdf: &[u8]| -> Vec<String> {
        docugrid_typeset::extract_tagged_text(pdf)
            .unwrap()
            .into_iter()
            .map(|b| b.text)
            .filter(|t| !t.contains(". . ."))
            .collect()
    };
    assert_eq!(text(&pieces.pdf), text(&whole.pdf));

    // Same bookmarks.
    assert_eq!(outline(&pieces.pdf), outline(&whole.pdf));

    // References across pieces read as in the whole document, and no
    // placeholder link is left.
    let s = strings(&pieces.pdf);
    assert!(!s.iter().any(|t| t.contains("dgd-goto")));
    let layers = docugrid_typeset::read_layers(&pieces.pdf).unwrap();
    let whole_layers = docugrid_typeset::read_layers(&whole.pdf).unwrap();
    // Every chart and picture lands in its layer; a span that runs over a
    // page break may land in the layer of the block on the other side, and
    // the pieces break one page differently.
    let figures = |l: &docugrid_typeset::LayerSummary| -> Vec<(docugrid_typeset::Layer, usize)> {
        l.tagged
            .iter()
            .map(|(layer, roles)| (*layer, roles.get("Figure").copied().unwrap_or(0)))
            .collect()
    };
    assert_eq!(figures(&layers), figures(&whole_layers));
    let roles = |l: &docugrid_typeset::LayerSummary| {
        let mut all = std::collections::BTreeMap::<String, usize>::new();
        for r in l.tagged.values() {
            for (role, n) in r {
                *all.entry(role.clone()).or_default() += n;
            }
        }
        all
    };
    assert_eq!(roles(&layers), roles(&whole_layers));
}

/// Phase WP: author, subject and keywords are in the PDF's properties and
/// its XMP metadata, whether it was laid out whole or in pieces.
#[test]
fn document_details_are_pdf_properties() {
    let (mut document, _) = document();
    document.details = docugrid_ast::DocumentDetails {
        author: "A. Rahman".into(),
        subject: "Liquidity \"Q3\"".into(),
        keywords: vec!["LCR".into(), "NSFR".into()],
    };
    for budget in [usize::MAX / 4, 20_000] {
        let made = make(&document, budget);
        let pdf = lopdf::Document::load_mem(&made.pdf).unwrap();
        let info = pdf.trailer.get(b"Info").unwrap().as_reference().unwrap();
        let info = pdf.get_dictionary(info).unwrap();
        let value = |key: &[u8]| lopdf::decode_text_string(info.get(key).unwrap()).unwrap();
        assert_eq!(value(b"Author"), "A. Rahman");
        assert_eq!(value(b"Subject"), "Liquidity \"Q3\"");
        assert_eq!(value(b"Keywords"), "LCR, NSFR");
        let xmp = pdf.catalog().unwrap().get(b"Metadata").unwrap();
        let xmp = pdf.get_object(xmp.as_reference().unwrap()).unwrap();
        let xmp = xmp.as_stream().unwrap().get_plain_content().unwrap();
        let xmp = String::from_utf8(xmp).unwrap();
        for word in ["A. Rahman", "Liquidity", "NSFR"] {
            assert!(xmp.contains(word), "{word} in {xmp}");
        }
    }
}

/// Phase 11: the index gives the page of every place a term is marked at,
/// in the pieces before and after it too, and each page once.
#[test]
fn the_index_has_the_pages_of_every_piece() {
    let marked = |text: &str, term: serde_json::Value| json!({"type": "text", "text": text, "marks": {"index": term}});
    let plain = |text: &str| json!({"type": "text", "text": text});
    let filler = "The committee reviewed the position and noted the change. ".repeat(12);
    let mut blocks = vec![
        json!({"id": "ix-front", "content": {"type": "index"}}),
        json!({"id": "brk", "content": {"type": "page_break"}}),
    ];
    for page in 0..8 {
        let term = if page % 2 == 0 {
            "Liquidity"
        } else {
            "capital"
        };
        blocks.push(json!({"id": format!("h{page}"), "content": {"type": "heading", "level": 1, "inlines":
            if page == 3 { [marked("Buffers", json!({"term": "Buffers"}))] } else { [plain("Position")] }}}));
        blocks.push(
            json!({"id": format!("p{page}"), "content": {"type": "paragraph", "inlines": [
                plain(&filler),
                marked("words", json!({"term": term})),
                plain(" and "),
                marked("words", json!({"term": term})),
                plain(" and "),
                marked("ratio", json!({"term": term, "sub": "ratio"})),
                {"type": "footnote", "inlines": [marked("ALCO", json!({"term": "ALCO"}))]}
            ]}}),
        );
        blocks.push(json!({"id": format!("l{page}"), "content": {"type": "list", "ordered": false, "items": [
            {"inlines": [plain(&filler)], "children": [{"inlines": [marked("gap", json!({"term": "Gap"}))]}]}]}}));
        blocks.push(json!({"id": format!("b{page}"), "content": {"type": "page_break"}}));
    }
    blocks.push(json!({"id": "ix", "content": {"type": "index"}}));
    let doc = json!({"schema_version": 1, "title": "Index", "sections": [
        {"id": "s1", "master_page": "report-body", "blocks": blocks}]});
    let document = docugrid_ast::Document::from_json(&serde_json::to_vec(&doc).unwrap()).unwrap();
    let whole = make(&document, usize::MAX / 4);
    let pieces = make(&document, 4_000);
    assert_eq!(whole.pieces, 1);
    assert!(pieces.pieces >= 3, "{} pieces", pieces.pieces);
    assert_eq!((whole.pages, pieces.pages), (10, 10));
    let want = [
        "ALCO, 2, 3, 4, 5, 6, 7, 8, 9",
        "Buffers, 5",
        "capital, 3, 5, 7, 9",
        "ratio, 3, 5, 7, 9",
        "Gap, 2, 3, 4, 5, 6, 7, 8, 9",
        "Liquidity, 2, 4, 6, 8",
        "ratio, 2, 4, 6, 8",
    ];
    for made in [&whole, &pieces] {
        let text: Vec<String> = docugrid_typeset::extract_tagged_text(&made.pdf)
            .unwrap()
            .into_iter()
            .map(|b| b.text.trim().to_string())
            .collect();
        for line in want {
            let found = text.iter().filter(|t| *t == line).count();
            assert_eq!(found, 2, "in both indexes, {line}: {text:?}");
        }
        assert!(!strings(&made.pdf).iter().any(|t| t.contains("dgd-goto")));
    }
}

/// Phase WP: an endnote's number and its note link to each other, and a
/// contents list in the middle of a section to its headings, across pieces.
#[test]
fn endnotes_and_contents_lists_link_across_pieces() {
    let plain = |text: &str| json!({"type": "text", "text": text});
    let filler = "The committee reviewed the position and noted the change. ".repeat(20);
    let mut blocks = Vec::new();
    for page in 0..6 {
        if page == 4 {
            blocks.push(json!({"id": "list", "content": {"type": "contents"}}));
        }
        blocks.push(json!({"id": format!("h{page}"), "content": {"type": "heading", "level": 1, "inlines": [plain("Position")]}}));
        blocks.push(
            json!({"id": format!("p{page}"), "content": {"type": "paragraph", "inlines": [
            plain(&filler), {"type": "footnote", "endnote": true, "inlines": [plain("A source")]}]}}),
        );
        blocks.push(json!({"id": format!("b{page}"), "content": {"type": "page_break"}}));
    }
    blocks.push(json!({"id": "end", "content": {"type": "paragraph", "inlines": [plain("End")]}}));
    let doc = json!({"schema_version": 1, "title": "Notes", "sections": [
        {"id": "s1", "master_page": "report-body", "blocks": blocks}]});
    let document = docugrid_ast::Document::from_json(&serde_json::to_vec(&doc).unwrap()).unwrap();
    let whole = make(&document, usize::MAX / 4);
    let pieces = make(&document, 3_000);
    assert!(pieces.pieces >= 3, "{} pieces", pieces.pieces);
    assert_eq!(whole.pages, pieces.pages);
    let links = |pdf: &[u8]| {
        let pdf = lopdf::Document::load_mem(pdf).unwrap();
        let all = pdf.objects.values().filter_map(|o| o.as_dict().ok());
        all.filter(|d| {
            d.get(b"Subtype")
                .is_ok_and(|s| s.as_name().is_ok_and(|n| n == b"Link"))
        })
        .count()
    };
    // Six numbers, six notes and six headings, each a link.
    assert!(links(&whole.pdf) >= 18, "{}", links(&whole.pdf));
    assert_eq!(links(&pieces.pdf), links(&whole.pdf));
    assert!(!strings(&pieces.pdf).iter().any(|t| t.contains("dgd-goto")));
}
