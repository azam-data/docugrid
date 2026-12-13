//! Reading text out of a PDF the way viewers that ignore `/ActualText` do.

/// Text of every glyph on every page in drawing order, read only through each
/// font's `/ToUnicode` map, the way viewers that ignore `/ActualText` (such as
/// Firefox and many desktop PDF readers) copy it.
pub fn glyph_text(pdf: &[u8]) -> String {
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
    out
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
