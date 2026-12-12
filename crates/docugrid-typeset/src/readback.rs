//! Tagged-PDF text read-back.
//!
//! The Phase 0 exit gate asks for *intact Bangla/Arabic `/ToUnicode`
//! read-back*: a PDF that DocuGrid exports must give back the original text
//! when a screen reader, a search tool or Acrobat's Reflow mode reads it. This
//! module reads text the way an assistive tool does:
//!
//! 1. Each page's content stream is split into marked-content sequences
//!    (`/Span <</MCID n>> BDC … EMC`).
//! 2. Glyph codes are mapped to Unicode through each font's `/ToUnicode`
//!    CMap. A `/Span <</ActualText …>>` cluster (used for Bangla conjuncts and
//!    reordered vowel signs) replaces the glyphs it wraps.
//! 3. The structure tree (`/StructTreeRoot`) is walked in logical order, and
//!    each paragraph-level element yields one [`TaggedBlock`].
//! 4. Glyphs of right-to-left paragraphs are drawn in visual order, so the
//!    paragraph's glyph clusters are reversed back into logical order.
//!
//! It is deliberately small: it understands what Typst/krilla emit, not every
//! PDF in the wild. It is test and audit tooling, not a general PDF parser.

use std::collections::HashMap;

use lopdf::content::Content;
use lopdf::{Dictionary, Document, Object, ObjectId};

/// Upper bound on any single decompressed stream (content or CMap).
const MAX_STREAM_BYTES: usize = 64 * 1024 * 1024;
/// Upper bound on structure-tree depth, to stop reference cycles.
const MAX_TREE_DEPTH: usize = 64;

/// Errors from [`extract_tagged_text`].
#[derive(Debug, thiserror::Error)]
pub enum ReadbackError {
    /// The PDF could not be parsed.
    #[error("PDF could not be parsed: {0}")]
    Parse(#[from] lopdf::Error),
    /// The PDF has no structure tree, so it is not a tagged PDF.
    #[error("PDF is not tagged (no /StructTreeRoot)")]
    NotTagged,
}

/// One paragraph-level structure element and the text it reads as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaggedBlock {
    /// Structure role, e.g. `H1` or `P`.
    pub role: String,
    /// `/Lang` of the element (or inherited from an ancestor), if any.
    pub lang: Option<String>,
    /// Text in logical (reading) order.
    pub text: String,
}

/// Reads every paragraph-level element of a tagged PDF in reading order.
pub fn extract_tagged_text(pdf: &[u8]) -> Result<Vec<TaggedBlock>, ReadbackError> {
    let doc = Document::load_mem(pdf)?;
    let root_ref = doc
        .catalog()?
        .get(b"StructTreeRoot")
        .map_err(|_| ReadbackError::NotTagged)?;
    let (_, root) = doc.dereference(root_ref)?;

    let mut marked = HashMap::new();
    for page_id in doc.get_pages().values() {
        collect_page(&doc, *page_id, &mut marked)?;
    }

    let mut blocks = Vec::new();
    let root = root.as_dict().map_err(|_| ReadbackError::NotTagged)?;
    if let Ok(kids) = root.get(b"K") {
        walk(&doc, kids, None, None, &marked, &mut blocks, None, 0);
    }
    Ok(blocks)
}

/// Text of one marked-content sequence, as atomic clusters in drawing order.
type Clusters = Vec<String>;

/// Glyph-code to Unicode mapping of one font.
type ToUnicode = HashMap<u32, String>;

fn collect_page(
    doc: &Document,
    page_id: ObjectId,
    out: &mut HashMap<(ObjectId, i64), Clusters>,
) -> Result<(), ReadbackError> {
    let mut cmaps: HashMap<Vec<u8>, ToUnicode> = HashMap::new();
    for (name, font) in doc.get_page_fonts(page_id)? {
        cmaps.insert(name, font_to_unicode(doc, font));
    }
    let data = doc.get_page_content_with_limit(page_id, MAX_STREAM_BYTES)?;
    let content = Content::decode(&data)?;

    enum Frame {
        Mcid(i64, Clusters),
        ActualText(String),
        Other,
    }
    let mut stack: Vec<Frame> = Vec::new();
    let mut font: Option<Vec<u8>> = None;

    for op in content.operations {
        match op.operator.as_str() {
            "BDC" | "BMC" => {
                let props = op.operands.get(1).map(|o| doc.dereference(o).map(|x| x.1));
                let props = match props {
                    Some(Ok(Object::Dictionary(d))) => Some(d),
                    _ => None,
                };
                let frame = match props {
                    Some(d) if d.has(b"MCID") => {
                        let n = d.get(b"MCID").and_then(Object::as_i64).unwrap_or(-1);
                        Frame::Mcid(n, Vec::new())
                    }
                    Some(d) if d.has(b"ActualText") => Frame::ActualText(
                        d.get(b"ActualText")
                            .ok()
                            .and_then(|o| o.as_str().ok())
                            .map(decode_text_string)
                            .unwrap_or_default(),
                    ),
                    _ => Frame::Other,
                };
                stack.push(frame);
            }
            "EMC" => match stack.pop() {
                Some(Frame::Mcid(n, clusters)) => {
                    out.entry((page_id, n)).or_default().extend(clusters);
                }
                Some(Frame::ActualText(text)) => push_cluster(&mut stack, text),
                _ => {}
            },
            "Tf" => {
                font = op
                    .operands
                    .first()
                    .and_then(|o| o.as_name().ok())
                    .map(<[u8]>::to_vec);
            }
            "Tj" | "'" | "\"" | "TJ" => {
                // Glyphs inside an ActualText span are replaced by that text.
                if stack.iter().any(|f| matches!(f, Frame::ActualText(_))) {
                    continue;
                }
                let Some(map) = font.as_ref().and_then(|f| cmaps.get(f)) else {
                    continue;
                };
                for bytes in shown_strings(&op.operator, &op.operands) {
                    for pair in bytes.chunks(2) {
                        let code = pair.iter().fold(0u32, |acc, b| (acc << 8) | u32::from(*b));
                        if let Some(text) = map.get(&code) {
                            push_cluster(&mut stack, text.clone());
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn push_cluster(stack: &mut [Frame], text: String) {
        for frame in stack.iter_mut().rev() {
            if let Frame::Mcid(_, clusters) = frame {
                clusters.push(text);
                return;
            }
        }
    }
    Ok(())
}

fn shown_strings<'a>(operator: &str, operands: &'a [Object]) -> Vec<&'a [u8]> {
    let string = |o: &'a Object| match o {
        Object::String(s, _) => Some(s.as_slice()),
        _ => None,
    };
    match operator {
        "TJ" => operands
            .first()
            .and_then(|o| o.as_array().ok())
            .map(|arr| arr.iter().filter_map(string).collect())
            .unwrap_or_default(),
        _ => operands.last().and_then(string).into_iter().collect(),
    }
}

fn font_to_unicode(doc: &Document, font: &Dictionary) -> ToUnicode {
    let stream = font
        .get(b"ToUnicode")
        .ok()
        .and_then(|o| doc.dereference(o).ok())
        .and_then(|(_, o)| o.as_stream().ok());
    let Some(stream) = stream else {
        return ToUnicode::new();
    };
    let data = stream
        .decompressed_content_with_limit(MAX_STREAM_BYTES)
        .unwrap_or_else(|_| stream.content.clone());
    parse_cmap(&data)
}

/// Parses the `bfchar` / `bfrange` sections of a ToUnicode CMap.
fn parse_cmap(data: &[u8]) -> ToUnicode {
    #[derive(Debug)]
    enum Tok {
        Hex(Vec<u8>),
        Open,
        Close,
        Word(String),
    }
    let mut toks = Vec::new();
    let mut i = 0;
    while i < data.len() {
        match data[i] {
            b'<' => {
                let end = data[i + 1..]
                    .iter()
                    .position(|&b| b == b'>')
                    .map(|p| i + 1 + p);
                let Some(end) = end else { break };
                let hex: Vec<u8> = data[i + 1..end]
                    .iter()
                    .copied()
                    .filter(u8::is_ascii_hexdigit)
                    .collect();
                let bytes = hex
                    .chunks(2)
                    .filter_map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok())
                    .collect();
                toks.push(Tok::Hex(bytes));
                i = end + 1;
            }
            b'[' => {
                toks.push(Tok::Open);
                i += 1;
            }
            b']' => {
                toks.push(Tok::Close);
                i += 1;
            }
            b if b.is_ascii_alphabetic() => {
                let start = i;
                while i < data.len() && data[i].is_ascii_alphanumeric() {
                    i += 1;
                }
                toks.push(Tok::Word(
                    String::from_utf8_lossy(&data[start..i]).into_owned(),
                ));
            }
            _ => i += 1,
        }
    }

    let code = |b: &[u8]| b.iter().fold(0u32, |acc, x| (acc << 8) | u32::from(*x));
    let mut map = ToUnicode::new();
    let mut it = toks.into_iter().peekable();
    while let Some(tok) = it.next() {
        let Tok::Word(w) = tok else { continue };
        match w.as_str() {
            "beginbfchar" => {
                while let (Some(Tok::Hex(src)), Some(Tok::Hex(dst))) = (it.next(), it.next()) {
                    map.insert(code(&src), utf16be(&dst));
                    if matches!(it.peek(), Some(Tok::Word(_))) {
                        break;
                    }
                }
            }
            "beginbfrange" => {
                while let (Some(Tok::Hex(lo)), Some(Tok::Hex(hi))) = (it.next(), it.next()) {
                    let (lo, hi) = (code(&lo), code(&hi));
                    if hi < lo || hi - lo > 0xFFFF {
                        break;
                    }
                    match it.next() {
                        Some(Tok::Hex(dst)) => {
                            let base = utf16_units(&dst);
                            for (offset, c) in (lo..=hi).enumerate() {
                                let mut units = base.clone();
                                if let Some(last) = units.last_mut() {
                                    *last = last.wrapping_add(offset as u16);
                                }
                                map.insert(c, String::from_utf16_lossy(&units));
                            }
                        }
                        Some(Tok::Open) => {
                            let mut c = lo;
                            while let Some(Tok::Hex(dst)) = it.next() {
                                map.insert(c, utf16be(&dst));
                                c += 1;
                            }
                        }
                        _ => break,
                    }
                    if matches!(it.peek(), Some(Tok::Word(_))) {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    map
}

fn utf16_units(bytes: &[u8]) -> Vec<u16> {
    bytes
        .chunks(2)
        .map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)]))
        .collect()
}

fn utf16be(bytes: &[u8]) -> String {
    String::from_utf16_lossy(&utf16_units(bytes))
}

/// Decodes a PDF text string (UTF-16BE with BOM, or PDFDocEncoding ≈ Latin-1).
fn decode_text_string(bytes: &[u8]) -> String {
    match bytes {
        [0xFE, 0xFF, rest @ ..] => utf16be(rest),
        _ => bytes.iter().map(|&b| char::from(b)).collect(),
    }
}

/// Roles that start a new block of text.
fn is_block_role(role: &str) -> bool {
    matches!(
        role,
        "P" | "H"
            | "H1"
            | "H2"
            | "H3"
            | "H4"
            | "H5"
            | "H6"
            | "LI"
            | "LBody"
            | "Lbl"
            | "TD"
            | "TH"
            | "Caption"
            | "Title"
            | "BlockQuote"
            | "Note"
    )
}

#[allow(clippy::too_many_arguments)]
fn walk(
    doc: &Document,
    obj: &Object,
    page: Option<ObjectId>,
    lang: Option<&str>,
    marked: &HashMap<(ObjectId, i64), Clusters>,
    blocks: &mut Vec<TaggedBlock>,
    mut current: Option<&mut (String, Option<String>, Clusters)>,
    depth: usize,
) {
    if depth > MAX_TREE_DEPTH {
        return;
    }
    let Ok((_, obj)) = doc.dereference(obj) else {
        return;
    };
    match obj {
        Object::Array(items) => {
            for item in items {
                walk(
                    doc,
                    item,
                    page,
                    lang,
                    marked,
                    blocks,
                    current.as_deref_mut(),
                    depth + 1,
                );
            }
        }
        Object::Integer(mcid) => {
            if let (Some(page), Some(cur)) = (page, current)
                && let Some(clusters) = marked.get(&(page, *mcid))
            {
                cur.2.extend(clusters.iter().cloned());
            }
        }
        Object::Dictionary(dict) => {
            let page = dict
                .get(b"Pg")
                .ok()
                .and_then(|o| o.as_reference().ok())
                .or(page);
            let ty = dict.get(b"Type").ok().and_then(|o| o.as_name().ok());
            if ty == Some(b"MCR".as_slice()) {
                if let Ok(mcid) = dict.get(b"MCID") {
                    walk(doc, mcid, page, lang, marked, blocks, current, depth + 1);
                }
                return;
            }
            let own_lang = dict
                .get(b"Lang")
                .ok()
                .and_then(|o| o.as_str().ok())
                .map(decode_text_string);
            let lang = own_lang.as_deref().or(lang);
            let role = dict
                .get(b"S")
                .ok()
                .and_then(|o| o.as_name().ok())
                .map(|n| String::from_utf8_lossy(n).into_owned())
                .unwrap_or_default();
            let Ok(kids) = dict.get(b"K") else { return };
            if current.is_none() && is_block_role(&role) {
                let mut block = (role, lang.map(str::to_owned), Clusters::new());
                walk(
                    doc,
                    kids,
                    page,
                    lang,
                    marked,
                    blocks,
                    Some(&mut block),
                    depth + 1,
                );
                let (role, lang, clusters) = block;
                blocks.push(TaggedBlock {
                    text: logical_text(clusters, lang.as_deref()),
                    role,
                    lang,
                });
            } else {
                walk(doc, kids, page, lang, marked, blocks, current, depth + 1);
            }
        }
        _ => {}
    }
}

/// Joins clusters into logical order, reversing right-to-left paragraphs.
fn logical_text(mut clusters: Clusters, lang: Option<&str>) -> String {
    let rtl_lang = lang.is_some_and(|l| {
        let primary = l.split(['-', '_']).next().unwrap_or_default();
        matches!(
            primary,
            "ar" | "fa" | "ur" | "he" | "ps" | "sd" | "ug" | "yi"
        )
    });
    let rtl_chars = clusters.iter().flat_map(|c| c.chars()).any(is_strong_rtl);
    if rtl_lang || rtl_chars && !clusters.iter().flat_map(|c| c.chars()).any(is_strong_ltr) {
        clusters.reverse();
    }
    let text: String = clusters.concat();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_strong_rtl(c: char) -> bool {
    matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF)
}

fn is_strong_ltr(c: char) -> bool {
    c.is_alphabetic() && !is_strong_rtl(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bfchar_and_both_bfrange_forms() {
        let cmap = b"2 beginbfchar\n<0001> <0054>\n<0002> <09AC09BE>\nendbfchar\n\
            2 beginbfrange\n<0010> <0012> <0041>\n<0020> <0021> [<0627> <FB01>]\nendbfrange";
        let map = parse_cmap(cmap);
        assert_eq!(map[&1], "T");
        assert_eq!(map[&2], "\u{09AC}\u{09BE}");
        assert_eq!(map[&0x11], "B");
        assert_eq!(map[&0x12], "C");
        assert_eq!(map[&0x20], "\u{0627}");
        assert_eq!(map[&0x21], "\u{FB01}");
    }

    #[test]
    fn rtl_paragraph_clusters_are_reversed_into_logical_order() {
        let visual = vec![
            "ي".to_owned(),
            "ب".to_owned(),
            "ر".to_owned(),
            "ع".to_owned(),
        ];
        assert_eq!(logical_text(visual, Some("ar")), "عربي");
        let ltr = vec!["a".to_owned(), "b".to_owned()];
        assert_eq!(logical_text(ltr, Some("en")), "ab");
    }

    #[test]
    fn text_strings_decode_utf16_and_latin1() {
        assert_eq!(decode_text_string(&[0xFE, 0xFF, 0x09, 0xAC]), "\u{09AC}");
        assert_eq!(decode_text_string(b"en"), "en");
    }
}
