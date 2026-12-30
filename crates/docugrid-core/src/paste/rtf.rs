//! Pictures in a copy from Word. Word's HTML only names files in its own
//! temporary folder, which DocuGrid never reads; the same copy's RTF holds
//! the pictures themselves, as hex. This finds them, in order.

const MAX_PICTURES: usize = 100;

/// Groups whose pictures are not in the copied text: a second copy for old
/// readers, bullet pictures, headers and footers, shape backgrounds.
const SKIP: [&str; 15] = [
    "nonshppict",
    "listpicture",
    "header",
    "headerl",
    "headerr",
    "headerf",
    "footer",
    "footerl",
    "footerr",
    "footerf",
    "background",
    "template",
    "themedata",
    "datastore",
    "colorschememapping",
];

/// The pictures in RTF text, in order: their bytes, or `None` for one in a
/// format DocuGrid can't show (Windows drawings: EMF, WMF).
pub(crate) fn pictures(rtf: &str) -> Vec<Option<Vec<u8>>> {
    let s = rtf.as_bytes();
    let mut found = Vec::new();
    if !s.starts_with(b"{\\rtf") {
        return found;
    }
    let mut depth = 0usize;
    // The depth of the group being left out.
    let mut skip = None;
    let mut i = 0;
    while i < s.len() && found.len() < MAX_PICTURES {
        match s[i] {
            b'\\' => i += 1, // an escaped brace or backslash, or a word
            b'}' => {
                if skip == Some(depth) {
                    skip = None;
                }
                depth = depth.saturating_sub(1);
            }
            b'{' => {
                depth += 1;
                let word = group_word(&s[i + 1..]);
                if skip.is_some() {
                    // Already left out.
                } else if SKIP.iter().any(|w| w.as_bytes() == word) {
                    skip = Some(depth);
                } else if word == b"pict" {
                    let end = group_end(s, i);
                    found.push(picture(&s[i + 1..end]));
                    depth -= 1;
                    i = end;
                }
            }
            _ => {}
        }
        i += 1;
    }
    found
}

/// The first word of a group, after its brace: `\pict`, `\*\shppict`.
fn group_word(s: &[u8]) -> &[u8] {
    let s = s.strip_prefix(b"\\*").unwrap_or(s);
    let Some(s) = s.strip_prefix(b"\\") else {
        return b"";
    };
    let end = s.iter().position(|b| !b.is_ascii_lowercase());
    &s[..end.unwrap_or(s.len())]
}

/// Where the brace is that closes the group opened at `at`.
fn group_end(s: &[u8], at: usize) -> usize {
    let mut depth = 0usize;
    let mut i = at;
    while i < s.len() {
        match s[i] {
            b'\\' => i += 1,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
        i += 1;
    }
    s.len()
}

/// The bytes of a `\pict` group.
fn picture(group: &[u8]) -> Option<Vec<u8>> {
    let mut hex = Vec::new();
    let mut known = false;
    // The groups inside hold the picture's properties, not its bytes.
    let mut depth = 0usize;
    let mut i = 0;
    while i < group.len() {
        match group[i] {
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            b'\\' => {
                let start = i + 1;
                let letters = group[start..]
                    .iter()
                    .take_while(|b| b.is_ascii_alphabetic());
                i = start + letters.count();
                let word = &group[start..i];
                if depth == 0 && word == b"bin" {
                    return None; // its bytes as they are, not as text
                }
                known |= depth == 0 && (word == b"pngblip" || word == b"jpegblip");
                if group.get(i) == Some(&b'-') {
                    i += 1;
                }
                i += group[i.min(group.len())..]
                    .iter()
                    .take_while(|b| b.is_ascii_digit())
                    .count();
                if group.get(i) == Some(&b' ') {
                    i += 1;
                }
                continue;
            }
            b if b.is_ascii_whitespace() || depth > 0 => {}
            b => hex.push(char::from(b).to_digit(16)?),
        }
        i += 1;
    }
    if !known || hex.len() < 16 || hex.len() % 2 == 1 {
        return None;
    }
    let byte = |two: &[u32]| u8::try_from(two[0] * 16 + two[1]).ok();
    hex.chunks_exact(2).map(byte).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_come_out_in_order_once_each() {
        let png = "89504e470d0a1a0a0001020304";
        let jpg = "ffd8ffe000104a464946000101";
        let (a, b) = png.split_at(10);
        let rtf = format!(
            "{{\\rtf1\\ansi{{\\*\\listtable{{\\*\\listpicture{{\\pict\\pngblip {png}}}}}}}{{\\header{{\\pict\\pngblip {png}}}}}
            text \\{{ {{\\*\\shppict{{\\pict{{\\*\\picprop{{\\sp{{\\sn a}}{{\\sv 1}}}}}}\\picw10\\pngblip\\bliptag-12{{\\*\\blipuid 00ff}}{a}\r\n{b}}}}}
            {{\\nonshppict{{\\pict\\wmetafile8 0102}}}}{{\\*\\shppict{{\\pict\\jpegblip {jpg}}}}}{{\\*\\shppict{{\\pict\\emfblip 0102030405060708}}}}}}"
        );
        let hex = |p: &Option<Vec<u8>>| {
            p.as_ref()
                .map(|p| p.iter().map(|b| format!("{b:02x}")).collect::<String>())
        };
        let found: Vec<_> = pictures(&rtf).iter().map(hex).collect();
        assert_eq!(found, [Some(png.to_owned()), Some(jpg.to_owned()), None]);
        assert!(pictures("not rtf {\\pict\\pngblip 00}").is_empty());
        let broken = format!("{{\\rtf1{{\\pict\\pngblip {}", "zz".repeat(20));
        assert_eq!(pictures(&broken), [None]);
        assert_eq!(pictures("{\\rtf1{\\pict\\pngblip\\bliptag"), [None]);
    }
}
