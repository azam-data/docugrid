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

/// Text of every glyph on every page in drawing order, read only through each
/// font's `/ToUnicode` map, the way viewers that ignore `/ActualText` (such as
/// Firefox) copy it. The invisible filler U+2060 that DocuGrid maps to extra
/// glyphs of a cluster is dropped, as those viewers drop it.
fn glyph_text(pdf: &[u8]) -> String {
    use lopdf::{Document, Object};
    use std::collections::HashMap;

    fn hex_units(s: &str) -> Vec<u16> {
        (0..s.len() / 4)
            .map(|i| u16::from_str_radix(&s[i * 4..i * 4 + 4], 16).expect("well-formed PDF"))
            .collect()
    }

    fn to_unicode(doc: &Document, font: &lopdf::Dictionary) -> HashMap<u16, String> {
        let mut map = HashMap::new();
        let Ok(Object::Reference(id)) = font.get(b"ToUnicode") else {
            return map;
        };
        let stream = doc
            .get_object(*id)
            .expect("well-formed PDF")
            .as_stream()
            .expect("well-formed PDF");
        let data = stream
            .decompressed_content()
            .unwrap_or_else(|_| stream.content.clone());
        let cmap = String::from_utf8_lossy(&data);
        let tokens: Vec<&str> = cmap
            .split(|c: char| c.is_whitespace())
            .filter(|t| !t.is_empty())
            .collect();
        let hex = |t: &str| t.trim_start_matches('<').trim_end_matches('>').to_string();
        let mut i = 0;
        while i < tokens.len() {
            match tokens[i] {
                "beginbfchar" => {
                    i += 1;
                    while tokens[i] != "endbfchar" {
                        let src =
                            u16::from_str_radix(&hex(tokens[i]), 16).expect("well-formed PDF");
                        let dst = String::from_utf16(&hex_units(&hex(tokens[i + 1])))
                            .expect("well-formed PDF");
                        map.insert(src, dst);
                        i += 2;
                    }
                }
                "beginbfrange" => {
                    i += 1;
                    while tokens[i] != "endbfrange" {
                        let lo = u16::from_str_radix(&hex(tokens[i]), 16).expect("well-formed PDF");
                        let hi =
                            u16::from_str_radix(&hex(tokens[i + 1]), 16).expect("well-formed PDF");
                        let mut units = hex_units(&hex(tokens[i + 2]));
                        for code in lo..=hi {
                            map.insert(code, String::from_utf16(&units).expect("well-formed PDF"));
                            *units.last_mut().expect("well-formed PDF") += 1;
                        }
                        i += 3;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        map
    }

    let doc = Document::load_mem(pdf).expect("PDF parses");
    let mut out = String::new();
    for page in doc.get_pages().into_values() {
        let fonts: HashMap<Vec<u8>, HashMap<u16, String>> = doc
            .get_page_fonts(page)
            .expect("well-formed PDF")
            .into_iter()
            .map(|(name, font)| (name, to_unicode(&doc, font)))
            .collect();
        let content = doc
            .get_and_decode_page_content(page)
            .expect("well-formed PDF");
        let mut current = None;
        let mut show = |bytes: &[u8], map: Option<&HashMap<u16, String>>| {
            let Some(map) = map else { return };
            for pair in bytes.chunks(2) {
                if let [a, b] = pair
                    && let Some(text) = map.get(&u16::from_be_bytes([*a, *b]))
                {
                    out.push_str(text);
                }
            }
        };
        for op in content.operations {
            match op.operator.as_str() {
                "Tf" => current = op.operands[0].as_name().ok().map(<[u8]>::to_vec),
                "Tj" => {
                    let map = current.as_ref().and_then(|f| fonts.get(f));
                    show(op.operands[0].as_str().expect("well-formed PDF"), map);
                }
                "TJ" => {
                    let map = current.as_ref().and_then(|f| fonts.get(f));
                    for item in op.operands[0].as_array().expect("well-formed PDF") {
                        if let Ok(bytes) = item.as_str() {
                            show(bytes, map);
                        }
                    }
                }
                _ => {}
            }
        }
        out.push('\n');
    }
    out.replace('\u{2060}', "")
}

fn without_spaces(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

#[test]
fn bangla_glyph_text_has_no_repeated_letters() {
    // Firefox copies text from /ToUnicode alone. Each glyph must carry only its
    // own share of a cluster, or letters repeat ("ত্রৈত্রৈমি...").
    let text = without_spaces(&glyph_text(&render(Conformance::PdfA2aAndUa1)));
    for line in [
        "বাংলাদেশ ব্যাংকের তারল্য প্রতিবেদন অনুযায়ী ব্যাংকের অবস্থান শক্তিশালী।",
        "ক্ষ জ্ঞ ত্র শ্র স্ত্র ন্দ্র কি কী কে কৈ কো কৌ",
    ] {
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
