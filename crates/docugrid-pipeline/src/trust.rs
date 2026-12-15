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
//!
//! Saved SQL views (part 4b-6b-2) go through the same gate: a view from a
//! file runs only once the user approves its SQL, or once the host has
//! checked the file's "saved here" mark ([`TrustGate::approve_views`]).
//! Changing a view's SQL drops its approval.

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
    /// File name only (the full path stays in Rust; the frontend never gets
    /// it). For a saved SQL view, `None`.
    pub file_name: Option<String>,
    /// For a saved SQL view, its SQL, shown in full before the user approves.
    pub sql: Option<String>,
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
    display_name: String,
    what: What,
}

#[derive(Debug, Clone)]
enum What {
    File {
        path: ExternalPath,
        approved_path: Option<ExternalPath>,
    },
    View {
        sql: String,
        approved_sql: Option<String>,
    },
}

impl Entry {
    fn approved(&self) -> bool {
        match &self.what {
            What::File { approved_path, .. } => approved_path.is_some(),
            What::View { approved_sql, .. } => approved_sql.is_some(),
        }
    }

    fn approve(&mut self) {
        match &mut self.what {
            What::File {
                path,
                approved_path,
            } => *approved_path = Some(path.clone()),
            What::View { sql, approved_sql } => *approved_sql = Some(sql.clone()),
        }
    }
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
            let old = self.entries.get(&s.id).map(|e| &e.what);
            let what = if let Some(path) = s.external_path() {
                let approved_path = match old {
                    Some(What::File {
                        approved_path: Some(p),
                        ..
                    }) if p == path => Some(p.clone()),
                    _ => None,
                };
                What::File {
                    path: path.clone(),
                    approved_path,
                }
            } else if let Some(sql) = s.view_sql() {
                let approved_sql = match old {
                    Some(What::View {
                        approved_sql: Some(a),
                        ..
                    }) if a == sql => Some(a.clone()),
                    _ => None,
                };
                What::View {
                    sql: sql.to_owned(),
                    approved_sql,
                }
            } else {
                continue;
            };
            next.insert(
                s.id.clone(),
                Entry {
                    display_name: s.display_name.clone(),
                    what,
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
                file_name: match &e.what {
                    What::File { path, .. } => Some(path.file_name().to_owned()),
                    What::View { .. } => None,
                },
                sql: match &e.what {
                    What::File { .. } => None,
                    What::View { sql, .. } => Some(sql.clone()),
                },
                approved: e.approved(),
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
        e.approve();
        Ok(())
    }

    /// Approves every saved SQL view as its SQL stands now. The host calls
    /// this only when the document's "saved here" mark checks out with this
    /// Windows account's key, or for a view the user just made with SQL.
    pub fn approve_views(&mut self) {
        for e in self.entries.values_mut() {
            if matches!(e.what, What::View { .. }) {
                e.approve();
            }
        }
    }

    /// Whether every saved SQL view is approved (so the file may carry a
    /// fresh "saved here" mark).
    #[must_use]
    pub fn views_all_approved(&self) -> bool {
        self.entries
            .values()
            .all(|e| !matches!(e.what, What::View { .. }) || e.approved())
    }

    /// Withdraws approval.
    pub fn revoke(&mut self, source: &Id) {
        if let Some(e) = self.entries.get_mut(source) {
            match &mut e.what {
                What::File { approved_path, .. } => *approved_path = None,
                What::View { approved_sql, .. } => *approved_sql = None,
            }
        }
    }

    /// Whether a source may be read: sources that are not linked files or
    /// saved SQL views (clipboard, snapshots) always may; the others only
    /// once approved.
    #[must_use]
    pub fn is_allowed(&self, source: &Id) -> bool {
        self.entries.get(source).is_none_or(Entry::approved)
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
            .filter_map(|e| match &e.what {
                What::File { approved_path, .. } => approved_path.clone(),
                What::View { .. } => None,
            })
            .collect()
    }
}
