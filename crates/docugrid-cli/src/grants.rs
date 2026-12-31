//! The folders an agent was given, and what it may do in each.
//!
//! An agent never sees a file dialog. Each command that opens or writes a
//! file names it, and the file must sit inside a folder given on the
//! command line with the right level. Paths are resolved (links followed)
//! before they are checked, so `..` and links can't step outside.

use std::path::{Component, Path, PathBuf};

use docugrid_core::FileKind;

/// What an agent may do inside a folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Open files (documents, data files, pictures, PDFs, scans).
    Read,
    /// Open files, and save documents (`.dgd`).
    Edit,
    /// Open files, and write PDF and Word exports.
    Export,
}

impl Level {
    /// What the level allows, in a few words.
    #[must_use]
    pub fn allows(self) -> &'static str {
        match self {
            Self::Read => "open files",
            Self::Edit => "open files and save documents",
            Self::Export => "open files and write PDF and Word exports",
        }
    }

    /// The command-line flag that gives this level.
    #[must_use]
    pub fn flag(self) -> &'static str {
        match self {
            Self::Read => "--read",
            Self::Edit => "--edit",
            Self::Export => "--export",
        }
    }
}

/// Folders given on the command line.
#[derive(Debug, Clone, Default)]
pub struct Grants {
    dirs: Vec<(PathBuf, Level)>,
}

/// Windows device names, which are not files wherever they appear.
const DEVICES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

fn has_extension(path: &Path, kind: FileKind) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| kind.extensions().iter().any(|k| e.eq_ignore_ascii_case(k)))
}

fn extensions_text(kind: FileKind) -> String {
    kind.extensions()
        .iter()
        .map(|e| format!(".{e}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || "that path".to_owned(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// A resolved path on Windows reads `\\?\C:\...`. A data source takes only
/// `C:\...`, and refuses all that starts with `\\` as a network or device
/// path (`ExternalPath`, which checks each name after this). Network paths
/// (`\\?\UNC\...`) stay as they are, and so are refused there.
fn plain_drive(path: PathBuf) -> PathBuf {
    let plain = path
        .to_str()
        .and_then(|p| p.strip_prefix(r"\\?\"))
        .filter(|p| matches!(p.as_bytes(), [d, b':', b'\\', ..] if d.is_ascii_alphabetic()))
        .map(PathBuf::from);
    plain.unwrap_or(path)
}

impl Grants {
    /// Adds a folder. It must exist.
    ///
    /// # Errors
    /// When the folder can't be found.
    pub fn add(&mut self, dir: &Path, level: Level) -> Result<(), String> {
        let canon = std::fs::canonicalize(dir)
            .map_err(|_| format!("{} {}: folder not found", level.flag(), dir.display()))?;
        if !canon.is_dir() {
            return Err(format!("{} {}: not a folder", level.flag(), dir.display()));
        }
        self.dirs.push((canon, level));
        Ok(())
    }

    /// The folders and what each allows, for telling the agent.
    pub fn folders(&self) -> impl Iterator<Item = (&Path, Level)> {
        self.dirs.iter().map(|(d, l)| (d.as_path(), *l))
    }

    /// Whether no folder was given.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.dirs.is_empty()
    }

    fn inside(&self, path: &Path, levels: &[Level]) -> bool {
        self.dirs
            .iter()
            .any(|(dir, level)| levels.contains(level) && path.starts_with(dir))
    }

    /// Checks a file the agent wants opened, and returns its resolved path.
    ///
    /// # Errors
    /// A message for the agent when the file is missing, of the wrong kind
    /// or outside every given folder.
    pub fn check_open(&self, path: &Path, kind: FileKind) -> Result<PathBuf, String> {
        let name = name_of(path);
        let canon = std::fs::canonicalize(path).map_err(|_| format!("{name}: file not found"))?;
        if !canon.is_file() {
            return Err(format!("{name}: not a file"));
        }
        if !has_extension(&canon, kind) {
            return Err(format!(
                "{name}: this command takes a {} ({})",
                kind.label(),
                extensions_text(kind)
            ));
        }
        if !self.inside(&canon, &[Level::Read, Level::Edit, Level::Export]) {
            return Err(format!(
                "{name} is outside the folders this agent was given (--read, --edit or --export)"
            ));
        }
        Ok(match kind {
            FileKind::Csv | FileKind::Parquet | FileKind::Excel => plain_drive(canon),
            _ => canon,
        })
    }

    /// Checks where the agent wants a file written, and returns the
    /// resolved path. The folder must exist; the file may not.
    ///
    /// # Errors
    /// A message for the agent when the place is not allowed.
    pub fn check_write(&self, path: &Path, kind: FileKind) -> Result<PathBuf, String> {
        let level = match kind {
            FileKind::Document => Level::Edit,
            FileKind::Pdf | FileKind::Docx => Level::Export,
            _ => return Err("agents can't write that kind of file".into()),
        };
        let name = name_of(path);
        let Some(Component::Normal(file)) = path.components().next_back() else {
            return Err(format!("{name}: give a file name"));
        };
        let file_text = file.to_string_lossy();
        let stem = file_text.split('.').next().unwrap_or_default();
        if file_text.contains(':')
            || file_text.ends_with('.')
            || file_text.ends_with(' ')
            || DEVICES.iter().any(|d| stem.eq_ignore_ascii_case(d))
        {
            return Err(format!("{name}: not a usable file name"));
        }
        if !has_extension(path, kind) {
            return Err(format!(
                "{name}: the file name must end in {}",
                extensions_text(kind)
            ));
        }
        let parent = match path.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
            _ => PathBuf::from("."),
        };
        let dir = std::fs::canonicalize(&parent)
            .map_err(|_| format!("{name}: its folder was not found"))?;
        let target = dir.join(file);
        if let Ok(meta) = std::fs::symlink_metadata(&target)
            && !meta.file_type().is_file()
        {
            return Err(format!(
                "{name}: something that is not a plain file is already there"
            ));
        }
        if !self.inside(&target, &[level]) {
            return Err(format!(
                "{name} is outside the folders this agent may write {} to ({})",
                kind.label().to_lowercase(),
                level.flag()
            ));
        }
        Ok(target)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn levels_are_kept_apart() {
        let root = tempfile::tempdir().unwrap();
        let read = root.path().join("in");
        let out = root.path().join("out");
        std::fs::create_dir_all(&read).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(read.join("a.dgd"), b"x").unwrap();
        std::fs::write(root.path().join("b.dgd"), b"x").unwrap();
        let mut g = Grants::default();
        g.add(&read, Level::Read).unwrap();
        g.add(&out, Level::Export).unwrap();

        assert!(
            g.check_open(&read.join("a.dgd"), FileKind::Document)
                .is_ok()
        );
        assert!(g.check_open(&read.join("a.dgd"), FileKind::Pdf).is_err());
        assert!(
            g.check_open(&root.path().join("b.dgd"), FileKind::Document)
                .is_err()
        );
        assert!(
            g.check_open(&read.join("..").join("b.dgd"), FileKind::Document)
                .is_err()
        );
        // Read-only: no saving there.
        assert!(
            g.check_write(&read.join("a.dgd"), FileKind::Document)
                .is_err()
        );
        // Export folder: PDFs yes, documents no.
        assert!(g.check_write(&out.join("r.pdf"), FileKind::Pdf).is_ok());
        assert!(
            g.check_write(&out.join("r.dgd"), FileKind::Document)
                .is_err()
        );
        assert!(g.check_write(&out.join("r.txt"), FileKind::Pdf).is_err());
        assert!(g.check_write(&out.join("NUL.pdf"), FileKind::Pdf).is_err());
        assert!(
            g.check_write(&out.join("x.pdf:evil"), FileKind::Pdf)
                .is_err()
        );
        assert!(
            g.check_write(&out.join("missing").join("r.pdf"), FileKind::Pdf)
                .is_err()
        );
        assert!(
            g.check_write(&out.join("..").join("r.pdf"), FileKind::Pdf)
                .is_err()
        );
        assert!(
            g.check_write(&out.join("k.dgkey"), FileKind::Keyfile)
                .is_err()
        );
    }

    #[test]
    fn only_a_resolved_path_on_a_drive_is_made_plain() {
        for (given, plain) in [
            (r"\\?\C:\Reports\a.csv", r"C:\Reports\a.csv"),
            (r"C:\Reports\a.csv", r"C:\Reports\a.csv"),
            (r"\\?\UNC\server\share\a.csv", r"\\?\UNC\server\share\a.csv"),
            (r"\\server\share\a.csv", r"\\server\share\a.csv"),
            (r"\\.\C:\a.csv", r"\\.\C:\a.csv"),
            ("/reports/a.csv", "/reports/a.csv"),
        ] {
            assert_eq!(plain_drive(given.into()), PathBuf::from(plain));
        }
    }

    #[cfg(unix)]
    #[test]
    fn links_cant_step_outside() {
        let root = tempfile::tempdir().unwrap();
        let given = root.path().join("given");
        let secret = root.path().join("secret");
        std::fs::create_dir_all(&given).unwrap();
        std::fs::create_dir_all(&secret).unwrap();
        std::fs::write(secret.join("s.dgd"), b"x").unwrap();
        std::os::unix::fs::symlink(secret.join("s.dgd"), given.join("link.dgd")).unwrap();
        std::os::unix::fs::symlink(&secret, given.join("dir")).unwrap();
        let mut g = Grants::default();
        g.add(&given, Level::Edit).unwrap();
        assert!(
            g.check_open(&given.join("link.dgd"), FileKind::Document)
                .is_err()
        );
        assert!(
            g.check_write(&given.join("link.dgd"), FileKind::Document)
                .is_err()
        );
        assert!(
            g.check_write(&given.join("dir").join("new.dgd"), FileKind::Document)
                .is_err()
        );
        assert!(
            g.check_write(&given.join("new.dgd"), FileKind::Document)
                .is_ok()
        );
    }
}
