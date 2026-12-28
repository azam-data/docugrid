//! Phase 4b part 6b: SQL tables and saved SQL views. SQL in the Data panel
//! may create tables kept inside the document, change their rows and
//! columns, rename and drop them (6b-1), and save read-only views that run
//! live (6b-2). Every change is logged, and the last five can be undone.
//!
//! The checks run here first (layer 1); the worker repeats them, asks
//! DuckDB's own parser, runs the statement on a working copy and hands back
//! the table as Parquet. Only then does the document change.

use std::collections::BTreeMap;

use docugrid_pipeline::sql::{ChangeKind, CheckedChange, check_read, owned};
use docugrid_pipeline::{
    ChangeEntry, DataQueries, Id, Input as PipelineInput, MAX_CHANGE_LOG, MAX_LOGGED_SQL_CHARS,
    Pipeline, Source, SourceKind,
};

use super::{Host, Response, Result, Session, WorkerRequest, WorkerResponse, worker_error};
use crate::ipc::SqlLogEntry;
use dgd_dataworker::client::ClientError;
use dgd_dataworker::protocol::{MAX_SNAPSHOT_BYTES, from_hex};

/// Most SQL changes that can be undone.
pub(super) const MAX_SQL_UNDO: usize = 5;
/// Most bytes the SQL undo steps may hold together.
pub(super) const MAX_SQL_UNDO_BYTES: usize = 128 * 1024 * 1024;

/// What one SQL change replaced, so it can be undone.
pub(super) struct SqlUndo {
    /// The data queries before (without the change log, which stays).
    queries: DataQueries,
    /// The table's source and its bytes before (`None`: it did not exist).
    source: Id,
    before: Option<Vec<u8>>,
    /// What to say when it is undone.
    what: String,
    /// Whether the saved SQL view was approved before the change, so undo
    /// restores that approval and no more.
    view_trusted: bool,
}

impl SqlUndo {
    fn size(&self) -> usize {
        self.before.as_ref().map_or(0, Vec::len)
    }
}

fn hash(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

fn now_iso() -> String {
    let d = crate::util::pdf_date_now();
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        d.year, d.month, d.day, d.hour, d.minute, d.second
    )
}

fn rows_text(n: u64) -> String {
    if n == 1 {
        "1 row".into()
    } else {
        format!("{n} rows")
    }
}

impl<H: Host> Session<H> {
    /// Runs a checked change to a SQL table in the worker, then updates the
    /// document, the change log and the undo steps.
    pub(super) fn data_sql_change(
        &mut self,
        sql: &str,
        change: &CheckedChange,
        names: &BTreeMap<String, Id>,
        timeout: u32,
    ) -> Result<Response> {
        let owned = owned(&self.doc.queries);
        for t in &change.reads {
            if let Some(p) = names.get(t) {
                self.check_trust(p)?;
            }
        }
        // The table's view, for a table that exists.
        let view = names.get(&change.target).cloned();
        if matches!(
            change.kind,
            ChangeKind::Drop | ChangeKind::DropView | ChangeKind::Rename
        ) && let Some(r) = self.views_reading(&change.target, names).first()
        {
            let what = if change.kind == ChangeKind::Rename {
                "Change that view first, then rename it."
            } else {
                "Remove or change that view first."
            };
            return Err(format!(
                "{} is read by the saved SQL view {r}. {what}",
                change.shown
            ));
        }
        if matches!(change.kind, ChangeKind::Drop | ChangeKind::DropView)
            && let Some(v) = &view
        {
            let readers: Vec<String> = self
                .doc
                .queries
                .pipelines
                .iter()
                .filter(|p| p.inputs().any(|i| i == &PipelineInput::Pipeline(v.clone())))
                .map(|p| p.name.clone().unwrap_or_else(|| p.id.to_string()))
                .collect();
            if let Some(r) = readers.first() {
                return Err(format!(
                    "{} is read by the view {r}. Remove that view first, or keep the table.",
                    change.shown
                ));
            }
        }
        let new_source = if change.kind == ChangeKind::Create {
            Some(self.next_data_id("src")?)
        } else if change.kind == ChangeKind::CreateView {
            Some(self.next_data_id("sqlview")?)
        } else {
            None
        };
        let queries = self.doc.queries_with_settings();
        let r = self.engine()?.request_within(
            &WorkerRequest::Sql {
                queries,
                sql: sql.to_owned(),
                limit: 1,
                timeout_secs: timeout,
                new_source: new_source.clone(),
            },
            std::time::Duration::from_secs(u64::from(timeout) + 15),
        );
        let (source, rows, parquet) = match r {
            Ok(WorkerResponse::SqlChanged {
                table,
                rows,
                parquet,
                ..
            }) => (table, rows, parquet),
            Err(ClientError::Timeout(_) | ClientError::Crashed { .. }) => {
                self.stop_engine();
                return Err(format!(
                    "The change was still running after its {timeout}-second limit, so DocuGrid stopped the data engine. Nothing was changed."
                ));
            }
            other => return Err(worker_error(other)),
        };
        let mine = if change.kind.is_view() {
            &owned.views
        } else {
            &owned.tables
        };
        let expected = new_source
            .clone()
            .or_else(|| mine.get(&change.target).cloned());
        if expected.as_ref() != Some(&source) || (change.kind.is_view() && parquet.is_some()) {
            self.stop_engine();
            return Err("the data engine changed a different table".into());
        }
        let bytes = match parquet {
            Some(h) => {
                let b = from_hex(&h).ok_or("the data engine sent a damaged table")?;
                if b.len() > MAX_SNAPSHOT_BYTES || !b.starts_with(b"PAR1") || !b.ends_with(b"PAR1")
                {
                    self.stop_engine();
                    return Err("the data engine sent a damaged table".into());
                }
                Some(b)
            }
            None => None,
        };

        let before_bytes = self.doc.snapshots.get(&source).cloned();
        let before_queries = self.doc.queries.clone();
        let view_trusted = change.kind.is_view() && self.doc.trust.is_allowed(&source);
        let mut q = self.doc.queries.clone();
        let (table_name, message) = match change.kind {
            ChangeKind::Create | ChangeKind::CreateView => {
                let mut with = q.clone();
                let kind = if change.kind == ChangeKind::Create {
                    SourceKind::Snapshot {
                        name: source.as_str().to_ascii_lowercase(),
                    }
                } else {
                    SourceKind::SqlView {
                        sql: view_query(change)?,
                    }
                };
                with.sources.push(Source {
                    id: source.clone(),
                    display_name: change.shown.clone(),
                    kind,
                });
                let pid = {
                    let tmp = std::mem::replace(&mut self.doc.queries, with.clone());
                    let pid = self.next_data_id("view");
                    self.doc.queries = tmp;
                    pid?
                };
                with.pipelines.push(Pipeline {
                    id: pid,
                    input: PipelineInput::Source(source.clone()),
                    steps: Vec::new(),
                    off: Vec::new(),
                    name: None,
                    pivot: None,
                });
                q = with;
                let message = if change.kind == ChangeKind::Create {
                    format!(
                        "Made the SQL table {} with {}.",
                        change.shown,
                        rows_text(rows)
                    )
                } else {
                    format!("Saved the SQL view {}.", change.shown)
                };
                (change.shown.clone(), message)
            }
            ChangeKind::ReplaceView => {
                let sql = view_query(change)?;
                if let Some(s) = q.sources.iter_mut().find(|s| s.id == source) {
                    s.kind = SourceKind::SqlView { sql };
                }
                (
                    change.shown.clone(),
                    format!("Changed the SQL view {}.", change.shown),
                )
            }
            ChangeKind::DropView => {
                q.sources.retain(|s| s.id != source);
                q.pipelines
                    .retain(|p| p.input != PipelineInput::Source(source.clone()));
                (
                    change.shown.clone(),
                    format!("Removed the SQL view {}.", change.shown),
                )
            }
            ChangeKind::Replace => (
                change.shown.clone(),
                format!("Replaced {}: it now has {}.", change.shown, rows_text(rows)),
            ),
            ChangeKind::Insert => (
                change.shown.clone(),
                format!("Added {} to {}.", rows_text(rows), change.shown),
            ),
            ChangeKind::Update => (
                change.shown.clone(),
                format!("Changed {} in {}.", rows_text(rows), change.shown),
            ),
            ChangeKind::Delete => (
                change.shown.clone(),
                format!("Deleted {} from {}.", rows_text(rows), change.shown),
            ),
            ChangeKind::Alter => (
                change.shown.clone(),
                format!("Changed the columns of {}.", change.shown),
            ),
            ChangeKind::Rename => {
                let new = change.new_name.clone().unwrap_or_default();
                if let Some(s) = q.sources.iter_mut().find(|s| s.id == source) {
                    s.display_name.clone_from(&new);
                }
                if let Some(v) = &view
                    && let Some(p) = q.pipelines.iter_mut().find(|p| &p.id == v)
                    && p.name.is_some()
                {
                    p.name = Some(new.clone());
                }
                (new.clone(), format!("Renamed {} to {new}.", change.shown))
            }
            ChangeKind::Drop => {
                q.sources.retain(|s| s.id != source);
                q.pipelines
                    .retain(|p| p.input != PipelineInput::Source(source.clone()));
                (
                    change.shown.clone(),
                    format!("Dropped the SQL table {}.", change.shown),
                )
            }
        };

        // The change log.
        let mut statement: String = sql.trim().chars().take(MAX_LOGGED_SQL_CHARS).collect();
        if sql.trim().chars().count() > MAX_LOGGED_SQL_CHARS {
            statement.push('…');
        }
        let after = match (&bytes, change.kind) {
            (Some(b), _) => Some(hash(b)),
            (None, ChangeKind::Drop) => None,
            (None, _) => before_bytes.as_deref().map(hash),
        };
        q.change_log.push(ChangeEntry {
            at: now_iso(),
            statement,
            table: table_name.chars().take(200).collect(),
            rows,
            before: before_bytes.as_deref().map(hash),
            after,
        });
        if q.change_log.len() > MAX_CHANGE_LOG {
            let extra = q.change_log.len() - MAX_CHANGE_LOG;
            q.change_log.drain(..extra);
        }

        let sources_before = self.sources_version;
        self.set_queries(q)?;
        // A view the user just wrote runs without the Trust Banner.
        if matches!(
            change.kind,
            ChangeKind::CreateView | ChangeKind::ReplaceView
        ) {
            self.doc.trust.approve(&source).map_err(|e| e.to_string())?;
        }
        match (&bytes, change.kind) {
            (Some(b), _) => {
                self.doc.snapshots.insert(source.clone(), b.clone());
            }
            (None, ChangeKind::Drop) => {
                self.doc.snapshots.remove(&source);
            }
            (None, _) => {}
        }
        // The worker already holds the table as it now is.
        if self.sources_version != sources_before
            && let Some(e) = self.engine.as_mut()
        {
            e.sources_version = self.sources_version;
        }

        // The undo step.
        self.doc.sql_undo.push(SqlUndo {
            queries: before_queries,
            source,
            before: before_bytes,
            what: message.clone(),
            view_trusted,
        });
        while self.doc.sql_undo.len() > MAX_SQL_UNDO
            || self.doc.sql_undo.iter().map(SqlUndo::size).sum::<usize>() > MAX_SQL_UNDO_BYTES
        {
            self.doc.sql_undo.remove(0);
        }
        Ok(Response::SqlChanged {
            message,
            data: self.data_view(),
        })
    }

    /// Undoes the last SQL change.
    pub(super) fn data_sql_undo(&mut self) -> Result<Response> {
        let step = self
            .doc
            .sql_undo
            .pop()
            .ok_or("There's no SQL change to undo.")?;
        let mut q = step.queries;
        q.change_log = std::mem::take(&mut self.doc.queries.change_log);
        let after = self.doc.snapshots.get(&step.source).map(|b| hash(b));
        let table = names_of(&q, &step.source)
            .or_else(|| names_of(&self.doc.queries, &step.source))
            .unwrap_or_else(|| step.source.to_string());
        q.change_log.push(ChangeEntry {
            at: now_iso(),
            statement: "UNDO".into(),
            table,
            rows: 0,
            before: after,
            after: step.before.as_deref().map(hash),
        });
        if q.change_log.len() > MAX_CHANGE_LOG {
            let extra = q.change_log.len() - MAX_CHANGE_LOG;
            q.change_log.drain(..extra);
        }
        self.set_queries(q)?;
        if step.view_trusted {
            let _ = self.doc.trust.approve(&step.source);
        }
        match step.before {
            Some(b) => self.doc.snapshots.insert(step.source, b),
            None => self.doc.snapshots.remove(&step.source),
        };
        // The worker loads every table again on the next run.
        self.stop_engine();
        self.sources_version += 1;
        let what = step.what.trim_end_matches('.');
        Ok(Response::SqlChanged {
            message: format!("Undone: {what}."),
            data: self.data_view(),
        })
    }

    /// The change log, newest first.
    pub(super) fn data_sql_log(&self) -> Response {
        let short = |h: &Option<String>| h.as_ref().map(|h| h.chars().take(12).collect());
        Response::SqlLog {
            entries: self
                .doc
                .queries
                .change_log
                .iter()
                .rev()
                .map(|e| SqlLogEntry {
                    at: e.at.clone(),
                    statement: e.statement.clone(),
                    table: e.table.clone(),
                    rows: e.rows,
                    before: short(&e.before),
                    after: short(&e.after),
                })
                .collect(),
        }
    }

    /// Keeps a statement that is about to run in the file's SQL history. It
    /// is saved with the file's next save, but doesn't count as a change to
    /// it: a look at the data shouldn't ask to be saved.
    pub(super) fn keep_sql(&mut self, sql: &str) {
        self.doc.sql_history.push(now_iso(), sql);
    }

    /// The statements in the SQL history, newest first.
    pub(super) fn data_sql_history(&self) -> Response {
        let entries = &self.doc.sql_history.entries;
        Response::SqlHistory {
            entries: entries.iter().rev().cloned().collect(),
        }
    }

    /// Empties the SQL history, which is a change to the file: they may
    /// still be in it as it was last saved.
    pub(super) fn data_sql_clear_history(&mut self) -> Response {
        self.doc.sql_history.entries.clear();
        self.doc.changes.mark();
        self.data_revision += 1;
        self.data_sql_history()
    }

    /// Empties the change log.
    pub(super) fn data_sql_clear_log(&mut self) -> Result<Response> {
        let mut q = self.doc.queries.clone();
        q.change_log.clear();
        self.set_queries(q)?;
        Ok(self.data_sql_log())
    }
}

impl<H: Host> Session<H> {
    /// The saved SQL views (shown names) whose SQL reads the Data view
    /// `name`.
    fn views_reading(&self, name: &str, names: &BTreeMap<String, Id>) -> Vec<String> {
        self.doc
            .queries
            .sources
            .iter()
            .filter(|s| {
                s.view_sql()
                    .and_then(|sql| check_read(sql, names).ok())
                    .is_some_and(|r| r.tables.contains(name))
            })
            .map(|s| s.display_name.clone())
            .collect()
    }
}

/// The query a `CREATE [OR REPLACE] VIEW` saves.
fn view_query(change: &CheckedChange) -> Result<String> {
    match change.probes.as_slice() {
        [q] => Ok(q.clone()),
        _ => Err("unexpected statement".into()),
    }
}

/// The shown name of the source `id`.
fn names_of(q: &DataQueries, id: &Id) -> Option<String> {
    q.sources
        .iter()
        .find(|s| &s.id == id)
        .map(|s| s.display_name.clone())
}
