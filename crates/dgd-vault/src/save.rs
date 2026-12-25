//! Writing to disk: atomic saves and the auto-recovery draft store.
//!
//! Nothing here writes plaintext for a protected document. A protected
//! document is serialised and encrypted in memory, and only the ciphertext
//! reaches the disk. Saves never use the system temp directory: the temporary
//! file sits next to the target (same volume, so the final rename is
//! atomic) and holds the same ciphertext that the final file will.

use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::{ContainerKind, Package, Protection, VaultError};

fn random_hex<const N: usize>() -> io::Result<String> {
    let mut raw = [0u8; N];
    getrandom::fill(&mut raw).map_err(|_| io::Error::other("system random generator failed"))?;
    Ok(raw.iter().map(|b| format!("{b:02x}")).collect())
}

/// Writes `bytes` to `path` atomically: a temporary file in the same folder
/// is written, flushed to disk and renamed over the target, so a crash or
/// power cut leaves either the old file or the new one, never half of each.
/// The temporary file is removed if anything fails.
///
/// # Errors
/// Any I/O error.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no file name"))?;
    let tmp = dir.join(format!(
        ".{}.{}.tmp",
        name.to_string_lossy(),
        random_hex::<8>()?
    ));
    let result = (|| {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut f = options.open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)?;
        #[cfg(unix)]
        {
            // Make the rename itself durable.
            fs::File::open(dir)?.sync_all()?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Saves a package as a document at `path` (atomically).
///
/// # Errors
/// [`VaultError`] from serialisation, encryption or the file system.
pub fn save(path: &Path, package: &Package, protection: Protection<'_>) -> Result<(), VaultError> {
    let bytes = package.to_bytes(protection)?;
    write_atomic(path, &bytes)?;
    Ok(())
}

/// Reads a whole file, refusing anything over `max` bytes before reading.
///
/// # Errors
/// I/O errors, or [`VaultError::Limit`].
pub fn read_limited(path: &Path, max: usize) -> Result<Vec<u8>, VaultError> {
    let f = fs::File::open(path)?;
    let len = f.metadata()?.len();
    if len > max as u64 {
        return Err(VaultError::Limit("file larger than allowed"));
    }
    let mut out = Vec::with_capacity(usize::try_from(len).unwrap_or(0));
    f.take(max as u64 + 1).read_to_end(&mut out)?;
    if out.len() > max {
        return Err(VaultError::Limit("file larger than allowed"));
    }
    Ok(out)
}

/// Identifies one open document's draft: 128 random bits as hex.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DraftId(String);

impl DraftId {
    /// A fresh random ID.
    ///
    /// # Errors
    /// If the system random generator fails.
    pub fn generate() -> io::Result<Self> {
        Ok(Self(random_hex::<16>()?))
    }

    /// Parses an ID (32 lowercase hex digits).
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        (s.len() == 32
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
        .then(|| Self(s.to_owned()))
    }

    /// The ID as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One draft found in the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftInfo {
    pub id: DraftId,
    pub path: PathBuf,
    /// [`ContainerKind::EncryptedRecovery`] or [`ContainerKind::Plain`].
    pub kind: ContainerKind,
    pub modified: Option<SystemTime>,
}

/// File extension of auto-recovery drafts.
pub const DRAFT_EXTENSION: &str = "dgdraft";

/// Auto-recovery drafts, one file per open document, in a folder the app
/// owns (on Windows, under `%LOCALAPPDATA%`).
///
/// A protected document's drafts are `DGRC` containers encrypted under keys
/// derived from the document's master key with the separate `K_tmp` label,
/// so they need the same passphrase (and keyfile) to recover, and can't be
/// renamed into a document. An unprotected document's drafts are plain,
/// like the document itself.
#[derive(Debug, Clone)]
pub struct RecoveryStore {
    dir: PathBuf,
}

/// Held by the running program a draft belongs to. The system lets go of it
/// when the program ends in any way, so a draft nobody holds was left
/// behind.
#[derive(Debug)]
pub struct DraftHold {
    _file: fs::File,
}

impl RecoveryStore {
    /// Opens (creating if needed) the draft folder.
    ///
    /// # Errors
    /// I/O errors.
    pub fn open(dir: impl Into<PathBuf>) -> io::Result<Self> {
        let dir = dir.into();
        fs::create_dir_all(&dir)?;
        Ok(Self { dir })
    }

    fn path(&self, id: &DraftId) -> PathBuf {
        self.dir.join(format!("{}.{DRAFT_EXTENSION}", id.as_str()))
    }

    /// The draft folder.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn hold_path(&self, id: &DraftId) -> PathBuf {
        self.dir.join(format!("{}.lock", id.as_str()))
    }

    /// Whether there is a draft `id`.
    #[must_use]
    pub fn has(&self, id: &DraftId) -> bool {
        self.path(id).is_file()
    }

    /// Holds a draft, there already or to come, for this program. `None`
    /// when it is held already.
    ///
    /// # Errors
    /// I/O errors.
    pub fn hold(&self, id: &DraftId) -> io::Result<Option<DraftHold>> {
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.hold_path(id))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(DraftHold { _file: file })),
            Err(fs::TryLockError::WouldBlock) => Ok(None),
            Err(fs::TryLockError::Error(e)) => Err(e),
        }
    }

    /// Whether a running program holds the draft.
    #[must_use]
    pub fn is_held(&self, id: &DraftId) -> bool {
        fs::File::open(self.hold_path(id))
            .is_ok_and(|f| matches!(f.try_lock_shared(), Err(fs::TryLockError::WouldBlock)))
    }

    /// Writes (or replaces) a draft atomically.
    ///
    /// # Errors
    /// [`VaultError`] from serialisation, encryption or the file system.
    pub fn save(
        &self,
        id: &DraftId,
        package: &Package,
        protection: Protection<'_>,
    ) -> Result<PathBuf, VaultError> {
        let bytes = package.to_recovery_bytes(protection)?;
        let path = self.path(id);
        write_atomic(&path, &bytes)?;
        Ok(path)
    }

    /// Reads a draft's bytes (open them with [`crate::open`] and
    /// [`crate::Expect::Recovery`]).
    ///
    /// # Errors
    /// I/O errors or [`VaultError::Limit`].
    pub fn load(&self, id: &DraftId, max: usize) -> Result<Vec<u8>, VaultError> {
        read_limited(&self.path(id), max)
    }

    /// Lists drafts left behind (for example after a crash). Files that are
    /// not drafts are ignored.
    ///
    /// # Errors
    /// I/O errors reading the folder.
    pub fn list(&self) -> io::Result<Vec<DraftInfo>> {
        let mut out = Vec::new();
        for entry in fs::read_dir(&self.dir)? {
            let entry = entry?;
            let path = entry.path();
            let Some(id) = path
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.strip_suffix(&format!(".{DRAFT_EXTENSION}")))
                .and_then(DraftId::parse)
            else {
                continue;
            };
            let mut magic = [0u8; 8];
            let Ok(mut f) = fs::File::open(&path) else {
                continue;
            };
            if f.read_exact(&mut magic).is_err() {
                continue;
            }
            if let Ok(kind @ (ContainerKind::Plain | ContainerKind::EncryptedRecovery)) =
                ContainerKind::detect(&magic)
            {
                out.push(DraftInfo {
                    id,
                    path,
                    kind,
                    modified: f.metadata().and_then(|m| m.modified()).ok(),
                });
            }
        }
        out.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(out)
    }

    /// Deletes a draft (after a normal save or when the user discards it).
    /// Let go of its [`DraftHold`] first.
    ///
    /// # Errors
    /// I/O errors other than the draft already being gone.
    pub fn discard(&self, id: &DraftId) -> io::Result<()> {
        for path in [self.path(id), self.hold_path(id)] {
            match fs::remove_file(path) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        Ok(())
    }
}
