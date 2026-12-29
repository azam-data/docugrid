//! Keeping work safe (Phase WP): autosave, and a recovery copy of the
//! unsaved changes, offered back after a crash.
//!
//! The UI sends `keep_safe` every few minutes, when nobody is typing. With
//! autosave on, a report that has a file is saved to it; any other gets a
//! recovery copy in the app's own data folder. A protected report's copy is
//! encrypted with the report's own key ([`dgd_vault::RecoveryStore`]).
//!
//! A copy goes away when its report is saved, or closed by someone who said
//! the changes may go ([`Draft`] is dropped). One whose DocuGrid stopped any
//! other way stays, and the next DocuGrid lists it: a running one holds its
//! copies ([`dgd_vault::DraftHold`]), so another window's are not listed.

use std::path::{Path, PathBuf};

use dgd_vault::{ContainerKind, DraftHold, DraftId, Protection, RecoveryStore, VaultLimits};
use serde::{Deserialize, Serialize};

use super::{OpenDoc, OpenedFrom, Result, Session};
use crate::host::Host;
use crate::ipc::{KeptHow, RecoveryView, Response};
use crate::util::{file_name, millis, now_ms, read_json, write_json};

const MAX_NOTE_BYTES: usize = 256 * 1024;
const NOTE_VERSION: u32 = 1;
const IN_USE: &str = "Another DocuGrid window has that report open.";

/// What the open report has that its file, or its recovery copy, hasn't.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Changes {
    unsaved: bool,
    uncopied: bool,
    /// How often it was changed.
    count: u64,
}

impl Changes {
    /// The report was changed.
    pub(super) fn mark(&mut self) {
        self.unsaved = true;
        self.uncopied = true;
        self.count += 1;
    }

    #[cfg(debug_assertions)]
    pub(super) fn count(self) -> u64 {
        self.count
    }

    pub(super) fn unsaved(self) -> bool {
        self.unsaved
    }
}

/// A file's time and size: tells whether someone else wrote it since.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Stamp {
    modified: u64,
    len: u64,
}

impl Stamp {
    /// `None` when the file can't be looked at.
    pub(super) fn of(path: &Path) -> Option<Self> {
        let meta = std::fs::metadata(path).ok()?;
        Some(Self {
            modified: millis(meta.modified().ok()?),
            len: meta.len(),
        })
    }
}

/// What is kept beside a recovery copy, in the clear: nothing of a
/// protected report but its file's name and place, which the list of recent
/// reports has too.
#[derive(Debug, Serialize, Deserialize)]
struct Note {
    version: u32,
    /// The name to show: the file's, or an unsaved report's title.
    name: String,
    /// The report's own file, and how it was when the copy's report was
    /// opened or last saved.
    path: Option<String>,
    file: Option<Stamp>,
    /// When the copy was made (milliseconds since 1970, UTC).
    at: u64,
}

impl Note {
    fn place(dir: &Path, id: &DraftId) -> PathBuf {
        dir.join(format!("{}.json", id.as_str()))
    }

    fn read(dir: &Path, id: &DraftId) -> Option<Self> {
        read_json::<Self>(&Self::place(dir, id), MAX_NOTE_BYTES)
            .filter(|n| n.version == NOTE_VERSION)
    }
}

/// The open report's recovery copy. Dropping it deletes the copy.
#[derive(Debug)]
pub(super) struct Draft {
    store: RecoveryStore,
    id: DraftId,
    /// Let go before the files are deleted.
    hold: Option<DraftHold>,
}

impl Draft {
    /// A place for a new copy.
    fn new(dir: &Path) -> Result<Self> {
        let store = RecoveryStore::open(dir).map_err(|e| e.to_string())?;
        let id = DraftId::generate().map_err(|e| e.to_string())?;
        Self::take(store, id)
    }

    /// Holds the copy `id` for this session.
    fn take(store: RecoveryStore, id: DraftId) -> Result<Self> {
        let hold = store.hold(&id).map_err(|e| e.to_string())?.ok_or(IN_USE)?;
        Ok(Self {
            store,
            id,
            hold: Some(hold),
        })
    }
}

impl Drop for Draft {
    fn drop(&mut self) {
        self.hold = None;
        let _ = std::fs::remove_file(Note::place(self.store.dir(), &self.id));
        let _ = self.store.discard(&self.id);
    }
}

impl OpenDoc {
    /// The open report is what its file at `path` holds.
    pub(super) fn now_saved(&mut self, path: PathBuf) {
        self.stamp = Stamp::of(&path);
        self.path = Some(path);
        self.changes = Changes::default();
        self.documents_saved();
        self.old_master = None;
        self.recovered = false;
        self.draft = None;
    }

    /// Whether autosave may write the report's file: not one that somebody
    /// else changed, nor that of a report brought back after a crash, until
    /// the user has looked at it and saved it.
    fn may_autosave(&self) -> std::result::Result<Option<PathBuf>, &'static str> {
        let Some(path) = self.path.clone().filter(|_| !self.recovered) else {
            return Ok(None);
        };
        match Stamp::of(&path) {
            Some(now) if Some(now) == self.stamp => Ok(Some(path)),
            Some(_) => Err(
                "Autosave stopped: the file was changed by something else. Use Save to replace it, or Save As to keep both.",
            ),
            None => Err(
                "Autosave can't reach the report's file. Use Save As to save it somewhere else.",
            ),
        }
    }
}

impl<H: Host> Session<H> {
    /// Saves the open report's changes by itself, or copies them to safety.
    pub(super) fn keep_safe(&mut self) -> Result<Response> {
        if !self.doc.changes.unsaved {
            return Ok(self.kept(KeptHow::Nothing, None));
        }
        let mut problem = None;
        if self.writing.settings().autosave {
            match self.doc.may_autosave() {
                Ok(Some(path)) => match self.write_file(path) {
                    Ok(()) => return Ok(self.kept(KeptHow::Saved, None)),
                    Err(e) => problem = Some(format!("Autosave could not save the report: {e}")),
                },
                Ok(None) => {}
                Err(why) => problem = Some(why.to_owned()),
            }
        }
        let copied = self.doc.changes.uncopied && self.copy_to_safety()?;
        let how = if copied {
            KeptHow::Copied
        } else {
            KeptHow::Nothing
        };
        Ok(self.kept(how, problem))
    }

    fn kept(&mut self, how: KeptHow, problem: Option<String>) -> Response {
        Response::KeptSafe {
            how,
            problem,
            state: self.state(),
        }
    }

    /// Writes the recovery copy. False when this session keeps none.
    fn copy_to_safety(&mut self) -> Result<bool> {
        let Some(dir) = self.config.recovery_dir.clone() else {
            return Ok(false);
        };
        self.write_parts()?;
        let doc = &mut self.doc;
        let draft = match &mut doc.draft {
            Some(draft) => draft,
            none => none.insert(Draft::new(&dir)?),
        };
        // Protection just turned off holds until the user saves without it.
        let master = doc.master.as_ref().or(doc.old_master.as_ref());
        let name = match &doc.path {
            Some(path) => file_name(path),
            None if master.is_some() => "A protected report".into(),
            None => doc.package.document().title.clone(),
        };
        let note = Note {
            version: NOTE_VERSION,
            name,
            path: doc
                .path
                .as_ref()
                .and_then(|p| p.to_str())
                .map(str::to_owned),
            file: doc.stamp,
            at: now_ms(),
        };
        let protection = master.map_or(Protection::None, Protection::Encrypted);
        draft
            .store
            .save(&draft.id, &doc.package, protection)
            .map_err(|e| format!("The recovery copy could not be made: {e}"))?;
        write_json(&Note::place(&dir, &draft.id), &note).map_err(|e| e.to_string())?;
        doc.changes.uncopied = false;
        Ok(true)
    }

    /// The copies left behind by a DocuGrid that stopped, newest first.
    pub(super) fn recovery_copies(&self) -> Response {
        let mut copies = Vec::new();
        if let Some(dir) = self.config.recovery_dir.as_deref().filter(|d| d.is_dir())
            && let Ok(store) = RecoveryStore::open(dir)
            && let Ok(found) = store.list()
        {
            for info in found.into_iter().filter(|i| !store.is_held(&i.id)) {
                let note = Note::read(dir, &info.id);
                copies.push(RecoveryView {
                    id: info.id.as_str().to_owned(),
                    at: note
                        .as_ref()
                        .map(|n| n.at)
                        .or(info.modified.map(millis))
                        .unwrap_or(0),
                    name: note.map_or_else(|| "A report".into(), |n| n.name),
                    protected: info.kind == ContainerKind::EncryptedRecovery,
                });
            }
        }
        copies.sort_by_key(|c| std::cmp::Reverse(c.at));
        Response::RecoveryCopies { copies }
    }

    /// The store and the copy `id` in it, if no running DocuGrid holds it.
    fn left_behind(&self, id: &str) -> Result<(RecoveryStore, DraftId)> {
        const GONE: &str = "That copy is not there any more.";
        let dir = self.config.recovery_dir.as_deref().ok_or(GONE)?;
        let id = DraftId::parse(id).ok_or(GONE)?;
        let store = RecoveryStore::open(dir).map_err(|e| e.to_string())?;
        if !store.has(&id) {
            return Err(GONE.into());
        }
        if store.is_held(&id) {
            return Err(IN_USE.into());
        }
        Ok((store, id))
    }

    /// Opens a copy as the report it is of, with unsaved changes. A
    /// protected one asks for its passphrase first (`unlock`).
    pub(super) fn recover(&mut self, id: &str) -> Result<Response> {
        let (store, draft) = self.left_behind(id)?;
        let bytes = store
            .load(&draft, VaultLimits::default().max_container)
            .map_err(|e| e.to_string())?;
        self.open_bytes(bytes, OpenedFrom::Recovery(id.to_owned()))
    }

    /// Makes `doc`, read from the copy `id`, the report the copy is of. The
    /// copy stays, as this report's own, until a save.
    pub(super) fn take_over(&self, doc: &mut OpenDoc, id: &str) -> Result<()> {
        let (store, id) = self.left_behind(id)?;
        let draft = Draft::take(store, id)?;
        if let Some(note) = Note::read(draft.store.dir(), &draft.id) {
            let path = note.path.map(PathBuf::from);
            // Save goes to the report's own file only while that is as the
            // copy's report knew it; else it asks where.
            doc.stamp = path.as_deref().and_then(Stamp::of);
            doc.path = path.filter(|_| doc.stamp.is_some() && doc.stamp == note.file);
        }
        doc.changes.unsaved = true;
        doc.recovered = true;
        doc.draft = Some(draft);
        Ok(())
    }

    /// Deletes a copy the user doesn't want.
    pub(super) fn drop_recovery(&mut self, id: &str) -> Result<Response> {
        let (store, id) = self.left_behind(id)?;
        drop(Draft::take(store, id)?);
        Ok(self.recovery_copies())
    }

    /// The window is closing, and the user said that unsaved changes may
    /// go: so does their copy.
    pub fn closing(&mut self) {
        self.doc.draft = None;
    }
}
