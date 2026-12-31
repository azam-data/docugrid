//! Find and replace, and word counts, over the report's own text (Phase 11).
//!
//! The one search both editors, the agents and (later) other editors use.
//! [`Finder`] searches plain strings; [`Document::find`] and
//! [`Document::replace`] walk every text of the document: paragraphs,
//! headings, list items, captions and footnotes. Text split by formatting
//! is searched as one; live values, equations and the like between two
//! pieces of text are never part of a match.
//!
//! What counts as the same text, for every script:
//! - the two ways Unicode writes one letter (Bangla `য়` as one character or
//!   as `য` with a dot, `ো` as one sign or two; `é`), and the marks nobody
//!   sees (joiners, direction marks, soft hyphens);
//! - straight and curly quotes, and every kind of space;
//! - without *match case*: capital and small letters, and Arabic with or
//!   without its vowel marks and stretching (typed marks must match).
//!
//! A match is always whole letters: an accent, a Bangla dot, or the rest
//! of a joined Bangla letter (`ক` in `ক্ষ`) keeps it from matching. Vowel
//! signs don't, so `ব্যাংক` is found in `ব্যাংকের`.

use std::ops::Range;

use unicode_normalization::char::{decompose_canonical, is_combining_mark};

use crate::model::{Block, BlockContent, BlockId, Document, Inline, ListItem, Marks};
use crate::{AstError, Change, Command, JoinedText, Track};

/// Stands for an inline that is not text; never part of a match.
const NOT_TEXT: char = '\u{fffc}';
/// The Bangla sign that joins two consonants.
const HASANTA: char = '\u{9cd}';

/// How to search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FindOptions {
    /// Capital and small letters differ, and so do Arabic vowel marks.
    pub match_case: bool,
    /// Only where no letter, digit or `_` touches the match.
    pub whole_words: bool,
}

/// A prepared search.
#[derive(Debug, Clone)]
pub struct Finder {
    needle: String,
    options: FindOptions,
    /// Leave Arabic vowel marks and stretching out of the text searched.
    skip_vowel_marks: bool,
}

/// Text made ready to compare: what each byte of `text` came from.
struct Folded {
    text: String,
    /// For each byte of `text`, the byte range of its character in the
    /// original text.
    from: Vec<(usize, usize)>,
}

fn is_vowel_mark(c: char) -> bool {
    matches!(c, '\u{610}'..='\u{61a}' | '\u{640}' | '\u{64b}'..='\u{652}' | '\u{670}' | '\u{6d6}'..='\u{6dc}' | '\u{6df}'..='\u{6e8}' | '\u{6ea}'..='\u{6ed}')
}

/// Characters nobody sees: joiners, direction marks, soft hyphens.
fn is_invisible(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
}

/// A mark that makes another letter of the one before it.
fn completes_letter(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}' | '\u{9bc}' | '\u{653}'..='\u{655}')
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || is_combining_mark(c)
}

fn fold(text: &str, match_case: bool, skip_vowel_marks: bool) -> Folded {
    let mut out = Folded {
        text: String::with_capacity(text.len()),
        from: Vec::with_capacity(text.len()),
    };
    for (at, c) in text.char_indices() {
        if is_invisible(c) || (skip_vowel_marks && is_vowel_mark(c)) {
            continue;
        }
        let from = (at, at + c.len_utf8());
        let mut push = |c: char| {
            out.text.push(c);
            out.from.extend(std::iter::repeat_n(from, c.len_utf8()));
        };
        decompose_canonical(c, |c| match c {
            '\u{2018}' | '\u{2019}' => push('\''),
            '\u{201c}' | '\u{201d}' => push('"'),
            c if c.is_whitespace() => push(' '),
            c if match_case => push(c),
            'ς' => push('σ'),
            c => c.to_lowercase().for_each(&mut push),
        });
    }
    out
}

impl Finder {
    /// Prepares a search for `text`; `None` when there is nothing in it to
    /// look for.
    #[must_use]
    pub fn new(text: &str, options: FindOptions) -> Option<Self> {
        let skip_vowel_marks = !options.match_case && !text.chars().any(is_vowel_mark);
        let needle = fold(text, options.match_case, skip_vowel_marks).text;
        (!needle.is_empty() && !needle.contains(NOT_TEXT)).then_some(Self {
            needle,
            options,
            skip_vowel_marks,
        })
    }

    /// Whether `text` holds a match.
    #[must_use]
    pub fn is_in(&self, text: &str) -> bool {
        !self.matches(text).is_empty()
    }

    /// Where the matches in `text` are (byte ranges), in order; none
    /// overlap.
    #[must_use]
    pub fn matches(&self, text: &str) -> Vec<Range<usize>> {
        let folded = fold(text, self.options.match_case, self.skip_vowel_marks);
        let mut out = Vec::new();
        let mut next = 0;
        while let Some(found) = folded.text[next..].find(&self.needle) {
            let start = next + found;
            let end = start + self.needle.len();
            if let Some(range) = self.accept(text, &folded, start, end) {
                out.push(range);
                next = end;
            } else {
                next = start
                    + folded.text[start..]
                        .chars()
                        .next()
                        .map_or(1, char::len_utf8);
            }
        }
        out
    }

    /// The place in `text` of the folded match `start..end`, if it is
    /// whole letters and, when asked, whole words.
    fn accept(
        &self,
        text: &str,
        folded: &Folded,
        start: usize,
        end: usize,
    ) -> Option<Range<usize>> {
        let (first, last) = (folded.from[start], folded.from[end - 1]);
        // One character can fold to several: the match takes all or none.
        if start > 0 && folded.from[start - 1] == first {
            return None;
        }
        if folded.from.get(end) == Some(&last) {
            return None;
        }
        let before = folded.text[..start].chars().next_back();
        let after = folded.text[end..].chars().next();
        let joined = |a: Option<char>, b: Option<char>| {
            a == Some(HASANTA) && b.is_some_and(char::is_alphabetic)
        };
        let head = self.needle.chars().next();
        let tail = self.needle.chars().next_back();
        if after.is_some_and(completes_letter)
            || joined(before, head)
            || (after == Some(HASANTA) && tail != Some(HASANTA))
        {
            return None;
        }
        if self.options.whole_words
            && ((head.is_some_and(is_word_char) && before.is_some_and(is_word_char))
                || (tail.is_some_and(is_word_char) && after.is_some_and(is_word_char)))
        {
            return None;
        }
        // Vowel marks left out of the search that sit on the last letter
        // belong to the match.
        let mut stop = last.1;
        if self.skip_vowel_marks {
            stop += text[stop..]
                .chars()
                .take_while(|c| is_vowel_mark(*c))
                .map(char::len_utf8)
                .sum::<usize>();
        }
        Some(first.0..stop)
    }
}

/// Which text of a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextSlot {
    /// A paragraph's or heading's text.
    Body,
    /// A list item's text, by its path (`[2, 0]`: the first item under the
    /// third).
    Item(Vec<usize>),
    /// A table's, chart's or picture's caption.
    Caption,
}

/// One text of the document: a run of inlines on its own lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextRef {
    pub block: BlockId,
    pub slot: TextSlot,
    /// For a footnote's text: which inline of the slot it is.
    pub footnote: Option<usize>,
}

/// A match in the document. `start` and `end` count as the editor does:
/// text in UTF-16 units, every other inline as one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextMatch {
    pub text: TextRef,
    pub start: usize,
    pub end: usize,
}

/// The inlines as one string to search, [`NOT_TEXT`] for each that is not
/// text.
fn joined(inlines: &[Inline]) -> JoinedText {
    JoinedText::new(inlines, |_| NOT_TEXT)
}

fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// The matches in `inlines`, as byte ranges in the joined text and as the
/// editor counts.
fn matches_in(finder: &Finder, joined: &JoinedText) -> Vec<(Range<usize>, Range<usize>)> {
    let (mut byte, mut unit) = (0, 0);
    let mut units = |to: usize| {
        unit += utf16_len(&joined.text[byte..to]);
        byte = to;
        unit
    };
    finder
        .matches(&joined.text)
        .into_iter()
        .map(|r| {
            let start = units(r.start) + joined.left_out_before(r.start);
            let end = units(r.end) + joined.left_out_until(r.end);
            (r, start..end)
        })
        .collect()
}

/// `inlines` with the byte `ranges` of its joined text replaced by `with`,
/// which takes the formatting of the first letter it replaces. With `track`,
/// as tracked changes: the text replaced stays, deleted, with `with` after
/// it.
fn replaced(
    inlines: &[Inline],
    starts: &[usize],
    ranges: &[Range<usize>],
    with: &str,
    track: Option<&Change>,
) -> Vec<Inline> {
    if let Some(change) = track {
        return replaced_tracked(inlines, starts, ranges, with, change);
    }
    let mut out = Vec::with_capacity(inlines.len());
    for (inline, &start) in inlines.iter().zip(starts) {
        let Inline::Text { text, marks } = inline else {
            out.push(inline.clone());
            continue;
        };
        if inline.is_deleted() {
            out.push(inline.clone());
            continue;
        }
        let end = start + text.len();
        let mut new = String::with_capacity(text.len());
        let mut at = start;
        for r in ranges.iter().filter(|r| r.start < end && r.end > start) {
            new.push_str(&text[at - start..r.start.max(at) - start]);
            if r.start >= start {
                new.push_str(with);
            }
            at = r.end.min(end);
        }
        new.push_str(&text[at - start..]);
        if !new.is_empty() {
            out.push(Inline::Text {
                text: new,
                marks: marks.clone(),
            });
        }
    }
    out
}

fn replaced_tracked(
    inlines: &[Inline],
    starts: &[usize],
    ranges: &[Range<usize>],
    with: &str,
    change: &Change,
) -> Vec<Inline> {
    fn push(out: &mut Vec<Inline>, text: &str, marks: Marks) {
        if !text.is_empty() {
            let text = text.to_owned();
            out.push(Inline::Text { text, marks });
        }
    }
    let mut out = Vec::with_capacity(inlines.len());
    // The formatting of the first letter replaced.
    let mut look = Marks::default();
    for (inline, &start) in inlines.iter().zip(starts) {
        let Inline::Text { text, marks } = inline else {
            out.push(inline.clone());
            continue;
        };
        if inline.is_deleted() {
            out.push(inline.clone());
            continue;
        }
        let end = start + text.len();
        let own = marks.track.inserted.as_ref();
        let own = own.is_some_and(|c| c.author == change.author);
        let mut at = start;
        for r in ranges.iter().filter(|r| r.start < end && r.end > start) {
            let from = r.start.max(at);
            let to = r.end.min(end);
            push(&mut out, &text[at - start..from - start], marks.clone());
            if r.start >= start {
                look.clone_from(marks);
            }
            // Words of one's own that were still a tracked change just go.
            if !own {
                let mut gone = marks.clone();
                gone.track.deleted = Some(change.clone());
                push(&mut out, &text[from - start..to - start], gone);
            }
            if r.end <= end {
                let mut new = look.clone();
                new.track = Track {
                    inserted: Some(change.clone()),
                    deleted: None,
                };
                new.formatted = None;
                push(&mut out, with, new);
            }
            at = to;
        }
        push(&mut out, &text[at - start..], marks.clone());
    }
    out
}

/// Calls `visit` with each text of a block, in reading order: a text, then
/// its footnotes, then (a list) the items under it. A block that was taken
/// out has none.
fn block_texts<'a>(block: &'a Block, visit: &mut dyn FnMut(TextRef, &'a [Inline])) {
    if block.is_deleted() {
        return;
    }
    let mut with_footnotes = |slot: TextSlot, inlines: &'a [Inline]| {
        let place = |footnote| TextRef {
            block: block.id.clone(),
            slot: slot.clone(),
            footnote,
        };
        visit(place(None), inlines);
        for (i, inline) in inlines.iter().enumerate() {
            if let Inline::Footnote { inlines, .. } = inline
                && !inline.is_deleted()
            {
                visit(place(Some(i)), inlines);
            }
        }
    };
    match &block.content {
        BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } => {
            with_footnotes(TextSlot::Body, inlines);
        }
        BlockContent::List { items, .. } => {
            fn walk<'a>(
                items: &'a [ListItem],
                path: &mut Vec<usize>,
                visit: &mut dyn FnMut(TextSlot, &'a [Inline]),
            ) {
                for (i, item) in items.iter().enumerate() {
                    path.push(i);
                    visit(TextSlot::Item(path.clone()), &item.inlines);
                    walk(&item.children, path, visit);
                    path.pop();
                }
            }
            walk(items, &mut Vec::new(), &mut with_footnotes);
        }
        BlockContent::Table { caption, .. }
        | BlockContent::Chart { caption, .. }
        | BlockContent::Image { caption, .. } => {
            with_footnotes(TextSlot::Caption, caption);
        }
        BlockContent::Equation { .. }
        | BlockContent::PageBreak
        | BlockContent::ColumnBreak
        | BlockContent::Bibliography { .. }
        | BlockContent::Index
        | BlockContent::Contents { .. } => {}
    }
}

/// The inlines of a text of `block`, to change.
fn text_mut<'a>(block: &'a mut Block, text: &TextRef) -> Option<&'a mut Vec<Inline>> {
    let inlines = match (&mut block.content, &text.slot) {
        (
            BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. },
            TextSlot::Body,
        ) => inlines,
        (BlockContent::List { items, .. }, TextSlot::Item(path)) => {
            let (first, rest) = path.split_first()?;
            let mut item = items.get_mut(*first)?;
            for n in rest {
                item = item.children.get_mut(*n)?;
            }
            &mut item.inlines
        }
        (
            BlockContent::Table { caption, .. }
            | BlockContent::Chart { caption, .. }
            | BlockContent::Image { caption, .. },
            TextSlot::Caption,
        ) => caption,
        _ => return None,
    };
    match text.footnote {
        None => Some(inlines),
        Some(i) => match inlines.get_mut(i)? {
            Inline::Footnote { inlines, .. } => Some(inlines),
            _ => None,
        },
    }
}

impl Block {
    /// Calls `visit` with each text of the block, in reading order: none
    /// when it was taken out.
    pub fn texts<'a>(&'a self, mut visit: impl FnMut(TextRef, &'a [Inline])) {
        block_texts(self, &mut visit);
    }
}

impl Document {
    /// Calls `visit` with each text of the report, in reading order (a
    /// footnote's text comes after the text it belongs to).
    pub fn texts<'a>(&'a self, mut visit: impl FnMut(TextRef, &'a [Inline])) {
        for block in self.sections.iter().flat_map(|s| &s.blocks) {
            block_texts(block, &mut visit);
        }
    }

    /// Every match in the report's text, in reading order. `seen` gets each
    /// match with the joined text it is in and its byte range there.
    pub fn find(&self, finder: &Finder, mut seen: impl FnMut(TextMatch, &str, Range<usize>)) {
        self.texts(|text, inlines| {
            let joined = joined(inlines);
            for (bytes, units) in matches_in(finder, &joined) {
                let found = TextMatch {
                    text: text.clone(),
                    start: units.start,
                    end: units.end,
                };
                seen(found, &joined.text, bytes);
            }
        });
    }

    /// The commands that replace every match with `with` (or only the one
    /// at `only`, if there is a match exactly there), and how many matches
    /// they replace. With `track` they are tracked changes.
    ///
    /// # Errors
    /// [`AstError::Invalid`] when `with` runs over more than one line.
    pub fn replace(
        &self,
        finder: &Finder,
        with: &str,
        only: Option<&TextMatch>,
        track: Option<&Change>,
    ) -> Result<(Vec<Command>, usize), AstError> {
        if with.chars().any(char::is_control) {
            return Err(AstError::Invalid {
                at: "replacement".into(),
                reason: "the replacement must be one line of plain text",
            });
        }
        let mut commands = Vec::new();
        let mut count = 0;
        for block in self.sections.iter().flat_map(|s| &s.blocks) {
            if only.is_some_and(|m| m.text.block != block.id) {
                continue;
            }
            let mut changes = Vec::new();
            block_texts(block, &mut |text, inlines| {
                if only.is_some_and(|m| m.text != text) {
                    return;
                }
                let joined = joined(inlines);
                let ranges: Vec<Range<usize>> = matches_in(finder, &joined)
                    .into_iter()
                    .filter(|(_, units)| {
                        only.is_none_or(|m| (m.start, m.end) == (units.start, units.end))
                    })
                    .map(|(bytes, _)| bytes)
                    .collect();
                if !ranges.is_empty() {
                    count += ranges.len();
                    changes.push((
                        text,
                        replaced(inlines, &joined.starts, &ranges, with, track),
                    ));
                }
            });
            if changes.is_empty() {
                continue;
            }
            let mut block = block.clone();
            // Last first: a text's footnotes are found by where they are
            // in it, which its own change can move.
            for (text, inlines) in changes.into_iter().rev() {
                if let Some(slot) = text_mut(&mut block, &text) {
                    *slot = if text.footnote.is_none() {
                        keep_footnotes(slot, inlines)
                    } else {
                        inlines
                    };
                }
            }
            commands.push(Command::ReplaceBlock { block });
        }
        Ok((commands, count))
    }
}

/// `new` (made from the text before its footnotes changed) with the
/// footnotes `old` has now.
fn keep_footnotes(old: &mut Vec<Inline>, mut new: Vec<Inline>) -> Vec<Inline> {
    let changed = std::mem::take(old)
        .into_iter()
        .filter(|i| matches!(i, Inline::Footnote { .. }));
    let places = new
        .iter_mut()
        .filter(|i| matches!(i, Inline::Footnote { .. }));
    for (place, note) in places.zip(changed) {
        *place = note;
    }
    new
}

/// How much text there is, counted as Word does: words are what stands
/// between spaces (something with a letter or digit in it), characters are
/// Unicode characters, so a Bangla vowel sign is one of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WordCount {
    pub words: usize,
    pub characters: usize,
    pub characters_no_spaces: usize,
}

impl WordCount {
    /// Adds the words and characters of `text`; line ends count as neither.
    pub fn add(&mut self, text: &str) {
        self.words += text
            .split_whitespace()
            .filter(|w| w.chars().any(char::is_alphanumeric))
            .count();
        for c in text
            .chars()
            .filter(|c| !c.is_control() && !is_invisible(*c))
        {
            self.characters += 1;
            self.characters_no_spaces += usize::from(!c.is_whitespace());
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::{Marks, Section, SectionId};

    const ANY: FindOptions = FindOptions {
        match_case: false,
        whole_words: false,
    };
    const CASE: FindOptions = FindOptions {
        match_case: true,
        whole_words: false,
    };
    const WORDS: FindOptions = FindOptions {
        match_case: false,
        whole_words: true,
    };

    fn found<'a>(needle: &str, text: &'a str, options: FindOptions) -> Vec<&'a str> {
        let ranges = Finder::new(needle, options).unwrap().matches(text);
        ranges.into_iter().map(|r| &text[r]).collect()
    }

    fn bold(text: &str) -> Inline {
        Inline::Text {
            text: text.into(),
            marks: Marks {
                bold: true,
                ..Marks::default()
            },
        }
    }

    fn document(blocks: Vec<BlockContent>) -> Document {
        Document {
            schema_version: crate::SCHEMA_VERSION,
            title: "T".into(),
            sections: vec![Section {
                id: SectionId::new("s1").unwrap(),
                master_page: "report-body".into(),
                title: None,
                columns: None,
                canvas: None,
                blocks: blocks
                    .into_iter()
                    .enumerate()
                    .map(|(i, content)| Block {
                        id: BlockId::new(format!("b{i}")).unwrap(),
                        dir: crate::Direction::default(),
                        lang: None,
                        span: None,
                        sidebar: None,
                        format: Default::default(),
                        track: Default::default(),
                        content,
                    })
                    .collect(),
            }],
            comments: vec![],
            saved_texts: vec![],
            sources: vec![],
            citation_style: crate::CitationStyle::AuthorDate,
            endnotes_at: crate::EndnotePlace::Report,
            track_changes: false,
            details: crate::DocumentDetails::default(),
            settings: Vec::new(),
            look: crate::DocumentLook::default(),
            sample_data: Vec::new(),
        }
    }

    fn paragraph(inlines: Vec<Inline>) -> BlockContent {
        BlockContent::Paragraph {
            style: crate::ParagraphStyle::default(),
            align: crate::Align::default(),
            inlines,
        }
    }

    fn replace(doc: &mut Document, needle: &str, with: &str, only: Option<&TextMatch>) -> usize {
        let finder = Finder::new(needle, ANY).unwrap();
        let (commands, count) = doc.replace(&finder, with, only, None).unwrap();
        for c in commands {
            c.apply(doc).unwrap();
        }
        doc.validate().unwrap();
        count
    }

    fn all(doc: &Document, needle: &str) -> Vec<TextMatch> {
        let mut out = Vec::new();
        doc.find(&Finder::new(needle, ANY).unwrap(), |m, _, _| out.push(m));
        out
    }

    #[test]
    fn case_and_whole_words() {
        assert_eq!(
            found("bank", "Bank, bank's banker", ANY),
            ["Bank", "bank", "bank"]
        );
        assert_eq!(found("bank", "Bank, bank's banker", CASE), ["bank", "bank"]);
        assert_eq!(
            found("bank", "Bank, bank's banker_1", WORDS),
            ["Bank", "bank"]
        );
        assert_eq!(
            found("50%", "50% of 150%", WORDS),
            ["50%"],
            "edges that are no letters don't count"
        );
        assert_eq!(found("aa", "aaaa", ANY).len(), 2, "matches don't overlap");
        assert!(Finder::new("", ANY).is_none());
        assert!(Finder::new("\u{200d}", ANY).is_none());
        assert!(Finder::new("a\u{fffc}", ANY).is_none());
    }

    #[test]
    fn quotes_spaces_and_accents() {
        assert_eq!(
            found("bank's 10 crore", "Bank’s 10\u{a0}crore", ANY),
            ["Bank’s 10\u{a0}crore"]
        );
        assert_eq!(
            found("café", "cafe\u{301} CAFÉ cafe", ANY),
            ["cafe\u{301}", "CAFÉ"]
        );
        assert_eq!(
            found("cafe", "café cafe\u{301} cafe", ANY),
            ["cafe"],
            "an accent makes another letter"
        );
        assert_eq!(found("coop", "co\u{ad}op", ANY), ["co\u{ad}op"]);
    }

    #[test]
    fn bangla() {
        // The same letters in one character or two.
        assert_eq!(
            found("আ\u{9df}", "আ\u{9af}\u{9bc}ে আ\u{9df}", ANY),
            ["আ\u{9af}\u{9bc}", "আ\u{9df}"]
        );
        assert_eq!(
            found("ল\u{9cb}ন", "ল\u{9c7}\u{9be}ন", CASE),
            ["ল\u{9c7}\u{9be}ন"]
        );
        assert!(
            found("ল\u{9c7}", "ল\u{9cb}ন", ANY).is_empty(),
            "half a vowel sign is no match"
        );
        // Endings joined to a word.
        assert_eq!(found("ব্যাংক", "ব্যাংকের ব্যাংক", ANY), ["ব্যাংক", "ব্যাংক"]);
        assert_eq!(found("ব্যাংক", "ব্যাংকের ব্যাংক।", WORDS).len(), 1);
        // Part of a joined letter is no match, nor য in য়.
        assert!(found("ক", "ক্ষমতা", ANY).is_empty());
        assert!(found("ষ", "ক্ষমতা", ANY).is_empty());
        assert!(found("য", "হয়", ANY).is_empty());
        assert_eq!(found("ক্ষ", "ক্ষমতা", ANY), ["ক্ষ"]);
        // Joiners nobody sees.
        assert_eq!(found("র্যাংক", "র\u{200d}্যাংক", ANY), ["র\u{200d}্যাংক"]);
    }

    #[test]
    fn arabic() {
        assert_eq!(
            found("كتاب", "كِتَابٌ وكتاب", ANY),
            ["كِتَابٌ", "كتاب"],
            "the last vowel mark goes with the match"
        );
        assert_eq!(found("كتاب", "كِتَابٌ كتاب", CASE), ["كتاب"]);
        assert_eq!(
            found("كِتاب", "كِتاب كتاب", ANY),
            ["كِتاب"],
            "marks typed must match"
        );
        assert_eq!(found("بنك", "بـنـك", ANY), ["بـنـك"]);
        assert_eq!(found("بنك", "البنك بنك", WORDS).len(), 1);
        assert!(found("ا", "أ", ANY).is_empty(), "another letter");
    }

    #[test]
    fn places_count_as_the_editor_does() {
        let doc = document(vec![
            paragraph(vec![
                Inline::text("😀 To"),
                bold("tal"),
                Inline::Footnote {
                    track: Track::NONE,
                    inlines: vec![Inline::text("a total")],
                    endnote: false,
                },
                Inline::DataPill {
                    track: Track::NONE,
                    reference: "S!A1".into(),
                },
                Inline::text("total"),
            ]),
            BlockContent::List {
                ordered: false,
                look: crate::ListLook::default(),
                items: vec![ListItem {
                    inlines: vec![Inline::text("one")],
                    children: vec![ListItem {
                        inlines: vec![Inline::text("total")],
                        children: vec![],
                        track: Track::NONE,
                    }],
                    track: Track::NONE,
                }],
            },
            BlockContent::Chart {
                chart: "c".into(),
                width: crate::ChartWidth::default(),
                place: crate::Placement::default(),
                wrap: false,
                caption: vec![Inline::text("Total")],
            },
        ]);
        let list = all(&doc, "total");
        let places: Vec<_> = list
            .iter()
            .map(|m| {
                (
                    m.text.block.as_str(),
                    m.text.slot.clone(),
                    m.text.footnote,
                    m.start,
                    m.end,
                )
            })
            .collect();
        assert_eq!(
            places,
            [
                ("b0", TextSlot::Body, None, 3, 8),
                ("b0", TextSlot::Body, None, 10, 15),
                ("b0", TextSlot::Body, Some(2), 2, 7),
                ("b1", TextSlot::Item(vec![0, 0]), None, 0, 5),
                ("b2", TextSlot::Caption, None, 0, 5),
            ]
        );
    }

    #[test]
    fn replace_keeps_formatting_and_everything_else() {
        let pill = Inline::DataPill {
            track: Track::NONE,
            reference: "S!A1".into(),
        };
        let note = |t: &str| Inline::Footnote {
            track: Track::NONE,
            inlines: vec![Inline::text(t)],
            endnote: false,
        };
        let mut doc = document(vec![
            paragraph(vec![
                Inline::text("old To"),
                bold("tal, total"),
                note("total"),
                pill.clone(),
                Inline::text("total"),
            ]),
            BlockContent::Equation {
                latex: "total".into(),
            },
        ]);
        let third = all(&doc, "total")[2].clone();
        assert_eq!(replace(&mut doc, "total", "sum", Some(&third)), 1);
        assert_eq!(
            replace(&mut doc, "total", "sum", Some(&third)),
            0,
            "no match is there any more"
        );
        assert_eq!(replace(&mut doc, "total", "net", None), 3);
        let BlockContent::Paragraph { inlines, .. } = &doc.sections[0].blocks[0].content else {
            panic!()
        };
        // "To" + "tal" was one match: its replacement looks as "To" did.
        assert_eq!(
            *inlines,
            [
                Inline::text("old net"),
                bold(", net"),
                note("net"),
                pill,
                Inline::text("sum")
            ]
        );
        assert_eq!(
            doc.sections[0].blocks[1].content,
            BlockContent::Equation {
                latex: "total".into()
            }
        );
        assert_eq!(
            replace(&mut doc, "net", "", None),
            3,
            "replaced with nothing"
        );
        let finder = Finder::new("sum", ANY).unwrap();
        assert!(doc.replace(&finder, "a\nb", None, None).is_err());
    }

    #[test]
    fn counts_words_and_characters() {
        let count = |t: &str| {
            let mut c = WordCount::default();
            c.add(t);
            (c.words, c.characters, c.characters_no_spaces)
        };
        assert_eq!(count("Net profit – up 5%.\nNew line"), (6, 27, 22));
        assert_eq!(count("ব্যাংকের আমানত"), (2, 14, 13));
        assert_eq!(count("البنك المركزي"), (2, 13, 12));
        assert_eq!(count("  "), (0, 2, 0));
    }
}
