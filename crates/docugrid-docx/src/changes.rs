//! Word's own tracked changes (Phase TC): `w:ins` and `w:del` round what was
//! put in or taken out, in the end of a paragraph too, and `w:rPrChange` and
//! `w:pPrChange` with how it looked before.

use std::cell::Cell;

use docugrid_ast::{Block, BlockContent, BlockTrack, Change, LookChange, Track};

use super::comments::date;
use super::esc;

/// Numbers the changes, far from the numbers of bookmarks and comments.
#[derive(Debug)]
pub(crate) struct Changes {
    next: Cell<u32>,
}

impl Default for Changes {
    fn default() -> Self {
        Self {
            next: Cell::new(1_000_000),
        }
    }
}

impl Changes {
    /// The attributes every change has.
    fn by(&self, author: &str, at: &str) -> String {
        let id = self.next.replace(self.next.get() + 1);
        let at = date(at).map_or_else(String::new, |at| format!(" w:date=\"{at}Z\""));
        format!("w:id=\"{id}\" w:author=\"{}\"{at}", esc(author))
    }

    /// `runs` (runs and equations) as the change they are.
    pub(crate) fn runs(&self, track: &Track, runs: String) -> String {
        if track.is_none() || runs.is_empty() {
            return runs;
        }
        let mut s = runs;
        if let Some(Change { author, at }) = &track.deleted {
            // Text taken out has elements of its own.
            for (from, to) in [("w:t>", "w:delText>"), ("w:instrText>", "w:delInstrText>")] {
                s = s.replace(&format!("</{from}"), &format!("</{to}"));
                let (open, to) = (from.trim_end_matches('>'), to.trim_end_matches('>'));
                for next in [">", " "] {
                    s = s.replace(&format!("<{open}{next}"), &format!("<{to}{next}"));
                }
            }
            s = format!("<w:del {}>{s}</w:del>", self.by(author, at));
        }
        if let Some(Change { author, at }) = &track.inserted {
            s = format!("<w:ins {}>{s}</w:ins>", self.by(author, at));
        }
        s
    }

    fn signs(&self, inserted: Option<&Change>, deleted: Option<&Change>) -> String {
        let mut s = String::new();
        for (tag, change) in [("ins", inserted), ("del", deleted)] {
            if let Some(Change { author, at }) = change {
                s.push_str(&format!("<w:{tag} {}/>", self.by(author, at)));
            }
        }
        s
    }

    /// In a paragraph's properties: that its end was put in or taken out.
    pub(crate) fn end(&self, inserted: Option<&Change>, deleted: Option<&Change>) -> String {
        let signs = self.signs(inserted, deleted);
        if signs.is_empty() {
            signs
        } else {
            format!("<w:rPr>{signs}</w:rPr>")
        }
    }

    /// Last in the properties (`tag`: `w:rPr` or `w:pPr`) of what looks
    /// different now: its properties before.
    pub(crate) fn look(&self, tag: &str, author: &str, at: &str, was: &str) -> String {
        format!(
            "<{tag}Change {}><{tag}>{was}</{tag}></{tag}Change>",
            self.by(author, at)
        )
    }

    /// A block put in or taken out whole: every run, end of a paragraph and
    /// row of a table in `xml`. A break between Word's sections stays as it
    /// is, or the text before would take the look of the next one.
    pub(crate) fn whole(&self, track: &BlockTrack, xml: &str) -> String {
        let (inserted, deleted) = (track.inserted.as_ref(), track.deleted.as_ref());
        let runs = Track {
            inserted: inserted.cloned(),
            deleted: deleted.cloned(),
        };
        let mut out = String::with_capacity(xml.len() * 2);
        let mut rest = xml;
        while let Some(at) = rest.find('<') {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            // Up to and with `end`.
            let until = |end: &str| rest.find(end).map_or(rest.len(), |n| n + end.len());
            let taken = if rest.starts_with("<w:r>") {
                let n = until("</w:r>");
                out.push_str(&self.runs(&runs, rest[..n].to_owned()));
                n
            } else if rest.starts_with("<m:oMath>") {
                let n = until("</m:oMath>");
                out.push_str(&self.runs(&runs, rest[..n].to_owned()));
                n
            } else if rest.starts_with("<w:p><w:pPr>") {
                let n = until("</w:pPr>");
                let props = &rest[..n];
                if props.contains("<w:sectPr") {
                    out.push_str(props);
                } else {
                    out.push_str(props.trim_end_matches("</w:pPr>"));
                    out.push_str(&self.end(inserted, deleted));
                    out.push_str("</w:pPr>");
                }
                n
            } else if rest.starts_with("<w:p>") {
                let end = self.end(inserted, deleted);
                out.push_str(&format!("<w:p><w:pPr>{end}</w:pPr>"));
                "<w:p>".len()
            } else if rest.starts_with("</w:trPr>") {
                out.push_str(&self.signs(inserted, deleted));
                out.push_str("</w:trPr>");
                "</w:trPr>".len()
            } else {
                let n = until(">");
                out.push_str(&rest[..n]);
                n
            };
            rest = &rest[taken..];
        }
        out.push_str(rest);
        out
    }
}

/// `block` as it looked before `change`, with the text it has now.
pub(crate) fn before(block: &Block, change: &LookChange) -> Block {
    let mut was = change.was.block(&block.id);
    was.lang = block.lang;
    let text = match &block.content {
        BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } => inlines,
        _ => return was,
    };
    if let BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } =
        &mut was.content
    {
        inlines.clone_from(text);
    }
    was
}
