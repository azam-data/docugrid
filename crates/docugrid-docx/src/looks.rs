//! The looks of a group's documents in one Word file (Phase MD). Word knows a
//! style by its name, for the whole file. A document that shows its styles as
//! the first one does shares them; for another look there is a set of its
//! own, "heading 1 (2)" beside "heading 1", so that a change to a style in
//! Word still changes all of it in the documents that look so.

use std::fmt::Write as _;

/// The styles of the documents written so far, each look once.
#[derive(Default)]
pub(crate) struct Looks {
    /// `word/styles.xml` as each look by itself would have it.
    sets: Vec<String>,
}

/// One of them. The first has the plain names.
#[derive(Clone, Copy)]
pub(crate) struct Look(usize);

const NAMED: [&str; 3] = ["<w:pStyle", "<w:rStyle", "<w:tblStyle"];
/// The one style that all looks share.
const SHARED: &str = "TableNormal";

impl Looks {
    /// The look whose styles are `styles`.
    pub(crate) fn of(&mut self, styles: String) -> Look {
        let known = self.sets.iter().position(|s| *s == styles);
        Look(known.unwrap_or_else(|| {
            self.sets.push(styles);
            self.sets.len() - 1
        }))
    }

    /// `word/styles.xml` for the file.
    pub(crate) fn into_styles(self) -> String {
        const END: &str = "</w:styles>";
        let mut sets = self.sets.into_iter();
        let mut out = sets.next().unwrap_or_default();
        if out.ends_with(END) {
            out.truncate(out.len() - END.len());
        }
        for (n, set) in sets.enumerate() {
            out.push_str(&Look(n + 1).styles(&set));
        }
        out.push_str(END);
        out
    }
}

/// What stands between `from` and `to` in `xml`.
fn between<'a>(xml: &'a str, from: &str, to: &str) -> Option<&'a str> {
    let rest = &xml[xml.find(from)? + from.len()..];
    rest.find(to).map(|end| &rest[..end])
}

impl Look {
    /// The end of its styles' ids.
    fn end(self) -> String {
        format!("-look{}", self.0 + 1)
    }

    /// Has the paragraphs, words and tables of `xml` name this look's styles.
    pub(crate) fn put_on(self, xml: &mut String) {
        if self.0 == 0 {
            return;
        }
        let end = self.end();
        for named in NAMED {
            *xml = with_ends(xml, &format!("{named} w:val=\""), &end);
        }
        // A paragraph that names no style has the file's usual one.
        let normal = format!("<w:pStyle w:val=\"Normal{end}\"/>");
        let mut out = String::with_capacity(xml.len() + xml.len() / 8);
        let mut paragraphs = xml.split("<w:p>");
        out.push_str(paragraphs.next().unwrap_or_default());
        for rest in paragraphs {
            out.push_str("<w:p>");
            match rest.strip_prefix("<w:pPr>") {
                Some(props) if props.starts_with("<w:pStyle") => out.push_str(rest),
                Some(props) => {
                    let _ = write!(out, "<w:pPr>{normal}{props}");
                }
                None => {
                    let _ = write!(out, "<w:pPr>{normal}</w:pPr>{rest}");
                }
            }
        }
        *xml = out;
    }

    /// The styles of `set`, the styles of a whole file, under ids and names
    /// of their own. What the file says for all text goes in its Normal.
    fn styles(self, set: &str) -> String {
        let end = self.end();
        let words = between(set, "<w:rPrDefault>", "</w:rPrDefault>").unwrap_or_default();
        let paragraph = between(set, "<w:pPrDefault>", "</w:pPrDefault>").unwrap_or_default();
        let mut out = String::new();
        for style in set.split("<w:style ").skip(1) {
            let style = style.split("</w:style>").next().unwrap_or_default();
            if style.contains(&format!("w:styleId=\"{SHARED}\"")) {
                continue;
            }
            let mut s = format!("<w:style {style}");
            if s.contains("w:styleId=\"Normal\"") {
                s = s.replace(" w:default=\"1\"", "");
                s.push_str(paragraph);
                s.push_str(words);
            }
            if !s.contains(" w:customStyle=") {
                s = s.replacen("<w:style ", "<w:style w:customStyle=\"1\" ", 1);
            }
            for named in [" w:styleId=\"", "<w:basedOn w:val=\"", "<w:next w:val=\""] {
                s = with_ends(&s, named, &end);
            }
            s = s.replace(&format!("\"{SHARED}{end}\""), &format!("\"{SHARED}\""));
            s = with_ends(&s, "<w:name w:val=\"", &format!(" ({})", self.0 + 1));
            out.push_str(&s);
            out.push_str("</w:style>\n");
        }
        out
    }
}

/// `xml` with `end` at the end of each value that starts after `before`.
fn with_ends(xml: &str, before: &str, end: &str) -> String {
    let mut out = String::with_capacity(xml.len() + 64);
    let mut pieces = xml.split(before);
    out.push_str(pieces.next().unwrap_or_default());
    for piece in pieces {
        let (value, rest) = piece.split_once('"').unwrap_or((piece, ""));
        let _ = write!(out, "{before}{value}{end}\"{rest}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_look_has_styles_of_its_own() {
        let set = |size: u8| {
            format!(
                "<w:styles><w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val=\"{size}\"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr/></w:pPrDefault></w:docDefaults><w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style><w:style w:type=\"paragraph\" w:styleId=\"Title\"><w:name w:val=\"Title\"/><w:basedOn w:val=\"Normal\"/></w:style></w:styles>"
            )
        };
        let mut looks = Looks::default();
        let (first, second, again) = (looks.of(set(20)), looks.of(set(24)), looks.of(set(20)));
        assert_eq!((first.0, second.0, again.0), (0, 1, 0));
        let mut text = "<w:p><w:pPr><w:pStyle w:val=\"Title\"/></w:pPr></w:p><w:p><w:pPr><w:jc/></w:pPr></w:p><w:p><w:r/></w:p>".to_owned();
        let as_it_was = text.clone();
        first.put_on(&mut text);
        assert_eq!(text, as_it_was);
        second.put_on(&mut text);
        assert_eq!(
            text,
            "<w:p><w:pPr><w:pStyle w:val=\"Title-look2\"/></w:pPr></w:p><w:p><w:pPr><w:pStyle w:val=\"Normal-look2\"/><w:jc/></w:pPr></w:p><w:p><w:pPr><w:pStyle w:val=\"Normal-look2\"/></w:pPr><w:r/></w:p>"
        );
        let styles = looks.into_styles();
        assert!(styles.contains("w:styleId=\"Normal-look2\"><w:name w:val=\"Normal (2)\"/><w:pPr/><w:rPr><w:sz w:val=\"24\"/></w:rPr></w:style>"), "{styles}");
        assert!(styles.contains("<w:basedOn w:val=\"Normal-look2\"/>"));
        assert_eq!(styles.matches("w:default=\"1\"").count(), 1);
        assert_eq!(styles.matches("</w:styles>").count(), 1);
    }
}
