//! Phase 7 part 3: the page editor. The document laid out on its pages
//! (in the render worker, like every layout), a caret where a click lands
//! and the shading of a selection, which may run over many pages. Part 4:
//! the caret moved by the keyboard, and a selection's text to copy.
//! Phase 9 part 1: typing on the pages goes through the old editor's
//! document; `live_place` finds its caret on the pages again. Part 3:
//! list items' text and captions too (`slot_inlines`).

use std::sync::{Arc, PoisonError};

use docugrid_ast::{BlockContent, BlockId, Inline, ListItem};
use docugrid_typeset::{
    Caret, CellSpan, ExportPreset, LiveCall, LiveDocument, LiveReply, Merges, Slot, TextPlace,
    TextPos, TypesetError, prepare_live,
};

use super::{Result, Session, Step, typeset_message};
use crate::data::table_spans;
use crate::host::Host;
use crate::ipc::{CellPivot, LiveCaretAt, LivePos, LiveSlot, Response, SpanView};
use crate::pivot_look::{group_name, groups_in, pivot_of};

/// Most page pictures sent in one answer.
pub(super) const MAX_LIVE_SVGS: usize = 20;

impl<H: Host> Session<H> {
    /// Lays the document out again on the live layout, with its tracked
    /// changes shown or all `accepted`.
    pub(super) fn live_layout(&mut self, accepted: bool) -> Step {
        let input = self.snapshot(true, !accepted);
        let document = LiveDocument {
            file: self.doc.number,
            id: self.doc.package.open_id().to_string(),
        };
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
                document,
                text: prepared.text,
            };
            match live.live(Some(prepared.prepared), call, timeout) {
                Ok(LiveReply::Laid {
                    changed,
                    sizes,
                    sections,
                    ..
                }) => Response::LivePages {
                    sizes,
                    sections,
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
                            Slot::Cell { row, col } => LiveSlot::Cell { row, col },
                        },
                        inlines: h.caret.place.inlines,
                        offset: h.caret.offset,
                        at: h.at,
                    }),
                },
                Ok(LiveReply::Laid {
                    changed,
                    sizes,
                    sections,
                    ..
                }) => Response::LivePages {
                    sizes,
                    sections,
                    changed,
                    warnings: Vec::new(),
                },
                Ok(LiveReply::Checking) => Response::LiveChecking,
                Ok(LiveReply::Selection(boxes)) => Response::LiveSelection { boxes },
                Ok(LiveReply::Text(text)) => Response::LiveText { text },
                Ok(LiveReply::Figures(figures)) => Response::LiveFigures { figures },
                Ok(LiveReply::Marks(marks)) => Response::LiveMarks { marks },
                other => live_failed(other),
            }
        })))
    }

    /// The Calc cell behind cell (`row`, `col`) of table block `block` on
    /// the pages (Phase 10 part 1).
    pub(super) fn live_cell(&self, block: &str, row: usize, col: usize) -> Result<Response> {
        let id = BlockId::new(block).map_err(|e| e.to_string())?;
        let found = self
            .doc
            .document()
            .block(&id)
            .ok_or("That block is no longer in the document.")?;
        let BlockContent::Table { table, .. } = &found.content else {
            return Err("That block is not a table.".into());
        };
        let calc = &self.doc.calc;
        let t = calc
            .table(table)
            .ok_or_else(|| format!("There is no table named {table} in Calc."))?;
        let spans = table_spans(calc, t);
        // A cell under a merged cell is that cell.
        let CellSpan { row, col, .. } = self.whole_cell(&found.content, row, col);
        let (Some(row), Some(col)) = (cell_row(t, row), cell_col(t, col)) else {
            return Err(format!("Table {} has no such cell.", t.name));
        };
        let input = match calc
            .formula(&t.sheet, row, col)
            .map(str::to_owned)
            .or_else(|| calc.engine_formula(&t.sheet, row, col).ok().flatten())
        {
            Some(f) => f,
            None => match calc.value(&t.sheet, row, col) {
                Ok(docugrid_calc::CalcValue::Empty) => String::new(),
                _ => calc.formatted(&t.sheet, row, col).unwrap_or_default(),
            },
        };
        Ok(Response::LiveCell {
            table: t.name.clone(),
            rows: usize::try_from(t.rows).unwrap_or(0),
            columns: t.columns.len(),
            sheet: t.sheet.clone(),
            row,
            col,
            input,
            header: row == t.header_row,
            source: t.source.clone(),
            pivot: self.cell_pivot(t, row - t.header_row - 1),
            merges: spans
                .into_iter()
                .map(|s| SpanView {
                    row: s.row,
                    col: s.col,
                    rows: s.rows,
                    cols: s.cols,
                })
                .collect(),
        })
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
        let offset = match (slot_inlines(&found.content, slot), inlines) {
            (Some(list), [index]) => edit_offset(list, *index, offset),
            _ => None,
        };
        Ok(Response::LiveEditPlace {
            block: block.to_owned(),
            slot: slot.clone(),
            offset,
        })
    }
}

impl<H: Host> Session<H> {
    /// Where `offset` (as the old editor counts it) in a paragraph's or
    /// heading's text, a list item's text or a caption (`slot`) is on the
    /// pages.
    pub(super) fn live_place(&self, block: &str, slot: &LiveSlot, offset: usize) -> Result<Step> {
        let id = BlockId::new(block).map_err(|e| e.to_string())?;
        let found = self
            .doc
            .document()
            .block(&id)
            .ok_or("That block is no longer in the document.")?;
        let place = match slot {
            // A cell's text is one run (Calc's text, not the document's):
            // its start is the only place asked for.
            LiveSlot::Cell { .. } => Some((0, 0)),
            _ => slot_inlines(&found.content, slot).and_then(|list| inline_place(list, offset)),
        };
        let Some((index, byte)) = place else {
            return Ok(Step::Reply(Response::LiveCaret { caret: None }));
        };
        self.live_ask(LiveCall::Place {
            caret: Caret {
                place: TextPlace {
                    block: id,
                    slot: match slot {
                        LiveSlot::Body => Slot::Body,
                        LiveSlot::Item(path) => Slot::Item(path.clone()),
                        LiveSlot::Caption => Slot::Caption,
                        LiveSlot::Cell { row, col } => {
                            let whole = self.whole_cell(&found.content, *row, *col);
                            Slot::Cell {
                                row: whole.row,
                                col: whole.col,
                            }
                        }
                    },
                    inlines: vec![index],
                },
                offset: byte,
            },
        })
    }
}

impl<H: Host> Session<H> {
    /// The groups round row `row` of Calc table `t` (0 the first under the
    /// names), if a pivot table with subtotals fills it.
    fn cell_pivot(&self, t: &docugrid_calc::TableGeometry, row: i32) -> Option<CellPivot> {
        let (view, layout) = pivot_of(&self.doc.queries, t)?;
        if layout.totals != docugrid_pipeline::GroupTotals::Subtotals || layout.rows.len() < 2 {
            return None;
        }
        let groups = groups_in(&self.doc.calc, t, &layout)?;
        let here = |rows: &std::ops::RangeInclusive<usize>| {
            usize::try_from(row).is_ok_and(|r| rows.contains(&r))
        };
        let names = |of: &mut dyn Iterator<Item = &Vec<String>>| -> Vec<String> {
            of.map(|path| group_name(path)).collect()
        };
        Some(CellPivot {
            view: view.to_string(),
            groups: names(&mut groups.iter().filter(|(_, r)| here(r)).map(|(p, _)| p)),
            outer: names(&mut groups.iter().map(|(p, _)| p).filter(|p| p.len() == 1)),
            closed: names(&mut layout.closed.iter()),
        })
    }

    /// The merged cell that a cell of a table block is part of, or itself.
    fn whole_cell(&self, content: &BlockContent, row: usize, col: usize) -> CellSpan {
        let calc = &self.doc.calc;
        let spans = match content {
            BlockContent::Table { table, .. } => calc.table(table).map(|t| table_spans(calc, t)),
            _ => None,
        };
        Merges::new(spans.unwrap_or_default()).at(row, col)
    }
}

/// The sheet row of table row `row` on the pages (0 the header row).
fn cell_row(t: &docugrid_calc::TableGeometry, row: usize) -> Option<i32> {
    let row = i32::try_from(row).ok()?;
    (row <= t.rows).then(|| t.header_row + row)
}

/// The sheet column of table column `col` on the pages.
fn cell_col(t: &docugrid_calc::TableGeometry, col: usize) -> Option<i32> {
    if col >= t.columns.len() {
        return None;
    }
    Some(t.left_col + i32::try_from(col).ok()?)
}

/// The text the page editor can type in for `slot` of a block: a
/// paragraph's or heading's text, a list item's (by its path) or a
/// table's, chart's or picture's caption. `None` when the block has no
/// such text.
pub(super) fn slot_inlines<'a>(content: &'a BlockContent, slot: &LiveSlot) -> Option<&'a [Inline]> {
    match (content, slot) {
        (
            BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. },
            LiveSlot::Body,
        ) => Some(inlines),
        (BlockContent::List { items, .. }, LiveSlot::Item(path)) => {
            let (first, rest) = path.split_first()?;
            let item = rest
                .iter()
                .try_fold(items.get(*first)?, |item: &ListItem, n| {
                    item.children.get(*n)
                })?;
            Some(&item.inlines)
        }
        (
            BlockContent::Table { caption, .. }
            | BlockContent::Chart { caption, .. }
            | BlockContent::Image { caption, .. },
            LiveSlot::Caption,
        ) => Some(caption),
        _ => None,
    }
}

/// The text inline and byte offset in it for `offset` in `inlines` as the
/// old editor counts it (the reverse of [`edit_offset`]). Next to a
/// non-text inline the caret goes to the end of the text before it, else
/// the start of the text after it. On an empty line (no inlines, or after
/// a last line break) it is the empty line's place, index `inlines.len()`
/// (Phase 9 part 2). `None` when there is no text to put it in, or the
/// offset falls inside a letter.
pub(super) fn inline_place(inlines: &[Inline], offset: usize) -> Option<(usize, usize)> {
    let total: usize = inlines.iter().map(edit_size).sum();
    if ends_on_empty_line(inlines) && offset >= total {
        return Some((inlines.len(), 0));
    }
    let mut left = offset;
    let mut last = None;
    let mut next_start = false;
    for (index, inline) in inlines.iter().enumerate() {
        match inline {
            Inline::Text { text, .. } => {
                if next_start {
                    return Some((index, 0));
                }
                let units = text.encode_utf16().count();
                if left <= units {
                    return Some((index, byte_at(text, left)?));
                }
                left -= units;
                last = Some((index, text.len()));
            }
            _ if left == 0 => {
                if last.is_some() {
                    return last;
                }
                next_start = true;
            }
            _ => left -= 1,
        }
    }
    last
}

/// The byte offset of UTF-16 unit `units` in `text`; `None` inside a
/// letter written with two units.
fn byte_at(text: &str, units: usize) -> Option<usize> {
    let mut count = 0;
    for (byte, c) in text.char_indices() {
        if count == units {
            return Some(byte);
        }
        count += c.len_utf16();
        if count > units {
            return None;
        }
    }
    (count == units).then_some(text.len())
}

/// A position from the UI as a place in the layout.
pub(super) fn text_pos(p: LivePos) -> TextPos {
    TextPos {
        run: p.run,
        offset: p.offset,
    }
}

pub(super) fn live_failed(answer: std::result::Result<LiveReply, TypesetError>) -> Response {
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
    if index == inlines.len() && ends_on_empty_line(inlines) {
        return Some(inlines.iter().map(edit_size).sum());
    }
    let before: usize = inlines.get(..index)?.iter().map(edit_size).sum();
    let Inline::Text { text, .. } = inlines.get(index)? else {
        return None;
    };
    let head = text.get(..offset)?;
    Some(before + head.encode_utf16().count())
}

/// How long an inline is as the old editor counts it: text in UTF-16
/// units, every other inline as one.
pub(super) fn edit_size(inline: &Inline) -> usize {
    inline.editor_len()
}

/// Whether the text's last line is empty (no inlines, or a line break
/// last): the layout then has an empty line's place past the last inline.
fn ends_on_empty_line(inlines: &[Inline]) -> bool {
    inlines
        .last()
        .is_none_or(|i| matches!(i, Inline::LineBreak { .. }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_offsets_count_as_the_editor_does() {
        let inlines = vec![
            Inline::text("Hi "),
            Inline::DataPill {
                track: docugrid_ast::Track::NONE,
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

    #[test]
    fn a_last_line_break_leaves_an_empty_line() {
        let inlines = vec![Inline::text("Hi"), Inline::line_break()];
        // Before the break: the end of "Hi"; after it: the empty line.
        assert_eq!(inline_place(&inlines, 2), Some((0, 2)));
        assert_eq!(inline_place(&inlines, 3), Some((2, 0)));
        assert_eq!(edit_offset(&inlines, 2, 0), Some(3));
        assert_eq!(edit_offset(&inlines, 1, 0), None, "the break is no text");
        // A break with text after it leaves no empty line.
        let inlines = vec![Inline::text("a"), Inline::line_break(), Inline::text("b")];
        assert_eq!(inline_place(&inlines, 2), Some((2, 0)));
        assert_eq!(edit_offset(&inlines, 3, 0), None);
    }

    #[test]
    fn editor_offsets_find_their_text() {
        let inlines = vec![
            Inline::text("Hi "),
            Inline::DataPill {
                track: docugrid_ast::Track::NONE,
                reference: "T!A1".into(),
            },
            Inline::text("আমি x"),
        ];
        assert_eq!(inline_place(&inlines, 0), Some((0, 0)));
        assert_eq!(inline_place(&inlines, 3), Some((0, 3)), "before the pill");
        assert_eq!(inline_place(&inlines, 4), Some((2, 0)), "after the pill");
        assert_eq!(inline_place(&inlines, 8), Some((2, "আমি ".len())));
        assert_eq!(inline_place(&inlines, 9), Some((2, "আমি x".len())));
        assert_eq!(
            inline_place(&inlines, 20),
            Some((2, "আমি x".len())),
            "past the end"
        );
        // Each offset found maps back to itself.
        for n in 0..=9 {
            let back = inline_place(&inlines, n).and_then(|(i, b)| edit_offset(&inlines, i, b));
            assert_eq!(back, Some(n));
        }
        let pill_first = vec![
            Inline::DataPill {
                track: docugrid_ast::Track::NONE,
                reference: "T!A1".into(),
            },
            Inline::text("x"),
        ];
        assert_eq!(inline_place(&pill_first, 0), Some((1, 0)));
        assert_eq!(inline_place(&[], 0), Some((0, 0)), "an empty line");
        assert_eq!(edit_offset(&[], 0, 0), Some(0));
        assert_eq!(inline_place(&pill_first[..1], 0), None, "no text");
        assert_eq!(
            inline_place(&[Inline::text("😀")], 1),
            None,
            "inside a letter"
        );
    }

    #[test]
    fn list_items_and_captions_have_text_to_type_in() {
        let item = |t: &str, children| ListItem {
            inlines: vec![Inline::text(t)],
            children,
            track: docugrid_ast::Track::NONE,
        };
        let list = BlockContent::List {
            ordered: false,
            look: docugrid_ast::ListLook::default(),
            items: vec![item("a", vec![]), item("b", vec![item("b1", vec![])])],
        };
        let text = |slot| slot_inlines(&list, &slot).map(|l| l.to_vec());
        assert_eq!(text(LiveSlot::Item(vec![1])), Some(vec![Inline::text("b")]));
        assert_eq!(
            text(LiveSlot::Item(vec![1, 0])),
            Some(vec![Inline::text("b1")])
        );
        assert_eq!(text(LiveSlot::Item(vec![0, 0])), None, "no such item");
        assert_eq!(text(LiveSlot::Item(vec![])), None);
        assert_eq!(text(LiveSlot::Body), None, "a list has no body text");
        let chart = BlockContent::Chart {
            chart: "c1".into(),
            width: Default::default(),
            place: docugrid_ast::Placement::default(),
            wrap: false,
            caption: vec![Inline::text("Deposits")],
        };
        assert_eq!(
            slot_inlines(&chart, &LiveSlot::Caption),
            Some(&[Inline::text("Deposits")][..])
        );
        assert_eq!(slot_inlines(&chart, &LiveSlot::Body), None);
    }
}
