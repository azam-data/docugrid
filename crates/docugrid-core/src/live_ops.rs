//! Phase 7 part 3: the page editor. The document laid out on its pages
//! (in the render worker, like every layout), a caret where a click lands
//! and the shading of a selection, which may run over many pages. Part 4:
//! the caret moved by the keyboard, and a selection's text to copy.

use std::sync::{Arc, PoisonError};

use docugrid_ast::{BlockContent, BlockId, Inline};
use docugrid_typeset::{
    ExportPreset, LiveCall, LiveReply, Slot, TextPos, TypesetError, prepare_live,
};

use super::{Result, Session, Step, typeset_message};
use crate::host::Host;
use crate::ipc::{LiveCaretAt, LivePos, LiveSlot, Response};

/// Most page pictures sent in one answer.
pub(super) const MAX_LIVE_SVGS: usize = 20;

impl<H: Host> Session<H> {
    /// Lays the document out again on the live layout.
    pub(super) fn live_layout(&mut self) -> Step {
        let input = self.snapshot(true);
        let timeout = self.config.preview_timeout;
        let live = Arc::clone(&self.live);
        let figures = Arc::clone(&self.figures);
        Step::Later(Box::new(move || {
            let prepared = {
                let mut cache = figures.lock().unwrap_or_else(PoisonError::into_inner);
                prepare_live(input.input(ExportPreset::Digital), &mut cache)
            };
            let prepared = match prepared {
                Ok(p) => p,
                Err(e) => return Response::error(typeset_message(&e)),
            };
            let call = LiveCall::Update {
                text: prepared.text,
            };
            match live.live(Some(prepared.prepared), call, timeout) {
                Ok(LiveReply::Laid { changed, sizes, .. }) => Response::LivePages {
                    sizes,
                    changed,
                    warnings: prepared.warnings,
                },
                other => live_failed(other),
            }
        }))
    }

    /// Asks the live layout `call` and turns its answer into a response.
    pub(super) fn live_ask(&self, call: LiveCall) -> Result<Step> {
        if let LiveCall::Svgs(pages) = &call
            && pages.len() > MAX_LIVE_SVGS
        {
            return Err(format!("at most {MAX_LIVE_SVGS} pages at a time"));
        }
        let timeout = self.config.preview_timeout;
        let live = Arc::clone(&self.live);
        Ok(Step::Later(Box::new(move || {
            match live.live(None, call, timeout) {
                Ok(LiveReply::Svgs(svgs)) => Response::LiveSvgs { svgs },
                Ok(LiveReply::Caret(hit)) => Response::LiveCaret {
                    caret: hit.map(|h| LiveCaretAt {
                        pos: LivePos {
                            run: h.pos.run,
                            offset: h.pos.offset,
                        },
                        block: h.caret.place.block.as_str().to_owned(),
                        slot: match h.caret.place.slot {
                            Slot::Body => LiveSlot::Body,
                            Slot::Item(path) => LiveSlot::Item(path),
                            Slot::Caption => LiveSlot::Caption,
                        },
                        inlines: h.caret.place.inlines,
                        offset: h.caret.offset,
                        at: h.at,
                    }),
                },
                Ok(LiveReply::Laid { changed, sizes, .. }) => Response::LivePages {
                    sizes,
                    changed,
                    warnings: Vec::new(),
                },
                Ok(LiveReply::Checking) => Response::LiveChecking,
                Ok(LiveReply::Selection(boxes)) => Response::LiveSelection { boxes },
                Ok(LiveReply::Text(text)) => Response::LiveText { text },
                other => live_failed(other),
            }
        })))
    }

    /// The page editor closed.
    pub(super) fn live_end(&self) -> Response {
        self.live.end_live();
        Response::Ok
    }

    /// Where a place on the pages is in the old editor.
    pub(super) fn live_edit_place(
        &self,
        block: &str,
        slot: &LiveSlot,
        inlines: &[usize],
        offset: usize,
    ) -> Result<Response> {
        let id = BlockId::new(block).map_err(|e| e.to_string())?;
        let found = self
            .doc
            .document()
            .block(&id)
            .ok_or("That block is no longer in the document.")?;
        let offset = match (&found.content, slot, inlines) {
            (
                BlockContent::Paragraph { inlines: list, .. }
                | BlockContent::Heading { inlines: list, .. },
                LiveSlot::Body,
                [index],
            ) => edit_offset(list, *index, offset),
            _ => None,
        };
        Ok(Response::LiveEditPlace {
            block: block.to_owned(),
            offset,
        })
    }
}

/// A position from the UI as a place in the layout.
pub(super) fn text_pos(p: LivePos) -> TextPos {
    TextPos {
        run: p.run,
        offset: p.offset,
    }
}

fn live_failed(answer: std::result::Result<LiveReply, TypesetError>) -> Response {
    match answer {
        Err(e) => Response::error(typeset_message(&e)),
        Ok(_) => Response::error("the page layout sent an unexpected answer"),
    }
}

/// The offset in the old editor's paragraph for byte `offset` in inline
/// `index` of `inlines`: text counts in UTF-16 units (as the editor counts
/// it), every other inline as one. `None` when the place is not in a text
/// inline.
pub(super) fn edit_offset(inlines: &[Inline], index: usize, offset: usize) -> Option<usize> {
    let size = |inline: &Inline| match inline {
        Inline::Text { text, .. } => text.encode_utf16().count(),
        _ => 1,
    };
    let before: usize = inlines.get(..index)?.iter().map(size).sum();
    let Inline::Text { text, .. } = inlines.get(index)? else {
        return None;
    };
    let head = text.get(..offset)?;
    Some(before + head.encode_utf16().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_offsets_count_as_the_editor_does() {
        let inlines = vec![
            Inline::text("Hi "),
            Inline::DataPill {
                reference: "T!A1".into(),
            },
            Inline::text("আমি x"),
        ];
        assert_eq!(edit_offset(&inlines, 0, 2), Some(2));
        // "Hi " (3) + the pill (1) + "আমি " is 4 letters in UTF-16.
        assert_eq!(edit_offset(&inlines, 2, "আমি ".len()), Some(8));
        assert_eq!(edit_offset(&inlines, 1, 0), None, "not text");
        assert_eq!(edit_offset(&inlines, 2, 1), None, "inside a letter");
        assert_eq!(edit_offset(&inlines, 5, 0), None);
    }
}
