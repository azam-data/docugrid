//! Checking the report's writing (Phase 11 part 5): spelling now; a
//! grammar check adds its issues in [`Checker::issues`], and its kind to
//! [`IssueKind`].
//!
//! The texts are copied out and checked without holding the session
//! ([`Step::Later`]), so a long report, or a dictionary loading, never
//! holds up a key. Nothing about issues is kept: an answer is right for
//! the text as it was when asked, and the UI asks again.

use std::collections::{BTreeSet, HashSet};
use std::path::Path;
use std::sync::Arc;

use docugrid_ast::{BlockId, Inline, TextSlot};
use docugrid_spell::{Language, SpellChecker};
use docugrid_typeset::{Caret, LiveCall, LiveReply, TextPlace};

use super::find_ops::{laid_slot, live_slot};
use super::live_ops::{MAX_LIVE_SVGS, edit_size, live_failed};
use super::{Result, Session, Step};
use crate::host::Host;
use crate::ipc::{FindPlace, IssueKind, IssueView, Response};

/// Most issues one answer lists.
const MAX_ISSUES: usize = 5_000;

/// The spellchecker and the words it accepts besides its dictionaries.
pub(super) struct Speller {
    /// `None` without a dictionaries folder.
    checker: Option<Arc<SpellChecker>>,
    /// Words accepted until the app closes.
    ignored: BTreeSet<String>,
    /// The words the checker was last given.
    given: Vec<String>,
}

impl Speller {
    pub(super) fn new(dictionaries: Option<&Path>) -> Self {
        Self {
            checker: dictionaries.map(|dir| Arc::new(SpellChecker::new(dir))),
            ignored: BTreeSet::new(),
            given: Vec::new(),
        }
    }

    /// Has the checker accept the user's `words` and the ignored ones.
    fn accept(&mut self, words: &[String]) {
        let all: Vec<String> = words.iter().chain(&self.ignored).cloned().collect();
        if let Some(checker) = &self.checker
            && all != self.given
        {
            checker.set_personal(&all);
            self.given = all;
        }
    }
}

/// One text of the report, copied out to be checked.
struct ProofText {
    block: BlockId,
    slot: TextSlot,
    /// In a footnote: which inline of the slot it is, and where that is as
    /// the editor counts.
    footnote: Option<(usize, usize)>,
    /// The inlines as one string. Each one that is not text is one
    /// character: a line break; `0` for a live value or an equation, so
    /// letters touching it are part of an amount ("5bn"), not a word; or
    /// U+FFFC.
    text: String,
    /// Where each inline starts in `text`.
    starts: Vec<usize>,
}

impl ProofText {
    fn new(
        block: BlockId,
        slot: TextSlot,
        footnote: Option<(usize, usize)>,
        inlines: &[Inline],
    ) -> Self {
        let mut text = String::new();
        let mut starts = Vec::with_capacity(inlines.len());
        for i in inlines {
            starts.push(text.len());
            match i {
                Inline::Text { text: t, .. } => text.push_str(t),
                Inline::LineBreak => text.push('\n'),
                Inline::DataPill { .. } | Inline::Math { .. } => text.push('0'),
                Inline::CrossRef { .. } | Inline::Footnote { .. } => text.push('\u{fffc}'),
            }
        }
        Self {
            block,
            slot,
            footnote,
            text,
            starts,
        }
    }

    /// Bytes `start..end` as the UI names a place.
    fn place(&self, start: usize, end: usize) -> FindPlace {
        let units = |s: &str| s.chars().map(char::len_utf16).sum::<usize>();
        let from = units(&self.text[..start]);
        FindPlace {
            block: self.block.as_str().to_owned(),
            slot: live_slot(&self.slot),
            footnote: self.footnote.map(|(_, at)| at),
            start: from,
            end: from + units(&self.text[start..end]),
        }
    }

    /// Bytes `start..end` as the page layout names them.
    fn stretch(&self, start: usize, end: usize) -> (Caret, Caret) {
        // The inline that holds the letter at `at`.
        let caret = |at: usize, offset: usize| {
            let index = self.starts.partition_point(|s| *s <= at).saturating_sub(1);
            Caret {
                place: TextPlace {
                    block: self.block.clone(),
                    slot: laid_slot(&self.slot),
                    inlines: self
                        .footnote
                        .map(|(i, _)| i)
                        .into_iter()
                        .chain([index])
                        .collect(),
                },
                offset: offset - self.starts[index],
            }
        };
        (caret(start, start), caret(end.saturating_sub(1), end))
    }
}

/// What was found: each issue with its stretch of the pages' text.
#[derive(Default)]
struct Found {
    issues: Vec<(IssueView, (Caret, Caret))>,
    missing: BTreeSet<Language>,
}

impl Found {
    fn missing(&self) -> Vec<&'static str> {
        self.missing.iter().map(|l| l.code()).collect()
    }
}

/// The checks to run on texts copied out of the report.
struct Checker {
    spelling: Option<Arc<SpellChecker>>,
}

impl Checker {
    /// Everything found in `texts`, in reading order.
    fn issues<'a>(&self, texts: impl IntoIterator<Item = &'a ProofText>) -> Found {
        let mut found = Found::default();
        let Some(spelling) = &self.spelling else {
            found.missing.extend(Language::ALL);
            return found;
        };
        for t in texts {
            let (words, errors) = spelling.check_text(&t.text);
            found.missing.extend(errors.into_keys());
            found.issues.extend(words.into_iter().map(|w| {
                let issue = IssueView {
                    at: t.place(w.start, w.end),
                    kind: IssueKind::Spelling,
                    text: w.word,
                };
                (issue, t.stretch(w.start, w.end))
            }));
        }
        found
    }
}

impl<H: Host> Session<H> {
    /// The report's texts, or only those of `blocks`.
    fn proof_texts(&self, blocks: Option<&[String]>) -> Vec<ProofText> {
        let only: Option<HashSet<&str>> = blocks.map(|b| b.iter().map(String::as_str).collect());
        let mut texts = Vec::new();
        // The text a footnote is in comes just before it.
        let mut around: &[Inline] = &[];
        self.doc.document().texts(|r, inlines| {
            let footnote = r.footnote.map(|i| {
                let before = around.iter().take(i);
                (i, before.map(edit_size).sum())
            });
            if footnote.is_none() {
                around = inlines;
            }
            if only.as_ref().is_none_or(|o| o.contains(r.block.as_str())) {
                texts.push(ProofText::new(r.block, r.slot, footnote, inlines));
            }
        });
        texts
    }

    /// The checks as set up now.
    fn checker(&mut self) -> Checker {
        self.speller.accept(&self.writing.settings().words);
        Checker {
            spelling: self.speller.checker.clone(),
        }
    }

    pub(super) fn proofread(&mut self, blocks: Option<&[String]>) -> Step {
        let texts = self.proof_texts(blocks);
        let checker = self.checker();
        Step::Later(Box::new(move || {
            let found = checker.issues(&texts);
            Response::Proofread {
                total: found.issues.len(),
                missing: found.missing(),
                issues: found
                    .issues
                    .into_iter()
                    .take(MAX_ISSUES)
                    .map(|(issue, _)| issue)
                    .collect(),
            }
        }))
    }

    /// Checks the blocks on `pages` and finds the boxes to underline.
    pub(super) fn live_proof(&mut self, mut pages: Vec<usize>) -> Step {
        pages.truncate(MAX_LIVE_SVGS);
        let texts = self.proof_texts(None);
        let checker = self.checker();
        let timeout = self.config.preview_timeout;
        let live = Arc::clone(&self.live);
        Step::Later(Box::new(move || {
            let on_pages: HashSet<String> =
                match live.live(None, LiveCall::Blocks(pages.clone()), timeout) {
                    Ok(LiveReply::Blocks(blocks)) => blocks.into_iter().collect(),
                    other => return live_failed(other),
                };
            let shown = texts.iter().filter(|t| on_pages.contains(t.block.as_str()));
            let mut found = checker.issues(shown);
            found.issues.truncate(MAX_ISSUES);
            let stretches: Vec<_> = found
                .issues
                .iter()
                .enumerate()
                .map(|(i, (_, (from, to)))| (i, from.clone(), to.clone()))
                .collect();
            let mut marks = Vec::new();
            if !stretches.is_empty() {
                marks = match live.live(None, LiveCall::Marks(stretches), timeout) {
                    Ok(LiveReply::Marks(marks)) => marks,
                    other => return live_failed(other),
                };
            }
            marks.retain(|m| pages.contains(&m.at.page));
            Response::LiveProof {
                missing: found.missing(),
                issues: found.issues.into_iter().map(|(issue, _)| issue).collect(),
                marks,
            }
        }))
    }

    /// Looking for spellings can take a tenth of a second or more.
    pub(super) fn spelling_suggestions(&self, word: String) -> Step {
        let checker = self.speller.checker.clone();
        Step::Later(Box::new(move || {
            let found = checker.map_or_else(|| Ok(Vec::new()), |c| c.suggest(&word));
            match found {
                Ok(words) => Response::Suggestions { words },
                Err(_) => Response::error("The dictionary for this word is missing or damaged."),
            }
        }))
    }

    pub(super) fn learn_word(&mut self, word: &str, keep: bool) -> Result<Response> {
        let word = word.trim();
        if word.is_empty() || word.chars().count() > docugrid_spell::MAX_WORD_CHARS {
            return Err("That is not a word the dictionary can hold.".into());
        }
        if keep {
            self.writing.change(|s| s.words.push(word.to_owned()))?;
        } else {
            self.speller.ignored.insert(word.to_owned());
        }
        Ok(self.writing_settings())
    }

    pub(super) fn writing_settings(&mut self) -> Response {
        let settings = self.writing.settings();
        Response::WritingSettings {
            spelling: settings.spelling,
            words: settings.words.clone(),
        }
    }

    pub(super) fn set_writing_settings(
        &mut self,
        spelling: Option<bool>,
        words: Option<Vec<String>>,
    ) -> Result<Response> {
        self.writing.change(|s| {
            s.spelling = spelling.unwrap_or(s.spelling);
            if let Some(words) = words {
                s.words = words;
            }
        })?;
        Ok(self.writing_settings())
    }
}
