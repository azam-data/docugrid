//! The External File Trust Gate (blueprint §4.1).
//!
//! A document can name files on the user's PC as data sources. Opening a
//! document must never read them: every linked file starts *untrusted* in
//! each session, the UI shows the amber Trust Banner listing
//! [`TrustGate::pending`], and only after the user approves a source does its
//! path go into the sandboxed worker's DuckDB `allowed_paths`
//! ([`TrustGate::allowed_paths`]).
//!
//! Approvals are deliberately **not** stored in the document (a hostile file
//! could pre-approve itself) and do not outlive the session. Changing a
//! source's path drops its approval.

use std::collections::BTreeMap;

use crate::PipelineError;
use crate::ast::DataQueries;
use crate::names::Id;
use crate::source::ExternalPath;

/// One linked file waiting for (or holding) approval, as the banner shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedFile {
    /// Source ID.
    pub source: Id,
    /// The source's display name.
    pub display_name: String,
    /// File name only (the full path stays in Rust; the frontend never gets it).
    pub file_name: String,
    /// Whether the user approved it this session.
    pub approved: bool,
}

/// Per-session approval state for a document's linked files.
#[derive(Debug, Default, Clone)]
pub struct TrustGate {
    /// Source ID -> (path, display name, approved path).
    entries: BTreeMap<Id, Entry>,
}

#[derive(Debug, Clone)]
struct Entry {
    path: ExternalPath,
    display_name: String,
    approved_path: Option<ExternalPath>,
}

impl TrustGate {
    /// A gate for a freshly opened document: every linked file is untrusted.
    #[must_use]
    pub fn for_document(queries: &DataQueries) -> Self {
        let mut gate = Self::default();
        gate.sync(queries);
        gate
    }

    /// Updates the gate after the document's sources changed. A source whose
    /// path changed loses its approval; removed sources are forgotten.
    pub fn sync(&mut self, queries: &DataQueries) {
        let mut next = BTreeMap::new();
        for s in &queries.sources {
            let Some(path) = s.external_path() else {
                continue;
            };
            let approved_path = self
                .entries
                .get(&s.id)
                .and_then(|e| e.approved_path.clone())
                .filter(|p| p == path);
            next.insert(
                s.id.clone(),
                Entry {
                    path: path.clone(),
                    display_name: s.display_name.clone(),
                    approved_path,
                },
            );
        }
        self.entries = next;
    }

    /// Every linked file, for the banner and the Data Panel.
    #[must_use]
    pub fn linked_files(&self) -> Vec<LinkedFile> {
        self.entries
            .iter()
            .map(|(id, e)| LinkedFile {
                source: id.clone(),
                display_name: e.display_name.clone(),
                file_name: e.path.file_name().to_owned(),
                approved: e.approved_path.is_some(),
            })
            .collect()
    }

    /// Linked files still waiting for approval (non-empty = show the banner).
    #[must_use]
    pub fn pending(&self) -> Vec<LinkedFile> {
        self.linked_files()
            .into_iter()
            .filter(|f| !f.approved)
            .collect()
    }

    /// Records the user's explicit approval of one source (called only from
    /// the Trust Banner's button handler, never automatically).
    pub fn approve(&mut self, source: &Id) -> Result<(), PipelineError> {
        let e = self
            .entries
            .get_mut(source)
            .ok_or_else(|| PipelineError::UnknownReference(source.to_string()))?;
        e.approved_path = Some(e.path.clone());
        Ok(())
    }

    /// Withdraws approval.
    pub fn revoke(&mut self, source: &Id) {
        if let Some(e) = self.entries.get_mut(source) {
            e.approved_path = None;
        }
    }

    /// Whether a source may be read: sources that are not linked files
    /// (clipboard, snapshots) always may; linked files only once approved.
    #[must_use]
    pub fn is_allowed(&self, source: &Id) -> bool {
        self.entries
            .get(source)
            .is_none_or(|e| e.approved_path.is_some())
    }

    /// Errors unless every listed source may be read.
    pub fn check<'a>(
        &self,
        sources: impl IntoIterator<Item = &'a Id>,
    ) -> Result<(), PipelineError> {
        for s in sources {
            if !self.is_allowed(s) {
                return Err(PipelineError::NotTrusted(s.to_string()));
            }
        }
        Ok(())
    }

    /// Paths for the worker's DuckDB `allowed_paths`: approved files only.
    #[must_use]
    pub fn allowed_paths(&self) -> Vec<ExternalPath> {
        self.entries
            .values()
            .filter_map(|e| e.approved_path.clone())
            .collect()
    }
}
