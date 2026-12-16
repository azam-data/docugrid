//! Data sources and the paths of linked files.
//!
//! A linked file's path is stored in `data_queries.json`, so it is attacker
//! controlled. [`ExternalPath`] accepts only plain local absolute paths to a
//! file with the expected extension. Refused, among others:
//!
//! * network paths (`\\server\share\...`, `//server/...`): opening one makes
//!   Windows send the user's NTLM credentials to that server;
//! * device and namespace paths (`\\?\`, `\\.\`, `CON`, `NUL`, `COM1`, ...);
//! * NTFS alternate data streams (`report.csv:hidden`);
//! * relative paths and `..` components;
//! * URLs (`http:`, `file:`, `s3:`), which DuckDB extensions could fetch.
//!
//! A valid path is still only a *request*: it is never read until the user
//! approves it through the [`crate::TrustGate`].

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::PipelineError;
use crate::names::Id;

/// Longest linked path, in characters.
pub const MAX_PATH_CHARS: usize = 1024;

/// A data source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// Source ID (registered in DuckDB as `src_<id>`).
    pub id: Id,
    /// Name shown to the user (file name or a label), 1..=200 characters.
    pub display_name: String,
    /// What the source is.
    pub kind: SourceKind,
}

/// Field delimiters for CSV and pasted text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Delimiter {
    /// Detect from the data.
    Auto,
    /// `,`
    Comma,
    /// `;`
    Semicolon,
    /// Tab.
    Tab,
    /// `|`
    Pipe,
}

impl Delimiter {
    /// The delimiter character, if fixed.
    #[must_use]
    pub fn char(self) -> Option<char> {
        match self {
            Delimiter::Auto => None,
            Delimiter::Comma => Some(','),
            Delimiter::Semicolon => Some(';'),
            Delimiter::Tab => Some('\t'),
            Delimiter::Pipe => Some('|'),
        }
    }
}

/// Source kinds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum SourceKind {
    /// A linked CSV file (needs Trust Gate approval before every session's first read).
    Csv {
        /// Absolute local path.
        path: ExternalPath,
        /// Delimiter.
        #[serde(default = "auto")]
        delimiter: Delimiter,
        /// First row holds column names (`None` = detect).
        #[serde(default)]
        header: Option<bool>,
    },
    /// A linked Parquet file.
    Parquet {
        /// Absolute local path.
        path: ExternalPath,
    },
    /// A linked Excel workbook (read by `calamine` inside the sandbox).
    Excel {
        /// Absolute local path.
        path: ExternalPath,
        /// Sheet name (first sheet when omitted).
        #[serde(default)]
        sheet: Option<String>,
        /// First row holds column names (default true).
        #[serde(default = "yes")]
        header: bool,
    },
    /// Data pasted from the clipboard; held in the document, not on disk.
    Clipboard,
    /// A Calc table's calculated values, read from the workbook when the
    /// data engine starts or the table changes.
    CalcTable {
        /// Calc table name.
        table: String,
    },
    /// An embedded Parquet snapshot (`snapshots/<name>.parquet`).
    Snapshot {
        /// Snapshot name inside the package.
        name: String,
    },
    /// A saved SQL view (part 4b-6b-2): one read-only query over other Data
    /// views, by their SQL names. It is checked again every time it runs,
    /// and a file from someone else runs it only once Human allows it in
    /// the Trust Banner.
    SqlView {
        /// The query (`SELECT`, `WITH` or `VALUES`), as DocuGrid's checker
        /// printed it.
        sql: String,
    },
}

fn auto() -> Delimiter {
    Delimiter::Auto
}

fn yes() -> bool {
    true
}

impl Source {
    /// Field-level checks beyond the type system.
    pub fn validate(&self) -> Result<(), PipelineError> {
        let n = self.display_name.chars().count();
        if n == 0 || n > 200 || self.display_name.chars().any(char::is_control) {
            return Err(PipelineError::Value(
                "display names are 1 to 200 characters without control characters".into(),
            ));
        }
        match &self.kind {
            SourceKind::Csv { path, .. } => path.check_extension(&["csv", "tsv", "txt"]),
            SourceKind::Parquet { path } => path.check_extension(&["parquet"]),
            SourceKind::Excel { path, sheet, .. } => {
                if let Some(s) = sheet
                    && (s.is_empty() || s.chars().count() > 31 || s.chars().any(char::is_control))
                {
                    return Err(PipelineError::Value("invalid sheet name".into()));
                }
                path.check_extension(&["xlsx", "xlsm", "xlsb", "xls", "ods"])
            }
            SourceKind::Clipboard => Ok(()),
            SourceKind::CalcTable { table } => {
                let ok = !table.is_empty()
                    && table.len() <= 64
                    && table
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    && !table.as_bytes()[0].is_ascii_digit();
                if ok {
                    Ok(())
                } else {
                    Err(PipelineError::Value("invalid Calc table name".into()))
                }
            }
            SourceKind::Snapshot { name } => {
                let ok = !name.is_empty()
                    && name.len() <= 64
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
                if ok {
                    Ok(())
                } else {
                    Err(PipelineError::Value("invalid snapshot name".into()))
                }
            }
            SourceKind::SqlView { sql } => {
                if sql.trim().is_empty()
                    || sql.len() > crate::sql::MAX_SQL_BYTES
                    || sql.contains('\0')
                {
                    Err(PipelineError::Value("invalid SQL view".into()))
                } else {
                    Ok(())
                }
            }
        }
    }

    /// The query of a saved SQL view.
    #[must_use]
    pub fn view_sql(&self) -> Option<&str> {
        match &self.kind {
            SourceKind::SqlView { sql } => Some(sql),
            _ => None,
        }
    }

    /// The same source reading `path` instead of its own linked file (the
    /// data worker's private copy). Sources without a file are unchanged.
    #[must_use]
    pub fn with_external_path(&self, path: ExternalPath) -> Self {
        let mut s = self.clone();
        match &mut s.kind {
            SourceKind::Csv { path: p, .. }
            | SourceKind::Parquet { path: p }
            | SourceKind::Excel { path: p, .. } => *p = path,
            SourceKind::Clipboard
            | SourceKind::CalcTable { .. }
            | SourceKind::Snapshot { .. }
            | SourceKind::SqlView { .. } => {}
        }
        s
    }

    /// The linked file, if this source reads one from disk.
    #[must_use]
    pub fn external_path(&self) -> Option<&ExternalPath> {
        match &self.kind {
            SourceKind::Csv { path, .. }
            | SourceKind::Parquet { path }
            | SourceKind::Excel { path, .. } => Some(path),
            SourceKind::Clipboard
            | SourceKind::CalcTable { .. }
            | SourceKind::Snapshot { .. }
            | SourceKind::SqlView { .. } => None,
        }
    }
}

/// A validated absolute local file path (see the module notes).
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ExternalPath(String);

const WINDOWS_DEVICE_NAMES: &[&str] = &[
    "con", "prn", "aux", "nul", "conin$", "conout$", "com0", "com1", "com2", "com3", "com4",
    "com5", "com6", "com7", "com8", "com9", "lpt0", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6",
    "lpt7", "lpt8", "lpt9", "com¹", "com²", "com³", "lpt¹", "lpt²", "lpt³",
];

impl ExternalPath {
    /// Validates a path. Windows form `C:\dir\file.csv`; on other platforms
    /// (development only) `/dir/file.csv` is also accepted.
    pub fn new(s: &str) -> Result<Self, PipelineError> {
        if s.is_empty() || s.chars().count() > MAX_PATH_CHARS {
            return Err(PipelineError::Path("paths are 1 to 1024 characters"));
        }
        if s.chars().any(|c| c.is_control()) {
            return Err(PipelineError::Path("control characters"));
        }
        if s.contains('\'') {
            // DuckDB would accept a doubled quote, but no real file the Trust
            // Gate shows to a non-technical user needs one; refuse rather than
            // depend on escaping.
            return Err(PipelineError::Path(
                "single quotes are not supported in paths",
            ));
        }
        let lower = s.to_ascii_lowercase();
        if lower.contains("://") || lower.starts_with("file:") {
            return Err(PipelineError::Path("URLs are not files"));
        }
        let (body, sep) = if let Some(rest) = windows_drive(s) {
            (rest, '\\')
        } else if cfg!(not(windows)) && s.starts_with('/') && !s.starts_with("//") {
            (&s[1..], '/')
        } else if s.starts_with("\\\\") || s.starts_with("//") {
            return Err(PipelineError::Path(
                "network and device paths are not allowed; copy the file to this PC",
            ));
        } else {
            return Err(PipelineError::Path(
                "paths must be absolute, like C:\\Data\\file.csv",
            ));
        };
        if sep == '\\' && body.contains('/') {
            return Err(PipelineError::Path("use \\ as the folder separator"));
        }
        if body.contains(':') {
            return Err(PipelineError::Path(
                "':' is only allowed after the drive letter",
            ));
        }
        let parts: Vec<&str> = body.split(sep).collect();
        for (i, part) in parts.iter().enumerate() {
            if part.is_empty() {
                return Err(PipelineError::Path("empty folder name"));
            }
            if *part == "." || *part == ".." {
                return Err(PipelineError::Path("'.' and '..' are not allowed"));
            }
            if sep == '\\' {
                if part.ends_with(' ') || part.ends_with('.') {
                    return Err(PipelineError::Path("names cannot end with a space or dot"));
                }
                if part.chars().any(|c| "<>\"|?*".contains(c)) {
                    return Err(PipelineError::Path(
                        "characters not allowed in Windows names",
                    ));
                }
                let stem = part
                    .split('.')
                    .next()
                    .unwrap_or("")
                    .trim_end()
                    .to_lowercase();
                if WINDOWS_DEVICE_NAMES.contains(&stem.as_str()) {
                    return Err(PipelineError::Path("device names are not files"));
                }
            }
            if i + 1 == parts.len() && !part.contains('.') {
                return Err(PipelineError::Path("the file needs an extension"));
            }
        }
        Ok(Self(s.to_owned()))
    }

    /// The path text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The file name (what the Trust Banner shows).
    #[must_use]
    pub fn file_name(&self) -> &str {
        self.0.rsplit(['\\', '/']).next().unwrap_or(&self.0)
    }

    /// Lower-case extension.
    #[must_use]
    pub fn extension(&self) -> String {
        self.file_name()
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default()
    }

    fn check_extension(&self, allowed: &[&str]) -> Result<(), PipelineError> {
        if allowed.contains(&self.extension().as_str()) {
            Ok(())
        } else {
            Err(PipelineError::Path(
                "the file type does not match the source kind",
            ))
        }
    }
}

/// `C:\rest` → `Some("rest")`.
fn windows_drive(s: &str) -> Option<&str> {
    let b = s.as_bytes();
    (b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\').then(|| &s[3..])
}

impl std::fmt::Debug for ExternalPath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.0, f)
    }
}

impl Serialize for ExternalPath {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for ExternalPath {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Self::new(&s).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn accepts_plain_local_paths() {
        for ok in [
            r"C:\Data\loans.csv",
            r"D:\Treasury\ALM 2026\মোট.parquet",
            r"c:\a\b.xlsx",
        ] {
            assert!(ExternalPath::new(ok).is_ok(), "{ok} refused");
        }
        #[cfg(not(windows))]
        assert!(ExternalPath::new("/tmp/x/data.csv").is_ok());
    }

    #[test]
    fn refuses_dangerous_paths() {
        for bad in [
            r"\\evil.example\share\x.csv",
            r"\\?\C:\x.csv",
            r"\\.\pipe\x.csv",
            "//evil/share/x.csv",
            r"C:\Data\..\Windows\x.csv",
            r"C:\Data\.\x.csv",
            r"C:\Data\x.csv:secret",
            r"C:\Data\x.csv::$DATA",
            r"C:\Data\CON.csv",
            r"C:\Data\nul.csv",
            r"C:\Data\x.csv.",
            r"C:\Data/x.csv",
            r"C:Data\x.csv",
            r"Data\x.csv",
            "x.csv",
            "https://evil.example/x.csv",
            "file:///C:/x.csv",
            "s3://bucket/x.parquet",
            r"C:\Data\x'; ATTACH 'y.csv",
            "C:\\Data\\a\0.csv",
            r"C:\Data\noext",
            r"C:\Data\a?.csv",
        ] {
            assert!(ExternalPath::new(bad).is_err(), "{bad:?} accepted");
        }
    }

    #[test]
    fn extension_must_match_kind() {
        let src = Source {
            id: Id::new("a").unwrap(),
            display_name: "a".into(),
            kind: SourceKind::Parquet {
                path: ExternalPath::new(r"C:\x\a.csv").unwrap(),
            },
        };
        assert!(src.validate().is_err());
    }
}
