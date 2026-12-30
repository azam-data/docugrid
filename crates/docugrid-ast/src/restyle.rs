//! How text becomes a heading or a list, and how words and paragraphs get
//! another look: the working out behind the named commands for it, on one
//! block at a time. The window shows the same at once (`editor.js`,
//! `listmodel.js`, `ownstylesmodel.js`) and takes what is worked out here
//! when that is something else; `docs/samples/restyle-cases.json` holds both
//! to the same results.
//!
//! With changes tracked, each function gets who makes the change, and keeps
//! how the words or the paragraph looked before.

use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::comments::each_text;
use crate::ownlook::InParts;
use crate::track::{each_text_mut, join_texts};
use crate::{
    Align, Block, BlockContent, BlockId, BlockLook, BlockTrack, Change, Color, Direction,
    FormatChange, FormatPart, Inline, Lang, Link, ListItem, ListLook, LookChange, Marker, Marks,
    OwnStyle, ParagraphFormat, ParagraphStyle, Script, StyleId, StyledAs, Styles, TextPart,
    TextSlot, Track,
};

/// What a piece of text is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum TextKind {
    Paragraph,
    Callout,
    Quote,
    #[serde(rename = "heading_1")]
    Heading1,
    #[serde(rename = "heading_2")]
    Heading2,
    #[serde(rename = "heading_3")]
    Heading3,
    #[serde(rename = "heading_4")]
    Heading4,
    #[serde(rename = "heading_5")]
    Heading5,
    #[serde(rename = "heading_6")]
    Heading6,
    /// A list with bullets.
    Bullets,
    /// A numbered list.
    Numbers,
}

impl TextKind {
    /// The level, for a heading.
    #[must_use]
    pub const fn level(self) -> Option<u8> {
        Some(match self {
            Self::Heading1 => 1,
            Self::Heading2 => 2,
            Self::Heading3 => 3,
            Self::Heading4 => 4,
            Self::Heading5 => 5,
            Self::Heading6 => 6,
            _ => return None,
        })
    }

    /// Whether the items are numbered, for a list.
    #[must_use]
    pub const fn ordered(self) -> Option<bool> {
        match self {
            Self::Bullets => Some(false),
            Self::Numbers => Some(true),
            _ => None,
        }
    }

    /// The paragraph's look, for a paragraph.
    #[must_use]
    pub const fn paragraph(self) -> Option<ParagraphStyle> {
        match self {
            Self::Paragraph => Some(ParagraphStyle::Normal),
            Self::Callout => Some(ParagraphStyle::Callout),
            Self::Quote => Some(ParagraphStyle::Quote),
            _ => None,
        }
    }

    /// A paragraph or heading of this kind; `None` for a list.
    fn content(self, align: Align, inlines: Vec<Inline>) -> Option<BlockContent> {
        if let Some(level) = self.level() {
            return Some(BlockContent::Heading {
                level,
                align,
                inlines,
            });
        }
        self.paragraph().map(|style| BlockContent::Paragraph {
            style,
            align,
            inlines,
        })
    }
}

/// What to change of how words look; what is `None` stays. An inner `None`
/// takes that off the words.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MarksChange {
    /// First takes everything below off the words, but not a link.
    pub clear: bool,
    pub style: Option<Option<StyleId>>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub strike: Option<bool>,
    pub small_caps: Option<bool>,
    pub color: Option<Option<Color>>,
    pub highlight: Option<Option<Color>>,
    pub font: Option<Option<String>>,
    pub size_half_pt: Option<Option<u16>>,
    pub script: Option<Option<Script>>,
    pub letter_spacing_tenths_pt: Option<Option<i16>>,
    pub link: Option<Option<Link>>,
}

impl MarksChange {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn apply(&self, marks: &mut Marks) {
        fn set<T: Clone>(to: &mut T, from: Option<&T>) {
            if let Some(v) = from {
                to.clone_from(v);
            }
        }
        if self.clear {
            marks.style = None;
            for &part in Marks::PARTS {
                marks.copy_part(part, &Marks::default());
            }
        }
        set(&mut marks.style, self.style.as_ref());
        set(&mut marks.bold, self.bold.as_ref());
        set(&mut marks.italic, self.italic.as_ref());
        set(&mut marks.underline, self.underline.as_ref());
        set(&mut marks.strike, self.strike.as_ref());
        set(&mut marks.small_caps, self.small_caps.as_ref());
        set(&mut marks.color, self.color.as_ref());
        set(&mut marks.highlight, self.highlight.as_ref());
        set(&mut marks.font, self.font.as_ref());
        set(&mut marks.size_half_pt, self.size_half_pt.as_ref());
        set(&mut marks.script, self.script.as_ref());
        set(
            &mut marks.letter_spacing_tenths_pt,
            self.letter_spacing_tenths_pt.as_ref(),
        );
        set(&mut marks.link, self.link.as_ref());
    }
}

/// What to change of how a paragraph, heading or list is spaced; what is
/// `None` stays.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SpacingChange {
    /// These parts become automatic first, or as the style has them not.
    pub automatic: Vec<FormatPart>,
    pub space_before_pt: Option<u16>,
    pub space_after_pt: Option<u16>,
    pub line_percent: Option<u16>,
    pub indent_start_tenths_mm: Option<u16>,
    pub indent_end_tenths_mm: Option<u16>,
    pub first_line_tenths_mm: Option<i16>,
    pub keep_with_next: Option<bool>,
    pub keep_together: Option<bool>,
    pub page_break_before: Option<bool>,
    pub shading: Option<String>,
}

impl SpacingChange {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn apply(&self, f: &mut ParagraphFormat) {
        for &part in &self.automatic {
            f.copy_part(part, &ParagraphFormat::default());
        }
        f.space_before_pt = self.space_before_pt.or(f.space_before_pt);
        f.space_after_pt = self.space_after_pt.or(f.space_after_pt);
        f.line_percent = self.line_percent.or(f.line_percent);
        if let Some(v) = self.indent_start_tenths_mm {
            f.indent_start_tenths_mm = v;
        }
        if let Some(v) = self.indent_end_tenths_mm {
            f.indent_end_tenths_mm = v;
        }
        if let Some(v) = self.first_line_tenths_mm {
            f.first_line_tenths_mm = v;
        }
        f.keep_with_next = self.keep_with_next.unwrap_or(f.keep_with_next);
        f.keep_together = self.keep_together.unwrap_or(f.keep_together);
        f.page_break_before = self.page_break_before.unwrap_or(f.page_break_before);
        if let Some(c) = &self.shading {
            f.shading = Some(c.to_uppercase());
        }
    }
}

/// How the items of a list are marked, changed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListChange {
    /// The marker of the items at `level`.
    pub marker: Option<Marker>,
    /// 0: the list's own items.
    pub level: usize,
    pub start: Option<u16>,
    pub continues: Option<bool>,
}

/// Why a list item stays at its level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CantMove {
    /// There is no such item, or the block is no list.
    NoItem,
    /// The first item of a list has none above it to go under.
    First,
    /// It is at the first level already.
    Outermost,
    TooDeep,
}

// ----- tracked changes -------------------------------------------------

/// How words with `marks` look: without what is about them and doesn't show.
fn look_of(marks: &Marks) -> Marks {
    Marks {
        index: None,
        comments: Vec::new(),
        track: Track::NONE,
        formatted: None,
        ..marks.clone()
    }
}

fn is_own(change: Option<&Change>, who: &Change) -> bool {
    change.is_some_and(|c| c.author == who.author)
}

/// `marks` were `before`: keeps how the words looked, until they look so
/// again. What `who` put in themselves is new anyway.
fn track_words(before: &Marks, marks: &mut Marks, who: &Change) {
    if is_own(marks.track.inserted.as_ref(), who) {
        return;
    }
    let (old, new) = (look_of(before), look_of(marks));
    if old == new {
        return;
    }
    let known = marks.formatted.as_ref();
    let was = known.map_or(old, |f| f.was.clone());
    if was == new {
        marks.formatted = None;
    } else if known.is_none_or(|f| f.author != who.author) {
        marks.formatted = Some(Box::new(FormatChange {
            author: who.author.clone(),
            at: who.at.clone(),
            was,
        }));
    }
}

impl Block {
    fn look(&self) -> Option<BlockLook> {
        let styled = match &self.content {
            BlockContent::Paragraph { style, align, .. } => StyledAs::Paragraph {
                style: *style,
                align: *align,
            },
            BlockContent::Heading { level, align, .. } => StyledAs::Heading {
                level: *level,
                align: *align,
            },
            BlockContent::List { ordered, look, .. } => StyledAs::List {
                ordered: *ordered,
                look: look.clone(),
            },
            _ => return None,
        };
        Some(BlockLook {
            dir: self.dir,
            format: self.format.clone(),
            styled,
        })
    }

    /// Whether all of its text is `who`'s own, its end too.
    fn is_new(&self, who: &Change) -> bool {
        let mut own = is_own(self.track.inserted.as_ref(), who) && self.track.deleted.is_none();
        each_text(self, &mut |inlines| {
            own &= inlines
                .iter()
                .all(|i| is_own(i.track().inserted.as_ref(), who));
        });
        own
    }

    /// As [`track_words`], for the block, which was `before`.
    fn track_look(&mut self, before: &Self, who: Option<&Change>) {
        let (Some(who), Some(was), Some(look)) = (who, before.look(), self.look()) else {
            return;
        };
        let known = before.track.formatted.as_deref();
        if was == look || before.is_new(who) {
            return;
        }
        let first = known.map_or(was, |k| k.was.clone());
        if first == look {
            self.track.formatted = None;
        } else if known.is_none_or(|k| k.author != who.author) {
            self.track.formatted = Some(Box::new(LookChange {
                author: who.author.clone(),
                at: who.at.clone(),
                was: first,
            }));
        }
    }

    /// Marks it, and all of its text, as put in by `who`.
    pub fn track_as_new(&mut self, who: &Change) {
        fn items(list: &mut [ListItem], who: &Change) {
            for item in list {
                item.track.inserted = Some(who.clone());
                items(&mut item.children, who);
            }
        }
        each_text_mut(self, &mut |inlines| {
            for inline in inlines {
                inline.track_mut().inserted = Some(who.clone());
            }
        });
        if let BlockContent::List { items: list, .. } = &mut self.content {
            items(list, who);
        } else {
            self.track.inserted = Some(who.clone());
        }
    }
}

// ----- words -----------------------------------------------------------

/// Cuts the text runs of `inlines` so that one starts at `at`, counted as
/// the editor does. `false` when that is inside a letter or past the end.
pub(crate) fn cut_at(inlines: &mut Vec<Inline>, at: usize) -> bool {
    let mut left = at;
    for i in 0..inlines.len() {
        if left == 0 {
            return true;
        }
        let len = inlines[i].editor_len();
        if left >= len {
            left -= len;
            continue;
        }
        let Inline::Text { text, marks } = &mut inlines[i] else {
            return false;
        };
        let mut units = 0;
        let byte = text.char_indices().find_map(|(b, c)| {
            let here = (units == left).then_some(b);
            units += c.len_utf16();
            here
        });
        let Some(byte) = byte else { return false };
        let rest = Inline::Text {
            text: text.split_off(byte),
            marks: marks.clone(),
        };
        inlines.insert(i + 1, rest);
        return true;
    }
    left == 0
}

impl Block {
    /// The text at `slot`: of a paragraph or heading, or of a list item.
    #[must_use]
    pub fn text_at(&self, slot: &TextSlot) -> Option<&Vec<Inline>> {
        match (&self.content, slot) {
            (
                BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. },
                TextSlot::Body,
            ) => Some(inlines),
            (BlockContent::List { items, .. }, TextSlot::Item(path)) => {
                let (first, rest) = path.split_first()?;
                let first = items.get(*first)?;
                let item = rest.iter().try_fold(first, |i, n| i.children.get(*n))?;
                Some(&item.inlines)
            }
            _ => None,
        }
    }

    pub(crate) fn text_at_mut(&mut self, slot: &TextSlot) -> Option<&mut Vec<Inline>> {
        match (&mut self.content, slot) {
            (
                BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. },
                TextSlot::Body,
            ) => Some(inlines),
            (BlockContent::List { items, .. }, TextSlot::Item(path)) => {
                let (first, rest) = path.split_first()?;
                let first = items.get_mut(*first)?;
                let item = rest.iter().try_fold(first, |i, n| i.children.get_mut(*n))?;
                Some(&mut item.inlines)
            }
            _ => None,
        }
    }

    /// Changes how the words at `range` of the text at `slot` look; the
    /// range counts UTF-16 units, and all that is not text as one. `false`,
    /// with nothing changed, when they are not there.
    pub fn format_words(
        &mut self,
        slot: &TextSlot,
        range: &Range<usize>,
        change: &MarksChange,
        who: Option<&Change>,
    ) -> bool {
        let Some(text) = self.text_at_mut(slot) else {
            return false;
        };
        let mut new = text.clone();
        if range.start > range.end || !cut_at(&mut new, range.start) || !cut_at(&mut new, range.end)
        {
            return false;
        }
        let mut at = 0;
        for inline in &mut new {
            let here = range.contains(&at);
            at += inline.editor_len();
            if let (true, Inline::Text { marks, .. }) = (here, inline) {
                let before = marks.clone();
                change.apply(marks);
                if let Some(who) = who {
                    track_words(&before, marks, who);
                }
            }
        }
        *text = join_texts(new);
        true
    }

    /// The same for all of its words; not for those in its notes.
    pub fn format_all(&mut self, change: &MarksChange, who: Option<&Change>) {
        for slot in self.text_slots() {
            let len = self
                .text_at(&slot)
                .map_or(0, |t| t.iter().map(Inline::editor_len).sum());
            self.format_words(&slot, &(0..len), change, who);
        }
    }

    /// Where its texts are; none for a block without running text.
    #[must_use]
    pub fn text_slots(&self) -> Vec<TextSlot> {
        fn items(list: &[ListItem], above: &[usize], out: &mut Vec<TextSlot>) {
            for (i, item) in list.iter().enumerate() {
                let path = [above, &[i]].concat();
                out.push(TextSlot::Item(path.clone()));
                items(&item.children, &path, out);
            }
        }
        match &self.content {
            BlockContent::Paragraph { .. } | BlockContent::Heading { .. } => vec![TextSlot::Body],
            BlockContent::List { items: list, .. } => {
                let mut out = Vec::new();
                items(list, &[], &mut out);
                out
            }
            _ => Vec::new(),
        }
    }
}

// ----- what a block is --------------------------------------------------

/// The items one after another, those under others too.
fn flat(items: Vec<ListItem>, out: &mut Vec<ListItem>) {
    for mut item in items {
        let under = std::mem::take(&mut item.children);
        out.push(item);
        flat(under, out);
    }
}

impl ParagraphFormat {
    /// Without its style: only what the paragraph sets.
    fn without_style(self) -> Self {
        Self {
            style: None,
            not_from_style: Vec::new(),
            ..self
        }
    }

    /// Leaves out what only a paragraph can have.
    #[must_use]
    pub fn for_others(self) -> Self {
        Self {
            tabs: Vec::new(),
            drop_cap_lines: None,
            ..self
        }
    }

    /// Everything as it shows: its own over its style's.
    fn shown(&self, styles: &Styles) -> Self {
        let out = match self.own_style(styles) {
            Some(style) => self.over(&style.format),
            None => self.clone(),
        };
        out.without_style()
    }

    /// Itself, showing as `shown`: only what differs from its style is kept.
    fn showing(&self, shown: &Self, styles: &Styles) -> Self {
        let Some(style) = self.own_style(styles) else {
            return shown.clone();
        };
        let (mut own, parts) = shown.since(&style.format);
        own.style.clone_from(&self.style);
        let align = self.not_from_style.contains(&FormatPart::Align);
        own.not_from_style = align.then_some(FormatPart::Align).into_iter().collect();
        own.not_from_style.extend(parts);
        own
    }

    /// Itself on a block that is to stand as `align` says.
    fn aligned(&mut self, align: Align, styles: &Styles) {
        let Some(style) = self.own_style(styles) else {
            return;
        };
        let apart = align == Align::Start && style.align != Align::Start;
        self.not_from_style.retain(|p| *p != FormatPart::Align);
        if apart {
            self.not_from_style.insert(0, FormatPart::Align);
        }
    }
}

impl Block {
    /// Makes it a paragraph, heading or list. A list that becomes paragraphs
    /// has one for each item: the first is this block, the others are
    /// answered, with the ids that `new_id` gives.
    ///
    /// # Errors
    /// What `new_id` answers. A list can't become a heading, and what is not
    /// text can't become any of these: `Ok(None)`, with nothing changed.
    pub fn set_kind<E>(
        &mut self,
        kind: TextKind,
        who: Option<&Change>,
        mut new_id: impl FnMut() -> Result<BlockId, E>,
    ) -> Result<Option<Vec<Self>>, E> {
        let before = self.clone();
        if let BlockContent::List {
            ordered,
            look,
            items,
        } = &mut self.content
        {
            if let Some(now) = kind.ordered() {
                if *ordered != now {
                    *ordered = now;
                    *look = ListLook::default();
                    self.track_look(&before, who);
                }
                return Ok(Some(Vec::new()));
            }
            let Some(style) = kind.paragraph() else {
                return Ok(None);
            };
            let mut lines = Vec::new();
            flat(std::mem::take(items), &mut lines);
            let last = lines.len().saturating_sub(1);
            let mut out = Vec::with_capacity(lines.len());
            for (i, line) in lines.into_iter().enumerate() {
                let mut b = Self {
                    id: match i {
                        0 => before.id.clone(),
                        _ => new_id()?,
                    },
                    span: before.span.filter(|_| i == 0),
                    content: BlockContent::Paragraph {
                        style,
                        align: Align::Start,
                        inlines: line.inlines,
                    },
                    track: BlockTrack {
                        inserted: line.track.inserted,
                        deleted: line.track.deleted,
                        formatted: None,
                    },
                    ..before.clone()
                };
                // The space round the list goes to the first and the last.
                if i > 0 {
                    b.format.space_before_pt = None;
                }
                if i < last {
                    b.format.space_after_pt = None;
                }
                out.push(b);
            }
            if !out.is_empty() {
                *self = out.remove(0);
            }
            return Ok(Some(out));
        }
        let (BlockContent::Paragraph { inlines, align, .. }
        | BlockContent::Heading { inlines, align, .. }) = &mut self.content
        else {
            return Ok(None);
        };
        let (inlines, align) = (std::mem::take(inlines), *align);
        if let Some(ordered) = kind.ordered() {
            self.content = BlockContent::List {
                ordered,
                look: ListLook::default(),
                items: vec![ListItem {
                    inlines,
                    children: Vec::new(),
                    track: Track {
                        inserted: self.track.inserted.take(),
                        deleted: self.track.deleted.take(),
                    },
                }],
            };
            // Not tracked: a paragraph made a list.
            self.track = BlockTrack::NONE;
            self.format = std::mem::take(&mut self.format).for_others();
            return Ok(Some(Vec::new()));
        }
        if let Some(content) = kind.content(align, inlines) {
            self.content = content;
            self.format = std::mem::take(&mut self.format).without_style();
        }
        if !matches!(self.content, BlockContent::Paragraph { .. }) {
            self.format = std::mem::take(&mut self.format).for_others();
        }
        self.track_look(&before, who);
        Ok(Some(Vec::new()))
    }

    /// Gives a paragraph, heading or list one of the report's own styles, or
    /// takes its style off. What was set on its spacing gives way to the
    /// style; a new page stays one. `false` for any other block.
    pub fn give_style(
        &mut self,
        style: Option<(&StyleId, &OwnStyle)>,
        styles: &Styles,
        who: Option<&Change>,
    ) -> bool {
        if !self.content.is_text() {
            return false;
        }
        let before = self.clone();
        let Some((id, style)) = style else {
            self.format = std::mem::take(&mut self.format).without_style();
            self.track_look(&before, who);
            return true;
        };
        let starts = self.format.shown(styles).page_break_before;
        self.format = ParagraphFormat {
            style: Some(id.clone()),
            page_break_before: starts && !style.format.page_break_before,
            ..ParagraphFormat::default()
        };
        if let BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } =
            &mut self.content
        {
            self.content = BlockContent::Paragraph {
                style: ParagraphStyle::Normal,
                align: Align::Start,
                inlines: std::mem::take(inlines),
            };
        }
        self.uncover(&style.text, who);
        self.track_look(&before, who);
        true
    }

    /// Takes from its words what is set on all of them and `text`, its
    /// style's look, sets too: it would hide the style.
    fn uncover(&mut self, text: &Marks, who: Option<&Change>) {
        let mut all: Option<(Marks, Vec<TextPart>)> = None;
        each_text(self, &mut |inlines| {
            for inline in inlines {
                let Inline::Text { marks, .. } = inline else {
                    continue;
                };
                let (first, parts) = all.get_or_insert_with(|| {
                    let both = |p: &&TextPart| text.sets(**p) && marks.sets(**p);
                    (
                        marks.clone(),
                        Marks::PARTS.iter().filter(both).copied().collect(),
                    )
                });
                parts.retain(|p| !first.differs(*p, marks));
            }
        });
        let Some((_, parts)) = all.filter(|(_, parts)| !parts.is_empty()) else {
            return;
        };
        for slot in self.text_slots() {
            let Some(inlines) = self.text_at_mut(&slot) else {
                continue;
            };
            for inline in inlines.iter_mut() {
                if let Inline::Text { marks, .. } = inline {
                    let before = marks.clone();
                    for &part in &parts {
                        marks.copy_part(part, &Marks::default());
                    }
                    if let Some(who) = who {
                        track_words(&before, marks, who);
                    }
                }
            }
            *inlines = join_texts(std::mem::take(inlines));
        }
    }

    /// Aligns a paragraph or heading; `false` for any other block.
    pub fn set_align(&mut self, to: Align, styles: &Styles, who: Option<&Change>) -> bool {
        let before = self.clone();
        let (BlockContent::Paragraph { align, .. } | BlockContent::Heading { align, .. }) =
            &mut self.content
        else {
            return false;
        };
        *align = to;
        self.format.aligned(to, styles);
        self.track_look(&before, who);
        true
    }

    /// Changes the spacing it shows; what its style gives it stays the
    /// style's. `false` for a block that isn't a paragraph, heading or list.
    pub fn set_spacing(
        &mut self,
        change: &SpacingChange,
        styles: &Styles,
        who: Option<&Change>,
    ) -> bool {
        if !self.content.is_text() {
            return false;
        }
        let before = self.clone();
        let mut shown = self.format.shown(styles);
        change.apply(&mut shown);
        self.format = self.format.showing(&shown, styles);
        self.track_look(&before, who);
        true
    }

    pub fn set_direction(&mut self, dir: Direction, who: Option<&Change>) {
        let before = self.clone();
        self.dir = dir;
        self.track_look(&before, who);
    }

    pub fn set_language(&mut self, lang: Option<Lang>) {
        self.lang = lang;
    }
}

// ----- lists -----------------------------------------------------------

impl ListLook {
    /// As it is kept: only what differs from an automatic list.
    #[must_use]
    pub fn clean(mut self, ordered: bool) -> Self {
        if self
            .markers
            .first()
            .is_some_and(|m| m.is_number() != ordered)
        {
            self.markers.clear();
        }
        self.markers.truncate(Self::MAX_LEVELS);
        while let Some(last) = self.markers.pop() {
            if self.marker(ordered, self.markers.len()) != last {
                self.markers.push(last);
                break;
            }
        }
        self.continues &= ordered;
        self.start = self.start.filter(|n| ordered && !self.continues && *n > 1);
        self
    }
}

impl Block {
    /// Changes how a list is marked; a paragraph or heading becomes a list
    /// first. `false` for any other block.
    pub fn mark_list(&mut self, change: &ListChange, who: Option<&Change>) -> bool {
        let before = self.clone();
        if !matches!(self.content, BlockContent::List { .. }) {
            let made = self.set_kind(TextKind::Bullets, None, || Err(()));
            if !matches!(made, Ok(Some(_))) {
                return false;
            }
        }
        let BlockContent::List { ordered, look, .. } = &mut self.content else {
            return false;
        };
        if let Some(marker) = change.marker {
            let level = change.level;
            let now = if level > 0 {
                *ordered
            } else {
                marker.is_number()
            };
            // A list that turns from numbers to bullets keeps nothing of its
            // levels.
            if now != *ordered {
                look.markers.clear();
            }
            while look.markers.len() < level {
                look.markers.push(look.marker(now, look.markers.len()));
            }
            // These numbers go on through all the levels below.
            if marker == Marker::Outline {
                look.markers.truncate(level);
            }
            match look.markers.get_mut(level) {
                Some(m) => *m = marker,
                None => look.markers.push(marker),
            }
            *ordered = now;
        }
        if change.start.is_some() || change.continues.is_some() {
            if !*ordered {
                look.markers.clear();
            }
            *ordered = true;
            look.start = change.start;
            look.continues = change.continues.unwrap_or(false);
        }
        *look = std::mem::take(look).clean(*ordered);
        // Not tracked: a paragraph made a list.
        if matches!(before.content, BlockContent::List { .. }) {
            self.track_look(&before, who);
        }
        true
    }

    /// Moves the item at `path` of a list a level in (under the item above
    /// it) or out, with what is under it.
    ///
    /// # Errors
    /// Why it stays where it is; nothing is changed then.
    pub fn move_item(&mut self, path: &[usize], inwards: bool) -> Result<(), CantMove> {
        let BlockContent::List { items, .. } = &mut self.content else {
            return Err(CantMove::NoItem);
        };
        let mut new = items.clone();
        moved(&mut new, path, inwards)?;
        if new.iter().map(depth).max() > Some(ListLook::MAX_LEVELS) {
            return Err(CantMove::TooDeep);
        }
        *items = new;
        Ok(())
    }
}

fn depth(item: &ListItem) -> usize {
    1 + item.children.iter().map(depth).max().unwrap_or(0)
}

fn moved(list: &mut Vec<ListItem>, path: &[usize], inwards: bool) -> Result<(), CantMove> {
    let (&i, rest) = path.split_first().ok_or(CantMove::NoItem)?;
    if i >= list.len() {
        return Err(CantMove::NoItem);
    }
    match rest {
        [] if !inwards => Err(CantMove::Outermost),
        [] if i == 0 => Err(CantMove::First),
        [] => {
            let item = list.remove(i);
            list[i - 1].children.push(item);
            Ok(())
        }
        [k] if !inwards => {
            // After the item it was under; those after it go under it.
            let under = &mut list[i].children;
            if *k >= under.len() {
                return Err(CantMove::NoItem);
            }
            let after = under.split_off(k + 1);
            let mut item = under.remove(*k);
            item.children.extend(after);
            list.insert(i + 1, item);
            Ok(())
        }
        _ => moved(&mut list[i].children, rest, inwards),
    }
}
