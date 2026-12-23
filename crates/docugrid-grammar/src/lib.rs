//! DocuGrid's offline grammar check (Phase 11 part 5), for English only.
//!
//! The rules are those of `harper-core` (Apache-2.0): plain code and a small
//! language model built into the program. Nothing leaves the machine.
//!
//! [`Checker`] is large (its word list, its rules and the model) and reads
//! whatever text a document holds, so in the app it lives in the sandboxed
//! render worker, where a time and memory limit can stop it. The app itself
//! only uses [`is_english`], [`Options`] and [`Issue`].

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use docugrid_spell::{English, addresses};
use harper_core::linting::{Lint, LintGroup, LintKind, Suggestion};
use harper_core::parsers::PlainEnglish;
use harper_core::spell::FstDictionary;
use harper_core::{Dialect, Document, remove_overlaps};
use serde::{Deserialize, Serialize};

/// Longest text checked, in bytes; a longer one is skipped.
pub const MAX_TEXT_BYTES: usize = 64 * 1024;
/// Most fixes given for one issue.
const MAX_FIXES: usize = 5;
/// This many texts at once are shared out between threads, at most
/// [`MAX_THREADS`]: each needs a tenth of a second and some 20 MB for rules
/// of its own.
const SHARED_OUT: usize = 60;
const MAX_THREADS: usize = 4;
const THREAD_STACK: usize = 16 * 1024 * 1024;
/// Most texts whose issues are remembered.
const MAX_REMEMBERED: usize = 5_000;

/// What to check for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    /// Which English is right.
    pub english: English,
    /// The rules the user turned off, as [`Issue::rule`] names them.
    pub off: Vec<String>,
}

/// Something wrong in a text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Issue {
    /// Byte offsets of the piece of text it is about.
    pub start: usize,
    pub end: usize,
    /// The rule that found it, such as `RepeatedWords`.
    pub rule: String,
    /// What is wrong, in a sentence or two.
    pub message: String,
    /// What to put in place of the whole piece; an empty one takes it out.
    pub fixes: Vec<String>,
}

/// Whether `text` is one to check: most of its letters are English ones.
#[must_use]
pub fn is_english(text: &str) -> bool {
    let (mut latin, mut other) = (0usize, 0usize);
    for c in text.chars().filter(|c| c.is_alphabetic()) {
        if c.is_ascii() {
            latin += 1;
        } else {
            other += 1;
        }
    }
    latin > 1 && latin > other && text.len() <= MAX_TEXT_BYTES
}

/// The grammar check. Making one is quick; it loads its rules with the first
/// text.
#[derive(Default)]
pub struct Checker {
    options: Options,
    /// The rules, for the kind of English they were made for.
    rules: Option<(Dialect, LintGroup)>,
    /// What was found in texts checked before, with these options.
    before: HashMap<String, Vec<Issue>>,
}

impl std::fmt::Debug for Checker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Checker")
            .field("options", &self.options)
            .field("before", &self.before.len())
            .finish_non_exhaustive()
    }
}

impl Checker {
    /// [`Self::check`] for each of `texts`; many new ones are checked side by
    /// side.
    pub fn check_all(&mut self, texts: &[&str], options: &Options) -> Vec<Vec<Issue>> {
        self.follow(options);
        let new: Vec<&str> = texts
            .iter()
            .copied()
            .filter(|t| is_english(t) && !self.before.contains_key(*t))
            .collect();
        // Half of the processor stays free for typing.
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get() / 2);
        let threads = threads.min(MAX_THREADS);
        if new.len() >= SHARED_OUT && threads > 1 {
            let next = AtomicUsize::new(0);
            let found = std::thread::scope(|scope| {
                let helpers: Vec<_> = (0..threads)
                    .filter_map(|_| {
                        std::thread::Builder::new()
                            .stack_size(THREAD_STACK)
                            .spawn_scoped(scope, || {
                                let mut checker = Self::default();
                                while let Some(text) = new.get(next.fetch_add(1, Relaxed)) {
                                    checker.check(text, options);
                                }
                                checker.before
                            })
                            .ok()
                    })
                    .collect();
                helpers
                    .into_iter()
                    .filter_map(|h| h.join().ok())
                    .collect::<Vec<_>>()
            });
            self.make_room();
            self.before.extend(found.into_iter().flatten());
        }
        texts.iter().map(|t| self.check(t, options)).collect()
    }

    fn follow(&mut self, options: &Options) {
        if self.options != *options {
            self.options = options.clone();
            self.before.clear();
        }
    }

    fn make_room(&mut self) {
        if self.before.len() >= MAX_REMEMBERED {
            self.before.clear();
        }
    }

    /// What is wrong in `text`, in reading order, no two on the same letters.
    pub fn check(&mut self, text: &str, options: &Options) -> Vec<Issue> {
        if !is_english(text) {
            return Vec::new();
        }
        self.follow(options);
        if let Some(issues) = self.before.get(text) {
            return issues.clone();
        }
        let issues = self.look(text);
        self.make_room();
        self.before.insert(text.to_owned(), issues.clone());
        issues
    }

    fn look(&mut self, text: &str) -> Vec<Issue> {
        let dictionary = FstDictionary::curated();
        let document = Document::new(text, &PlainEnglish, &*dictionary);
        let found = self.rules().organized_lints(&document);

        let mut rule_of = HashMap::new();
        let mut lints: Vec<Lint> = Vec::new();
        for (rule, of_rule) in found {
            if self.options.off.contains(&rule) {
                continue;
            }
            for lint in of_rule.into_iter().filter(|l| wanted(l.lint_kind)) {
                rule_of.insert(key(&lint), rule.clone());
                lints.push(lint);
            }
        }
        remove_overlaps(&mut lints);

        let addresses = addresses(text);
        // Harper counts in characters.
        let mut at: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
        at.push(text.len());
        lints
            .into_iter()
            .filter_map(|lint| {
                let found = *at.get(lint.span.start)?..*at.get(lint.span.end)?;
                let piece = with_words(text, found.clone());
                let in_address = addresses
                    .iter()
                    .any(|a| a.start < piece.end && piece.start < a.end);
                if piece.is_empty() || in_address {
                    return None;
                }
                Some(Issue {
                    start: piece.start,
                    end: piece.end,
                    rule: rule_of.remove(&key(&lint))?,
                    fixes: fixes(text, &piece, &found, &lint.suggestions),
                    message: lint.message.replace('`', "\""),
                })
            })
            .collect()
    }

    fn rules(&mut self) -> &mut LintGroup {
        // With both kinds of English right, the British rules are the ones
        // to keep: they accept more American usage than the other way round.
        let dialect = match self.options.english {
            English::American => Dialect::American,
            English::British | English::Both => Dialect::British,
        };
        if self.rules.as_ref().is_none_or(|(d, _)| *d != dialect) {
            self.rules = None;
        }
        &mut self
            .rules
            .get_or_insert_with(|| (dialect, business_rules(dialect)))
            .1
    }
}

/// Harper's rules without those that are not about right and wrong in a
/// business report.
fn business_rules(dialect: Dialect) -> LintGroup {
    let mut rules = LintGroup::new_curated(FstDictionary::curated(), dialect);
    for rule in RULES_LEFT_OUT {
        rules.config.set_rule_enabled(rule, false);
    }
    rules
}

/// Rules left out: DocuGrid's own spellcheck does it, AutoCorrect does it,
/// or they are a matter of taste and mark good business English.
const RULES_LEFT_OUT: [&str; 15] = [
    // "crore", "data source", "roadmap" and "interbank" are fine; new words are the
    // spellcheck's to judge.
    "SpellCheck",
    "SplitWords",
    "CompoundNouns",
    "OrthographicConsistency",
    "RoadMap",
    "Regionalisms",
    // Quotes and dashes: AutoCorrect.
    "Dashes",
    "NumericRangeEnDash",
    "UseEllipsisCharacter",
    // Taste.
    "ExpandControl",
    "LongSentences",
    "OkToOkay",
    "OxfordComma",
    // Labels, list items and table notes start small and end openly.
    "SentenceCapitalization",
    "Spaces",
];

/// Whether an issue of this kind is grammar, and not spelling or a word
/// that another country would use.
fn wanted(kind: LintKind) -> bool {
    !matches!(kind, LintKind::Spelling | LintKind::Regionalism)
}

/// Names a lint among those of one text.
fn key(lint: &Lint) -> (usize, usize, u64) {
    (lint.span.start, lint.span.end, lint.spanless_hash())
}

/// `found`, or when that is only a space (a word is missing there), the
/// words on both sides too: something to underline, and to read in a menu.
fn with_words(text: &str, found: Range<usize>) -> Range<usize> {
    if !text[found.clone()].trim().is_empty() {
        return found;
    }
    let before = text[..found.start].trim_end();
    let last_word = before.split_whitespace().next_back().map_or(0, str::len);
    let after = text[found.end..].trim_start();
    let next_word = after.split_whitespace().next().map_or(0, str::len);
    before.len() - last_word..text.len() - after.len() + next_word
}

/// What to put in place of `piece`, for suggestions about `found` in it.
fn fixes(
    text: &str,
    piece: &Range<usize>,
    found: &Range<usize>,
    suggestions: &[Suggestion],
) -> Vec<String> {
    let old = &text[found.clone()];
    let mut out: Vec<String> = Vec::new();
    for s in suggestions {
        let new = match s {
            Suggestion::ReplaceWith(with) => with.iter().collect(),
            Suggestion::InsertAfter(more) => {
                old.chars().chain(more.iter().copied()).collect::<String>()
            }
            Suggestion::Remove => String::new(),
        };
        // "A" becomes "An", not "AN".
        let new = match new.strip_prefix(old) {
            Some(rest) if old.len() == 1 && rest.len() == 1 => {
                old.to_owned() + &rest.to_lowercase()
            }
            _ => new,
        };
        let fix = [
            &text[piece.start..found.start],
            &new,
            &text[found.end..piece.end],
        ]
        .concat();
        let fix = fix.trim_end().to_owned();
        if fix != text[piece.clone()] && !out.contains(&fix) {
            out.push(fix);
        }
    }
    out.truncate(MAX_FIXES);
    out
}
