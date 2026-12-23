//! What the user set for writing (Phase 11 part 5): their own dictionary
//! and whether spelling is checked while typing. The grammar check's and
//! AutoCorrect's settings belong here too.
//!
//! Kept in one small JSON file in the app's local data folder, never in a
//! document. It is read again before each use, so two windows share it.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::util::{read_json, write_json};

/// Most words the user's dictionary holds.
pub(crate) const MAX_WORDS: usize = 20_000;
/// Longest settings file read.
const MAX_FILE_BYTES: usize = 8 * 1024 * 1024;
const VERSION: u32 = 1;

/// The settings as kept. Every field has a default, so a file written
/// before a setting existed still reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct WritingSettings {
    version: u32,
    /// Underline misspelled words while typing.
    pub(crate) spelling: bool,
    /// The user's own dictionary, in alphabetical order.
    pub(crate) words: Vec<String>,
}

impl Default for WritingSettings {
    fn default() -> Self {
        Self {
            version: VERSION,
            spelling: true,
            words: Vec::new(),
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
    /// The dictionary would grow past [`MAX_WORDS`], or the file can't be
    /// written; the settings then stay as they were.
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
        if let Some(store) = &self.store {
            // A file that no longer reads may still hold the user's words:
            // it is put aside, not written over.
            if store.exists() && self.kept().is_none() {
                let _ = std::fs::rename(store, store.with_extension("damaged.json"));
            }
            write_json(store, &new)
                .map_err(|e| format!("Your dictionary could not be saved: {e}"))?;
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
        assert!(writing.settings().spelling);
    }

    #[test]
    fn without_a_store_the_words_last_for_the_session() {
        let mut writing = Writing::new(None);
        learn(&mut writing, "taka");
        assert_eq!(writing.settings().words, ["taka"]);
    }
}
