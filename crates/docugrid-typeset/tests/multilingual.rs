//! Phase 0 exit gate: intact Bangla / Arabic text read-back from the exported
//! tagged PDF (PDF/A-2a + PDF/UA-1).

use docugrid_typeset::{
    Conformance, PdfDate, RenderOptions, TaggedBlock, extract_tagged_text, render_pdf,
};

#[path = "support/glyph_text.rs"]
mod glyph_text;

use glyph_text::{actual_text, glyph_pieces, glyph_text, hidden_characters};

const FIXTURE: &str = include_str!("fixtures/multilingual.typ");

/// Every Bangla line of the fixture, as written.
const BANGLA_LINES: [&str; 4] = [
    "বাংলাদেশ ব্যাংকের তারল্য প্রতিবেদন অনুযায়ী ব্যাংকের অবস্থান শক্তিশালী।",
    "ক্ষ জ্ঞ ত্র শ্র স্ত্র ন্দ্র কি কী কে কৈ কো কৌ",
    "ত্রৈমাসিক প্রবৃদ্ধি দ্বারা শক্তিশালী অনুমোদিত ঝুঁকি",
    "জুড়ে খুচরা শৃঙ্খলাবদ্ধ পর্ষদ পর্যবেক্ষণ মোট আমানত ৳ 52,310",
];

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

fn without_spaces(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

#[test]
fn bangla_glyph_text_has_no_repeated_letters() {
    // Firefox copies text from /ToUnicode alone. Each glyph must carry only its
    // own share of a cluster, or letters repeat ("ত্রৈত্রৈমি...").
    let text = without_spaces(&glyph_text(&render(Conformance::PdfA2aAndUa1)));
    for line in BANGLA_LINES {
        assert!(
            text.contains(&without_spaces(line)),
            "Bangla line not found in glyph text: {line}\n{text}"
        );
    }
}

#[test]
fn arabic_glyph_text_has_each_letter_once() {
    // Arabic is drawn right to left, so compare the letters, not their order.
    let text = glyph_text(&render(Conformance::PdfA2aAndUa1));
    let arabic = |s: &str| {
        let mut v: Vec<char> = s
            .chars()
            .filter(|c| ('\u{0600}'..='\u{06FF}').contains(c))
            .collect();
        v.sort_unstable();
        v
    };
    assert_eq!(
        arabic(&text),
        arabic("التقرير المالي للخزينة نسبة تغطية السيولة مرتفعة")
    );
}

#[test]
fn copied_text_has_no_hidden_characters() {
    // A viewer that copies from /ToUnicode must not paste zero-width or
    // format characters, which Notepad and similar editors show as boxes.
    let text = glyph_text(&render(Conformance::PdfA2aAndUa1));
    let hidden = hidden_characters(&text);
    assert!(
        hidden.is_empty(),
        "hidden characters in copied text: {hidden:?}\n{text}"
    );
}

#[test]
fn bangla_copies_exactly_in_viewers_that_read_actual_text() {
    // Acrobat, Chrome, Edge and SumatraPDF copy a word wrapped in /ActualText
    // as written: every conjunct, ra and ba form, vowel sign and the taka
    // sign, with spaces only between words.
    let text = actual_text(&render(Conformance::PdfA2aAndUa1));
    for line in BANGLA_LINES {
        assert!(
            text.contains(line),
            "Bangla line not copied exactly: {line}\n{text}"
        );
    }
}

#[test]
fn bangla_text_sits_on_glyphs_that_take_up_room() {
    // Viewers that copy glyph by glyph put a space wherever one glyph's text
    // does not meet the next. A ra or ba form or a vowel sign drawn under or
    // over its letter takes up no room, so its text must ride with the
    // letter ("প্র", not "প ্র").
    let pieces = glyph_pieces(&render(Conformance::PdfA2aAndUa1));
    let stray: Vec<&str> = pieces
        .iter()
        .filter(|p| p.font.contains("Bengali") && p.width <= 0.0)
        .map(|p| p.text.as_str())
        .collect();
    assert!(
        stray.is_empty(),
        "Bangla text on glyphs that take up no room: {stray:?}"
    );
    assert!(
        pieces
            .iter()
            .any(|p| p.font.contains("Bengali") && p.text == "\u{09F3}"),
        "the taka sign is not copied as itself"
    );
}
