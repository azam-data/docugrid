//! Pasting into a text: what a block becomes, and what comes after it, when
//! other blocks go in at a place in its words. The first and last of those
//! join the words on either side, as in any word processor.

use std::ops::Range;

use crate::model::{
    Align, Block, BlockContent, BlockId, Direction, Inline, ListItem, Marks, ParagraphStyle,
};
use crate::restyle::cut_at;
use crate::track::join_texts;
use crate::{AstError, BlockTrack, Change, ParagraphFormat, TextSlot, Track};

/// What a paste made of a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spliced {
    /// The blocks in its place; one of them has its ID.
    pub blocks: Vec<Block>,
    /// Where what went in ends: the block, the text in it, and how far in,
    /// counted as the editor does. `None` after a table or a picture.
    pub end: Option<(BlockId, TextSlot, usize)>,
}

/// A text cut in two.
struct Cut {
    head: Vec<Inline>,
    tail: Vec<Inline>,
}

fn len(inlines: &[Inline]) -> usize {
    inlines.iter().map(Inline::editor_len).sum()
}

fn joined(mut a: Vec<Inline>, b: Vec<Inline>) -> Vec<Inline> {
    a.extend(b);
    join_texts(a)
}

/// Cuts `text` at `range`; what is in the range goes, or stays as taken out
/// by `who`.
fn cut(text: &[Inline], range: &Range<usize>, who: Option<&Change>) -> Option<Cut> {
    let mut head = text.to_vec();
    if range.start > range.end || !cut_at(&mut head, range.start) || !cut_at(&mut head, range.end) {
        return None;
    }
    let after = |inlines: &[Inline], at: usize| {
        let mut left = at;
        inlines
            .iter()
            .position(|i| {
                let here = left == 0;
                left = left.saturating_sub(i.editor_len());
                here
            })
            .unwrap_or(inlines.len())
    };
    let tail = head.split_off(after(&head, range.end));
    let mut taken = head.split_off(after(&head, range.start));
    if let Some(who) = who {
        // One's own words that are still a tracked change just go.
        taken.retain(|i| {
            let by = i.track().inserted.as_ref();
            i.is_deleted() || by.is_none_or(|c| c.author != who.author)
        });
        for i in &mut taken {
            i.track_mut().deleted.get_or_insert_with(|| who.clone());
        }
        head.extend(taken);
    }
    Some(Cut { head, tail })
}

/// The text of a paragraph or heading.
fn body(block: &mut Block) -> Option<&mut Vec<Inline>> {
    match &mut block.content {
        BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } => {
            Some(inlines)
        }
        _ => None,
    }
}

/// The items of a list.
fn items(block: &mut Block) -> Option<&mut Vec<ListItem>> {
    match &mut block.content {
        BlockContent::List { items, .. } => Some(items),
        _ => None,
    }
}

/// The last item, however far in, and where it is.
fn last_item<'a>(list: &'a mut [ListItem], path: &mut Vec<usize>) -> Option<&'a mut ListItem> {
    let at = list.len().checked_sub(1)?;
    path.push(at);
    let last = &mut list[at];
    if last.children.is_empty() {
        Some(last)
    } else {
        last_item(&mut last.children, path)
    }
}

/// `list` cut after the item at `path`: that item is the last of the first
/// part, and those under it or after it are the second.
fn cut_list(list: &mut Vec<ListItem>, path: &[usize]) -> Option<(Vec<ListItem>, Vec<ListItem>)> {
    let (&at, rest) = path.split_first()?;
    let mut after = list.split_off((at + 1).min(list.len()));
    let item = list.get_mut(at)?;
    if rest.is_empty() {
        return Some((std::mem::take(&mut item.children), after));
    }
    let (under, mut inner) = cut_list(&mut item.children, rest)?;
    inner.append(&mut after);
    Some((under, inner))
}

fn is_text(block: &Block) -> bool {
    matches!(
        block.content,
        BlockContent::Paragraph { .. } | BlockContent::Heading { .. }
    )
}

/// The words of `new`, when it is only words: one paragraph, or, in the
/// middle of a text, one heading or list item.
fn words(new: &[Block], in_text: bool) -> Option<Vec<Inline>> {
    let [only] = new else { return None };
    match &only.content {
        BlockContent::Paragraph { inlines, .. } => Some(inlines.clone()),
        BlockContent::Heading { inlines, .. } if in_text => Some(inlines.clone()),
        BlockContent::List { items, .. } if in_text => match items.as_slice() {
            [item] if item.children.is_empty() => Some(item.inlines.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// An empty paragraph.
fn empty_line() -> Result<Block, AstError> {
    Ok(Block {
        id: BlockId::generate()?,
        dir: Direction::Auto,
        lang: None,
        span: None,
        format: ParagraphFormat::default(),
        sidebar: None,
        track: BlockTrack::NONE,
        content: BlockContent::Paragraph {
            style: ParagraphStyle::Normal,
            align: Align::Start,
            inlines: Vec::new(),
        },
    })
}

impl Block {
    /// How words put in at `at` of the text at `slot` look, to look like
    /// those round them.
    #[must_use]
    pub fn marks_at(&self, slot: &TextSlot, at: usize) -> Marks {
        let mut left = at;
        let mut before = None;
        let mut after = None;
        for i in self.text_at(slot).into_iter().flatten() {
            let marks = match i {
                Inline::Text { marks, .. } => Some(marks),
                _ => None,
            };
            if left == 0 {
                after = marks;
                break;
            }
            before = marks;
            if left < i.editor_len() {
                after = marks;
                break;
            }
            left -= i.editor_len();
        }
        let mut marks = before.or(after).cloned().unwrap_or_default();
        // A link ends where its words do.
        if after.is_none_or(|m| m.link != marks.link) || before.is_none() {
            marks.link = None;
        }
        Marks {
            index: None,
            comments: Vec::new(),
            track: Track::NONE,
            formatted: None,
            ..marks
        }
    }

    /// This block with the blocks `new` in place of the words at `range` of
    /// its text at `slot`; the range counts as `format_words` does. With
    /// `room`, an empty line follows a table or picture at the end, to go on
    /// typing in. As a tracked change by `who`, words taken out stay.
    ///
    /// # Errors
    /// No random numbers for new IDs. `None` when there is no such place.
    pub fn splice(
        &self,
        slot: &TextSlot,
        range: &Range<usize>,
        mut new: Vec<Self>,
        room: bool,
        who: Option<&Change>,
    ) -> Result<Option<Spliced>, AstError> {
        let Some(text) = self.text_at(slot) else {
            return Ok(None);
        };
        let Some(cut) = cut(text, range, who) else {
            return Ok(None);
        };
        for block in &mut new {
            if let Some(who) = who {
                block.track_as_new(who);
            }
            if block.content.is_text() {
                block.sidebar.clone_from(&self.sidebar);
            }
        }
        let in_text = !cut.head.is_empty() || matches!(slot, TextSlot::Item(_));
        if let Some(words) = words(&new, in_text) {
            let mut block = self.clone();
            let at = len(&cut.head) + len(&words);
            if let Some(text) = block.text_at_mut(slot) {
                *text = joined(joined(cut.head, words), cut.tail);
            }
            let end = Some((self.id.clone(), slot.clone(), at));
            return Ok(Some(Spliced {
                blocks: vec![block],
                end,
            }));
        }
        let spliced = match slot {
            TextSlot::Item(path) => self.splice_item(path, cut, new, room, who)?,
            _ => self.splice_body(cut, new, room, who)?,
        };
        Ok(Some(spliced))
    }

    fn splice_body(
        &self,
        cut: Cut,
        mut new: Vec<Self>,
        room: bool,
        who: Option<&Change>,
    ) -> Result<Spliced, AstError> {
        let Cut { head, tail } = cut;
        let mut out = Vec::new();
        let on_empty_line = head.is_empty() && tail.is_empty();
        if on_empty_line {
            // On an empty line they take its place.
            let own = self.track.inserted.as_ref();
            if let Some(who) = who.filter(|w| own.is_none_or(|c| c.author != w.author)) {
                let mut line = self.clone();
                line.track.deleted.get_or_insert_with(|| who.clone());
                out.push(line);
            }
        } else if !head.is_empty() || new.first().is_some_and(is_paragraph) {
            // The first joins the words before.
            let mut first = self.clone();
            let mut inlines = head;
            if let Some(words) = take_first(&mut new) {
                inlines = joined(inlines, words);
            }
            // The end of this text is now a new one, unless none follows.
            if !tail.is_empty() || new.last().is_some_and(|b| b.content.is_text()) {
                give_end(&mut first.track, inserted(who));
            }
            if let Some(text) = body(&mut first) {
                *text = inlines;
            }
            out.push(first);
        }
        let ended = (!on_empty_line).then(|| Track {
            inserted: self.track.inserted.clone(),
            deleted: self.track.deleted.clone(),
        });
        let end = join_last(&mut new, tail.clone(), ended);
        let mut rest = None;
        if end.is_none() && !tail.is_empty() {
            // After a table or picture the words go on in a block like this.
            let mut block = self.clone();
            if let Some(text) = body(&mut block) {
                *text = tail;
            }
            rest = Some(block);
        } else if end.is_none() && room {
            rest = Some(empty_line()?);
        }
        out.append(&mut new);
        out.extend(rest);
        self.keep_id(out, end)
    }

    fn splice_item(
        &self,
        path: &[usize],
        cut: Cut,
        mut new: Vec<Self>,
        room: bool,
        who: Option<&Change>,
    ) -> Result<Spliced, AstError> {
        let mut first = self.clone();
        let Cut { head, mut tail } = cut;
        let none = || AstError::Invalid {
            at: self.id.to_string(),
            reason: "no such list item",
        };
        // One list goes into this one, item by item.
        if let [only] = new.as_mut_slice()
            && let Some(more) = items(only)
        {
            let mut more = std::mem::take(more);
            let list = items(&mut first).ok_or_else(none)?;
            let (at, siblings) = siblings(list, path).ok_or_else(none)?;
            let mut inner = Vec::new();
            let count = more.len();
            let last = last_item(&mut more, &mut inner).ok_or_else(none)?;
            let offset = len(&last.inlines);
            last.inlines = joined(std::mem::take(&mut last.inlines), tail);
            last.children = std::mem::take(&mut siblings[at].children);
            last.track = siblings[at].track.clone();
            let before = if inner == [0] { len(&head) } else { 0 };
            let mut rest = more.split_off(1.min(count));
            let opening = more.pop().ok_or_else(none)?;
            siblings[at] = ListItem {
                inlines: joined(head, opening.inlines),
                ..opening
            };
            siblings.splice(at + 1..=at, rest.drain(..));
            let mut end = path.to_vec();
            if let Some(place) = end.last_mut() {
                *place += inner[0];
            }
            end.extend(&inner[1..]);
            return Ok(Spliced {
                blocks: vec![first],
                end: Some((self.id.clone(), TextSlot::Item(end), offset + before)),
            });
        }
        // Otherwise the list ends here, and goes on after them.
        let list = items(&mut first).ok_or_else(none)?;
        let (under, after) = cut_list(list, path).ok_or_else(none)?;
        let words = new
            .first()
            .is_some_and(is_text)
            .then(|| take_first(&mut new))
            .flatten();
        if let Some(text) = first.text_at_mut(&TextSlot::Item(path.to_vec())) {
            *text = joined(head, words.unwrap_or_default());
        }
        let joins = new.last().is_some_and(|b| b.content.is_text());
        let mut ended = Track::NONE;
        if (joins || !tail.is_empty() || !under.is_empty())
            && let Some(item) = items(&mut first).and_then(|l| last_item(l, &mut Vec::new()))
        {
            ended = std::mem::replace(&mut item.track, inserted(who));
        }
        let words_after = if joins {
            std::mem::take(&mut tail)
        } else {
            Vec::new()
        };
        let end = join_last(&mut new, words_after, Some(ended.clone()));
        let mut rest = after;
        if let Some(list) = new.last_mut().and_then(items) {
            // The list that went in last goes on with these.
            if let Some(last) = last_item(list, &mut Vec::new()) {
                last.children = under;
            }
            list.append(&mut rest);
        } else if !tail.is_empty() || !under.is_empty() {
            let track = if joins { Track::NONE } else { ended };
            let item = ListItem {
                inlines: tail,
                children: under,
                track,
            };
            rest.insert(0, item);
        }
        let mut out = vec![first];
        out.append(&mut new);
        if !rest.is_empty() {
            let mut block = self.clone();
            block.id = BlockId::generate()?;
            if let Some(items) = items(&mut block) {
                *items = rest;
            }
            out.push(block);
        } else if end.is_none() && room {
            out.push(empty_line()?);
        }
        self.keep_id(out, end)
    }

    /// Sees to it that just one of `blocks`, the first that can, has this
    /// block's ID.
    fn keep_id(
        &self,
        mut blocks: Vec<Self>,
        mut end: Option<(BlockId, TextSlot, usize)>,
    ) -> Result<Spliced, AstError> {
        let mut mine = blocks.iter().position(|b| b.id == self.id);
        if mine.is_none() {
            mine = blocks.iter().position(|b| b.content.is_text()).or(Some(0));
            if let Some(block) = mine.and_then(|i| blocks.get_mut(i)) {
                if let Some(end) = end.as_mut().filter(|e| e.0 == block.id) {
                    end.0 = self.id.clone();
                }
                block.id = self.id.clone();
            }
        }
        for (i, block) in blocks.iter_mut().enumerate() {
            if block.id == self.id && Some(i) != mine {
                block.id = BlockId::generate()?;
            }
        }
        Ok(Spliced { blocks, end })
    }
}

/// Puts the words `tail` at the end of the last of `new`, when it has a text,
/// which then ends as `ended` says, and answers where what went in ends.
fn join_last(
    new: &mut [Block],
    tail: Vec<Inline>,
    ended: Option<Track>,
) -> Option<(BlockId, TextSlot, usize)> {
    let last = new.last_mut()?;
    let id = last.id.clone();
    let mut path = Vec::new();
    let (slot, text): (_, &mut Vec<Inline>) = if is_text(last) {
        if let Some(ended) = ended {
            give_end(&mut last.track, ended);
        }
        (TextSlot::Body, body(last)?)
    } else {
        let item = last_item(items(last)?, &mut path)?;
        if let Some(ended) = ended {
            item.track = ended;
        }
        (TextSlot::Item(path), &mut item.inlines)
    };
    let at = len(text);
    *text = joined(std::mem::take(text), tail);
    Some((id, slot, at))
}

/// Makes the end of a text one that was put in or taken out as `end` says.
fn give_end(track: &mut BlockTrack, end: Track) {
    track.inserted = end.inserted;
    track.deleted = end.deleted;
}

fn is_paragraph(block: &Block) -> bool {
    matches!(block.content, BlockContent::Paragraph { .. })
}

fn inserted(who: Option<&Change>) -> Track {
    Track {
        inserted: who.cloned(),
        deleted: None,
    }
}

/// The list that the item at `path` is in, and which of it.
fn siblings<'a>(
    list: &'a mut Vec<ListItem>,
    path: &[usize],
) -> Option<(usize, &'a mut Vec<ListItem>)> {
    let (&at, rest) = path.split_first()?;
    if rest.is_empty() {
        return (at < list.len()).then_some((at, list));
    }
    siblings(&mut list.get_mut(at)?.children, rest)
}

/// Takes the words off the start of `new`: its first block, or the first
/// item of a list; `None` when it starts with something else.
fn take_first(new: &mut Vec<Block>) -> Option<Vec<Inline>> {
    let first = new.first_mut()?;
    if let Some(text) = body(first) {
        let text = std::mem::take(text);
        new.remove(0);
        return Some(text);
    }
    let list = items(first)?;
    if list.is_empty() {
        return None;
    }
    let item = list.remove(0);
    list.splice(0..0, item.children);
    if list.is_empty() {
        new.remove(0);
    }
    Some(item.inlines)
}
