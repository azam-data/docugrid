//! Showing on the pages the tracked changes that the text itself can't show
//! (Phase TC): says which blocks have changes, whose, and which ends of
//! paragraphs and breaks were put in or taken out; the layout finds them.
//! And going through the changes, to accept or reject them.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use docugrid_ast::{
    Block, BlockContent, BlockId, Change, ChangeKind, Document, ListItem, ReviewChange, Transaction,
};
use docugrid_typeset::{ChangesCall, HiddenAt, HiddenEnd, HiddenKind, LiveCall, LiveReply, Slot};

use super::find_ops::live_slot;
use super::hidden_ops;
use super::live_ops::{MAX_LIVE_SVGS, live_failed};
use super::{Result, Session, Step};
use crate::host::Host;
use crate::ipc::{
    ChangeAuthor, ChangeNote, ChangeSign, ChangedBlock, FindPlace, Response, ReviewChangeView,
};

/// Most changes listed at a time.
const MAX_CHANGES: usize = 2_000;

/// Whose changes wait, each with a colour.
pub(super) fn authors(doc: &Document) -> Vec<ChangeAuthor> {
    let authors = doc.change_authors().into_iter().enumerate();
    authors
        .map(|(n, name)| ChangeAuthor {
            name: name.to_owned(),
            color: docugrid_typeset::change_color(n).to_owned(),
        })
        .collect()
}

/// What to look for on the pages, and what each thing found means.
#[derive(Debug, Default)]
struct Changed {
    blocks: BTreeMap<String, (BlockId, Option<ChangeNote>, Vec<ChangeNote>)>,
    ends: Vec<(HiddenEnd, ChangeNote)>,
    breaks: Vec<((HiddenKind, HiddenAt), ChangeNote)>,
}

impl From<ReviewChange> for ReviewChangeView {
    fn from(c: ReviewChange) -> Self {
        let block = c.place.block.to_string();
        let place = c.place.slot.map(|slot| FindPlace {
            block: block.clone(),
            slot: live_slot(&slot),
            footnote: c.place.footnote,
            start: c.place.start,
            end: c.place.end,
        });
        Self {
            id: c.id,
            kind: c.kind,
            author: c.author,
            at: c.at,
            text: c.text,
            looks: c.looks,
            block,
            place,
        }
    }
}

impl<H: Host> Session<H> {
    pub(super) fn review_changes(&self) -> Response {
        let changes = self.doc.document().review_changes();
        Response::Changes {
            total: changes.len(),
            changes: changes
                .into_iter()
                .take(MAX_CHANGES)
                .map(Into::into)
                .collect(),
        }
    }

    /// Accepts or rejects the changes called `ids`, all without it.
    pub(super) fn settle_changes(
        &mut self,
        accept: bool,
        ids: Option<&[String]>,
    ) -> Result<Response> {
        let (commands, count) = self.doc.document().settle_changes(accept, ids);
        if count > 0 {
            let what = match (accept, ids.is_some()) {
                (true, true) => "Accept change",
                (true, false) => "Accept all changes",
                (false, true) => "Reject change",
                (false, false) => "Reject all changes",
            };
            let tx = Transaction {
                label: what.into(),
                commands,
                coalesce: None,
            };
            let doc = self.doc.package.document_mut();
            self.doc
                .history
                .apply(doc, tx)
                .map_err(|e| format!("edit refused: {e}"))?;
            self.doc.changes.mark();
        }
        Ok(Response::ChangesSettled {
            count,
            state: self.state(),
        })
    }

    pub(super) fn live_changes(&self, mut pages: Vec<usize>) -> Step {
        pages.truncate(MAX_LIVE_SVGS);
        let mut changed = changed(self.doc.document());
        let timeout = self.config.preview_timeout;
        let live = Arc::clone(&self.live);
        Step::Later(Box::new(move || {
            if changed.blocks.is_empty() && changed.breaks.is_empty() {
                return Response::LiveChanges {
                    blocks: Vec::new(),
                    signs: Vec::new(),
                };
            }
            let on_pages: HashSet<String> =
                match live.live(None, LiveCall::Blocks(pages.clone()), timeout) {
                    Ok(LiveReply::Blocks(blocks)) => blocks.into_iter().collect(),
                    other => return live_failed(other),
                };
            changed
                .ends
                .retain(|(e, _)| on_pages.contains(e.text.place.block.as_str()));
            let call = ChangesCall {
                pages,
                blocks: changed.blocks.values().map(|(id, ..)| id.clone()).collect(),
                ends: changed.ends.iter().map(|(e, _)| e.clone()).collect(),
                breaks: changed.breaks.iter().map(|(b, _)| b.clone()).collect(),
            };
            let at = match live.live(None, LiveCall::Changes(call), timeout) {
                Ok(LiveReply::Changes(at)) => at,
                other => return live_failed(other),
            };
            let blocks = at.blocks.into_iter().filter_map(|(b, edge)| {
                let (_, whole, changes) = changed.blocks.get(&b.block)?.clone();
                Some(ChangedBlock {
                    block: b.block,
                    page: b.page,
                    left: b.left,
                    top: b.top,
                    right: b.right,
                    bottom: b.bottom,
                    edge,
                    whole,
                    changes,
                })
            });
            let ends = at.ends.into_iter().map(|(n, at)| ChangeSign {
                at,
                change: changed.ends[n].1.clone(),
            });
            let breaks = at.breaks.into_iter().map(|(n, at)| ChangeSign {
                at,
                change: changed.breaks[n].1.clone(),
            });
            Response::LiveChanges {
                blocks: blocks.collect(),
                signs: ends.chain(breaks).collect(),
            }
        }))
    }
}

/// What an end or a whole block shows: that it was taken out, if it was
/// both put in and taken out.
fn note(inserted: Option<&Change>, deleted: Option<&Change>) -> Option<ChangeNote> {
    let (kind, change) = match (inserted, deleted) {
        (_, Some(change)) => (ChangeKind::Deleted, change),
        (Some(change), None) => (ChangeKind::Inserted, change),
        (None, None) => return None,
    };
    Some(ChangeNote {
        kind,
        author: change.author.clone(),
        at: change.at.clone(),
    })
}

fn block_note(block: &Block) -> Option<ChangeNote> {
    note(block.track.inserted.as_ref(), block.track.deleted.as_ref())
}

/// Who did what in `block`, each once, with the last time.
fn notes(block: &Block) -> Vec<ChangeNote> {
    let mut last: BTreeMap<(&str, ChangeKind), &str> = BTreeMap::new();
    block.each_change(&mut |c| {
        let at = last.entry((c.author, c.kind)).or_insert(c.at);
        *at = c.at.max(at);
    });
    let notes = last.into_iter().map(|((author, kind), at)| ChangeNote {
        kind,
        author: author.to_owned(),
        at: at.to_owned(),
    });
    notes.collect()
}

fn item_at<'a>(items: &'a [ListItem], path: &[usize]) -> Option<&'a ListItem> {
    let (first, rest) = path.split_first()?;
    let item = items.get(*first)?;
    if rest.is_empty() {
        Some(item)
    } else {
        item_at(&item.children, rest)
    }
}

/// What was done to the end of the text at `slot` of `block`.
fn end_note(block: &Block, slot: &Slot) -> Option<ChangeNote> {
    match (&block.content, slot) {
        (BlockContent::List { items, .. }, Slot::Item(path)) => {
            let track = &item_at(items, path)?.track;
            note(track.inserted.as_ref(), track.deleted.as_ref())
        }
        (_, Slot::Body) => block_note(block),
        _ => None,
    }
}

fn changed(doc: &Document) -> Changed {
    let mut out = Changed::default();
    let mut blocks: HashMap<&str, &Block> = HashMap::new();
    for block in doc.sections.iter().flat_map(|s| &s.blocks) {
        let changes = notes(block);
        if changes.is_empty() {
            continue;
        }
        blocks.insert(block.id.as_str(), block);
        let is_break = matches!(
            block.content,
            BlockContent::PageBreak | BlockContent::ColumnBreak
        );
        if !is_break {
            let whole = block_note(block).filter(|_| !block.content.is_text());
            let id = block.id.to_string();
            out.blocks.insert(id, (block.id.clone(), whole, changes));
        }
    }
    if blocks.is_empty() {
        return out;
    }
    for end in hidden_ops::ends(doc) {
        let place = &end.text.place;
        if end.kind == HiddenKind::Paragraph
            && let Some(block) = blocks.get(place.block.as_str())
            && let Some(note) = end_note(block, &place.slot)
        {
            out.ends.push((end, note));
        }
    }
    for (id, kind, at) in hidden_ops::breaks(doc) {
        if let Some(note) = blocks.get(id.as_str()).and_then(|b| block_note(b)) {
            out.breaks.push(((kind, at), note));
        }
    }
    out
}
