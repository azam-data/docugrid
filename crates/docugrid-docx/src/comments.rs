//! Word's own comments (Phase TC): where each starts and ends in the text,
//! `comments.xml` with who said what, and `commentsExtended.xml`, which says
//! what answers what and what is resolved.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use docugrid_ast::{Block, Comment, CommentId, Document, Inline, Marks};

use super::esc;

const REL_COMMENTS: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments";
const REL_EXTENDED: &str =
    "http://schemas.microsoft.com/office/2011/relationships/commentsExtended";
const TYPE_COMMENTS: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.comments+xml";
const TYPE_EXTENDED: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.commentsExtended+xml";

/// A comment and its answers: Word has them all at the same words, each with
/// a number of its own.
struct Thread {
    /// The number of the comment; its answers have the next ones.
    first: usize,
    count: usize,
    /// How many texts that name it are still to be written.
    left: usize,
    open: bool,
}

/// The comments still to be written in the text.
#[derive(Default)]
pub(crate) struct Comments {
    threads: BTreeMap<String, Thread>,
    /// The comments on a whole block, by the block.
    whole: BTreeMap<String, Vec<String>>,
}

impl Thread {
    fn start(&mut self) -> String {
        if std::mem::replace(&mut self.open, true) {
            return String::new();
        }
        self.each(|n| format!("<w:commentRangeStart w:id=\"{n}\"/>"))
    }

    fn end(&self) -> String {
        self.each(|n| {
            format!(
                "<w:commentRangeEnd w:id=\"{n}\"/><w:r><w:commentReference w:id=\"{n}\"/></w:r>"
            )
        })
    }

    fn each(&self, xml: impl Fn(usize) -> String) -> String {
        (self.first..self.first + self.count).map(xml).collect()
    }
}

impl Comments {
    /// The comments of `document`, numbered from `first` on.
    pub(crate) fn new(document: &Document, mut first: usize) -> Self {
        let mut out = Self::default();
        for c in &document.comments {
            let count = 1 + c.replies.len();
            let thread = Thread {
                first,
                count,
                left: 0,
                open: false,
            };
            out.threads.insert(c.id.to_string(), thread);
            first += count;
        }
        for block in document.sections.iter().flat_map(|s| &s.blocks) {
            for id in block.commented_runs().into_iter().flatten() {
                if let Some(t) = out.threads.get_mut(id.as_str()) {
                    t.left += 1;
                }
            }
        }
        for c in &document.comments {
            let id = c.id.to_string();
            if out.threads.get(&id).is_some_and(|t| t.left == 0) {
                let block = c.block.to_string();
                out.whole.entry(block).or_default().push(id);
            }
        }
        out
    }

    /// What stands before and after a text with these marks: the starts and
    /// ends of the comments that start or end there.
    pub(crate) fn around(&mut self, marks: &Marks) -> (String, String) {
        let (mut before, mut after) = (String::new(), String::new());
        for id in &marks.comments {
            let Some(t) = self.threads.get_mut(id.as_str()).filter(|t| t.left > 0) else {
                continue;
            };
            before.push_str(&t.start());
            t.left -= 1;
            if t.left == 0 {
                after.push_str(&t.end());
            }
        }
        (before, after)
    }

    /// The text `gone` is not written: its comments go to the text after it.
    pub(crate) fn skip(&mut self, gone: &[CommentId], next: Option<&mut Inline>) {
        let Some(Inline::Text { marks, .. }) = next else {
            return;
        };
        for id in gone {
            if !marks.comments.contains(id) {
                marks.comments.push(id.clone());
            } else if let Some(t) = self.threads.get_mut(id.as_str()) {
                t.left = t.left.saturating_sub(1);
            }
        }
    }

    /// Whether there are comments on the whole of `block`.
    pub(crate) fn has(&self, block: &Block) -> bool {
        self.whole.contains_key(block.id.as_str())
    }

    /// Puts the comments on the whole of `block` round what was written of it
    /// (`out` from `start` on).
    pub(crate) fn on_block(&mut self, block: &Block, out: &mut String, start: usize) {
        let Some(ids) = self.whole.remove(block.id.as_str()) else {
            return;
        };
        // The mark of a comment stands in a paragraph.
        let Some(end) = out[start..].rfind("</w:p>") else {
            return;
        };
        let (mut before, mut after) = (String::new(), String::new());
        for id in ids {
            if let Some(t) = self.threads.get_mut(&id) {
                before.push_str(&t.start());
                after.push_str(&t.end());
            }
        }
        out.insert_str(start + end, &after);
        out.insert_str(start, &before);
    }
}

/// Word reads `w:date` as the writer's own time, with no zone: the date and
/// time as written, if it is one.
pub(crate) fn date(created: &str) -> Option<&str> {
    let at = created.get(..19)?;
    let fits = at.bytes().zip(b"0000-00-00T00:00:00").all(|(b, p)| {
        if *p == b'0' {
            b.is_ascii_digit()
        } else {
            b == *p
        }
    });
    fits.then_some(at)
}

fn initials(author: &str) -> String {
    let first = |w: &str| w.chars().next();
    author
        .split_whitespace()
        .filter_map(first)
        .take(3)
        .collect()
}

/// A number that Word knows a comment's last paragraph by.
fn para_id(n: usize) -> String {
    format!("{:08X}", 0x0D0C_0000 + n)
}

fn said(n: usize, author: &str, created: &str, text: &str) -> String {
    let mut s = format!(
        "<w:comment w:id=\"{n}\" w:author=\"{}\" w:initials=\"{}\"",
        esc(author),
        esc(&initials(author))
    );
    if let Some(at) = date(created) {
        let _ = write!(s, " w:date=\"{at}Z\"");
    }
    s.push('>');
    let lines: Vec<&str> = text.split('\n').collect();
    for (i, line) in lines.iter().enumerate() {
        let id = if i + 1 == lines.len() {
            format!(" w14:paraId=\"{}\"", para_id(n))
        } else {
            String::new()
        };
        let _ = write!(
            s,
            "<w:p{id}><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
            esc(line)
        );
    }
    s.push_str("</w:comment>");
    s
}

/// One of the two parts: its name, its type, its relation, its XML.
pub(crate) type Part = (&'static str, &'static str, &'static str, String);

/// The parts that hold what the comments say; none for a report without.
pub(crate) fn parts(comments: &[Comment]) -> Vec<Part> {
    if comments.is_empty() {
        return Vec::new();
    }
    let root = |name: &str, body: &str| {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<{name} xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\" xmlns:w15=\"http://schemas.microsoft.com/office/word/2012/wordml\" mc:Ignorable=\"w14 w15\">{body}</{name}>"
        )
    };
    let (mut text, mut extended) = (String::new(), String::new());
    let mut n = 0;
    for c in comments {
        let first = para_id(n);
        let done = u8::from(c.resolved);
        text.push_str(&said(n, &c.author, &c.created, &c.text));
        let _ = write!(
            extended,
            "<w15:commentEx w15:paraId=\"{first}\" w15:done=\"{done}\"/>"
        );
        n += 1;
        for r in &c.replies {
            text.push_str(&said(n, &r.author, &r.created, &r.text));
            let _ = write!(
                extended,
                "<w15:commentEx w15:paraId=\"{}\" w15:paraIdParent=\"{first}\" w15:done=\"{done}\"/>",
                para_id(n)
            );
            n += 1;
        }
    }
    vec![
        (
            "comments.xml",
            TYPE_COMMENTS,
            REL_COMMENTS,
            root("w:comments", &text),
        ),
        (
            "commentsExtended.xml",
            TYPE_EXTENDED,
            REL_EXTENDED,
            root("w15:commentsEx", &extended),
        ),
    ]
}
