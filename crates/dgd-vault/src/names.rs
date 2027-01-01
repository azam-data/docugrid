//! The package allow-list (blueprint §7).
//!
//! Entry names are matched exactly against a short list. There is no path
//! normalisation, so there is nothing for `../`, `C:\`, `\\server`, device
//! names (`CON`, `NUL`), trailing dots or spaces, alternate data streams
//! (`a:b`), Unicode look-alikes or case tricks to exploit: anything that is
//! not spelled exactly as below is refused before its data is read.

use docugrid_ast::DocumentId;

/// What a package entry holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PartKind {
    /// `manifest.json` (required).
    Manifest,
    /// `document.json`: the Canonical AST of a file with one document.
    Document,
    /// `documents.json`: the list of a file's documents, in place of
    /// `document.json` (Phase MD).
    DocumentList,
    /// `documents/<id>.json`: the Canonical AST of one on that list.
    ListedDocument,
    /// `theme.json`.
    Theme,
    /// `data_queries.json`.
    DataQueries,
    /// `charts.json`: chart specifications, keyed by chart id.
    Charts,
    /// `setting_rows.json`: each document's own rows of the Data views that read
    /// its settings (Phase MD).
    SettingRows,
    /// `agent_log.json`: what agents did to the file through the `dgd`
    /// command-line tool (part 6-3).
    AgentLog,
    /// `sql_history.json`: the statements run in the SQL editor (Phase 13).
    SqlHistory,
    /// `bibliography.bib`.
    Bibliography,
    /// `model.xlsx`: the IronCalc spreadsheet model.
    Model,
    /// `assets/<blake3>.<svg|png|jpg>`: content-addressed images.
    Asset,
    /// `snapshots/<name>.parquet`: embedded data snapshots.
    Snapshot,
    /// `fonts/<blake3>.<woff2|ttf|otf|ttc>`: content-addressed font files the
    /// document uses, kept only where the font's licence allows it. WOFF2
    /// since Phase 17; the others are in older files.
    Font,
    /// `versions.json`: the list of the report's earlier versions.
    VersionList,
    /// `versions/<time>.zip`: one of them, a small package of its own
    /// ([`crate::Package::to_version`]).
    Version,
}

impl PartKind {
    /// Whether the part is stored compressed. Already-compressed formats
    /// are stored as-is.
    #[must_use]
    pub fn deflate(self, name: &str) -> bool {
        match self {
            Self::Model | Self::Snapshot | Self::Version => false,
            Self::Asset => name.ends_with(".svg"),
            Self::Font => !name.ends_with(".woff2"),
            _ => true,
        }
    }

    /// Whether the part is JSON that must at least be well-formed.
    #[must_use]
    pub fn is_json(self) -> bool {
        matches!(
            self,
            Self::Manifest
                | Self::Document
                | Self::DocumentList
                | Self::ListedDocument
                | Self::Theme
                | Self::DataQueries
                | Self::Charts
                | Self::SettingRows
                | Self::AgentLog
                | Self::SqlHistory
                | Self::VersionList
        )
    }
}

/// Longest snapshot name (without `snapshots/` and `.parquet`).
pub const MAX_SNAPSHOT_NAME: usize = 64;

/// Classifies an entry name, or `None` if it is not allowed.
#[must_use]
pub fn classify(name: &str) -> Option<PartKind> {
    match name {
        "manifest.json" => return Some(PartKind::Manifest),
        "document.json" => return Some(PartKind::Document),
        "documents.json" => return Some(PartKind::DocumentList),
        "theme.json" => return Some(PartKind::Theme),
        "data_queries.json" => return Some(PartKind::DataQueries),
        "charts.json" => return Some(PartKind::Charts),
        "setting_rows.json" => return Some(PartKind::SettingRows),
        "agent_log.json" => return Some(PartKind::AgentLog),
        "sql_history.json" => return Some(PartKind::SqlHistory),
        "versions.json" => return Some(PartKind::VersionList),
        "bibliography.bib" => return Some(PartKind::Bibliography),
        "model.xlsx" => return Some(PartKind::Model),
        _ => {}
    }
    if let Some(rest) = name.strip_prefix("documents/") {
        let id = rest.strip_suffix(".json")?;
        return DocumentId::new(id)
            .is_ok()
            .then_some(PartKind::ListedDocument);
    }
    if let Some(rest) = name.strip_prefix("assets/") {
        let (hash, ext) = rest.split_once('.')?;
        let ok = hash.len() == 64
            && hash
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            && matches!(ext, "svg" | "png" | "jpg");
        return ok.then_some(PartKind::Asset);
    }
    if let Some(rest) = name.strip_prefix("fonts/") {
        let (hash, ext) = rest.split_once('.')?;
        let ok = hash.len() == 64
            && hash
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            && matches!(ext, "woff2" | "ttf" | "otf" | "ttc");
        return ok.then_some(PartKind::Font);
    }
    if let Some(rest) = name.strip_prefix("snapshots/") {
        let stem = rest.strip_suffix(".parquet")?;
        let ok = !stem.is_empty()
            && stem.len() <= MAX_SNAPSHOT_NAME
            && stem
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
        return ok.then_some(PartKind::Snapshot);
    }
    if let Some(rest) = name.strip_prefix("versions/") {
        let stem = rest.strip_suffix(".zip")?;
        let ok = (1..=16).contains(&stem.len()) && stem.bytes().all(|b| b.is_ascii_digit());
        return ok.then_some(PartKind::Version);
    }
    None
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn only_exact_names_pass() {
        let hash = "a".repeat(64);
        for good in [
            "manifest.json".to_owned(),
            "document.json".to_owned(),
            "documents.json".to_owned(),
            "documents/main.json".to_owned(),
            "documents/d0123456789abcdef01234567.json".to_owned(),
            "model.xlsx".to_owned(),
            "charts.json".to_owned(),
            "agent_log.json".to_owned(),
            "sql_history.json".to_owned(),
            format!("assets/{hash}.png"),
            format!("fonts/{hash}.ttf"),
            format!("fonts/{hash}.ttc"),
            format!("fonts/{hash}.woff2"),
            "snapshots/q1_2026-alm.parquet".to_owned(),
            "versions.json".to_owned(),
            "versions/1766640000000.zip".to_owned(),
        ] {
            assert!(classify(&good).is_some(), "{good}");
        }
        for bad in [
            "../manifest.json".to_owned(),
            "/manifest.json".to_owned(),
            "./manifest.json".to_owned(),
            "Manifest.json".to_owned(),
            "MANIFEST.JSON".to_owned(),
            "manifest.json ".to_owned(),
            "manifest.json.".to_owned(),
            "manifest.json:evil".to_owned(),
            "manifest.json\0.png".to_owned(),
            "assets/../manifest.json".to_owned(),
            "assets\\x.png".to_owned(),
            "assets//x.png".to_owned(),
            format!("assets/{hash}.exe"),
            format!("fonts/{hash}.TTF"),
            format!("fonts/{hash}.woff"),
            format!("fonts/../{hash}.ttf"),
            "fonts/calibri.ttf".to_owned(),
            format!("assets/{hash}.PNG"),
            format!("assets/{}.png", "A".repeat(64)),
            format!("assets/{hash}.png/"),
            format!("assets/sub/{hash}.png"),
            "assets/".to_owned(),
            "snapshots/.parquet".to_owned(),
            "snapshots/../x.parquet".to_owned(),
            "snapshots/CON.parquet".to_owned(),
            format!("snapshots/{}.parquet", "a".repeat(65)),
            "C:\\Windows\\win.ini".to_owned(),
            "\\\\server\\share\\x".to_owned(),
            "CON".to_owned(),
            "evil.exe".to_owned(),
            "documents/.json".to_owned(),
            "documents/Main.json".to_owned(),
            "documents/../document.json".to_owned(),
            "documents/a/b.json".to_owned(),
            "documents/a.json.exe".to_owned(),
            format!("documents/{}.json", "a".repeat(33)),
            "versions/.zip".to_owned(),
            "versions/../1.zip".to_owned(),
            "versions/1a.zip".to_owned(),
            format!("versions/{}.zip", "1".repeat(17)),
            "charts.JSON".to_owned(),
            "charts/x.json".to_owned(),
            "mаnifest.json".to_owned(), // Cyrillic а
            String::new(),
        ] {
            assert!(classify(&bad).is_none(), "{bad:?}");
        }
    }
}
