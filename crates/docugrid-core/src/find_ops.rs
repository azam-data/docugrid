//! Find and replace over the report, and word counts (Phase 11). The
//! search itself is `docugrid_ast`'s; this gives its places to the UI and
//! counts what it leaves alone: live values, equations, Calc's cells and
//! the titles.

use docugrid_ast::{
    BlockContent, BlockId, Change, FindOptions, Finder, Inline, TextMatch, TextRef, TextSlot,
    Transaction, WordCount,
};
use docugrid_typeset::theme::RunningPart;
use docugrid_typeset::{Caret, DocumentData as _, LiveCall, Slot, TextPlace};

use super::live_ops::{edit_size, inline_place, slot_inlines};
use super::{Result, Session, Step};
use crate::host::Host;
use crate::ipc::{FindPlace, FoundLeft, FoundView, LiveSlot, Response, TextSpan};

/// The author of tracked changes when the user has given no name (as
/// `NO_NAME` in the UI's `trackmodel.js`).
const NO_NAME: &str = "Author";
/// Most matches one answer lists, and one `live_marks` marks.
const MAX_MATCHES: usize = 2_000;
/// Letters shown on either side of a match.
const CONTEXT: usize = 30;

/// A text of a block as the UI names it.
pub(super) fn live_slot(slot: &TextSlot) -> LiveSlot {
    match slot {
        TextSlot::Body => LiveSlot::Body,
        TextSlot::Item(path) => LiveSlot::Item(path.clone()),
        TextSlot::Caption => LiveSlot::Caption,
    }
}

/// A text of a block as the page layout names it.
pub(super) fn laid_slot(slot: &TextSlot) -> Slot {
    match slot {
        TextSlot::Body => Slot::Body,
        TextSlot::Item(path) => Slot::Item(path.clone()),
        TextSlot::Caption => Slot::Caption,
    }
}

fn finder(text: &str, options: FindOptions) -> Result<Finder> {
    Finder::new(text, options).ok_or_else(|| "Type the text to find.".into())
}

impl<H: Host> Session<H> {
    pub(super) fn find(&mut self, text: &str, options: FindOptions) -> Result<Response> {
        let finder = finder(text, options)?;
        let mut total = 0;
        let mut found = Vec::new();
        self.doc.document().find(&finder, |m, text, bytes| {
            total += 1;
            if found.len() < MAX_MATCHES {
                let before = text[..bytes.start]
                    .char_indices()
                    .rev()
                    .take(CONTEXT)
                    .last();
                let after = text[bytes.end..].char_indices().nth(CONTEXT);
                let from = before.map_or(bytes.start, |(i, _)| i);
                let to = after.map_or(text.len(), |(i, _)| bytes.end + i);
                found.push((m, text[from..to].replace('\u{fffc}', " ")));
            }
        });
        let matches = found
            .into_iter()
            .filter_map(|(m, context)| {
                let at = self.find_place(&m)?;
                Some(FoundView { at, context })
            })
            .collect();
        Ok(Response::Found {
            total,
            matches,
            left: self.left_alone(&finder),
        })
    }

    /// The matches in the text of one of the app's own editors.
    pub(super) fn find_in_text(text: &str, find: &str, options: FindOptions) -> Result<Response> {
        let finder = finder(find, options)?;
        // Byte places to UTF-16 ones, in one pass over the text.
        let (mut byte, mut unit) = (0, 0);
        let mut to_unit = |at: usize| {
            unit += text[byte..at].encode_utf16().count();
            byte = at;
            unit
        };
        let matches = finder
            .matches(text)
            .into_iter()
            .map(|m| TextSpan {
                start: to_unit(m.start),
                end: to_unit(m.end),
            })
            .collect();
        Ok(Response::FoundInText { matches })
    }

    pub(super) fn replace(
        &mut self,
        text: &str,
        with: &str,
        options: FindOptions,
        at: Option<&FindPlace>,
    ) -> Result<Response> {
        let finder = finder(text, options)?;
        let only = match at.map(|at| self.text_match(at)) {
            None => None,
            Some(Some(m)) => Some(m),
            Some(None) => return Ok(self.replaced(0)),
        };
        let track = self.tracked_now();
        let (commands, count) = self
            .doc
            .document()
            .replace(&finder, with, only.as_ref(), track.as_ref())
            .map_err(|e| e.to_string())?;
        if count > 0 {
            let label = if only.is_some() {
                "Replace"
            } else {
                "Replace all"
            };
            let tx = Transaction {
                label: label.into(),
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
        Ok(self.replaced(count))
    }

    /// Who changes the text now, and when, while changes are tracked.
    pub(super) fn tracked_now(&mut self) -> Option<Change> {
        let name = &self.writing.settings().name;
        let author = if name.is_empty() { NO_NAME } else { name };
        self.doc.document().track_changes.then(|| Change {
            author: author.to_owned(),
            at: chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false),
        })
    }

    fn replaced(&mut self, count: usize) -> Response {
        Response::Replaced {
            count,
            state: self.state(),
        }
    }

    /// Counts what holds the text but isn't the report's own text.
    fn left_alone(&mut self, finder: &Finder) -> FoundLeft {
        let mut left = FoundLeft::default();
        let mut tables = std::collections::BTreeSet::new();
        let data = self.doc.resolved();
        let doc = self.doc.document();
        doc.texts(|_, inlines| {
            for i in inlines.iter().filter(|i| !i.is_deleted()) {
                match i {
                    Inline::DataPill { reference, .. } => {
                        let shown = data.value(reference).is_some_and(|v| finder.is_in(v));
                        left.live_values += usize::from(shown);
                    }
                    Inline::Math { latex, .. } => {
                        left.equations += usize::from(finder.is_in(latex))
                    }
                    _ => {}
                }
            }
        });
        let blocks = doc.sections.iter().flat_map(|s| &s.blocks);
        for block in blocks.filter(|b| !b.is_deleted()) {
            match &block.content {
                BlockContent::Equation { latex } => {
                    left.equations += usize::from(finder.is_in(latex));
                }
                BlockContent::Table { table, .. } => {
                    tables.insert(table.to_lowercase());
                }
                _ => {}
            }
        }
        for table in tables.iter().filter_map(|t| data.table(t)) {
            let names = table.columns.iter().map(|c| &c.header);
            let cells = table.rows.iter().flatten();
            left.table_cells += names.chain(cells).filter(|c| finder.is_in(c)).count();
        }
        let titles = doc.sections.iter().filter_map(|s| s.title.as_ref());
        left.titles = titles
            .chain([&doc.title])
            .filter(|t| finder.is_in(t))
            .count();
        // Only the headers and footers in use.
        let looks = &self.doc.theme.master_pages;
        let used: std::collections::BTreeSet<_> =
            doc.sections.iter().map(|s| &s.master_page).collect();
        for look in used.into_iter().filter_map(|m| looks.get(m)) {
            left.titles += look
                .all_running()
                .flat_map(|(_, r)| r.parts())
                .filter(|p| matches!(p, RunningPart::Text { text } if finder.is_in(text)))
                .count();
        }
        left
    }

    /// The report's words, or `text`'s.
    pub(super) fn count_words(&mut self, text: Option<&str>) -> Response {
        let mut count = WordCount::default();
        if let Some(text) = text {
            count.add(text);
        } else {
            let mut refs = Vec::new();
            self.doc.document().texts(|_, inlines| {
                for i in inlines.iter().filter(|i| !i.is_deleted()) {
                    if let Inline::DataPill { reference, .. } = i {
                        refs.push(reference.clone());
                    }
                }
            });
            let refs: Vec<&str> = refs.iter().map(String::as_str).collect();
            let mut values = self.doc.calc.resolve_references(&refs).into_iter();
            let mut line = String::new();
            self.doc.document().texts(|_, inlines| {
                line.clear();
                for i in inlines.iter().filter(|i| !i.is_deleted()) {
                    match i {
                        Inline::Text { text, .. } => line.push_str(text),
                        Inline::DataPill { .. } => {
                            line.push_str(&values.next().flatten().unwrap_or_default());
                        }
                        Inline::LineBreak { .. } => line.push('\n'),
                        Inline::Math { .. }
                        | Inline::CrossRef { .. }
                        | Inline::Footnote { .. }
                        | Inline::Sparkline(_)
                        | Inline::Citation(_) => {}
                    }
                }
                count.add(&line);
            });
        }
        Response::Words {
            words: count.words,
            characters: count.characters,
            characters_no_spaces: count.characters_no_spaces,
        }
    }

    /// The boxes of these matches on the pages.
    pub(super) fn live_marks(&self, places: &[FindPlace]) -> Result<Step> {
        if places.len() > MAX_MATCHES {
            return Err(format!("at most {MAX_MATCHES} matches at a time"));
        }
        // A match that is gone (an edit since the search) has no box.
        let stretches = places
            .iter()
            .enumerate()
            .filter_map(|(mark, p)| {
                let (from, to) = self.stretch(p)?;
                Some((mark, from, to))
            })
            .collect();
        self.live_ask(LiveCall::Marks(stretches))
    }

    fn stretch(&self, p: &FindPlace) -> Option<(Caret, Caret)> {
        let m = self.text_match(p)?;
        let block = self.doc.document().block(&m.text.block)?;
        let mut inlines = slot_inlines(&block.content, &p.slot)?;
        if let Some(i) = m.text.footnote {
            let Inline::Footnote { inlines: note, .. } = &inlines[i] else {
                return None;
            };
            inlines = note;
        }
        let caret = |offset| {
            let (index, byte) = inline_place(inlines, offset)?;
            Some(Caret {
                place: TextPlace {
                    block: m.text.block.clone(),
                    slot: laid_slot(&m.text.slot),
                    inlines: m.text.footnote.into_iter().chain([index]).collect(),
                },
                offset: byte,
            })
        };
        Some((caret(m.start)?, caret(m.end)?))
    }

    /// A match as the UI names its place.
    fn find_place(&self, m: &TextMatch) -> Option<FindPlace> {
        let slot = live_slot(&m.text.slot);
        let footnote = match m.text.footnote {
            None => None,
            Some(index) => {
                let block = self.doc.document().block(&m.text.block)?;
                let before = slot_inlines(&block.content, &slot)?.get(..index)?;
                Some(before.iter().map(edit_size).sum())
            }
        };
        Some(FindPlace {
            block: m.text.block.as_str().to_owned(),
            slot,
            footnote,
            start: m.start,
            end: m.end,
        })
    }

    /// The reverse of [`Self::find_place`]; `None` when there is no such
    /// text (any more).
    pub(super) fn text_match(&self, p: &FindPlace) -> Option<TextMatch> {
        let id = BlockId::new(&p.block).ok()?;
        let inlines = slot_inlines(&self.doc.document().block(&id)?.content, &p.slot)?;
        let footnote = match p.footnote {
            None => None,
            Some(offset) => {
                let mut at = 0;
                let index = inlines.iter().position(|i| {
                    let here = at == offset && matches!(i, Inline::Footnote { .. });
                    at += edit_size(i);
                    here
                })?;
                Some(index)
            }
        };
        let slot = match &p.slot {
            LiveSlot::Body => TextSlot::Body,
            LiveSlot::Item(path) => TextSlot::Item(path.clone()),
            LiveSlot::Caption => TextSlot::Caption,
            LiveSlot::Cell { .. } => return None,
        };
        Some(TextMatch {
            text: TextRef {
                block: id,
                slot,
                footnote,
            },
            start: p.start,
            end: p.end,
        })
    }
}
