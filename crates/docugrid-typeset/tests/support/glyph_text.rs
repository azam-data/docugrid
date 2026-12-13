//! Reading text out of a PDF the way PDF viewers copy it.

// Each test binary uses only some of these helpers.
#![allow(dead_code)]

use lopdf::{Dictionary, Document, Object};
use std::collections::HashMap;

/// Text of every glyph on every page in drawing order, read only through each
/// font's `/ToUnicode` map, the way viewers that ignore `/ActualText` (such as
/// Firefox and many desktop PDF readers) copy it.
pub fn glyph_text(pdf: &[u8]) -> String {
    joined(&walk(pdf, false))
}

/// Text on every page the way viewers that read `/ActualText` (Acrobat,
/// Chrome, Edge, SumatraPDF) copy it: a marked span with `/ActualText`
/// stands for all the glyphs inside it.
pub fn actual_text(pdf: &[u8]) -> String {
    joined(&walk(pdf, true))
}

/// One glyph as a viewer that ignores `/ActualText` sees it.
pub struct GlyphPiece {
    /// The font's `/BaseFont`, such as `ABCDEF+NotoSansBengali-Regular`.
    pub font: String,
    /// The glyph's width from the font's `/W` array, in thousandths of an em.
    pub width: f32,
    /// The glyph's text from the font's `/ToUnicode` map.
    pub text: String,
}

/// Every glyph that has text, in drawing order.
pub fn glyph_pieces(pdf: &[u8]) -> Vec<GlyphPiece> {
    walk(pdf, false).into_iter().flatten().collect()
}

struct FontInfo {
    name: String,
    to_unicode: HashMap<u16, String>,
    widths: HashMap<u16, f32>,
    default_width: f32,
}

fn joined(pages: &[Vec<GlyphPiece>]) -> String {
    let mut out = String::new();
    for page in pages {
        page.iter().for_each(|p| out.push_str(&p.text));
        out.push('\n');
    }
    out
}

/// The glyphs with text on each page, in drawing order.
fn walk(pdf: &[u8], honor_actual_text: bool) -> Vec<Vec<GlyphPiece>> {
    let mut pages = Vec::new();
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

    fn widths(doc: &Document, font: &Dictionary) -> (HashMap<u16, f32>, f32) {
        let mut map = HashMap::new();
        let resolve = |o: &Object| match o {
            Object::Reference(id) => doc.get_object(*id).expect("well-formed PDF").clone(),
            other => other.clone(),
        };
        let number = |o: &Object| match resolve(o) {
            Object::Integer(i) => i as f32,
            Object::Real(r) => r as f32,
            _ => 0.0,
        };
        let Ok(descendants) = font.get(b"DescendantFonts") else {
            return (map, 0.0);
        };
        let descendants = resolve(descendants);
        let Some(Object::Dictionary(cid)) = descendants
            .as_array()
            .ok()
            .and_then(|a| a.first())
            .map(resolve)
        else {
            return (map, 0.0);
        };
        let default_width = cid.get(b"DW").map(number).unwrap_or(1000.0);
        if let Ok(w) = cid.get(b"W") {
            let w = resolve(w);
            let items = w.as_array().expect("well-formed PDF");
            let mut i = 0;
            while i < items.len() {
                let first = number(&items[i]) as u16;
                match resolve(&items[i + 1]) {
                    Object::Array(list) => {
                        for (k, v) in list.iter().enumerate() {
                            map.insert(first + k as u16, number(v));
                        }
                        i += 2;
                    }
                    last => {
                        let last = number(&last) as u16;
                        let width = number(&items[i + 2]);
                        for c in first..=last {
                            map.insert(c, width);
                        }
                        i += 3;
                    }
                }
            }
        }
        (map, default_width)
    }

    fn decode(o: &Object) -> String {
        let bytes = o.as_str().expect("well-formed PDF");
        if let Some(units) = bytes.strip_prefix(&[0xFE, 0xFF]) {
            let units: Vec<u16> = units
                .chunks(2)
                .map(|p| u16::from_be_bytes([p[0], *p.get(1).unwrap_or(&0)]))
                .collect();
            String::from_utf16(&units).expect("well-formed PDF")
        } else {
            bytes.iter().map(|&b| char::from(b)).collect()
        }
    }

    let doc = Document::load_mem(pdf).expect("PDF parses");
    for page in doc.get_pages().into_values() {
        let fonts: HashMap<Vec<u8>, FontInfo> = doc
            .get_page_fonts(page)
            .expect("well-formed PDF")
            .into_iter()
            .map(|(name, font)| {
                let (widths, default_width) = widths(&doc, font);
                let info = FontInfo {
                    name: font
                        .get(b"BaseFont")
                        .and_then(|n| n.as_name())
                        .map(|n| String::from_utf8_lossy(n).into_owned())
                        .unwrap_or_default(),
                    to_unicode: to_unicode(&doc, font),
                    widths,
                    default_width,
                };
                (name, info)
            })
            .collect();
        let content = doc
            .get_and_decode_page_content(page)
            .expect("well-formed PDF");
        let mut current: Option<Vec<u8>> = None;
        // One entry per open marked-content sequence: whether it is an
        // `/ActualText` span.
        let mut marks: Vec<bool> = Vec::new();
        fn show(out: &mut Vec<GlyphPiece>, bytes: &[u8], font: Option<&FontInfo>) {
            let Some(font) = font else { return };
            for pair in bytes.chunks(2) {
                if let [a, b] = pair {
                    let code = u16::from_be_bytes([*a, *b]);
                    if let Some(text) = font.to_unicode.get(&code) {
                        out.push(GlyphPiece {
                            font: font.name.clone(),
                            width: font
                                .widths
                                .get(&code)
                                .copied()
                                .unwrap_or(font.default_width),
                            text: text.clone(),
                        });
                    }
                }
            }
        }
        let mut pieces = Vec::new();
        for op in content.operations {
            let hidden = marks.iter().any(|&m| m);
            match op.operator.as_str() {
                "Tf" => current = op.operands[0].as_name().ok().map(<[u8]>::to_vec),
                "Tj" => {
                    let font = current.as_ref().and_then(|f| fonts.get(f));
                    if !hidden {
                        show(
                            &mut pieces,
                            op.operands[0].as_str().expect("well-formed PDF"),
                            font,
                        );
                    }
                }
                "TJ" => {
                    let font = current.as_ref().and_then(|f| fonts.get(f));
                    for item in op.operands[0].as_array().expect("well-formed PDF") {
                        if let Ok(bytes) = item.as_str()
                            && !hidden
                        {
                            show(&mut pieces, bytes, font);
                        }
                    }
                }
                "BMC" => marks.push(false),
                "BDC" => {
                    let actual = match op.operands.get(1) {
                        Some(Object::Dictionary(d)) => d.get(b"ActualText").ok().map(decode),
                        _ => None,
                    };
                    match actual {
                        Some(text) if honor_actual_text => {
                            if !hidden {
                                pieces.push(GlyphPiece {
                                    font: String::new(),
                                    width: 0.0,
                                    text,
                                });
                            }
                            marks.push(true);
                        }
                        _ => marks.push(false),
                    }
                }
                "EMC" => {
                    marks.pop();
                }
                _ => {}
            }
        }
        pages.push(pieces);
    }
    pages
}

/// Characters that a plain-text editor shows as a box or not at all:
/// invisible format characters (zero-width spaces and joiners, word joiner,
/// direction marks, soft hyphen, byte order mark), the replacement
/// character, and private-use characters.
pub fn hidden_characters(text: &str) -> Vec<char> {
    text.chars()
        .filter(|&c| {
            matches!(c,
                '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{180E}'
                | '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}'
                | '\u{FEFF}'
                | '\u{FFF9}'..='\u{FFFD}'
                | '\u{E000}'..='\u{F8FF}'
                | '\u{F0000}'..)
        })
        .collect()
}
