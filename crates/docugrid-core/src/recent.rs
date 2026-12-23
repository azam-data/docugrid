//! The list of recently opened and saved reports (Phase 11 part 4).
//!
//! The list is kept in one small JSON file in the app's local data folder,
//! never in a document, and holds only where each report is and when it
//! was last opened or saved. The UI gets file names and an `id` for each,
//! never a path. A list that can't be read or written is no reason to
//! refuse an open or a save: it starts empty, or stays as it was.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::ipc::RecentView;
use crate::util::file_name;

/// Reports kept on the list.
const MAX_RECENT: usize = 10;
/// Longest list file read (ten very long paths fit many times over).
const MAX_LIST_BYTES: usize = 1024 * 1024;
const LIST_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    path: String,
    /// When it was last opened or saved (milliseconds since 1970, UTC).
    at: u64,
}

impl Entry {
    /// Names the entry to the UI without telling where the file is.
    fn id(&self) -> String {
        blake3::hash(same_path_key(&self.path).as_bytes()).to_hex()[..16].to_owned()
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct ListFile {
    version: u32,
    files: Vec<Entry>,
}

/// Windows takes names in capital and small letters as the same file.
fn same_path_key(path: &str) -> String {
    if cfg!(windows) {
        path.to_lowercase()
    } else {
        path.to_owned()
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// The recent reports, newest first.
#[derive(Debug, Default)]
pub(crate) struct RecentFiles {
    /// Where the list is kept; `None` keeps it for this session only.
    store: Option<PathBuf>,
    files: Vec<Entry>,
}

impl RecentFiles {
    pub(crate) fn new(store: Option<PathBuf>) -> Self {
        Self {
            store,
            files: Vec::new(),
        }
    }

    /// Reads the list again: another DocuGrid window may have changed it.
    fn refresh(&mut self) {
        let Some(store) = &self.store else {
            return;
        };
        self.files = dgd_vault::read_limited(store, MAX_LIST_BYTES)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<ListFile>(&bytes).ok())
            .filter(|list| list.version == LIST_VERSION)
            .map(|list| list.files)
            .unwrap_or_default();
        self.files.truncate(MAX_RECENT);
    }

    /// Writes the list down.
    fn keep(&self) {
        let Some(store) = &self.store else {
            return;
        };
        let list = ListFile {
            version: LIST_VERSION,
            files: self.files.clone(),
        };
        let Ok(json) = serde_json::to_vec(&list) else {
            return;
        };
        if let Some(dir) = store.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = dgd_vault::write_atomic(store, &json);
    }

    /// Puts a report just opened or saved at the top.
    pub(crate) fn add(&mut self, path: &Path) {
        // A name that isn't valid Unicode can't be written down.
        let Some(path) = path.to_str() else {
            return;
        };
        self.refresh();
        let key = same_path_key(path);
        self.files.retain(|e| same_path_key(&e.path) != key);
        self.files.insert(
            0,
            Entry {
                path: path.to_owned(),
                at: now_ms(),
            },
        );
        self.files.truncate(MAX_RECENT);
        self.keep();
    }

    /// Takes one report off the list, or all of them.
    pub(crate) fn forget(&mut self, id: Option<&str>) {
        self.refresh();
        self.files.retain(|e| id.is_some_and(|id| e.id() != id));
        self.keep();
    }

    /// Where the report `id` is.
    pub(crate) fn path(&mut self, id: &str) -> Option<PathBuf> {
        self.refresh();
        let entry = self.files.iter().find(|e| e.id() == id)?;
        Some(PathBuf::from(&entry.path))
    }

    /// The list for the UI. The files themselves are not looked at: one on
    /// a network drive that is away could hold the list up.
    pub(crate) fn views(&mut self) -> Vec<RecentView> {
        self.refresh();
        self.files
            .iter()
            .map(|e| RecentView {
                id: e.id(),
                file_name: file_name(Path::new(&e.path)),
                at: e.at,
            })
            .collect()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn names(list: &mut RecentFiles) -> Vec<String> {
        list.views().into_iter().map(|v| v.file_name).collect()
    }

    #[test]
    fn newest_first_without_repeats_and_kept_between_runs() {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().join("app").join("recent-files.json");
        let mut list = RecentFiles::new(Some(store.clone()));
        assert!(list.views().is_empty());
        for n in 0..12 {
            list.add(&dir.path().join(format!("r{n}.dgd")));
        }
        list.add(&dir.path().join("r5.dgd"));
        let mut again = RecentFiles::new(Some(store));
        let shown = names(&mut again);
        assert_eq!(shown.len(), MAX_RECENT);
        assert_eq!(shown[..3], ["r5.dgd", "r11.dgd", "r10.dgd"]);
        assert_eq!(shown.iter().filter(|n| *n == "r5.dgd").count(), 1);

        // One taken off, seen by the other list too; then all.
        let id = again.views()[0].id.clone();
        assert_eq!(again.path(&id), Some(dir.path().join("r5.dgd")));
        again.forget(Some(&id));
        assert_eq!(names(&mut list)[0], "r11.dgd");
        assert_eq!(list.path(&id), None);
        list.forget(None);
        assert!(again.views().is_empty());
    }

    #[test]
    fn a_damaged_list_starts_empty_and_works_again() {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().join("recent-files.json");
        for bad in ["not json", r#"{"version":9,"files":[]}"#] {
            std::fs::write(&store, bad).unwrap();
            let mut list = RecentFiles::new(Some(store.clone()));
            assert!(list.views().is_empty());
            list.add(Path::new("/reports/a.dgd"));
            assert_eq!(names(&mut list), ["a.dgd"]);
        }
    }

    #[test]
    fn without_a_store_the_list_lasts_for_the_session() {
        let mut list = RecentFiles::new(None);
        list.add(Path::new("/one/a.dgd"));
        list.add(Path::new("/two/a.dgd"));
        let views = list.views();
        assert_eq!(views.len(), 2);
        assert_ne!(views[0].id, views[1].id);
    }
}
