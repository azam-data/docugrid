//! Phase 0 exit gate: intact Bangla / Arabic text read-back from the exported
//! tagged PDF (PDF/A-2a + PDF/UA-1).

use docugrid_typeset::{
    Conformance, PdfDate, RenderOptions, TaggedBlock, extract_tagged_text, render_pdf,
};

const FIXTURE: &str = include_str!("fixtures/multilingual.typ");

const DATE: PdfDate = PdfDate {
    year: 2026,
    month: 12,
    day: 12,
    hour: 0,
    minute: 0,
    second: 0,
};

fn render(conformance: Conformance) -> Vec<u8> {
    render_pdf(
        FIXTURE,
        &RenderOptions {
            conformance,
            created: DATE,
        },
    )
    .expect("fixture renders")
}

fn blocks() -> Vec<TaggedBlock> {
    extract_tagged_text(&render(Conformance::PdfA2aAndUa1)).expect("tagged PDF reads back")
}

fn find<'a>(blocks: &'a [TaggedBlock], lang: &str, index: usize) -> &'a TaggedBlock {
    blocks
        .iter()
        .filter(|b| b.lang.as_deref() == Some(lang))
        .nth(index)
        .unwrap_or_else(|| panic!("no block #{index} with lang {lang}: {blocks:#?}"))
}

#[test]
fn exports_pdf_a2a_and_ua1_with_embedded_fonts() {
    let pdf = render(Conformance::PdfA2aAndUa1);
    assert!(pdf.starts_with(b"%PDF-"));
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("pdfaid:part"), "PDF/A identification missing");
    assert!(
        text.contains("pdfuaid:part"),
        "PDF/UA identification missing"
    );
    // Font dictionaries sit inside compressed object streams; read them.
    let doc = lopdf::Document::load_mem(&pdf).expect("PDF parses");
    let mut embedded = Vec::new();
    for object in doc.objects.values() {
        if let Ok(dict) = object.as_dict()
            && dict.get(b"Type").and_then(|t| t.as_name()).ok()
                == Some(b"FontDescriptor".as_slice())
        {
            let name = dict
                .get(b"FontName")
                .and_then(|n| n.as_name())
                .expect("font name");
            assert!(
                dict.has(b"FontFile2") || dict.has(b"FontFile3"),
                "font program missing"
            );
            embedded.push(String::from_utf8_lossy(name).into_owned());
        }
    }
    for family in [
        "NotoSans-Regular",
        "NotoSansBengali-Regular",
        "NotoNaskhArabic-Regular",
    ] {
        assert!(
            embedded.iter().any(|n| n.ends_with(family)),
            "{family} not embedded: {embedded:?}"
        );
    }
}

#[test]
fn export_is_deterministic() {
    assert_eq!(
        render(Conformance::PdfA2aAndUa1),
        render(Conformance::PdfA2aAndUa1)
    );
}

#[test]
fn latin_heading_and_paragraph_read_back() {
    let blocks = blocks();
    assert_eq!(blocks[0].role, "H1");
    assert_eq!(blocks[0].text, "Treasury Liquidity Report");
    assert_eq!(
        blocks[1].text,
        "The Liquidity Coverage Ratio stood at 148.2% at quarter end."
    );
}

#[test]
fn bangla_reads_back_intact() {
    let blocks = blocks();
    assert_eq!(
        find(&blocks, "bn", 0).text,
        "বাংলাদেশ ব্যাংকের তারল্য প্রতিবেদন অনুযায়ী ব্যাংকের অবস্থান শক্তিশালী।"
    );
}

#[test]
fn bangla_conjuncts_and_reordered_vowel_signs_read_back_intact() {
    let blocks = blocks();
    assert_eq!(
        find(&blocks, "bn", 1).text,
        "ক্ষ জ্ঞ ত্র শ্র স্ত্র ন্দ্র কি কী কে কৈ কো কৌ"
    );
}

#[test]
fn arabic_reads_back_in_logical_order() {
    let blocks = blocks();
    assert_eq!(find(&blocks, "ar", 0).text, "التقرير المالي للخزينة");
    assert_eq!(find(&blocks, "ar", 1).text, "نسبة تغطية السيولة مرتفعة");
}
