//! Where each piece of the document's own text lies in the live markup
//! (Phase 7 part 2: placing the caret and selecting on the pages).
//!
//! Every [`Inline::Text`](docugrid_ast::Inline::Text) becomes one Typst
//! string literal (`#"…";`). The live compile ([`crate::compile::compile_live`])
//! records, for each of those literals, where it starts in the markup and
//! which text of which block it came from. A glyph on a laid-out page
//! carries the span of its literal and its byte offset in the literal's
//! value, so the map turns a glyph into a place in the document, and back.
//!
//! A *run* is one such literal. [`TextPos`] (a run and a byte offset) is a
//! place in one layout: runs are numbered in markup order, which is the
//! document's reading order, so positions compare in that order and a
//! selection is any span between two of them. The numbers change when the
//! document is compiled again; [`Caret`] (block, text and offset) is the
//! same place in terms of the document, which survives edits elsewhere.

use docugrid_ast::BlockId;

/// Which text of a block a run belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Slot {
    /// A paragraph's or heading's text.
    Body,
    /// A list item's text; the path picks the item (`[2]` is the third
    /// item, `[2, 0]` the first item under it).
    Item(Vec<usize>),
    /// A table's, chart's or picture's caption.
    Caption,
    /// A table cell's text (Phase 10 part 1): row 0 is the header row
    /// (the column names), the data rows count from 1; columns from 0.
    Cell { row: usize, col: usize },
}

/// The text a run came from: an [`Inline::Text`](docugrid_ast::Inline::Text)
/// of one block.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct TextPlace {
    pub block: BlockId,
    pub slot: Slot,
    /// Index of the inline in the slot's inlines; inside a footnote, the
    /// footnote's index and then the index in the footnote's inlines.
    pub inlines: Vec<usize>,
}

/// A caret in terms of the document: a byte offset in the text of one
/// [`Inline::Text`](docugrid_ast::Inline::Text), always between characters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Caret {
    pub place: TextPlace,
    pub offset: usize,
}

/// A place in one layout: run number (in reading order) and byte offset in
/// the run's text. Compare two to order them.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct TextPos {
    pub run: usize,
    pub offset: usize,
}

/// One run: where its literal starts in the markup, how long its text is,
/// and where the text came from.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Run {
    /// Offset of the literal's opening quote in the markup.
    start: usize,
    /// Length of the text in bytes.
    len: usize,
    place: TextPlace,
    /// Where it starts in the text of its place: 0 but in a paragraph with
    /// tabs, whose text is cut at each tab (Phase WP).
    #[serde(default)]
    from: usize,
}

/// The runs of one live compile, in markup order (empty for every other
/// compile), and where each of the document's sections starts in the
/// markup.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TextMap {
    runs: Vec<Run>,
    /// Where each section's markup starts, in order (the first one ends
    /// the prologue). The live layout keeps each section in a file of its
    /// own, so a key reads only its own section's markup again (Phase 8
    /// part 2).
    #[serde(default)]
    sections: Vec<usize>,
    /// Where the lists of endnotes start and end in the markup: a note
    /// there is far from the block whose text it belongs to.
    #[serde(default)]
    endnotes: Vec<(usize, usize)>,
}

impl TextMap {
    /// Number of runs.
    #[must_use]
    pub fn len(&self) -> usize {
        self.runs.len()
    }

    /// Whether there are no runs.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.runs.is_empty()
    }

    /// The run whose literal starts at `start` in the markup (where a
    /// glyph's span begins).
    #[must_use]
    pub fn run_at(&self, start: usize) -> Option<usize> {
        self.runs.binary_search_by_key(&start, |r| r.start).ok()
    }

    /// Where each section's markup starts, in order.
    #[must_use]
    pub fn section_starts(&self) -> &[usize] {
        &self.sections
    }

    /// Records where each section's markup starts.
    pub(crate) fn set_section_starts(&mut self, starts: Vec<usize>) {
        self.sections = starts;
    }

    /// Records where the lists of endnotes are.
    pub(crate) fn set_endnotes(&mut self, lists: Vec<(usize, usize)>) {
        self.endnotes = lists;
    }

    /// Whether a run is an endnote's text.
    pub(crate) fn in_endnotes(&self, run: usize) -> bool {
        self.runs.get(run).is_some_and(|r| {
            let holds = |&(from, to): &(usize, usize)| from <= r.start && r.start < to;
            self.endnotes.iter().any(holds)
        })
    }

    /// Where each run's literal starts in the markup, in run order.
    pub(crate) fn starts(&self) -> impl Iterator<Item = usize> + '_ {
        self.runs.iter().map(|r| r.start)
    }

    /// The block a run belongs to.
    #[must_use]
    pub fn block(&self, run: usize) -> Option<&BlockId> {
        self.runs.get(run).map(|r| &r.place.block)
    }

    /// Where a run's text came from.
    #[must_use]
    pub fn place(&self, run: usize) -> Option<&TextPlace> {
        self.runs.get(run).map(|r| &r.place)
    }

    /// Length of a run's text in bytes.
    #[must_use]
    pub fn run_len(&self, run: usize) -> Option<usize> {
        self.runs.get(run).map(|r| r.len)
    }

    /// The document place of a layout position.
    #[must_use]
    pub fn caret(&self, pos: TextPos) -> Option<Caret> {
        let run = self.runs.get(pos.run)?;
        (pos.offset <= run.len).then(|| Caret {
            place: run.place.clone(),
            offset: run.from + pos.offset,
        })
    }

    /// The position of `offset` in run `run`'s text, if it holds it.
    fn within(&self, run: usize, offset: usize) -> Option<TextPos> {
        let r = &self.runs[run];
        let at = offset.checked_sub(r.from)?;
        (at <= r.len).then_some(TextPos { run, offset: at })
    }

    /// Of the runs of one place (in order), the one that holds `offset`:
    /// where one piece of a text ends and the next starts, the next (the
    /// caret after a tab stands after its room).
    fn piece(&self, runs: &[usize], offset: usize) -> Option<TextPos> {
        runs.iter().rev().find_map(|&run| self.within(run, offset))
    }

    /// Where each of these stretches of the document's text (from, to) is
    /// in the layout, with the number it came with, sorted by where it
    /// starts; those not laid out are left out.
    pub(crate) fn stretches(
        &self,
        places: &[(usize, Caret, Caret)],
    ) -> Vec<(TextPos, TextPos, usize)> {
        let mut runs: std::collections::HashMap<&TextPlace, Vec<usize>> =
            std::collections::HashMap::new();
        for (i, r) in self.runs.iter().enumerate() {
            runs.entry(&r.place).or_default().push(i);
        }
        let pos = |c: &Caret| self.piece(runs.get(&c.place)?, c.offset);
        let mut out: Vec<_> = places
            .iter()
            .filter_map(|(mark, from, to)| Some((pos(from)?, pos(to)?, *mark)))
            .collect();
        out.sort_unstable();
        out
    }

    /// The layout position of a document place, if that text is laid out.
    #[must_use]
    pub fn pos(&self, caret: &Caret) -> Option<TextPos> {
        let first = self.runs.iter().position(|r| r.place == caret.place)?;
        // A text's pieces are runs one after another.
        let runs: Vec<usize> = (first..self.runs.len())
            .take_while(|&i| self.runs[i].place == caret.place)
            .collect();
        self.piece(&runs, caret.offset)
    }
}

/// Starts a run's literal in the markup while it is being written; removed
/// again by [`take_marks`]. A control character, so it can never come from
/// text: [`crate::compile::lit`] writes those as `\u{…}` escapes.
pub(crate) const MARK_OPEN: char = '\u{1}';
/// Ends the run number after [`MARK_OPEN`].
pub(crate) const MARK_CLOSE: char = '\u{2}';

/// `#"text";` for run `n`, with its start mark.
pub(crate) fn marked_literal(n: usize, literal: &str) -> String {
    format!("{MARK_OPEN}{n}{MARK_CLOSE}#{literal};")
}

/// Removes the run marks from `body`. `places[n]` (the place, the text's
/// length, and where it starts in the place's text) belongs to run `n`; `offset` is where `body` will start in the markup. Returns the
/// clean body, the map, and a function from offsets in the marked body to
/// offsets in the clean one.
pub(crate) fn take_marks(
    body: &str,
    places: Vec<(TextPlace, usize, usize)>,
    offset: usize,
) -> (String, TextMap, Shift) {
    let mut clean = String::with_capacity(body.len());
    let mut starts = vec![None; places.len()];
    let mut removed = Vec::new();
    let mut rest = body;
    let mut at = 0;
    while let Some(open) = rest.find(MARK_OPEN) {
        clean.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let close = after.find(MARK_CLOSE).unwrap_or(after.len());
        let mark_len = 1 + close + usize::from(close < after.len());
        if let Some(slot) = after[..close]
            .parse::<usize>()
            .ok()
            .and_then(|n| starts.get_mut(n))
        {
            // The literal's `"` comes after the `#` that follows the mark.
            *slot = Some(offset + clean.len() + 1);
        }
        removed.push((at + open, mark_len));
        at += open + mark_len;
        rest = &rest[open + mark_len..];
    }
    clean.push_str(rest);
    let mut runs: Vec<Run> = places
        .into_iter()
        .zip(starts)
        .filter_map(|((place, len, from), start)| {
            Some(Run {
                start: start?,
                len,
                place,
                from,
            })
        })
        .collect();
    runs.sort_by_key(|r| r.start);
    (
        clean,
        TextMap {
            runs,
            sections: Vec::new(),
            endnotes: Vec::new(),
        },
        Shift { removed },
    )
}

/// Maps offsets in a marked body to the clean body (see [`take_marks`]).
#[derive(Debug)]
pub(crate) struct Shift {
    /// Where each mark was (in the marked body) and its length, in order.
    removed: Vec<(usize, usize)>,
}

impl Shift {
    pub(crate) fn apply(&self, old: usize) -> usize {
        let gone: usize = self
            .removed
            .iter()
            .take_while(|(at, _)| *at < old)
            .map(|(_, len)| len)
            .sum();
        old - gone
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn place(block: &str, i: usize) -> TextPlace {
        TextPlace {
            block: BlockId::new(block).unwrap(),
            slot: Slot::Body,
            inlines: vec![i],
        }
    }

    #[test]
    fn marks_are_removed_and_runs_found_in_markup_order() {
        // Run 1 is written before run 0 in the body.
        let body = format!(
            "A {}B {}C",
            marked_literal(1, "\"two\""),
            marked_literal(0, "\"one\"")
        );
        let places = vec![(place("b0", 0), 3, 0), (place("b1", 0), 3, 0)];
        let (clean, map, shift) = take_marks(&body, places, 10);
        assert_eq!(clean, "A #\"two\";B #\"one\";C");
        assert_eq!(map.len(), 2);
        // Literal starts are offsets in the full markup (body at 10).
        assert_eq!(map.run_at(10 + 3), Some(0), "\"two\" comes first");
        assert_eq!(map.run_at(10 + 12), Some(1));
        assert_eq!(map.run_at(10 + 4), None);
        let first = map.caret(TextPos { run: 0, offset: 2 }).unwrap();
        assert_eq!(first.place, place("b1", 0));
        assert_eq!(map.pos(&first), Some(TextPos { run: 0, offset: 2 }));
        assert!(
            map.caret(TextPos { run: 0, offset: 4 }).is_none(),
            "past the end"
        );
        // Offsets after a mark move back by the mark's length.
        let marked_c = body.rfind('C').unwrap();
        assert_eq!(shift.apply(marked_c), clean.rfind('C').unwrap());
        assert_eq!(shift.apply(0), 0);
    }

    #[test]
    fn positions_order_by_run_then_offset() {
        let a = TextPos { run: 0, offset: 9 };
        let b = TextPos { run: 1, offset: 0 };
        assert!(a < b);
        assert!(TextPos { run: 1, offset: 2 } > b);
    }
}
