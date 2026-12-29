//! Showing on the pages what does not print (Phase 11, "hidden marks"):
//! says where the report's paragraphs, lines, pages and columns end; the
//! layout finds those places and the spaces.

use std::collections::HashSet;
use std::sync::Arc;

use docugrid_ast::{BlockContent, BlockId, Document, Inline, TextSlot};
use docugrid_typeset::{
    Caret, HiddenAt, HiddenCall, HiddenEnd, HiddenKind, LiveCall, LiveReply, TextPlace,
};

use super::find_ops::laid_slot;
use super::live_ops::{MAX_LIVE_SVGS, live_failed};
use super::{Session, Step};
use crate::host::Host;
use crate::ipc::Response;

impl<H: Host> Session<H> {
    pub(super) fn live_hidden(&self, mut pages: Vec<usize>) -> Step {
        pages.truncate(MAX_LIVE_SVGS);
        let mut ends = ends(self.doc.document());
        let breaks = breaks(self.doc.document());
        let breaks = breaks.into_iter().map(|(_, kind, at)| (kind, at)).collect();
        let timeout = self.config.preview_timeout;
        let live = Arc::clone(&self.live);
        Step::Later(Box::new(move || {
            let on_pages: HashSet<String> =
                match live.live(None, LiveCall::Blocks(pages.clone()), timeout) {
                    Ok(LiveReply::Blocks(blocks)) => blocks.into_iter().collect(),
                    other => return live_failed(other),
                };
            ends.retain(|e| on_pages.contains(e.text.place.block.as_str()));
            let call = HiddenCall {
                pages,
                ends,
                breaks,
            };
            match live.live(None, LiveCall::Hidden(call), timeout) {
                Ok(LiveReply::Hidden(marks)) => Response::LiveHidden { marks },
                other => live_failed(other),
            }
        }))
    }
}

/// The ends of the paragraphs, headings and list items and of the lines
/// broken inside them, each after the text before it. One with no text
/// before it (a paragraph that is only a live value) has no place.
pub(super) fn ends(doc: &Document) -> Vec<HiddenEnd> {
    let mut out = Vec::new();
    doc.texts(|text, inlines| {
        if text.footnote.is_some() || text.slot == TextSlot::Caption {
            return;
        }
        let mut end = |index: usize, offset: usize, kind, followed| {
            out.push(HiddenEnd {
                kind,
                text: Caret {
                    place: TextPlace {
                        block: text.block.clone(),
                        slot: laid_slot(&text.slot),
                        inlines: vec![index],
                    },
                    offset,
                },
                followed,
            });
        };
        for (i, inline) in inlines.iter().enumerate() {
            let Inline::Text { text, .. } = inline else {
                continue;
            };
            let after = &inlines[i + 1..];
            let next = after
                .iter()
                .position(|i| matches!(i, Inline::Text { .. } | Inline::LineBreak { .. }));
            let kind = match next.map(|n| &after[n]) {
                None => HiddenKind::Paragraph,
                Some(Inline::LineBreak { .. }) => HiddenKind::Line,
                Some(_) => continue,
            };
            end(i, text.len(), kind, next.unwrap_or(after.len()) > 0);
        }
        // An empty last line has a place of its own on the pages.
        if matches!(inlines.last(), None | Some(Inline::LineBreak { .. })) {
            end(inlines.len(), 0, HiddenKind::Paragraph, false);
        }
    });
    out
}

/// The page and column breaks: each one's own block, its kind and where it
/// is. The layout knows a column break only by the
/// block before it.
pub(super) fn breaks(doc: &Document) -> Vec<(BlockId, HiddenKind, HiddenAt)> {
    let mut out = Vec::new();
    for section in &doc.sections {
        let mut before = None;
        for block in &section.blocks {
            match block.content {
                BlockContent::PageBreak => {
                    let at = HiddenAt::Start(block.id.clone());
                    out.push((block.id.clone(), HiddenKind::PageBreak, at));
                }
                BlockContent::ColumnBreak => {
                    let at = before.take().map(HiddenAt::End);
                    out.extend(at.map(|at| (block.id.clone(), HiddenKind::ColumnBreak, at)));
                    continue;
                }
                _ => {}
            }
            before = Some(block.id.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use docugrid_ast::Block;

    fn block(id: &str, content: BlockContent) -> Block {
        Block {
            id: BlockId::new(id).unwrap(),
            dir: Default::default(),
            lang: None,
            span: None,
            sidebar: None,
            format: Default::default(),
            track: Default::default(),
            content,
        }
    }

    #[test]
    fn ends_come_after_the_text_before_them() {
        let pill = || Inline::DataPill {
            track: docugrid_ast::Track::NONE,
            reference: "T[A]".into(),
        };
        let mut doc = Document::new("T").unwrap();
        let mut add = |id: &str, inlines| {
            let content = BlockContent::Paragraph {
                style: Default::default(),
                align: Default::default(),
                inlines,
            };
            doc.sections[0].blocks.push(block(id, content));
        };
        add(
            "a",
            vec![
                Inline::text("one"),
                Inline::line_break(),
                Inline::text("two "),
                pill(),
            ],
        );
        add("b", vec![]);
        add("c", vec![pill()]);
        add(
            "d",
            vec![Inline::text("x"), Inline::text("y"), Inline::line_break()],
        );
        let found: Vec<_> = ends(&doc)
            .into_iter()
            .map(|e| {
                let place = e.text.place;
                (
                    place.block.to_string(),
                    place.inlines[0],
                    e.text.offset,
                    e.kind,
                    e.followed,
                )
            })
            .collect();
        let (line, para) = (HiddenKind::Line, HiddenKind::Paragraph);
        assert_eq!(
            found,
            [
                ("a".to_string(), 0, 3, line, false),
                ("a".to_string(), 2, 4, para, true),
                ("b".to_string(), 0, 0, para, false),
                ("d".to_string(), 1, 1, line, false),
                ("d".to_string(), 3, 0, para, false),
            ]
        );
    }

    #[test]
    fn a_column_break_is_after_the_block_before_it() {
        let mut doc = Document::new("T").unwrap();
        doc.sections[0].blocks = vec![
            block("c0", BlockContent::ColumnBreak),
            block("p1", BlockContent::PageBreak),
            block("c1", BlockContent::ColumnBreak),
            block("c2", BlockContent::ColumnBreak),
        ];
        let [p1, c1] = ["p1", "c1"].map(|id| BlockId::new(id).unwrap());
        assert_eq!(
            breaks(&doc),
            [
                (
                    p1.clone(),
                    HiddenKind::PageBreak,
                    HiddenAt::Start(p1.clone())
                ),
                (c1, HiddenKind::ColumnBreak, HiddenAt::End(p1)),
            ]
        );
    }
}
