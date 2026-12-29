//! Tracked changes (Phase TC): who put a piece of text in or took it out,
//! and when.
//!
//! A tracked change stays in its place in the text: words put in are there
//! with `inserted`, words taken out stay with `deleted` until someone
//! accepts that. So whatever reads a report's text has to leave out what is
//! deleted ([`Inline::is_deleted`]). A copy of the report that must not show
//! its changes (a PDF, Word) is made from [`Document::accepted`].
//!
//! As in Word, the end of a paragraph, heading or list item is put in or
//! taken out too: `Enter` puts one in, and where one is taken out, the text
//! goes on into the next one. A paragraph is taken out by all of its text
//! and its end. A block without a text of its own is put in or taken out
//! whole.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    Align, Block, BlockContent, BlockId, Direction, Document, Inline, ListItem, ListLook, Marks,
    ParagraphFormat, ParagraphStyle,
};

/// Who made a change, and when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Change {
    pub author: String,
    /// RFC 3339 timestamp, as written by the app.
    pub at: String,
}

/// The tracked changes on a piece of text. It can have both: one person's
/// words, taken out by another.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Track {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inserted: Option<Change>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deleted: Option<Change>,
}

impl Track {
    pub const NONE: Self = Self {
        inserted: None,
        deleted: None,
    };

    #[must_use]
    pub fn is_none(&self) -> bool {
        *self == Self::NONE
    }
}

/// Words made to look different, and their marks before; `was` has no
/// comments, index term or changes, which are not how they look.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FormatChange {
    pub author: String,
    pub at: String,
    #[serde(default, skip_serializing_if = "Marks::is_plain")]
    pub was: Marks,
}

/// The tracked changes on a block: on the end of a paragraph or heading, on
/// the whole of a block without a text of its own. A list has them on its
/// items ([`ListItem::track`]), and only `formatted` itself.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct BlockTrack {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inserted: Option<Change>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deleted: Option<Change>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formatted: Option<Box<LookChange>>,
}

impl BlockTrack {
    pub const NONE: Self = Self {
        inserted: None,
        deleted: None,
        formatted: None,
    };

    #[must_use]
    pub fn is_none(&self) -> bool {
        *self == Self::NONE
    }
}

/// A paragraph, heading or list made to look different.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct LookChange {
    pub author: String,
    pub at: String,
    pub was: BlockLook,
}

/// How a paragraph, heading or list looks, without its text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct BlockLook {
    #[serde(default, skip_serializing_if = "is_auto")]
    pub dir: Direction,
    #[serde(default, skip_serializing_if = "ParagraphFormat::is_auto")]
    pub format: ParagraphFormat,
    #[serde(rename = "as")]
    pub styled: StyledAs,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if signature
fn is_auto(d: &Direction) -> bool {
    *d == Direction::Auto
}

impl BlockLook {
    /// An empty block that looks so.
    #[must_use]
    pub fn block(&self, id: &BlockId) -> Block {
        let content = match &self.styled {
            StyledAs::Paragraph { style, align } => BlockContent::Paragraph {
                style: *style,
                align: *align,
                inlines: Vec::new(),
            },
            StyledAs::Heading { level, align } => BlockContent::Heading {
                level: *level,
                align: *align,
                inlines: Vec::new(),
            },
            StyledAs::List { ordered, look } => BlockContent::List {
                ordered: *ordered,
                look: look.clone(),
                items: vec![ListItem {
                    inlines: Vec::new(),
                    children: Vec::new(),
                    track: Track::NONE,
                }],
            },
        };
        Block {
            id: id.clone(),
            dir: self.dir,
            lang: None,
            span: None,
            sidebar: None,
            format: self.format.clone(),
            track: BlockTrack::NONE,
            content,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum StyledAs {
    Paragraph {
        #[serde(default)]
        style: ParagraphStyle,
        #[serde(default)]
        align: Align,
    },
    Heading {
        level: u8,
        #[serde(default, skip_serializing_if = "Align::is_start")]
        align: Align,
    },
    List {
        ordered: bool,
        #[serde(default, skip_serializing_if = "ListLook::is_auto")]
        look: ListLook,
    },
}

impl Inline {
    #[must_use]
    pub fn track(&self) -> &Track {
        match self {
            Self::Text { marks, .. } => &marks.track,
            Self::Sparkline(s) => &s.track,
            Self::Citation(c) => &c.track,
            Self::DataPill { track, .. }
            | Self::Math { track, .. }
            | Self::CrossRef { track, .. }
            | Self::Footnote { track, .. }
            | Self::LineBreak { track } => track,
        }
    }

    pub fn track_mut(&mut self) -> &mut Track {
        match self {
            Self::Text { marks, .. } => &mut marks.track,
            Self::Sparkline(s) => &mut s.track,
            Self::Citation(c) => &mut c.track,
            Self::DataPill { track, .. }
            | Self::Math { track, .. }
            | Self::CrossRef { track, .. }
            | Self::Footnote { track, .. }
            | Self::LineBreak { track } => track,
        }
    }

    /// Whether it was taken out while changes were tracked: it is still
    /// there to be seen, but no longer part of what the report says.
    #[must_use]
    pub fn is_deleted(&self) -> bool {
        self.track().deleted.is_some()
    }

    /// Whether anything about it waits to be accepted or rejected.
    #[must_use]
    pub fn is_changed(&self) -> bool {
        !self.track().is_none()
            || matches!(self, Self::Text { marks, .. } if marks.formatted.is_some())
    }
}

impl Block {
    /// Whether it was taken out whole while changes were tracked. (A
    /// paragraph goes by its text and its end, so see also
    /// [`crate::accept_blocks`].)
    #[must_use]
    pub fn is_deleted(&self) -> bool {
        !self.content.is_text() && self.track.deleted.is_some()
    }

    /// Whether nothing of it is left once the changes are accepted: taken
    /// out whole, or a paragraph or heading with all of its text and its
    /// end taken out. It is still shown, but no longer counts.
    #[must_use]
    pub fn is_gone(&self) -> bool {
        self.track.deleted.is_some()
            && match &self.content {
                BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } => {
                    inlines.iter().all(Inline::is_deleted)
                }
                _ => true,
            }
    }

    /// Calls `f` with each change that waits in the block: in its texts,
    /// on its ends and on its look.
    pub fn each_change<'a>(&'a self, f: &mut impl FnMut(PendingChange<'a>)) {
        fn track<'a>(
            inserted: Option<&'a Change>,
            deleted: Option<&'a Change>,
            f: &mut impl FnMut(PendingChange<'a>),
        ) {
            for (kind, change) in [
                (ChangeKind::Inserted, inserted),
                (ChangeKind::Deleted, deleted),
            ] {
                if let Some(Change { author, at }) = change {
                    f(PendingChange { kind, author, at });
                }
            }
        }
        fn text<'a>(inlines: &'a [Inline], f: &mut impl FnMut(PendingChange<'a>)) {
            for i in inlines {
                let t = i.track();
                track(t.inserted.as_ref(), t.deleted.as_ref(), f);
                match i {
                    Inline::Text { marks, .. } => {
                        if let Some(FormatChange { author, at, .. }) = marks.formatted.as_deref() {
                            let kind = ChangeKind::Formatted;
                            f(PendingChange { kind, author, at });
                        }
                    }
                    Inline::Footnote { inlines, .. } => text(inlines, f),
                    _ => {}
                }
            }
        }
        fn items<'a>(list: &'a [ListItem], f: &mut impl FnMut(PendingChange<'a>)) {
            for item in list {
                text(&item.inlines, f);
                track(item.track.inserted.as_ref(), item.track.deleted.as_ref(), f);
                items(&item.children, f);
            }
        }
        match &self.content {
            BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } => {
                text(inlines, f);
            }
            BlockContent::List { items: list, .. } => items(list, f),
            BlockContent::Table { caption, .. }
            | BlockContent::Chart { caption, .. }
            | BlockContent::Image { caption, .. } => text(caption, f),
            _ => {}
        }
        track(self.track.inserted.as_ref(), self.track.deleted.as_ref(), f);
        if let Some(LookChange { author, at, .. }) = self.track.formatted.as_deref() {
            let kind = ChangeKind::Formatted;
            f(PendingChange { kind, author, at });
        }
    }
}

impl Block {
    /// Calls `f` with each inline of a paragraph, heading or list.
    pub(crate) fn each_inline<'a>(&'a self, f: &mut impl FnMut(&'a Inline)) {
        fn items<'a>(list: &'a [ListItem], f: &mut impl FnMut(&'a Inline)) {
            for item in list {
                item.inlines.iter().for_each(&mut *f);
                items(&item.children, f);
            }
        }
        match &self.content {
            BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } => {
                inlines.iter().for_each(f);
            }
            BlockContent::List { items: list, .. } => items(list, f),
            _ => {}
        }
    }
}

/// What was done, in a tracked change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum ChangeKind {
    Inserted,
    Deleted,
    Formatted,
}

/// A change that waits to be accepted or rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingChange<'a> {
    pub kind: ChangeKind,
    pub author: &'a str,
    pub at: &'a str,
}

impl Document {
    /// Whose changes wait, by the first change of each: so when someone new
    /// joins in, the others keep their places (and their colours).
    #[must_use]
    pub fn change_authors(&self) -> Vec<&str> {
        let mut first: BTreeMap<&str, &str> = BTreeMap::new();
        for block in self.sections.iter().flat_map(|s| &s.blocks) {
            block.each_change(&mut |c| {
                let at = first.entry(c.author).or_insert(c.at);
                *at = c.at.min(at);
            });
        }
        let mut authors: Vec<_> = first.into_iter().collect();
        authors.sort_by_key(|&(_, at)| at);
        authors.into_iter().map(|(author, _)| author).collect()
    }
}

impl BlockContent {
    /// A paragraph, heading or list.
    #[must_use]
    pub fn is_text(&self) -> bool {
        matches!(
            self,
            Self::Paragraph { .. } | Self::Heading { .. } | Self::List { .. }
        )
    }
}

/// `inlines` with neighbouring texts of the same look joined into one.
pub(crate) fn join_texts(inlines: Vec<Inline>) -> Vec<Inline> {
    let mut out: Vec<Inline> = Vec::with_capacity(inlines.len());
    for inline in inlines {
        if let Inline::Text { text, marks } = &inline
            && let Some(Inline::Text { text: t, marks: m }) = out.last_mut()
            && m == marks
        {
            t.push_str(text);
            continue;
        }
        out.push(inline);
    }
    out
}

/// Calls `f` with each text of the block: its own, its list items', its
/// caption's, and the notes in them (after the text they are in).
pub(crate) fn each_text_mut(block: &mut Block, f: &mut impl FnMut(&mut Vec<Inline>)) {
    fn text(inlines: &mut Vec<Inline>, f: &mut impl FnMut(&mut Vec<Inline>)) {
        f(inlines);
        for inline in inlines {
            if let Inline::Footnote { inlines, .. } = inline {
                f(inlines);
            }
        }
    }
    fn items(list: &mut [ListItem], f: &mut impl FnMut(&mut Vec<Inline>)) {
        for item in list {
            text(&mut item.inlines, f);
            items(&mut item.children, f);
        }
    }
    match &mut block.content {
        BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } => {
            text(inlines, f);
        }
        BlockContent::List { items: list, .. } => items(list, f),
        BlockContent::Table { caption, .. }
        | BlockContent::Chart { caption, .. }
        | BlockContent::Image { caption, .. } => text(caption, f),
        BlockContent::Equation { .. }
        | BlockContent::PageBreak
        | BlockContent::ColumnBreak
        | BlockContent::Bibliography { .. }
        | BlockContent::Index
        | BlockContent::Contents { .. } => {}
    }
}

/// A text's inlines as one string, what is deleted left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinedText {
    pub text: String,
    /// Where each inline starts in `text`. A deleted one starts where the
    /// next one does.
    pub starts: Vec<usize>,
    /// What is left out: where in `text`, and its length as the editor
    /// counts (text in UTF-16 units, every other inline as one).
    left_out: Vec<(usize, usize)>,
}

impl JoinedText {
    /// `sign` is the character for an inline that is not text.
    #[must_use]
    pub fn new(inlines: &[Inline], sign: impl Fn(&Inline) -> char) -> Self {
        let mut joined = Self {
            text: String::new(),
            starts: Vec::with_capacity(inlines.len()),
            left_out: Vec::new(),
        };
        for i in inlines {
            let at = joined.text.len();
            joined.starts.push(at);
            match i {
                _ if i.is_deleted() => joined.left_out.push((at, i.editor_len())),
                Inline::Text { text, .. } => joined.text.push_str(text),
                _ => joined.text.push(sign(i)),
            }
        }
        joined
    }

    /// How much is left out before the letter at byte `at`.
    #[must_use]
    pub fn left_out_before(&self, at: usize) -> usize {
        let before = self.left_out.iter().take_while(|(b, _)| *b <= at);
        before.map(|(_, len)| len).sum()
    }

    /// How much is left out before the end of the letter that ends at byte
    /// `at`.
    #[must_use]
    pub fn left_out_until(&self, at: usize) -> usize {
        let before = self.left_out.iter().take_while(|(b, _)| *b < at);
        before.map(|(_, len)| len).sum()
    }
}

impl Inline {
    /// How long it is as the editor counts: text in UTF-16 units, every
    /// other inline as one.
    #[must_use]
    pub fn editor_len(&self) -> usize {
        match self {
            Self::Text { text, .. } => text.encode_utf16().count(),
            _ => 1,
        }
    }
}
