//! Charts and pictures kept ready between compiles (Phase 7, typing on the
//! pages).
//!
//! Turning a document into markup draws every chart and shrinks every
//! picture for the export preset. Typing on the pages compiles the
//! document again after every key, while its charts and pictures almost
//! never change, so a [`FigureCache`] keeps each finished chart and picture
//! by what it was made from. A compile that is handed the cache
//! ([`crate::compile::compile_live`]) reuses them, and the cache then drops
//! whatever that compile did not use, so it holds no more than one
//! document's figures.

use std::collections::{HashMap, HashSet};

/// Finished charts and pictures, by what they were made from. Keep one per
/// open document.
#[derive(Debug, Default)]
pub struct FigureCache {
    files: HashMap<u128, CachedFile>,
    used: HashSet<u128>,
}

/// A chart or picture as it goes into the world.
#[derive(Debug, Clone)]
pub(crate) struct CachedFile {
    /// The file's name in the world (pictures are named by their bytes;
    /// charts are named by the compiler).
    pub name: String,
    /// The finished file.
    pub bytes: Vec<u8>,
}

impl FigureCache {
    /// An empty cache.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// How many charts and pictures are kept.
    #[must_use]
    pub fn len(&self) -> usize {
        self.files.len()
    }

    /// Whether nothing is kept.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The file made from `key`, made with `make` if it is not kept yet.
    pub(crate) fn get_or_make<E>(
        &mut self,
        key: u128,
        make: impl FnOnce() -> Result<CachedFile, E>,
    ) -> Result<CachedFile, E> {
        self.used.insert(key);
        if let Some(file) = self.files.get(&key) {
            return Ok(file.clone());
        }
        let file = make()?;
        self.files.insert(key, file.clone());
        Ok(file)
    }

    /// Drops every file the last compile did not use, and starts counting
    /// again for the next one.
    pub(crate) fn sweep(&mut self) {
        let used = std::mem::take(&mut self.used);
        self.files.retain(|key, _| used.contains(key));
    }
}
