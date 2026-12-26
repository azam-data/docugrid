//! Comments on words (Phase TC): which texts name them, and what keeps them
//! with their words when blocks go.
//!
//! The words of a comment carry its id in their marks, so typing around and
//! in them needs nothing. A comment that no text names is on its whole block:
//! a table or a chart, or a paragraph whose commented words were deleted.

use std::collections::BTreeSet;

use crate::{
    Block, BlockContent, BlockId, Command, Comment, CommentId, Document, Inline, ListItem,
};

/// Calls `f` with each text of the block that comments can be on: a
/// paragraph's, a heading's or a list's, not a caption or a note.
fn each_text<'a>(block: &'a Block, f: &mut impl FnMut(&'a [Inline])) {
    fn items<'a>(list: &'a [ListItem], f: &mut impl FnMut(&'a [Inline])) {
        for item in list {
            f(&item.inlines);
            items(&item.children, f);
        }
    }
    match &block.content {
        BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } => {
            f(inlines);
        }
        BlockContent::List { items: list, .. } => items(list, f),
        _ => {}
    }
}

impl Block {
    /// The comments named by each text run of the block, in reading order
    /// (runs with none are left out).
    #[must_use]
    pub fn commented_runs(&self) -> Vec<&[CommentId]> {
        let mut out = Vec::new();
        each_text(self, &mut |inlines| {
            out.extend(inlines.iter().filter_map(|i| match i {
                Inline::Text { marks, .. } if !marks.comments.is_empty() => {
                    Some(marks.comments.as_slice())
                }
                _ => None,
            }));
        });
        out
    }

    /// Takes the names of comments out of its texts: a copy of the words is
    /// not what was commented on.
    pub fn forget_comments(&mut self) {
        fn texts(inlines: &mut Vec<Inline>) {
            let mut out: Vec<Inline> = Vec::with_capacity(inlines.len());
            for mut inline in std::mem::take(inlines) {
                if let Inline::Text { text, marks } = &mut inline {
                    marks.comments.clear();
                    // Words cut apart by a comment are one text again.
                    if let Some(Inline::Text { text: t, marks: m }) = out.last_mut()
                        && m == marks
                    {
                        t.push_str(text);
                        continue;
                    }
                }
                out.push(inline);
            }
            *inlines = out;
        }
        fn items(list: &mut [ListItem]) {
            for item in list {
                texts(&mut item.inlines);
                items(&mut item.children);
            }
        }
        if self.commented_runs().is_empty() {
            return;
        }
        match &mut self.content {
            BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } => {
                texts(inlines);
            }
            BlockContent::List { items: list, .. } => items(list),
            _ => {}
        }
    }
}

impl Document {
    /// The block a comment is on: the first with words that name it, else
    /// the one it was put on.
    #[must_use]
    pub fn comment_block<'a>(&'a self, comment: &'a Comment) -> &'a BlockId {
        self.block_naming(&comment.id).unwrap_or(&comment.block)
    }

    fn block_naming(&self, id: &CommentId) -> Option<&BlockId> {
        let names = |b: &&Block| b.commented_runs().iter().any(|ids| ids.contains(id));
        let mut blocks = self.sections.iter().flat_map(|s| &s.blocks);
        blocks.find(names).map(|b| &b.id)
    }
}

/// The comments that `commands` could take with a block, as they are before.
pub(crate) fn before_removal(doc: &Document, commands: &[Command]) -> Vec<Comment> {
    let removes = |c: &Command| {
        matches!(
            c,
            Command::RemoveBlock { .. } | Command::RemoveSection { .. }
        )
    };
    if doc.comments.is_empty() || !commands.iter().any(removes) {
        return Vec::new();
    }
    let dropped: BTreeSet<&CommentId> = commands
        .iter()
        .filter_map(|c| match c {
            Command::RemoveComment { comment } => Some(comment),
            _ => None,
        })
        .collect();
    let kept = |c: &&Comment| !dropped.contains(&c.id);
    doc.comments.iter().filter(kept).cloned().collect()
}

/// Commands that bring back those of `before` that went with a block while
/// their words stand in another (two paragraphs joined into one).
pub(crate) fn follow_words(doc: &Document, before: Vec<Comment>) -> Vec<Command> {
    let there: BTreeSet<&CommentId> = doc.comments.iter().map(|c| &c.id).collect();
    before
        .into_iter()
        .filter(|c| !there.contains(&c.id))
        .filter_map(|c| {
            let block = doc.block_naming(&c.id)?.clone();
            Some(Command::AddComment {
                comment: Comment { block, ..c },
                index: None,
            })
        })
        .collect()
}
