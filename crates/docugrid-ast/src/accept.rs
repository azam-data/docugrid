//! A report with all of its tracked changes made (Phase TC).
//!
//! Where the end of a paragraph or list item was taken out, its text goes on
//! into the next one, which then looks as the first did; when none of its
//! text is left, it is gone and the next one stays as it is.

use crate::track::{each_text_mut, join_texts};
use crate::{Block, BlockContent, BlockTrack, Document, Inline, ListItem, Track};

/// A paragraph, a heading or a list item: a text that has an end.
struct Line {
    /// Its block, among those taken apart.
    block: usize,
    /// How deep it is nested in its list.
    depth: usize,
    inlines: Vec<Inline>,
    track: Track,
}

enum Part {
    Line(Line),
    Whole(Block),
}

impl Block {
    /// Makes the changes in its texts.
    fn accept_texts(&mut self) {
        each_text_mut(self, &mut |inlines| {
            if !inlines.iter().any(Inline::is_changed) {
                return;
            }
            let mut kept = std::mem::take(inlines);
            kept.retain(|i| !i.is_deleted());
            kept.iter_mut().for_each(Inline::settle);
            *inlines = join_texts(kept);
        });
    }

    /// Whether the changes are on more than its text and look.
    fn has_changed_ends(&self) -> bool {
        fn any(items: &[ListItem]) -> bool {
            items
                .iter()
                .any(|i| !i.track.is_none() || any(&i.children))
        }
        self.track.inserted.is_some()
            || self.track.deleted.is_some()
            || matches!(&self.content, BlockContent::List { items, .. } if any(items))
    }
}

/// Makes all the tracked changes in `blocks`, which follow one another in a
/// section.
pub fn accept_blocks(blocks: &mut Vec<Block>) {
    let ends = blocks.iter().any(Block::has_changed_ends);
    for block in blocks.iter_mut() {
        block.accept_texts();
        block.track.formatted = None;
    }
    if ends {
        let (shells, parts) = take_apart(std::mem::take(blocks));
        *blocks = put_together(&shells, join_lines(parts));
    }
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
            _ => parts.push(Part::Whole(block)),
        }
    }
    (shells, parts)
}

/// Leaves out what was taken out, and joins the lines whose end was.
fn join_lines(parts: Vec<Part>) -> Vec<Part> {
    let mut out = Vec::with_capacity(parts.len());
    // The line that goes on into the next one.
    let mut open: Option<Line> = None;
    for part in parts {
        match part {
            Part::Whole(block) if block.track.deleted.is_some() => {}
            Part::Whole(mut block) => {
                out.extend(open.take().map(Part::Line));
                block.track = BlockTrack::NONE;
                out.push(Part::Whole(block));
            }
            Part::Line(line) => {
                let goes_on = line.track.deleted.is_some();
                let line = match open.take() {
                    None => line,
                    Some(mut first) => {
                        first.inlines.extend(line.inlines);
                        first.inlines = join_texts(first.inlines);
                        first
                    }
                };
                if !goes_on {
                    out.push(Part::Line(line));
                } else if !line.inlines.is_empty() {
                    open = Some(line);
                }
            }
        }
    }
    out.extend(open.map(Part::Line));
    out
}

fn put_together(shells: &[Block], parts: Vec<Part>) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::with_capacity(parts.len());
    let mut last = None;
    for part in parts {
        let line = match part {
            Part::Whole(block) => {
                out.push(block);
                last = None;
                continue;
            }
            Part::Line(line) => line,
        };
        if last != Some(line.block) {
            out.push(shells[line.block].clone());
        }
        last = Some(line.block);
        match out.last_mut().map(|b| &mut b.content) {
            Some(BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. }) => {
                *inlines = line.inlines;
            }
            Some(BlockContent::List { items, .. }) => add_item(items, line.depth, line.inlines),
            _ => {}
        }
    }
    out
}

/// Adds an item at the end of a list, `depth` deep or as deep as it can go:
/// the item it was under may be gone.
fn add_item(items: &mut Vec<ListItem>, depth: usize, inlines: Vec<Inline>) {
    match items.last_mut() {
        Some(last) if depth > 0 => add_item(&mut last.children, depth - 1, inlines),
        _ => items.push(ListItem {
            inlines,
            children: Vec::new(),
            track: Track::NONE,
        }),
    }
}

impl Document {
    /// Whether any change waits to be accepted or rejected.
    #[must_use]
    pub fn has_changes(&self) -> bool {
        let mut blocks = self.sections.iter().flat_map(|s| &s.blocks);
        let mut any = blocks.any(|b| !b.track.is_none() || b.has_changed_ends());
        self.texts(|_, inlines| any |= inlines.iter().any(Inline::is_changed));
        any
    }

    /// The report as it is with all of its changes accepted.
    #[must_use]
    pub fn accepted(&self) -> Self {
        let mut out = self.clone();
        for section in &mut out.sections {
            accept_blocks(&mut section.blocks);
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
