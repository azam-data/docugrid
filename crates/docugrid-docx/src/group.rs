//! The documents of a group in one Word file (Phase MD).
//!
//! They are written one after another, each by a writer of its own that goes
//! on in the parts of the file ([`Writer::next`]). What Word knows for the
//! whole file only (facing pages, hyphenation, where endnotes stand) is
//! worked out first ([`Whole`]). A document's contents list and index show
//! what its bookmark goes round. Numbers that start again in each document do
//! so by Word's own rules, so they stay right when the file is edited.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use docugrid_ast::EndnotePlace;
use docugrid_typeset::compile::Input;
use docugrid_typeset::group::Group;

use super::looks::Looks;
use super::{DocxError, DocxOutput, Writer, esc, list_field, pages_used};

/// What holds for the whole Word file, as far as the writers need it.
#[derive(Clone, Copy)]
pub(crate) struct Whole {
    /// Some even pages have headers or footers of their own, or something
    /// behind the text that changes sides.
    pub(crate) even_pages: bool,
    pub(crate) mirror_margins: bool,
    pub(crate) page_borders: bool,
    pub(crate) hyphenate: bool,
    pub(crate) endnotes_by_section: bool,
}

impl Whole {
    /// Of a report by itself.
    pub(crate) fn of(input: &Input<'_>) -> Self {
        let pages = || pages_used(input);
        Self {
            even_pages: pages().any(|mp| mp.even_pages.is_some() || mp.look_faces()),
            mirror_margins: pages().any(|mp| mp.mirror_margins),
            page_borders: pages().any(|mp| mp.border.is_some()),
            hyphenate: input.theme.typography.hyphenate,
            endnotes_by_section: input.document.endnotes_at == EndnotePlace::Section,
        }
    }

    /// Of a group: what one of its documents needs, all get.
    fn of_group(inputs: &[Input<'_>]) -> Self {
        let any = |f: fn(&Self) -> bool| inputs.iter().any(|i| f(&Self::of(i)));
        Self {
            even_pages: any(|w| w.even_pages),
            mirror_margins: any(|w| w.mirror_margins),
            page_borders: any(|w| w.page_borders),
            hyphenate: any(|w| w.hyphenate),
            // Each document's notes come at its own end.
            endnotes_by_section: true,
        }
    }
}

/// Where the document being written stands in its group.
#[derive(Clone)]
pub(crate) struct Place {
    /// Which of the file's documents it is, the group's own pages first.
    nth: usize,
    /// The group's own pages: their contents list is the group's.
    front: bool,
    last: bool,
    run_on: bool,
    /// The captions that still have to start again from 1.
    restart: BTreeSet<&'static str>,
}

impl Place {
    /// What the document's other bookmarks have in their names.
    pub(crate) fn mark(&self) -> String {
        format!("{}x", self.nth)
    }

    /// The bookmark round the whole document.
    fn bookmark(&self) -> String {
        format!("dgdoc{}", self.nth)
    }

    /// The bookmark at its end.
    fn end(&self) -> String {
        format!("dgend{}", self.nth)
    }
}

impl<'a> Writer<'a> {
    /// The writer of the document after this one's, in the same file.
    fn next(self, input: Input<'a>) -> Self {
        let said = self.said.iter().map(|c| 1 + c.replies.len()).sum();
        Self {
            rels: self.rels,
            media: self.media,
            parts: self.parts,
            content_overrides: self.content_overrides,
            images: self.images,
            sparklines: self.sparklines,
            running_pictures: self.running_pictures,
            look_files: self.look_files,
            running_kinds: self.running_kinds,
            running_count: self.running_count,
            comments: super::Comments::new(input.document, said),
            said: self.said,
            changes: self.changes,
            has_changes: self.has_changes,
            tracking: self.tracking,
            footnotes: self.footnotes,
            endnotes_before: self.endnotes.len(),
            endnotes: self.endnotes,
            lists_before: self.lists.len(),
            lists: self.lists,
            numbered: self.numbered,
            broken: self.broken,
            warnings: self.warnings,
            drawing_id: self.drawing_id,
            chains: self.chains,
            bookmark_id: self.bookmark_id,
            needs_update: self.needs_update,
            ..Self::new(input, self.whole)
        }
    }

    /// The end of a field's instruction that keeps it to this document.
    pub(crate) fn within(&self) -> String {
        self.place
            .as_ref()
            .map_or_else(String::new, |p| format!(" \\b {}", p.bookmark()))
    }

    /// Whether a caption counted by `seq` is the first of a document whose
    /// numbers start again.
    pub(crate) fn restarts(&mut self, seq: &str) -> bool {
        self.place.as_mut().is_some_and(|p| p.restart.remove(seq))
    }

    /// Whether page numbers start again with the section being written.
    pub(crate) fn pages_restart(&self, section: usize) -> bool {
        section == 0 && self.place.as_ref().is_some_and(|p| !p.run_on)
    }

    /// The field that shows how many pages there are: where the numbers
    /// start again, the number of the document's last page.
    pub(crate) fn page_count(&self) -> String {
        match &self.place {
            Some(p) if !p.run_on => format!("PAGEREF {}", p.end()),
            _ => "NUMPAGES".to_owned(),
        }
    }

    /// Whether the document is the last of the file.
    pub(crate) fn ends_file(&self) -> bool {
        self.place.as_ref().is_none_or(|p| p.last)
    }

    /// Whether the endnotes so far wait for a later section.
    pub(crate) fn endnotes_wait(&self, last_part: bool, last_section: bool) -> bool {
        match self.input.document.endnotes_at {
            EndnotePlace::Section => !last_part,
            EndnotePlace::Report => self.whole.endnotes_by_section && !(last_part && last_section),
        }
    }

    /// Whether the document's endnotes come after its last section.
    pub(crate) fn has_endnotes_after(&self) -> bool {
        self.input.document.endnotes_at == EndnotePlace::Report
            && self.endnotes.len() > self.endnotes_before
    }

    /// Has the notes start again from 1 with the document's `first` section.
    pub(crate) fn notes_restart(&self, first: bool) -> String {
        const RESTART: &str = "<w:numStart w:val=\"1\"/><w:numRestart w:val=\"eachSect\"/>";
        let Some(place) = self.place.as_ref().filter(|p| first && p.nth > 0) else {
            return String::new();
        };
        let mut s = String::new();
        if !place.run_on {
            let _ = write!(s, "<w:footnotePr>{RESTART}</w:footnotePr>");
        }
        let _ = write!(
            s,
            "<w:endnotePr><w:numFmt w:val=\"lowerRoman\"/>{RESTART}</w:endnotePr>"
        );
        s
    }

    /// The group's contents list, when these are the group's own pages: the
    /// documents, and when the numbers run on their headings too.
    pub(crate) fn group_contents(&mut self) -> Option<String> {
        let place = self.place.as_ref().filter(|p| p.front)?;
        // Without numbers that run on, a page number says nothing about
        // where a document is.
        let instr = if place.run_on {
            "TOC \\f d \\o \"1-2\" \\h \\z \\u"
        } else {
            "TOC \\f d \\n \\h \\z"
        };
        Some(list_field(instr))
    }

    /// Puts the document's bookmarks round `body`, and its `title` where the
    /// group's contents list finds it.
    fn bind(&mut self, place: &Place, body: &mut String, title: Option<&str>) {
        if let (Some(title), Some(at)) = (title, body.find("</w:p>")) {
            let words = esc(&title.replace(['"', '\\'], "'"));
            body.insert_str(
                at,
                &format!("<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> TC \"{words}\" \\f d \\l 1 </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>"),
            );
        }
        let Some(at) = body.rfind("</w:p>") else {
            return;
        };
        let (round, end) = (self.bookmark_id + 1, self.bookmark_id + 2);
        self.bookmark_id = end;
        let mut close = String::new();
        let _ = write!(
            close,
            "<w:bookmarkStart w:id=\"{end}\" w:name=\"{}\"/><w:bookmarkEnd w:id=\"{end}\"/><w:bookmarkEnd w:id=\"{round}\"/>",
            place.end()
        );
        body.insert_str(at, &close);
        body.insert_str(
            0,
            &format!(
                "<w:bookmarkStart w:id=\"{round}\" w:name=\"{}\"/>",
                place.bookmark()
            ),
        );
    }
}

/// Writes the Word copy of a group of documents.
///
/// # Errors
/// As [`super::export`].
pub fn export_group(group: &Group<'_>) -> Result<DocxOutput, DocxError> {
    let mut documents: Vec<(Input<'_>, Option<&str>)> = Vec::new();
    documents.extend(group.front.map(|front| (front, None)));
    documents.extend(group.members.iter().map(|m| (m.input, Some(m.title))));
    let inputs: Vec<Input<'_>> = documents.iter().map(|(input, _)| *input).collect();
    let whole = Whole::of_group(&inputs);
    let Some(first) = inputs.first() else {
        return Err(DocxError::Zip("the group has no documents".into()));
    };
    let mut looks = Looks::default();
    let mut body = String::new();
    let mut w = Writer::new(*first, whole);
    for (nth, (input, title)) in documents.iter().enumerate() {
        if nth > 0 {
            w = w.next(*input);
        }
        w.place = Some(Place {
            nth,
            front: title.is_none(),
            last: nth + 1 == documents.len(),
            run_on: group.run_on,
            restart: if nth > 0 && !group.run_on {
                BTreeSet::from(["Table", "Figure"])
            } else {
                BTreeSet::new()
            },
        });
        if !group.run_on {
            w.numbered = (0, 0, 0);
        }
        let (parts, footnotes, endnotes) = (w.parts.len(), w.footnotes.len(), w.endnotes.len());
        let mut text = w.document(*title)?;
        let look = looks.of(w.styles());
        look.put_on(&mut text);
        let headers = w.parts[parts..].iter_mut().map(|(_, xml)| xml);
        let notes = w.footnotes[footnotes..]
            .iter_mut()
            .chain(&mut w.endnotes[endnotes..]);
        headers.chain(notes).for_each(|xml| look.put_on(xml));
        body.push_str(&text);
    }
    if inputs
        .iter()
        .any(|i| Whole::of(i).hyphenate != whole.hyphenate)
    {
        w.warn("Word hyphenates the whole file or none of it, so documents that were not hyphenated are now");
    }
    w.file(&body, &looks.into_styles(), group.title)
}

impl Writer<'_> {
    /// The document's part of `word/document.xml`; `title` is for the
    /// group's contents list.
    pub(crate) fn document(&mut self, title: Option<&str>) -> Result<String, DocxError> {
        self.scan();
        self.warn_facing_pages();
        let mut body = self.body()?;
        if let Some(place) = self.place.clone() {
            self.bind(&place, &mut body, title);
        }
        self.has_changes |= self.input.document.has_changes();
        self.tracking |= self.input.document.has_changes() && self.input.document.track_changes;
        self.said
            .extend(self.input.document.comments.iter().cloned());
        Ok(body)
    }
}
