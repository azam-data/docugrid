//! Tracked changes made or undone (Phase TC): all of them for a report that
//! must not show them, or those a person accepts or rejects (`review.rs`).
//!
//! Accepting leaves out what was taken out; rejecting leaves out what was
//! put in. Where the end of a paragraph or list item is left out, its text
//! goes on into the next one, which then looks as the first did; when none
//! of its text is left, it is gone and the next one stays as it is.

use crate::track::join_texts;
use crate::{
    Block, BlockContent, BlockId, Change, Document, FormatChange, Inline, ListItem, LookChange,
    Marks, TextSlot, Track,
};

/// Something that can have tracked changes of its own, with those it has.
pub(crate) struct Piece<'a> {
    pub block: &'a BlockId,
    pub at: At<'a>,
    pub inserted: Option<&'a Change>,
    pub deleted: Option<&'a Change>,
}

pub(crate) enum At<'a> {
    /// An inline that starts `start` into the text at `slot`, or into the
    /// note `footnote` into that; both count as the editor does.
    Inline {
        slot: &'a TextSlot,
        footnote: Option<usize>,
        start: usize,
        inline: &'a Inline,
    },
    /// The end of the text at `slot`, which is so long.
    End { slot: &'a TextSlot, start: usize },
    /// All of a block without a text of its own.
    Whole(&'a BlockContent),
    /// How a block looks.
    Look(&'a Block),
}

/// What becomes of the changes on a piece: made (true), undone (false), or
/// left to wait.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Verdict {
    pub inserted: Option<bool>,
    pub deleted: Option<bool>,
    pub formatted: Option<bool>,
}

/// Is shown each piece of a report in reading order, and says what becomes
/// of its changes.
pub(crate) trait Judge {
    fn judge(&mut self, piece: &Piece<'_>) -> Verdict;
    /// A text aside begins (a caption, a note, a section's blocks): what
    /// comes until [`Self::leave`] doesn't go on from what was before.
    fn enter(&mut self) {}
    fn leave(&mut self) {}
}

/// Makes all changes.
struct All;

impl Judge for All {
    fn judge(&mut self, _: &Piece<'_>) -> Verdict {
        Verdict {
            inserted: Some(true),
            deleted: Some(true),
            formatted: Some(true),
        }
    }
}

/// Takes off the changes that were decided; false when what they are on is
/// left out by that.
fn stays(inserted: &mut Option<Change>, deleted: &mut Option<Change>, verdict: Verdict) -> bool {
    let put_in = verdict.inserted.filter(|_| inserted.is_some());
    let taken_out = verdict.deleted.filter(|_| deleted.is_some());
    if put_in.is_some() {
        *inserted = None;
    }
    if taken_out.is_some() {
        *deleted = None;
    }
    put_in != Some(false) && taken_out != Some(true)
}

/// The words look as they did before.
fn look_back(marks: &mut Marks, was: Marks) {
    let now = std::mem::take(marks);
    *marks = Marks {
        index: now.index,
        comments: now.comments,
        track: now.track,
        formatted: None,
        ..was
    };
}

/// A run through blocks that asks `judge` about each piece.
struct Settling<'a> {
    judge: &'a mut dyn Judge,
    /// Whether each line, and each block without a text, is left out, in
    /// the order of [`take_apart`].
    out: Vec<bool>,
}

impl Settling<'_> {
    /// Settles the changes in a text and in its notes; gives its length as
    /// it was.
    fn text(
        &mut self,
        block: &BlockId,
        slot: &TextSlot,
        footnote: Option<usize>,
        inlines: &mut Vec<Inline>,
    ) -> usize {
        let mut start = 0;
        let mut settled = false;
        inlines.retain_mut(|inline| {
            let at = start;
            start += inline.editor_len();
            let verdict = self.judge.judge(&Piece {
                block,
                at: At::Inline {
                    slot,
                    footnote,
                    start: at,
                    inline,
                },
                inserted: inline.track().inserted.as_ref(),
                deleted: inline.track().deleted.as_ref(),
            });
            let changed = inline.is_changed();
            if changed {
                let Track { inserted, deleted } = inline.track_mut();
                if !stays(inserted, deleted, verdict) {
                    settled = true;
                    return false;
                }
                if let (Inline::Text { marks, .. }, Some(made)) = (&mut *inline, verdict.formatted)
                    && let Some(change) = marks.formatted.take()
                    && !made
                {
                    let FormatChange { was, .. } = *change;
                    look_back(marks, was);
                }
                settled = true;
            }
            if let Inline::Footnote { inlines, .. } = inline {
                self.judge.enter();
                self.text(block, slot, Some(at), inlines);
                self.judge.leave();
            }
            true
        });
        if settled {
            *inlines = join_texts(std::mem::take(inlines));
        }
        start
    }

    /// Settles a text with an end of its own.
    fn line(
        &mut self,
        block: &BlockId,
        slot: &TextSlot,
        inlines: &mut Vec<Inline>,
        (inserted, deleted): (&mut Option<Change>, &mut Option<Change>),
    ) {
        let start = self.text(block, slot, None, inlines);
        let verdict = self.judge.judge(&Piece {
            block,
            at: At::End { slot, start },
            inserted: inserted.as_ref(),
            deleted: deleted.as_ref(),
        });
        self.out.push(!stays(inserted, deleted, verdict));
    }

    fn items(&mut self, block: &BlockId, path: &mut Vec<usize>, items: &mut [ListItem]) {
        for (n, item) in items.iter_mut().enumerate() {
            path.push(n);
            let Track { inserted, deleted } = &mut item.track;
            let slot = TextSlot::Item(path.clone());
            self.line(block, &slot, &mut item.inlines, (inserted, deleted));
            self.items(block, path, &mut item.children);
            path.pop();
        }
    }

    fn block(&mut self, block: &mut Block) {
        let Block {
            id, track, content, ..
        } = block;
        let ends = (&mut track.inserted, &mut track.deleted);
        match content {
            BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } => {
                self.line(id, &TextSlot::Body, inlines, ends);
            }
            BlockContent::List { items, .. } => self.items(id, &mut Vec::new(), items),
            _ => {
                let verdict = self.judge.judge(&Piece {
                    block: id,
                    at: At::Whole(content),
                    inserted: ends.0.as_ref(),
                    deleted: ends.1.as_ref(),
                });
                self.out.push(!stays(ends.0, ends.1, verdict));
                if let BlockContent::Table { caption, .. }
                | BlockContent::Chart { caption, .. }
                | BlockContent::Image { caption, .. } = content
                {
                    self.judge.enter();
                    self.text(id, &TextSlot::Caption, None, caption);
                    self.judge.leave();
                }
            }
        }
        let verdict = self.judge.judge(&Piece {
            block: &block.id,
            at: At::Look(block),
            inserted: None,
            deleted: None,
        });
        if let Some(made) = verdict.formatted
            && let Some(change) = block.track.formatted.take()
            && !made
        {
            block.look_as(&change);
        }
    }
}

impl Block {
    /// Looks again as it did before `change`, with the text it has now.
    fn look_as(&mut self, change: &LookChange) {
        let mut was = change.was.block(&self.id);
        match (&mut was.content, &mut self.content) {
            (
                BlockContent::Paragraph { inlines: to, .. }
                | BlockContent::Heading { inlines: to, .. },
                BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. },
            ) => *to = std::mem::take(inlines),
            (BlockContent::List { items: to, .. }, BlockContent::List { items, .. }) => {
                *to = std::mem::take(items);
            }
            _ => return,
        }
        self.dir = was.dir;
        self.format = was.format;
        self.content = was.content;
    }
}

/// Settles the changes in `blocks`, which follow one another in a section,
/// as `judge` says.
pub(crate) fn settle_blocks(blocks: &mut Vec<Block>, judge: &mut dyn Judge) {
    let out = Vec::with_capacity(blocks.len());
    let mut run = Settling { judge, out };
    run.judge.enter();
    for block in blocks.iter_mut() {
        run.block(block);
    }
    run.judge.leave();
    if run.out.contains(&true) {
        let (shells, parts) = take_apart(std::mem::take(blocks));
        *blocks = put_together(&shells, join_lines(parts, &run.out));
    }
}

/// Makes all the tracked changes in `blocks`, which follow one another in a
/// section.
pub fn accept_blocks(blocks: &mut Vec<Block>) {
    settle_blocks(blocks, &mut All);
}

/// A paragraph, a heading or a list item: a text that has an end.
struct Line {
    /// Its block, among those taken apart.
    block: usize,
    /// How deep it is nested in its list.
    depth: usize,
    inlines: Vec<Inline>,
    /// The changes on its end.
    track: Track,
}

enum Part {
    Line(Line),
    Whole(Box<Block>),
}

/// The blocks with a text of their own as their lines, and those blocks
/// without them.
fn take_apart(blocks: Vec<Block>) -> (Vec<Block>, Vec<Part>) {
    fn items(list: Vec<ListItem>, block: usize, depth: usize, out: &mut Vec<Part>) {
        for item in list {
            out.push(Part::Line(Line {
                block,
                depth,
                inlines: item.inlines,
                track: item.track,
            }));
            items(item.children, block, depth + 1, out);
        }
    }
    let mut shells = Vec::new();
    let mut parts = Vec::new();
    for mut block in blocks {
        let at = shells.len();
        match &mut block.content {
            BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } => {
                parts.push(Part::Line(Line {
                    block: at,
                    depth: 0,
                    inlines: std::mem::take(inlines),
                    track: Track {
                        inserted: block.track.inserted.take(),
                        deleted: block.track.deleted.take(),
                    },
                }));
                shells.push(block);
            }
            BlockContent::List { items: list, .. } => {
                items(std::mem::take(list), at, 0, &mut parts);
                shells.push(block);
            }
            _ => parts.push(Part::Whole(Box::new(block))),
        }
    }
    (shells, parts)
}

/// Leaves out the blocks that are `out`, and joins each line whose end is
/// with the next one.
fn join_lines(parts: Vec<Part>, out: &[bool]) -> Vec<Part> {
    let mut kept = Vec::with_capacity(parts.len());
    // The line that goes on into the next one.
    let mut open: Option<Line> = None;
    for (part, &out) in parts.into_iter().zip(out) {
        match part {
            Part::Whole(_) if out => {}
            Part::Whole(block) => {
                kept.extend(open.take().map(Part::Line));
                kept.push(Part::Whole(block));
            }
            Part::Line(line) => {
                let line = match open.take() {
                    None => line,
                    Some(mut first) => {
                        first.inlines.extend(line.inlines);
                        first.inlines = join_texts(first.inlines);
                        first.track = line.track;
                        first
                    }
                };
                if !out {
                    kept.push(Part::Line(line));
                } else if !line.inlines.is_empty() {
                    open = Some(line);
                }
            }
        }
    }
    kept.extend(open.map(Part::Line));
    kept
}

fn put_together(shells: &[Block], parts: Vec<Part>) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::with_capacity(parts.len());
    let mut last = None;
    for part in parts {
        let line = match part {
            Part::Whole(block) => {
                out.push(*block);
                last = None;
                continue;
            }
            Part::Line(line) => line,
        };
        if last != Some(line.block) {
            out.push(shells[line.block].clone());
        }
        last = Some(line.block);
        let Some(Block { track, content, .. }) = out.last_mut() else {
            continue;
        };
        match content {
            BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } => {
                *inlines = line.inlines;
                track.inserted = line.track.inserted;
                track.deleted = line.track.deleted;
            }
            BlockContent::List { items, .. } => {
                let item = ListItem {
                    inlines: line.inlines,
                    children: Vec::new(),
                    track: line.track,
                };
                add_item(items, line.depth, item);
            }
            _ => {}
        }
    }
    out
}

/// Adds an item at the end of a list, `depth` deep or as deep as it can go:
/// the item it was under may be gone.
fn add_item(items: &mut Vec<ListItem>, depth: usize, item: ListItem) {
    match items.last_mut() {
        Some(last) if depth > 0 => add_item(&mut last.children, depth - 1, item),
        _ => items.push(item),
    }
}

impl Document {
    /// Whether any change waits to be accepted or rejected.
    #[must_use]
    pub fn has_changes(&self) -> bool {
        let mut any = false;
        for block in self.sections.iter().flat_map(|s| &s.blocks) {
            block.each_change(&mut |_| any = true);
        }
        any
    }

    /// The report as it is with all of its changes accepted.
    #[must_use]
    pub fn accepted(&self) -> Self {
        let mut out = self.clone();
        for section in &mut out.sections {
            accept_blocks(&mut section.blocks);
            if let Some(canvas) = &section.canvas {
                let kept: std::collections::HashSet<_> =
                    section.blocks.iter().map(|b| &b.id).collect();
                section.canvas = Some(canvas.keeping(|b| kept.contains(b)));
            }
        }
        // A comment goes with its block, unless its words went on into
        // another.
        for mut comment in std::mem::take(&mut out.comments) {
            if out.block(&comment.block).is_none() {
                let Some(block) = out.block_naming(&comment.id) else {
                    continue;
                };
                comment.block = block.clone();
            }
            out.comments.push(comment);
        }
        out
    }
}
