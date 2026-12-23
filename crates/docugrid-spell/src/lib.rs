//! DocuGrid offline spellcheck (blueprint §5.5).
//!
//! English, Bangla and Arabic are checked with the pure-Rust Hunspell port
//! `spellbook`. Nothing leaves the machine.
//!
//! The dictionaries are **not compiled into the program**. They are data
//! files under their own licences (the Bangla one is GPL-2.0), shipped next
//! to the program in a `dictionaries` folder and fetched by
//! `scripts/fetch-dictionaries.{ps1,sh}`. Each file's SHA-256 is pinned in
//! [`Language::files`]; a file that does not match is refused, so a
//! dictionary swapped on disk cannot change what the checker accepts.
//!
//! A language is loaded the first time a word in its script is checked (the
//! Arabic dictionary alone is 7 MB), so English-only documents never pay
//! for the others.
//!
//! English has two dictionaries, American and British. Which of them count
//! is the user's choice ([`English`]); by default a word is right when
//! either has it.
//!
//! What is left alone, besides words the user accepted: numbers and words
//! with digits, short words in capitals (`IFRS`, `NPLs`), single letters,
//! words of two scripts, and web, mail and file addresses.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use spellbook::Dictionary;
use unicode_segmentation::UnicodeSegmentation;

/// Longest word checked, in characters. Longer "words" (hashes, base64,
/// pasted junk) are skipped instead of being run through the affix engine.
pub const MAX_WORD_CHARS: usize = 64;
/// Most suggestions returned for one word.
pub const MAX_SUGGESTIONS: usize = 8;
/// Everyday words of South Asian banking that the US English dictionary
/// lacks. Accepted in every form [`forms`] gives.
const EXTRA_WORDS: [&str; 11] = [
    "Tk", "crore", "crores", "fintech", "lakh", "lakhs", "poisha", "repo", "repos", "sukuk", "taka",
];
/// Largest dictionary file accepted, in bytes.
pub const MAX_DICTIONARY_BYTES: u64 = 32 * 1024 * 1024;

/// Which English spelling is right.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum English {
    /// American or British: "organization" and "organisation".
    #[default]
    Both,
    /// American only.
    American,
    /// British only.
    British,
}

impl English {
    /// The dictionaries that are asked.
    #[must_use]
    pub fn dictionaries(self) -> &'static [Language] {
        match self {
            Self::Both => &[Language::En, Language::EnGb],
            Self::American => &[Language::En],
            Self::British => &[Language::EnGb],
        }
    }
}

/// Spellcheck dictionaries, one for each language or kind of English.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Language {
    /// English (United States), SCOWL / Hunspell `en_US`. Also stands for
    /// English as such: the script's language is this one.
    En,
    /// English (United Kingdom), Hunspell `en_GB`.
    EnGb,
    /// Bangla (Bangladesh), Hunspell `bn_BD`.
    Bn,
    /// Arabic, Ayaspell `ar`.
    Ar,
}

/// A pinned dictionary file.
#[derive(Debug, Clone, Copy)]
pub struct DictionaryFile {
    /// File name inside the dictionaries folder.
    pub name: &'static str,
    /// Size in bytes.
    pub size: u64,
    /// Lowercase hex SHA-256.
    pub sha256: &'static str,
}

/// Where the dictionaries come from (LibreOffice/dictionaries, pinned commit).
pub const DICTIONARY_SOURCE: &str = "https://raw.githubusercontent.com/LibreOffice/dictionaries/79195b017e6d70151337856c59e7d13d311d6630";

impl Language {
    /// All dictionaries.
    pub const ALL: [Self; 4] = [Self::En, Self::EnGb, Self::Bn, Self::Ar];

    /// BCP 47 code, as used in `document.json`.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::EnGb => "en-GB",
            Self::Bn => "bn",
            Self::Ar => "ar",
        }
    }

    /// Path of the files inside the upstream repository.
    #[must_use]
    pub fn upstream_dir(self) -> &'static str {
        match self {
            Self::En | Self::EnGb => "en",
            Self::Bn => "bn_BD",
            Self::Ar => "ar",
        }
    }

    /// Licence of the dictionary data (not of DocuGrid).
    #[must_use]
    pub fn licence(self) -> &'static str {
        match self {
            Self::En => "SCOWL permissive licence (MIT-like)",
            Self::EnGb => "LGPL (used under LGPL-2.1)",
            Self::Bn => "GPL-2.0",
            Self::Ar => "GPL-2.0 / LGPL-2.1 / MPL-1.1 (used under MPL-1.1)",
        }
    }

    /// The `.aff` and `.dic` files, with pinned size and SHA-256.
    #[must_use]
    pub fn files(self) -> [DictionaryFile; 2] {
        match self {
            Self::En => [
                DictionaryFile {
                    name: "en_US.aff",
                    size: 3_205,
                    sha256: "e746c882dd6f303c2c46e7452804b9201115a6942cfeb15f18f8edf774d2e24e",
                },
                DictionaryFile {
                    name: "en_US.dic",
                    size: 551_762,
                    sha256: "f0b1a234bd178bdd01875b2a392a9647f888b8fe879f79c52aae62c2759b3647",
                },
            ],
            Self::EnGb => [
                DictionaryFile {
                    name: "en_GB.aff",
                    size: 44_158,
                    sha256: "0fd6ed120ef28957847d98ba5149b117e27116cf81b5aa36208453f6755a36fd",
                },
                DictionaryFile {
                    name: "en_GB.dic",
                    size: 1_230_571,
                    sha256: "04e90f34f5263bf26780e9c4a442e9ad16584e227af49ddd1b3b21b01df5b29c",
                },
            ],
            Self::Bn => [
                DictionaryFile {
                    name: "bn_BD.aff",
                    size: 125_422,
                    sha256: "6beeacefab0f691cb415c9ab8de227091a3be65510c3d8c0479513b261e61b97",
                },
                DictionaryFile {
                    name: "bn_BD.dic",
                    size: 2_237_684,
                    sha256: "cfc78b361861a726d22f0654d7c4e0b47f843c4a9e8b605c4c99e91ea683e116",
                },
            ],
            Self::Ar => [
                DictionaryFile {
                    name: "ar.aff",
                    size: 86_949,
                    sha256: "cec30b8621001e49618feb05aec1984c5fcfbf7d2ec309901d5cbf66585217a3",
                },
                DictionaryFile {
                    name: "ar.dic",
                    size: 7_217_161,
                    sha256: "2a3e5367f61c1583734db9d66734f5603e6be5c2d227cf5c5cd7e4ca586e34fe",
                },
            ],
        }
    }

    /// The language a word belongs to, from its script. `None` for words
    /// with digits, mixed scripts, or scripts without a dictionary.
    #[must_use]
    pub fn of_word(word: &str) -> Option<Self> {
        let mut found: Option<Self> = None;
        for c in word.chars() {
            let lang = match c {
                'a'..='z' | 'A'..='Z' | '\u{00C0}'..='\u{024F}' => Self::En,
                '\u{0980}'..='\u{09FF}' => Self::Bn,
                '\u{0600}'..='\u{06FF}'
                | '\u{0750}'..='\u{077F}'
                | '\u{08A0}'..='\u{08FF}'
                | '\u{FB50}'..='\u{FDFF}'
                | '\u{FE70}'..='\u{FEFF}' => Self::Ar,
                // Apostrophes and joiners belong to the word around them.
                '\'' | '’' | '\u{200C}' | '\u{200D}' | '-' => continue,
                _ => return None,
            };
            // Arabic-Indic digits sit in the Arabic block: skip numbers.
            if matches!(c, '\u{0660}'..='\u{0669}' | '\u{06F0}'..='\u{06F9}' | '\u{09E6}'..='\u{09EF}')
            {
                return None;
            }
            match found {
                None => found = Some(lang),
                Some(l) if l == lang => {}
                Some(_) => return None,
            }
        }
        found
    }
}

/// Where the app and `dgd` look for the dictionaries: the `dictionaries`
/// folder beside the program (or `DOCUGRID_DICTIONARIES`, for development).
#[must_use]
pub fn default_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("DOCUGRID_DICTIONARIES") {
        return Some(dir.into());
    }
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.join("dictionaries"))
}

/// Spellcheck errors.
#[derive(Debug, Clone, thiserror::Error)]
pub enum SpellError {
    /// The dictionary files are not installed.
    #[error("{lang} dictionary not found at {path}")]
    Missing { lang: &'static str, path: String },
    /// A file exists but is not the pinned one.
    #[error("{file} does not match the pinned dictionary (expected SHA-256 {expected})")]
    HashMismatch {
        file: String,
        expected: &'static str,
    },
    /// spellbook refused the files.
    #[error("{lang} dictionary could not be loaded: {message}")]
    Parse { lang: &'static str, message: String },
    /// I/O error.
    #[error("{0}")]
    Io(String),
}

/// A word that failed the check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Misspelling {
    /// Byte offset of the word in the checked text.
    pub start: usize,
    /// Byte offset just past the word.
    pub end: usize,
    /// The word.
    pub word: String,
    /// Its language ([`Language::En`] for any English).
    pub lang: Language,
}

type Slot = OnceLock<Result<Arc<Dictionary>, SpellError>>;

/// Spellchecker over a folder of pinned dictionaries.
pub struct SpellChecker {
    dir: PathBuf,
    slots: [Slot; Language::ALL.len()],
    english: Mutex<English>,
    personal: Mutex<HashSet<String>>,
}

impl std::fmt::Debug for SpellChecker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SpellChecker")
            .field("dir", &self.dir)
            .finish_non_exhaustive()
    }
}

impl SpellChecker {
    /// A checker reading dictionaries from `dir`. Nothing is read until a
    /// word needs a language.
    #[must_use]
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            slots: std::array::from_fn(|_| OnceLock::new()),
            english: Mutex::default(),
            personal: Mutex::new(HashSet::new()),
        }
    }

    /// Which languages are installed (files present; hashes are checked on
    /// load).
    #[must_use]
    pub fn installed(&self) -> Vec<Language> {
        Language::ALL
            .into_iter()
            .filter(|l| l.files().iter().all(|f| self.dir.join(f.name).is_file()))
            .collect()
    }

    /// Loads a language now (otherwise it loads on first use).
    ///
    /// # Errors
    /// [`SpellError`] if the files are missing, altered or unreadable.
    pub fn load(&self, lang: Language) -> Result<Arc<Dictionary>, SpellError> {
        let idx = Language::ALL
            .iter()
            .position(|l| *l == lang)
            .unwrap_or_default();
        self.slots[idx]
            .get_or_init(|| load_dictionary(&self.dir, lang).map(Arc::new))
            .clone()
    }

    /// Sets the words the user accepted ("Add to my dictionary"), in place
    /// of those before. They count as correct in every language: a word in
    /// small letters also with capitals, any of them with `'s`.
    pub fn set_personal<I, S>(&self, words: I)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let words = words
            .into_iter()
            .map(|w| tidy(w.as_ref().trim()))
            .filter(|w| !w.is_empty() && w.chars().count() <= MAX_WORD_CHARS)
            .collect();
        *self.personal.lock().unwrap_or_else(PoisonError::into_inner) = words;
    }

    /// Sets which English spelling is right.
    pub fn set_english(&self, english: English) {
        *self.english.lock().unwrap_or_else(PoisonError::into_inner) = english;
    }

    /// The dictionaries a word of `script`'s language is looked up in.
    fn dictionaries(&self, script: Language) -> &'static [Language] {
        match script {
            Language::En | Language::EnGb => self
                .english
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .dictionaries(),
            Language::Bn => &[Language::Bn],
            Language::Ar => &[Language::Ar],
        }
    }

    /// Those of a word's dictionaries that load, with the errors of the
    /// others.
    fn loaded(&self, script: Language) -> Loaded {
        let mut out = Loaded::default();
        for lang in self.dictionaries(script) {
            match self.load(*lang) {
                Ok(dict) => out.dicts.push(dict),
                Err(e) => out.errors.push((*lang, e)),
            }
        }
        out
    }

    /// As [`Self::loaded`], but an error when none loads.
    fn some_loaded(&self, script: Language) -> Result<Vec<Arc<Dictionary>>, SpellError> {
        let Loaded { dicts, mut errors } = self.loaded(script);
        match errors.pop() {
            Some((_, e)) if dicts.is_empty() => Err(e),
            _ => Ok(dicts),
        }
    }

    /// Whether `word` is one the user accepted, or one of [`EXTRA_WORDS`].
    fn is_personal(&self, word: &str) -> bool {
        let set = self.personal.lock().unwrap_or_else(PoisonError::into_inner);
        forms(word)
            .iter()
            .any(|w| set.contains(w) || EXTRA_WORDS.contains(&w.as_str()))
    }

    /// Checks one word. Words without a dictionary (numbers, other scripts,
    /// very long tokens) count as correct.
    ///
    /// # Errors
    /// [`SpellError`] if none of the word's dictionaries can be loaded.
    pub fn check(&self, word: &str) -> Result<bool, SpellError> {
        let Some(lang) = checkable(word) else {
            return Ok(true);
        };
        Ok(is_known(&self.some_loaded(lang)?, word) || self.is_personal(word))
    }

    /// Up to [`MAX_SUGGESTIONS`] replacements for a word, taken from each of
    /// its dictionaries in turn.
    ///
    /// # Errors
    /// [`SpellError`] if none of the word's dictionaries can be loaded.
    pub fn suggest(&self, word: &str) -> Result<Vec<String>, SpellError> {
        let Some(lang) = checkable(word) else {
            return Ok(Vec::new());
        };
        let found: Vec<Vec<String>> = self
            .some_loaded(lang)?
            .iter()
            .map(|dict| {
                let mut words = Vec::new();
                dict.suggest(word, &mut words);
                words
            })
            .collect();
        let mut out: Vec<String> = Vec::new();
        for i in 0..found.iter().map(Vec::len).max().unwrap_or(0) {
            for w in found.iter().filter_map(|words| words.get(i)) {
                if !out.contains(w) {
                    out.push(w.clone());
                }
            }
        }
        out.truncate(MAX_SUGGESTIONS);
        Ok(out)
    }

    /// Finds misspelled words in a run of text. Each word is checked in the
    /// language of its script, so mixed English/Bangla/Arabic paragraphs
    /// work without marking up the language. Dictionaries that fail to load
    /// are reported once in the error map; words left with none are skipped.
    #[must_use]
    pub fn check_text(&self, text: &str) -> (Vec<Misspelling>, BTreeMap<Language, SpellError>) {
        let mut found = Vec::new();
        let mut loaded: BTreeMap<Language, Loaded> = BTreeMap::new();
        let mut addresses = addresses(text).into_iter().peekable();
        for (start, word) in text.unicode_word_indices() {
            while addresses.next_if(|a| a.end <= start).is_some() {}
            if addresses.peek().is_some_and(|a| a.contains(&start)) {
                continue;
            }
            let Some(lang) = checkable(word) else {
                continue;
            };
            let dicts = &loaded
                .entry(lang)
                .or_insert_with(|| self.loaded(lang))
                .dicts;
            if !dicts.is_empty() && !is_known(dicts, word) && !self.is_personal(word) {
                found.push(Misspelling {
                    start,
                    end: start + word.len(),
                    word: word.to_string(),
                    lang,
                });
            }
        }
        let errors = loaded.into_values().flat_map(|l| l.errors).collect();
        (found, errors)
    }
}

/// The dictionaries of one script's language.
#[derive(Default)]
struct Loaded {
    dicts: Vec<Arc<Dictionary>>,
    errors: Vec<(Language, SpellError)>,
}

/// Language of a word worth checking.
fn checkable(word: &str) -> Option<Language> {
    let n = word.chars().count();
    if !(2..=MAX_WORD_CHARS).contains(&n) {
        return None;
    }
    let lang = Language::of_word(word)?;
    // Skip acronyms such as "VAT" or "IFRS", and "NPLs" or "ALCO's":
    // dictionaries do not list them.
    let stem = without_possessive(word);
    let stem = stem.strip_suffix('s').unwrap_or(stem);
    let is_acronym = (2..=6).contains(&stem.len()) && stem.bytes().all(|b| b.is_ascii_uppercase());
    (lang != Language::En || !is_acronym).then_some(lang)
}

fn without_possessive(word: &str) -> &str {
    word.strip_suffix("'s")
        .or_else(|| word.strip_suffix("’s"))
        .unwrap_or(word)
}

/// The byte ranges of web, mail and file addresses in `text`, in order.
#[must_use]
pub fn addresses(text: &str) -> Vec<Range<usize>> {
    text.split_whitespace()
        .filter(|t| t.contains("://") || t.contains('\\') || t.contains('@') || t.contains("www."))
        .map(|t| {
            // `t` is a piece of `text`, so this is where it starts there.
            let start = t.as_ptr() as usize - text.as_ptr() as usize;
            start..start + t.len()
        })
        .collect()
}

/// `word` as the dictionaries and the user's words are kept: straight
/// apostrophes, no unseen joiners, and each Bangla letter as one character
/// (`য` with a dot is `য়`, the two halves of `ো` are one sign).
fn tidy(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    for c in word.chars() {
        let pair = match (out.chars().next_back(), c) {
            (Some('\u{09AF}'), '\u{09BC}') => '\u{09DF}',
            (Some('\u{09A1}'), '\u{09BC}') => '\u{09DC}',
            (Some('\u{09A2}'), '\u{09BC}') => '\u{09DD}',
            (Some('\u{09C7}'), '\u{09BE}') => '\u{09CB}',
            (Some('\u{09C7}'), '\u{09D7}') => '\u{09CC}',
            (_, '\u{200C}' | '\u{200D}') => continue,
            (_, '’') => {
                out.push('\'');
                continue;
            }
            _ => {
                out.push(c);
                continue;
            }
        };
        out.pop();
        out.push(pair);
    }
    out
}

/// The forms of `word` that make it one of the user's words: as it is, in
/// small letters, and (all in capitals) with only the first one capital;
/// each without `'s` too.
fn forms(word: &str) -> Vec<String> {
    let word = tidy(word);
    let stem = without_possessive(&word);
    let mut out = Vec::with_capacity(6);
    for w in [word.as_str(), stem] {
        let small = w.to_lowercase();
        if w.to_uppercase() == w {
            let mut letters = small.chars();
            out.extend(
                letters
                    .next()
                    .map(|first| first.to_uppercase().chain(letters).collect::<String>()),
            );
        }
        out.push(w.to_owned());
        out.push(small);
    }
    out
}

/// Whether one of `dicts` has `word`: as typed, or (Bangla letters written
/// in two parts, joiners) as it keeps its words, or without its `'s`.
fn is_known(dicts: &[Arc<Dictionary>], word: &str) -> bool {
    let has = |word: &str| dicts.iter().any(|d| d.check(word));
    if has(word) {
        return true;
    }
    let tidy = tidy(word);
    let stem = without_possessive(&tidy);
    (tidy != word && has(&tidy)) || (stem.len() < tidy.len() && has(stem))
}

fn read_pinned(dir: &Path, lang: Language, file: DictionaryFile) -> Result<String, SpellError> {
    let path = dir.join(file.name);
    let meta = std::fs::metadata(&path).map_err(|_| SpellError::Missing {
        lang: lang.code(),
        path: path.display().to_string(),
    })?;
    if meta.len() > MAX_DICTIONARY_BYTES || meta.len() != file.size {
        return Err(SpellError::HashMismatch {
            file: file.name.to_string(),
            expected: file.sha256,
        });
    }
    let bytes = std::fs::read(&path).map_err(|e| SpellError::Io(e.to_string()))?;
    let digest = Sha256::digest(&bytes);
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    if hex != file.sha256 {
        return Err(SpellError::HashMismatch {
            file: file.name.to_string(),
            expected: file.sha256,
        });
    }
    String::from_utf8(bytes).map_err(|e| SpellError::Parse {
        lang: lang.code(),
        message: e.to_string(),
    })
}

/// Repairs two typos in the upstream `bn_BD.aff` that C Hunspell tolerates
/// and spellbook (which parses strictly) refuses. Both are applied after the
/// hash check, so the input is always the pinned file:
///
/// - Many lines end with a stray `$` (for example the rule header
///   `SFX X Y 2$`); C Hunspell reads the count with `atoi`. The `$` is never
///   part of a rule, so it is dropped.
/// - Ten verb rules write the condition `^য়া]া` where `[^য়া]া` ("not
///   ending in য় or া, then া") is meant, as in the neighbouring rules. The
///   missing `[` is put back.
fn repair_bn_aff(aff: &str) -> String {
    let mut out = String::with_capacity(aff.len());
    for line in aff.lines() {
        let line = line.trim_end().trim_end_matches('$').trim_end();
        let fields: Vec<&str> = line.split_whitespace().collect();
        let is_rule = fields.len() >= 5 && matches!(fields[0], "SFX" | "PFX");
        if is_rule
            && fields[4].starts_with('^')
            && fields[4].contains(']')
            && !fields[4].contains('[')
        {
            let mut fixed: Vec<String> = fields.iter().map(|f| (*f).to_string()).collect();
            fixed[4] = format!("[{}", fields[4]);
            out.push_str(&fixed.join(" "));
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

fn load_dictionary(dir: &Path, lang: Language) -> Result<Dictionary, SpellError> {
    let [aff, dic] = lang.files();
    let aff = read_pinned(dir, lang, aff)?;
    let dic = read_pinned(dir, lang, dic)?;
    // The British files start with a byte order mark.
    let [aff, dic] = [&aff, &dic].map(|s| s.trim_start_matches('\u{feff}'));
    let repaired;
    let aff = if lang == Language::Bn {
        repaired = repair_bn_aff(aff);
        &repaired
    } else {
        aff
    };
    Dictionary::new(aff, dic).map_err(|e| SpellError::Parse {
        lang: lang.code(),
        message: e.to_string(),
    })
}
