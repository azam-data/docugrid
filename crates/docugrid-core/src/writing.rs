//! What the user set for writing (Phase 11 part 5): their own dictionary,
//! what is checked while typing, which English is right, AutoCorrect, the
//! ruler and its units, the symbols used last, autosave, versions kept by
//! saving, the editor they picked, and the name on their comments.
//!
//! Kept in one small JSON file in the app's local data folder, never in a
//! document. It is read again before each use, so two windows share it.

use std::collections::BTreeMap;
use std::path::PathBuf;

use docugrid_spell::English;
use serde::{Deserialize, Serialize};

use crate::ipc::{Replacement, Units};
use crate::util::{read_json, write_json};

/// Most words the user's dictionary holds.
pub(crate) const MAX_WORDS: usize = 20_000;
/// Most of the user's own AutoCorrect replacements.
pub(crate) const MAX_REPLACEMENTS: usize = 2_000;
/// Longest text a replacement is made for, and longest it puts in
/// (characters).
const MAX_TYPED_CHARS: usize = 60;
const MAX_PUT_CHARS: usize = 1_000;
/// Most grammar rules turned off, and the longest name of one (bytes).
const MAX_RULES_OFF: usize = 2_000;
const MAX_RULE_BYTES: usize = 100;
/// Most symbols remembered as used last, and the longest of one (bytes).
const MAX_SYMBOLS: usize = 16;
const MAX_SYMBOL_BYTES: usize = 8;
/// Longest settings file read.
const MAX_FILE_BYTES: usize = 8 * 1024 * 1024;
/// Longest name of the user (characters).
const MAX_NAME_CHARS: usize = 80;
const VERSION: u32 = 1;

/// A replacement as kept: no spaces around either text, both on one line.
fn tidied(r: &Replacement) -> Result<Replacement, String> {
    let (typed, put) = (r.typed.trim(), r.put.trim());
    if typed.is_empty() || put.is_empty() {
        return Err("A replacement needs what you type and what to put in its place.".into());
    }
    if typed.chars().count() > MAX_TYPED_CHARS || put.chars().count() > MAX_PUT_CHARS {
        return Err(format!(
            "A replacement can stand for {MAX_TYPED_CHARS} typed characters at most, and put in {MAX_PUT_CHARS}."
        ));
    }
    if typed.chars().chain(put.chars()).any(char::is_control) {
        return Err("A replacement is one line of text.".into());
    }
    Ok(Replacement {
        typed: typed.to_owned(),
        put: put.to_owned(),
    })
}

/// The settings as kept. Every field has a default, so a file written
/// before a setting existed still reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct WritingSettings {
    version: u32,
    /// Check the text while typing.
    pub(crate) spelling: bool,
    /// Check its grammar too, there and with F7.
    pub(crate) grammar: bool,
    pub(crate) english: English,
    /// The grammar rules turned off, in alphabetical order.
    pub(crate) rules_off: Vec<String>,
    /// The user's own dictionary, in alphabetical order.
    pub(crate) words: Vec<String>,
    /// AutoCorrect: curly quotes, and dashes for typed hyphens.
    pub(crate) quotes: bool,
    pub(crate) dashes: bool,
    /// The user's own replacements, in alphabetical order, one for each
    /// `typed`.
    pub(crate) replacements: Vec<Replacement>,
    /// Show the rulers of the page.
    pub(crate) ruler: bool,
    /// Start in the classic editor, not on the pages.
    pub(crate) classic_editor: bool,
    /// What lengths are shown in.
    pub(crate) units: Units,
    /// The symbols put in last, newest first.
    pub(crate) symbols: Vec<String>,
    /// Save a report that has a file by itself, every few minutes.
    pub(crate) autosave: bool,
    /// Keep a version of the report in its file when it is saved.
    pub(crate) keep_versions: bool,
    /// Whose comments the user's are; empty until they say.
    pub(crate) name: String,
}

impl Default for WritingSettings {
    fn default() -> Self {
        Self {
            version: VERSION,
            spelling: true,
            grammar: true,
            english: English::default(),
            rules_off: Vec::new(),
            words: Vec::new(),
            quotes: true,
            dashes: true,
            replacements: Vec::new(),
            ruler: true,
            classic_editor: false,
            units: Units::default(),
            symbols: Vec::new(),
            autosave: false,
            keep_versions: false,
            name: String::new(),
        }
    }
}

/// What the user changes of the settings; what is `None` stays.
#[derive(Debug, Default)]
pub(crate) struct WritingChange {
    pub(crate) spelling: Option<bool>,
    pub(crate) grammar: Option<bool>,
    pub(crate) english: Option<English>,
    pub(crate) rules_off: Option<Vec<String>>,
    pub(crate) words: Option<Vec<String>>,
    pub(crate) quotes: Option<bool>,
    pub(crate) dashes: Option<bool>,
    pub(crate) replacements: Option<Vec<Replacement>>,
    pub(crate) ruler: Option<bool>,
    pub(crate) classic_editor: Option<bool>,
    pub(crate) units: Option<Units>,
    pub(crate) symbols: Option<Vec<String>>,
    pub(crate) autosave: Option<bool>,
    pub(crate) keep_versions: Option<bool>,
    pub(crate) name: Option<String>,
}

impl WritingSettings {
    pub(crate) fn take(&mut self, new: WritingChange) {
        self.spelling = new.spelling.unwrap_or(self.spelling);
        self.grammar = new.grammar.unwrap_or(self.grammar);
        self.english = new.english.unwrap_or(self.english);
        self.quotes = new.quotes.unwrap_or(self.quotes);
        self.dashes = new.dashes.unwrap_or(self.dashes);
        if let Some(rules) = new.rules_off {
            self.rules_off = rules;
        }
        if let Some(words) = new.words {
            self.words = words;
        }
        if let Some(replacements) = new.replacements {
            self.replacements = replacements;
        }
        self.ruler = new.ruler.unwrap_or(self.ruler);
        self.classic_editor = new.classic_editor.unwrap_or(self.classic_editor);
        self.units = new.units.unwrap_or(self.units);
        if let Some(symbols) = new.symbols {
            self.symbols = symbols;
        }
        self.autosave = new.autosave.unwrap_or(self.autosave);
        self.keep_versions = new.keep_versions.unwrap_or(self.keep_versions);
        if let Some(name) = new.name {
            self.name = name;
        }
    }
}

/// The settings and where they are kept.
#[derive(Debug, Default)]
pub(crate) struct Writing {
    /// `None` keeps them for this session only.
    store: Option<PathBuf>,
    settings: WritingSettings,
}

impl Writing {
    pub(crate) fn new(store: Option<PathBuf>) -> Self {
        Self {
            store,
            settings: WritingSettings::default(),
        }
    }

    /// What the file holds, if it can be read.
    fn kept(&self) -> Option<WritingSettings> {
        read_json::<WritingSettings>(self.store.as_deref()?, MAX_FILE_BYTES)
            .filter(|s| s.version == VERSION)
    }

    /// The settings now: another DocuGrid window may have changed them.
    pub(crate) fn settings(&mut self) -> &WritingSettings {
        if let Some(kept) = self.kept() {
            self.settings = kept;
        }
        &self.settings
    }

    /// Changes the settings and writes them down.
    ///
    /// # Errors
    /// The dictionary would grow past [`MAX_WORDS`], a replacement is not
    /// one that can be kept, or the file can't be written; the settings then
    /// stay as they were.
    pub(crate) fn change(
        &mut self,
        change: impl FnOnce(&mut WritingSettings),
    ) -> Result<(), String> {
        let mut new = self.settings().clone();
        change(&mut new);
        for w in &mut new.words {
            *w = w.trim().to_owned();
        }
        new.words.retain(|w| !w.is_empty());
        new.words.sort_unstable();
        new.words.dedup();
        if new.words.len() > MAX_WORDS {
            return Err(format!("Your dictionary can hold {MAX_WORDS} words."));
        }
        new.rules_off.sort_unstable();
        new.rules_off.dedup();
        if new.rules_off.len() > MAX_RULES_OFF
            || new.rules_off.iter().any(|r| r.len() > MAX_RULE_BYTES)
        {
            return Err("Those are not grammar rules DocuGrid has.".into());
        }
        new.symbols.truncate(MAX_SYMBOLS);
        if new.symbols.iter().any(|s| s.len() > MAX_SYMBOL_BYTES) {
            return Err("Those are not symbols DocuGrid has.".into());
        }
        new.name = new.name.trim().to_owned();
        if new.name.chars().count() > MAX_NAME_CHARS || new.name.chars().any(char::is_control) {
            return Err(format!(
                "Your name can be {MAX_NAME_CHARS} characters long, on one line."
            ));
        }
        // Of two for the same `typed`, the later one counts.
        let mut replacements = BTreeMap::new();
        for r in &new.replacements {
            let r = tidied(r)?;
            replacements.insert(r.typed.clone(), r);
        }
        new.replacements = replacements.into_values().collect();
        if new.replacements.len() > MAX_REPLACEMENTS {
            return Err(format!(
                "AutoCorrect can hold {MAX_REPLACEMENTS} replacements of your own."
            ));
        }
        if let Some(store) = &self.store {
            // A file that no longer reads may still hold the user's words:
            // it is put aside, not written over.
            if store.exists() && self.kept().is_none() {
                let _ = std::fs::rename(store, store.with_extension("damaged.json"));
            }
            write_json(store, &new)
                .map_err(|e| format!("Your writing settings could not be saved: {e}"))?;
        }
        self.settings = new;
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn learn(writing: &mut Writing, word: &str) {
        writing.change(|s| s.words.push(word.to_owned())).unwrap();
    }

    #[test]
    fn words_are_kept_sorted_and_shared_between_windows() {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().join("app").join("writing.json");
        let mut one = Writing::new(Some(store.clone()));
        let mut two = Writing::new(Some(store));
        assert!(one.settings().spelling && one.settings().words.is_empty());
        for w in ["taka", " Azamco ", "taka", "", "তারল্যতা"] {
            learn(&mut one, w);
        }
        assert_eq!(two.settings().words, ["Azamco", "taka", "তারল্যতা"]);
        two.change(|s| s.spelling = false).unwrap();
        learn(&mut one, "sukuk");
        assert!(!one.settings().spelling);
        assert_eq!(two.settings().words.len(), 4);
        // Too many words: refused, and nothing changes.
        let many = (0..=MAX_WORDS).map(|n| format!("w{n}"));
        assert!(one.change(|s| s.words.extend(many)).is_err());
        assert_eq!(one.settings().words.len(), 4);
    }

    #[test]
    fn a_damaged_file_is_put_aside() {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().join("writing.json");
        std::fs::write(&store, "{ my words").unwrap();
        let mut writing = Writing::new(Some(store.clone()));
        assert!(writing.settings().spelling);
        learn(&mut writing, "taka");
        assert_eq!(writing.settings().words, ["taka"]);
        let aside = std::fs::read_to_string(store.with_extension("damaged.json")).unwrap();
        assert_eq!(aside, "{ my words");
        // A file from before a setting existed.
        std::fs::write(&store, r#"{"version":1,"words":["taka"]}"#).unwrap();
        let settings = writing.settings();
        assert!(settings.spelling && settings.grammar && settings.quotes && settings.dashes);
        assert_eq!(settings.english, English::Both);
    }

    #[test]
    fn replacements_are_tidied_and_one_for_each_text() {
        let mut writing = Writing::new(None);
        let r = |typed: &str, put: &str| Replacement {
            typed: typed.to_owned(),
            put: put.to_owned(),
        };
        writing
            .change(|s| {
                s.replacements = vec![
                    r(" bb ", "Bank"),
                    r("বিবি", "বাংলাদেশ ব্যাংক"),
                    r("bb", "Bangladesh Bank "),
                ]
            })
            .unwrap();
        let kept = [r("bb", "Bangladesh Bank"), r("বিবি", "বাংলাদেশ ব্যাংক")];
        assert_eq!(writing.settings().replacements, kept);
        let long = "x".repeat(MAX_TYPED_CHARS + 1);
        for bad in [r("", "x"), r("x", " "), r("x", "a\nb"), r(&long, "x")] {
            assert!(
                writing
                    .change(|s| s.replacements.push(bad.clone()))
                    .is_err(),
                "{bad:?}"
            );
        }
        let many = (0..=MAX_REPLACEMENTS).map(|n| r(&format!("w{n}"), "x"));
        assert!(writing.change(|s| s.replacements.extend(many)).is_err());
        assert_eq!(writing.settings().replacements, kept);
    }

    #[test]
    fn without_a_store_the_words_last_for_the_session() {
        let mut writing = Writing::new(None);
        learn(&mut writing, "taka");
        assert_eq!(writing.settings().words, ["taka"]);
    }
}
