//! Going through the tracked changes of a report (Phase TC): the changes as
//! a person sees them, and accepting or rejecting some or all of them.
//!
//! What stands together and was done by one person is one change, over the
//! ends of paragraphs too, as in Word: three paragraphs taken out are
//! accepted at once. Words put in by one person and taken out by another
//! are a change of each.

use std::collections::{HashMap, HashSet};

use crate::accept::{At, Judge, Piece, Verdict, settle_blocks};
use crate::track::StyledAs;
use crate::{
    Align, Block, BlockContent, BlockId, Change, ChangeKind, Command, Direction, Document, Inline,
    LookChange, Marks, ParagraphStyle, Script, TextSlot,
};

/// Most letters of its text that a change is listed with.
const MAX_EXCERPT: usize = 200;

/// Where a change starts. `start` and `end` count as the editor does (text
/// in UTF-16 units, every other inline as one); `end` is where it ends in
/// the text it starts in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewPlace {
    pub block: BlockId,
    /// None for a block without a text of its own, taken whole.
    pub slot: Option<TextSlot>,
    /// In a note's text: where the note is in the slot's text.
    pub footnote: Option<usize>,
    pub start: usize,
    pub end: usize,
}

/// A change to accept or reject.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewChange {
    /// Names it for [`Document::settle_changes`], as long as the text
    /// before it in its paragraph stays the same.
    pub id: String,
    pub kind: ChangeKind,
    pub author: String,
    /// When its last part was made.
    pub at: String,
    /// What was put in, taken out or made to look different: its words, `¶`
    /// for the end of a paragraph, and the name in brackets of what is not
    /// text.
    pub text: String,
    /// What is different in the look of it.
    pub looks: Vec<String>,
    pub place: ReviewPlace,
}

/// The kinds of change that go on from piece to piece, each by itself.
#[derive(Debug, Clone, Copy)]
enum Lane {
    Inserted,
    Deleted,
    /// The look of words.
    Words,
    /// The look of paragraphs.
    Blocks,
}

impl Lane {
    fn kind(self) -> ChangeKind {
        match self {
            Self::Inserted => ChangeKind::Inserted,
            Self::Deleted => ChangeKind::Deleted,
            Self::Words | Self::Blocks => ChangeKind::Formatted,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Inserted => "in",
            Self::Deleted => "out",
            Self::Words => "look",
            Self::Blocks => "block",
        }
    }
}

/// The change under way in a lane.
#[derive(Debug, Clone)]
struct Open {
    author: String,
    looks: Vec<String>,
    verdict: Option<bool>,
    /// Its number among those found.
    n: usize,
}

type Lanes = [Option<Open>; 4];

/// Finds the changes in the pieces, and decides on each when it starts.
struct Review<F> {
    decide: F,
    /// How many were decided.
    decided: usize,
    /// The changes found, kept only for a list.
    list: Option<Vec<ReviewChange>>,
    found: usize,
    open: Lanes,
    /// Those that wait while a text aside is gone through.
    aside: Vec<Lanes>,
}

impl<F: FnMut(&str) -> Option<bool>> Review<F> {
    fn new(decide: F, list: bool) -> Self {
        Self {
            decide,
            decided: 0,
            list: list.then(Vec::new),
            found: 0,
            open: Lanes::default(),
            aside: Vec::new(),
        }
    }

    /// `piece` has a change in `lane` by `change`, or none.
    fn step(
        &mut self,
        lane: Lane,
        piece: &Piece<'_>,
        change: Option<(&str, &str)>,
        looks: Vec<String>,
    ) -> Option<bool> {
        let open = &mut self.open[lane as usize];
        let Some((author, at)) = change else {
            *open = None;
            return None;
        };
        let goes_on = open
            .as_ref()
            .is_some_and(|o| o.author == author && o.looks == looks);
        if !goes_on {
            let place = place_of(piece);
            let id = id_of(lane, &place);
            let verdict = (self.decide)(&id);
            self.decided += usize::from(verdict.is_some());
            *open = Some(Open {
                author: author.to_owned(),
                looks: looks.clone(),
                verdict,
                n: self.found,
            });
            self.found += 1;
            if let Some(list) = &mut self.list {
                list.push(ReviewChange {
                    id,
                    kind: lane.kind(),
                    author: author.to_owned(),
                    at: at.to_owned(),
                    text: String::new(),
                    looks,
                    place,
                });
            }
        }
        let open = open.as_ref()?;
        if let Some(change) = self.list.as_mut().and_then(|l| l.get_mut(open.n)) {
            change.take_in(piece, at);
        }
        open.verdict
    }
}

impl<F: FnMut(&str) -> Option<bool>> Judge for Review<F> {
    fn judge(&mut self, piece: &Piece<'_>) -> Verdict {
        fn by(change: Option<&Change>) -> Option<(&str, &str)> {
            change.map(|c| (c.author.as_str(), c.at.as_str()))
        }
        if let At::Look(block) = piece.at {
            let change = block.track.formatted.as_deref();
            let by = change.map(|c| (c.author.as_str(), c.at.as_str()));
            let looks = change.map_or_else(Vec::new, |c| block_looks(block, c));
            let formatted = self.step(Lane::Blocks, piece, by, looks);
            return Verdict {
                formatted,
                ..Verdict::default()
            };
        }
        let none = Vec::new;
        let inserted = self.step(Lane::Inserted, piece, by(piece.inserted), none());
        let deleted = self.step(Lane::Deleted, piece, by(piece.deleted), none());
        let formatted = match &piece.at {
            At::Inline {
                inline: Inline::Text { marks, .. },
                ..
            } => match marks.formatted.as_deref() {
                Some(c) => {
                    let by = Some((c.author.as_str(), c.at.as_str()));
                    self.step(Lane::Words, piece, by, word_looks(marks, &c.was))
                }
                None => self.step(Lane::Words, piece, None, none()),
            },
            // Words made bold over several paragraphs are one change.
            At::End { .. } => None,
            _ => self.step(Lane::Words, piece, None, none()),
        };
        Verdict {
            inserted,
            deleted,
            formatted,
        }
    }

    fn enter(&mut self) {
        self.aside.push(std::mem::take(&mut self.open));
    }

    fn leave(&mut self) {
        self.open = self.aside.pop().unwrap_or_default();
    }
}

impl ReviewChange {
    /// One more piece belongs to the change.
    fn take_in(&mut self, piece: &Piece<'_>, at: &str) {
        if at > self.at.as_str() {
            at.clone_into(&mut self.at);
        }
        let here = place_of(piece);
        let place = &mut self.place;
        if (&here.block, &here.slot, here.footnote) == (&place.block, &place.slot, place.footnote) {
            place.end = here.end;
        }
        let said = match &piece.at {
            At::Inline { inline, .. } => sign_of(inline),
            At::End { .. } => "¶",
            At::Whole(content) => name_of(content),
            At::Look(block) => return block.each_inline(&mut |i| self.say(sign_of(i))),
        };
        self.say(said);
    }

    fn say(&mut self, said: &str) {
        let left = MAX_EXCERPT.saturating_sub(self.text.chars().count());
        self.text.extend(said.chars().take(left));
        if left > 0 && said.chars().nth(left).is_some() {
            self.text.push('…');
        }
    }
}

fn place_of(piece: &Piece<'_>) -> ReviewPlace {
    let block = piece.block.clone();
    let (slot, footnote, start, len) = match &piece.at {
        At::Inline {
            slot,
            footnote,
            start,
            inline,
        } => (
            Some((*slot).clone()),
            *footnote,
            *start,
            inline.editor_len(),
        ),
        At::End { slot, start } => (Some((*slot).clone()), None, *start, 0),
        At::Whole(_) => (None, None, 0, 0),
        At::Look(block) => (Some(first_slot(block)), None, 0, 0),
    };
    ReviewPlace {
        block,
        slot,
        footnote,
        start,
        end: start + len,
    }
}

fn first_slot(block: &Block) -> TextSlot {
    match block.content {
        BlockContent::List { .. } => TextSlot::Item(vec![0]),
        _ => TextSlot::Body,
    }
}

fn id_of(lane: Lane, place: &ReviewPlace) -> String {
    let slot = match &place.slot {
        None => "whole".to_owned(),
        Some(TextSlot::Body) => "body".to_owned(),
        Some(TextSlot::Caption) => "caption".to_owned(),
        Some(TextSlot::Item(path)) => {
            let path: Vec<_> = path.iter().map(ToString::to_string).collect();
            path.join(".")
        }
    };
    let note = place.footnote.map_or(String::new(), |n| format!("/{n}"));
    let (block, start) = (place.block.as_str(), place.start);
    format!("{}:{block}:{slot}{note}:{start}", lane.name())
}

fn sign_of(inline: &Inline) -> &str {
    match inline {
        Inline::Text { text, .. } => text,
        Inline::DataPill { .. } => "[value]",
        Inline::Math { .. } => "[equation]",
        Inline::CrossRef { .. } => "[reference]",
        Inline::Footnote { .. } => "[note]",
        Inline::Sparkline(_) => "[sparkline]",
        Inline::Citation(_) => "[citation]",
        Inline::LineBreak { .. } => " ",
    }
}

fn name_of(content: &BlockContent) -> &'static str {
    match content {
        BlockContent::Table { .. } => "[table]",
        BlockContent::Chart { .. } => "[chart]",
        BlockContent::Image { .. } => "[picture]",
        BlockContent::Equation { .. } => "[equation]",
        BlockContent::PageBreak => "[page break]",
        BlockContent::ColumnBreak => "[column break]",
        BlockContent::Bibliography { .. } => "[bibliography]",
        BlockContent::Index => "[index]",
        BlockContent::Contents { .. } => "[contents]",
        BlockContent::Paragraph { .. }
        | BlockContent::Heading { .. }
        | BlockContent::List { .. } => "",
    }
}

/// How words look that looked as `was` before.
fn word_looks(now: &Marks, was: &Marks) -> Vec<String> {
    let mut out = Vec::new();
    if now.style != was.style {
        out.push("style".into());
    }
    for (now, was, name) in [
        (now.bold, was.bold, "bold"),
        (now.italic, was.italic, "italic"),
        (now.underline, was.underline, "underlined"),
        (now.strike, was.strike, "struck through"),
        (now.small_caps, was.small_caps, "small capitals"),
    ] {
        if now != was {
            out.push(if now {
                name.into()
            } else {
                format!("not {name}")
            });
        }
    }
    if now.script != was.script {
        let script = match now.script {
            Some(Script::Super) => "superscript",
            Some(Script::Sub) => "subscript",
            None => "not raised or lowered",
        };
        out.push(script.into());
    }
    if now.font != was.font {
        out.push(match &now.font {
            Some(font) => format!("font {font}"),
            None => "the report’s font".into(),
        });
    }
    if now.size_half_pt != was.size_half_pt {
        out.push(match now.size_half_pt {
            Some(n) if n % 2 == 1 => format!("{}.5 pt", n / 2),
            Some(n) => format!("{} pt", n / 2),
            None => "the usual size".into(),
        });
    }
    for (same, name) in [
        (now.color == was.color, "colour"),
        (now.highlight == was.highlight, "highlight"),
        (
            now.letter_spacing_tenths_pt == was.letter_spacing_tenths_pt,
            "letter spacing",
        ),
        (now.link == was.link, "link"),
    ] {
        if !same {
            out.push(name.into());
        }
    }
    out
}

/// What to say of text that stands as `align` and stood otherwise.
fn new_align(align: Align, old: Align) -> Option<String> {
    let words = match align {
        Align::Start => "aligned to its start",
        Align::Center => "centred",
        Align::End => "aligned to its end",
        Align::Justify => "justified",
    };
    (align != old).then(|| words.into())
}

/// How a paragraph, heading or list looks that looked otherwise before.
fn block_looks(block: &Block, change: &LookChange) -> Vec<String> {
    let was = &change.was;
    let mut out = Vec::new();
    match (&block.content, &was.styled) {
        (BlockContent::Heading { level, align, .. }, was) => {
            let (old_level, old_align) = match was {
                StyledAs::Heading { level, align } => (Some(*level), *align),
                StyledAs::Paragraph { align, .. } => (None, *align),
                StyledAs::List { .. } => (None, Align::Start),
            };
            if Some(*level) != old_level {
                out.push(format!("heading {level}"));
            }
            out.extend(new_align(*align, old_align));
        }
        (BlockContent::Paragraph { style, align, .. }, was) => {
            let (old_style, old_align) = match was {
                StyledAs::Paragraph { style, align } => (Some(*style), *align),
                StyledAs::Heading { align, .. } => (None, *align),
                StyledAs::List { .. } => (None, Align::Start),
            };
            if Some(*style) != old_style {
                let style = match style {
                    ParagraphStyle::Normal => "normal text",
                    ParagraphStyle::Callout => "callout",
                    ParagraphStyle::Quote => "quote",
                };
                out.push(style.into());
            }
            out.extend(new_align(*align, old_align));
        }
        (
            BlockContent::List { ordered, look, .. },
            StyledAs::List {
                ordered: old,
                look: old_look,
            },
        ) => {
            if ordered != old {
                out.push(if *ordered { "numbered" } else { "bullets" }.into());
            } else if look.markers != old_look.markers {
                out.push(
                    if *ordered {
                        "kind of numbers"
                    } else {
                        "kind of bullets"
                    }
                    .into(),
                );
            }
            if (look.start, look.continues) != (old_look.start, old_look.continues) {
                out.push("first number".into());
            }
        }
        _ => {}
    }
    if block.dir != was.dir {
        let dir = match block.dir {
            Direction::Auto => "direction by its text",
            Direction::Ltr => "left to right",
            Direction::Rtl => "right to left",
        };
        out.push(dir.into());
    }
    let (now, was) = (&block.format, &was.format);
    for (same, name) in [
        (now.style == was.style, "style"),
        (
            (now.space_before_pt, now.space_after_pt) == (was.space_before_pt, was.space_after_pt),
            "space above or below",
        ),
        (now.line_percent == was.line_percent, "line spacing"),
        (
            (
                now.indent_start_tenths_mm,
                now.indent_end_tenths_mm,
                now.first_line_tenths_mm,
            ) == (
                was.indent_start_tenths_mm,
                was.indent_end_tenths_mm,
                was.first_line_tenths_mm,
            ),
            "indents",
        ),
        (now.tabs == was.tabs, "tab stops"),
        (now.border == was.border, "border"),
        (now.shading == was.shading, "shading"),
        (now.drop_cap_lines == was.drop_cap_lines, "drop capital"),
        (
            (
                now.keep_with_next,
                now.keep_together,
                now.page_break_before,
                now.allow_lone_lines,
            ) == (
                was.keep_with_next,
                was.keep_together,
                was.page_break_before,
                was.allow_lone_lines,
            ),
            "where pages end",
        ),
        (now.no_line_numbers == was.no_line_numbers, "line numbers"),
        (now.no_hyphenation == was.no_hyphenation, "hyphenation"),
    ] {
        if !same {
            out.push(name.into());
        }
    }
    out
}

impl Document {
    /// The tracked changes that wait, in reading order.
    #[must_use]
    pub fn review_changes(&self) -> Vec<ReviewChange> {
        if !self.has_changes() {
            return Vec::new();
        }
        let mut review = Review::new(|_: &str| None, true);
        for section in &self.sections {
            settle_blocks(&mut section.blocks.clone(), &mut review);
        }
        review.list.unwrap_or_default()
    }

    /// The commands that accept (or reject) the changes called `ids`, all
    /// without it, and how many changes that is.
    #[must_use]
    pub fn settle_changes(&self, accept: bool, ids: Option<&[String]>) -> (Vec<Command>, usize) {
        let ids: Option<HashSet<&str>> = ids.map(|ids| ids.iter().map(String::as_str).collect());
        let chosen = |id: &str| ids.as_ref().is_none_or(|ids| ids.contains(id));
        let mut review = Review::new(|id: &str| chosen(id).then_some(accept), false);
        let mut commands = Vec::new();
        let mut gone = Vec::new();
        for section in &self.sections {
            let mut blocks = section.blocks.clone();
            settle_blocks(&mut blocks, &mut review);
            let kept: HashMap<&BlockId, &Block> = blocks.iter().map(|b| (&b.id, b)).collect();
            // The blocks that go are first: a comment in one of them follows
            // its words into another (`History::apply`).
            for block in section.blocks.iter().filter(|b| !kept.contains_key(&b.id)) {
                let block = block.id.clone();
                gone.push(block.clone());
                commands.push(Command::RemoveBlock { block });
            }
            for block in &section.blocks {
                if let Some(&new) = kept.get(&block.id)
                    && new != block
                {
                    let block = new.clone();
                    commands.push(Command::ReplaceBlock { block });
                }
            }
        }
        commands.extend(self.frames_without(&gone));
        (commands, review.decided)
    }
}
