//! Checking the report's writing (Phase 11 part 5): the spelling, here, and
//! the English grammar, in a render worker of its own.
//!
//! The texts are copied out and checked without holding the session
//! ([`Step::Later`]), so a long report, or a dictionary loading, never
//! holds up a key. Nothing about issues is kept: an answer is right for
//! the text as it was when asked, and the UI asks again.

use std::collections::{BTreeSet, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use docugrid_ast::{BlockId, Inline, TextSlot};
use docugrid_grammar::is_english;
use docugrid_renderworker::client::RenderPool;
use docugrid_spell::{Language, SpellChecker};
use docugrid_typeset::{Caret, LiveCall, LiveReply, TextPlace};

use super::find_ops::{laid_slot, live_slot};
use super::live_ops::{MAX_LIVE_SVGS, edit_size, live_failed};
use super::{Result, Session, Step};
use crate::host::Host;
use crate::ipc::{FindPlace, GrammarView, IssueKind, IssueView, Response};
use crate::writing::{WritingChange, WritingSettings};

/// Most issues one answer lists.
const MAX_ISSUES: usize = 5_000;
/// About how much text the grammar check gets at once, each time with the
/// whole time limit: some seconds' work.
const GRAMMAR_BYTES: usize = 128 * 1024;
/// What `missing` says when the grammar check could not run.
const GRAMMAR: &str = "grammar";

/// The spellchecker and the words it accepts besides its dictionaries.
pub(super) struct Speller {
    /// `None` without a dictionaries folder.
    checker: Option<Arc<SpellChecker>>,
    /// Words accepted until the app closes.
    ignored: BTreeSet<String>,
    /// The words the checker was last given.
    given: Vec<String>,
    /// Grammar left alone until the app closes: the rule and the text.
    ignored_grammar: HashSet<(String, String)>,
}

impl Speller {
    pub(super) fn new(dictionaries: Option<&Path>) -> Self {
        Self {
            checker: dictionaries.map(|dir| Arc::new(SpellChecker::new(dir))),
            ignored: BTreeSet::new(),
            given: Vec::new(),
            ignored_grammar: HashSet::new(),
        }
    }

    /// Has the checker go by the user's settings, and accept the ignored
    /// words too.
    fn follow(&mut self, settings: &WritingSettings) {
        let Some(checker) = &self.checker else { return };
        checker.set_english(settings.english);
        let words = settings.words.iter().chain(&self.ignored);
        let all: Vec<String> = words.cloned().collect();
        if all != self.given {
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
    /// Where the inlines that are not text are, line breaks aside.
    holes: Vec<usize>,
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
        let mut holes = Vec::new();
        for i in inlines {
            starts.push(text.len());
            if !matches!(i, Inline::Text { .. } | Inline::LineBreak) {
                holes.push(text.len());
            }
            match i {
                Inline::Text { text: t, .. } => text.push_str(t),
                Inline::LineBreak => text.push('\n'),
                Inline::DataPill { .. } | Inline::Math { .. } => text.push('0'),
                Inline::CrossRef { .. }
                | Inline::Footnote { .. }
                | Inline::Sparkline(_)
                | Inline::Citation(_) => {
                    text.push('\u{fffc}');
                }
            }
        }
        Self {
            block,
            slot,
            footnote,
            text,
            starts,
            holes,
        }
    }

    /// Whether something that is not text is in bytes `start..end`, or next
    /// to them. The check doesn't know what that says ("a 8%" or "a 5%"),
    /// and a fix would take it out.
    fn touches_a_hole(&self, start: usize, end: usize) -> bool {
        let before = self.text[..start].trim_end();
        let after = self.text[end..].trim_start();
        self.holes.iter().any(|h| {
            // The hole is a character of `text`: `0` or U+FFFC.
            let just_before = self.text[*h..].chars().next().map_or(0, char::len_utf8);
            *h + just_before >= before.len() && *h <= self.text.len() - after.len()
        })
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
    /// Dictionaries, by [`Language::code`], and [`GRAMMAR`].
    missing: BTreeSet<&'static str>,
}

/// The grammar check as set up now.
struct GrammarCheck {
    /// The render workers, one of which checks. `None`: it can't run.
    pool: Option<Arc<RenderPool>>,
    options: docugrid_grammar::Options,
    ignored: HashSet<(String, String)>,
    timeout: Duration,
}

impl GrammarCheck {
    /// What is wrong in each of `texts`; `None` when it could not run.
    fn check(&self, texts: &[&ProofText]) -> Option<Vec<Vec<docugrid_grammar::Issue>>> {
        let mut found = vec![Vec::new(); texts.len()];
        let mut left: Vec<usize> = (0..texts.len())
            .filter(|i| is_english(&texts[*i].text))
            .collect();
        let mut checked = Vec::with_capacity(left.len());
        while !left.is_empty() {
            let mut bytes = 0;
            let many = left
                .iter()
                .take_while(|i| {
                    let fits = bytes < GRAMMAR_BYTES;
                    bytes += texts[**i].text.len();
                    fits
                })
                .count();
            let some: Vec<usize> = left.drain(..many).collect();
            let asked: Vec<&str> = some.iter().map(|i| texts[*i].text.as_str()).collect();
            let pool = self.pool.as_ref()?;
            let answer = pool.check_grammar(&asked, &self.options, self.timeout);
            checked.extend(some.into_iter().zip(answer.ok()?));
        }
        for (i, mut issues) in checked {
            let t = texts[i];
            issues.retain(|g| {
                t.text.get(g.start..g.end).is_some_and(|piece| {
                    !t.touches_a_hole(g.start, g.end)
                        && !self.ignored.contains(&(g.rule.clone(), piece.to_owned()))
                })
            });
            found[i] = issues;
        }
        Some(found)
    }
}

/// The checks to run on texts copied out of the report.
struct Checker {
    spelling: Option<Arc<SpellChecker>>,
    /// `None` when the user turned it off.
    grammar: Option<GrammarCheck>,
}

impl Checker {
    /// Everything found in `texts`, in reading order.
    fn issues<'a>(&self, texts: impl IntoIterator<Item = &'a ProofText>) -> Found {
        let texts: Vec<&ProofText> = texts.into_iter().collect();
        let mut found = Found::default();
        let grammar = self.grammar.as_ref().and_then(|g| g.check(&texts));
        if self.grammar.is_some() && grammar.is_none() {
            found.missing.insert(GRAMMAR);
        }
        let mut grammar = grammar.unwrap_or_default().into_iter();
        for t in texts {
            let words = self.misspelled(t, &mut found.missing);
            let mut issues: Vec<(usize, usize, IssueKind, Option<GrammarView>)> = words
                .into_iter()
                .map(|(start, end)| (start, end, IssueKind::Spelling, None))
                .collect();
            let misspelled = issues.len();
            for g in grammar.next().unwrap_or_default() {
                // A misspelled word is that first.
                let word = |w: &(usize, usize, _, _)| w.0 < g.end && g.start < w.1;
                if !issues[..misspelled].iter().any(word) {
                    let view = GrammarView {
                        rule: g.rule,
                        message: g.message,
                        fixes: g.fixes,
                    };
                    issues.push((g.start, g.end, IssueKind::Grammar, Some(view)));
                }
            }
            issues.sort_by_key(|i| i.0);
            found
                .issues
                .extend(issues.into_iter().map(|(start, end, kind, grammar)| {
                    let issue = IssueView {
                        at: t.place(start, end),
                        kind,
                        text: t.text[start..end].to_owned(),
                        grammar,
                    };
                    (issue, t.stretch(start, end))
                }));
        }
        found
    }

    /// The misspelled words of `t`; dictionaries it lacks go into `missing`.
    fn misspelled(
        &self,
        t: &ProofText,
        missing: &mut BTreeSet<&'static str>,
    ) -> Vec<(usize, usize)> {
        let Some(spelling) = &self.spelling else {
            missing.extend(Language::ALL.map(Language::code));
            return Vec::new();
        };
        let (words, errors) = spelling.check_text(&t.text);
        missing.extend(errors.into_keys().map(Language::code));
        words.into_iter().map(|w| (w.start, w.end)).collect()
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
    fn checker(&mut self, spelling_only: bool) -> Checker {
        let settings = self.writing.settings();
        self.speller.follow(settings);
        Checker {
            spelling: self.speller.checker.clone(),
            grammar: (settings.grammar && !spelling_only).then(|| GrammarCheck {
                pool: self.render_pool.clone(),
                options: docugrid_grammar::Options {
                    english: settings.english,
                    off: settings.rules_off.clone(),
                },
                ignored: self.speller.ignored_grammar.clone(),
                timeout: self.config.preview_timeout,
            }),
        }
    }

    pub(super) fn proofread(&mut self, blocks: Option<&[String]>, spelling_only: bool) -> Step {
        let texts = self.proof_texts(blocks);
        let checker = self.checker(spelling_only);
        Step::Later(Box::new(move || {
            let found = checker.issues(&texts);
            Response::Proofread {
                total: found.issues.len(),
                missing: found.missing.into_iter().collect(),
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
    pub(super) fn live_proof(&mut self, mut pages: Vec<usize>, spelling_only: bool) -> Step {
        pages.truncate(MAX_LIVE_SVGS);
        let texts = self.proof_texts(None);
        let checker = self.checker(spelling_only);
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
                missing: found.missing.into_iter().collect(),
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

    pub(super) fn ignore_grammar(&mut self, rule: String, text: String) -> Response {
        self.speller.ignored_grammar.insert((rule, text));
        self.writing_settings()
    }

    pub(super) fn writing_settings(&mut self) -> Response {
        let settings = self.writing.settings();
        Response::WritingSettings {
            spelling: settings.spelling,
            grammar: settings.grammar,
            english: settings.english,
            rules_off: settings.rules_off.clone(),
            words: settings.words.clone(),
            quotes: settings.quotes,
            dashes: settings.dashes,
            replacements: settings.replacements.clone(),
            ruler: settings.ruler,
            units: settings.units,
            symbols: settings.symbols.clone(),
            autosave: settings.autosave,
            keep_versions: settings.keep_versions,
            name: settings.name.clone(),
        }
    }

    pub(super) fn set_writing_settings(&mut self, new: WritingChange) -> Result<Response> {
        self.writing.change(|s| s.take(new))?;
        Ok(self.writing_settings())
    }
}
