//! The worker's DuckDB engine: open locked, register sources, run pipelines.
//!
//! # How locking and linked files fit together
//!
//! `enable_external_access = false` stops every DuckDB file-system call
//! (`read_csv`, `COPY`, `ATTACH`, `INSTALL`, `glob`, ...). The only files
//! DuckDB may then read are those in `allowed_paths`, and once
//! `lock_configuration = true` nobody can change that list again. DuckDB
//! v1.5.4 does not accept `allowed_paths` through `duckdb_set_config`, so
//! [`Engine::open`] does this, in order, on a fresh in-memory database before
//! any request is read:
//!
//! 1. open with the start-up config (memory limit, threads, spill folder,
//!    extension autoload/autoinstall off, community and unsigned extensions
//!    off);
//! 2. `SET allowed_paths = [...]` with the files the user approved through
//!    the Trust Gate this session (often none);
//! 3. `SET enable_external_access = false`;
//! 4. `SET lock_configuration = true`;
//! 5. read every setting back and check that `SET enable_external_access =
//!    true` is refused. If any check fails the worker exits.
//!
//! If the engine has a spill folder, step 2 also sets `allowed_directories`
//! to its `exchange` subfolder: the one place DocuGrid's own statements
//! move SQL tables in and out as Parquet (part 4b-6b). User SQL never reaches
//! it: no statement that reads or writes files passes the SQL checks.
//!
//! # Private copies (part 4b-6c)
//!
//! On Windows the worker runs in an AppContainer that cannot open the
//! user's files at all. The app copies each approved file into the spill
//! folder's `inputs` subfolder before the worker starts
//! ([`EngineSettings::inputs`]) and refreshes a copy when its file changes.
//! The engine then pins `allowed_paths` to the copies and reads them in
//! place of the originals; the Trust Gate still checks the original path.
//!
//! When the user approves another linked file, the app starts a **new**
//! worker with the longer list and drops the old one (the worker holds no
//! state the app cannot rebuild: views and pasted tables are re-registered).
//! The alternative, streaming file bytes from the parent into DuckDB, would
//! put the file parsers back in the trusted process and was rejected.

mod sqlrun;

use std::collections::BTreeMap;
use std::path::PathBuf;

use docugrid_pipeline::{
    DataQueries, ExternalPath, Id, Limits, Source, SourceKind, Value, compile, register_view_sql,
};

use crate::duck::{Connection, Database, DuckError, DuckLib, Param, Rows};
use crate::ingest::{self, Grid};
use crate::protocol::{EngineSettings, ImportSummary, MAX_PREVIEW_ROWS, SandboxReport};

pub use sqlrun::{ChangeOutcome, SqlOutcome, SqlRun};

/// The row guardrail for materialising pipeline output into a Calc Table or
/// the document (blueprint §4.2: "50,000-row guardrail").
pub const MAX_MATERIALIZE_ROWS: u64 = 50_000;

/// Engine failure (user-presentable).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct EngineError(pub String);

impl From<DuckError> for EngineError {
    fn from(e: DuckError) -> Self {
        Self(e.to_string())
    }
}
impl From<docugrid_pipeline::PipelineError> for EngineError {
    fn from(e: docugrid_pipeline::PipelineError) -> Self {
        Self(e.to_string())
    }
}
impl From<ingest::IngestError> for EngineError {
    fn from(e: ingest::IngestError) -> Self {
        Self(e.to_string())
    }
}

fn err(s: impl Into<String>) -> EngineError {
    EngineError(s.into())
}

/// Validates settings.
pub fn check_settings(s: &EngineSettings) -> Result<(), EngineError> {
    if !(64..=448).contains(&s.memory_limit_mib) {
        return Err(err("memory limit must be 64 to 448 MiB"));
    }
    if !(1..=8).contains(&s.threads) {
        return Err(err("threads must be 1 to 8"));
    }
    if s.max_temp_mib > 64 * 1024 {
        return Err(err("spill limit must be at most 64 GiB"));
    }
    if s.allowed_paths.len() > 256 {
        return Err(err("at most 256 linked files"));
    }
    if !s.inputs.is_empty() {
        let Some(t) = &s.temp_directory else {
            return Err(err("file copies need the spill folder"));
        };
        let inputs = format!(
            "{}{sep}inputs{sep}",
            t.trim_end_matches(['\\', '/']),
            sep = std::path::MAIN_SEPARATOR
        );
        for i in &s.inputs {
            if !s.allowed_paths.contains(&i.path) {
                return Err(err("a file copy names a file that was not approved"));
            }
            if !i.copy.as_str().starts_with(&inputs) {
                return Err(err("file copies must be in the spill folder"));
            }
        }
    }
    if let Some(t) = &s.temp_directory
        && (t.is_empty() || t.contains(['\0', '\'']) || t.len() > 1024)
    {
        return Err(err("bad spill folder"));
    }
    Ok(())
}

/// Start-up config, applied before the database opens.
fn startup_config(s: &EngineSettings) -> Vec<(String, String)> {
    let mut v = vec![
        ("autoinstall_known_extensions", "false".to_owned()),
        ("autoload_known_extensions", "false".to_owned()),
        ("allow_community_extensions", "false".to_owned()),
        ("allow_unsigned_extensions", "false".to_owned()),
        ("enable_external_access", "true".to_owned()),
        ("memory_limit", format!("{}MiB", s.memory_limit_mib)),
        ("threads", s.threads.to_string()),
        ("preserve_insertion_order", "true".to_owned()),
        ("max_temp_directory_size", format!("{}MiB", s.max_temp_mib)),
    ];
    if let Some(t) = &s.temp_directory {
        v.push(("temp_directory", t.clone()));
    }
    v.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
}

/// The SQL that pins `allowed_paths` (paths were validated by
/// [`ExternalPath`]; quotes are doubled anyway).
fn allowed_paths_sql(s: &EngineSettings) -> String {
    let items: Vec<String> = s
        .allowed_paths
        .iter()
        .map(|p| format!("'{}'", local_path(s, p).as_str().replace('\'', "''")))
        .collect();
    format!("SET allowed_paths = [{}]", items.join(", "))
}

/// The path DuckDB and the Excel reader open for an approved file: its
/// private copy if the app made one, else the file itself.
fn local_path<'a>(s: &'a EngineSettings, p: &'a ExternalPath) -> &'a ExternalPath {
    s.inputs
        .iter()
        .find(|i| &i.path == p)
        .map_or(p, |i| &i.copy)
}

/// An open, locked engine.
pub struct Engine {
    lib: DuckLib,
    // Field order: the connection is dropped before the database.
    conn: Connection,
    _db: Database,
    settings: EngineSettings,
    registered: BTreeMap<Id, Source>,
    limits: Limits,
    /// Folder for moving SQL tables in and out as Parquet.
    exchange: Option<PathBuf>,
}

impl std::fmt::Debug for Engine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Engine")
            .field("registered", &self.registered.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl Engine {
    /// Opens and locks a database (see the module notes).
    pub fn open(lib: &DuckLib, settings: EngineSettings) -> Result<Self, EngineError> {
        check_settings(&settings)?;
        let db = lib.open_in_memory(&startup_config(&settings))?;
        let conn = db.connect()?;
        if !settings.allowed_paths.is_empty() {
            conn.execute_internal(&allowed_paths_sql(&settings))?;
        }
        let exchange = match &settings.temp_directory {
            Some(t) => {
                let dir = PathBuf::from(t).join("exchange");
                std::fs::create_dir_all(&dir)
                    .map_err(|e| err(format!("cannot make the exchange folder: {e}")))?;
                let text = format!("{}{}", dir.display(), std::path::MAIN_SEPARATOR);
                if text.contains(['\0', '\'']) {
                    return Err(err("bad exchange folder"));
                }
                conn.execute_internal(&format!("SET allowed_directories = ['{text}']"))?;
                Some(dir)
            }
            None => None,
        };
        conn.execute_internal("SET enable_external_access = false")?;
        conn.execute_internal("SET lock_configuration = true")?;
        let engine = Self {
            lib: lib.clone(),
            conn,
            _db: db,
            settings,
            registered: BTreeMap::new(),
            limits: Limits::default(),
            exchange,
        };
        engine.verify_locked()?;
        Ok(engine)
    }

    fn setting(&self, name: &str) -> Result<String, EngineError> {
        // `name` is one of our constants, never user input.
        let rows = self
            .conn
            .execute_internal(&format!("SELECT current_setting('{name}')::VARCHAR"))?;
        Ok(match rows.rows.first().and_then(|r| r.first()) {
            Some(crate::duck::Cell::Text(s)) => s.clone(),
            Some(other) => format!("{other:?}"),
            None => String::new(),
        })
    }

    /// Fails unless the lockdown is in force.
    pub fn verify_locked(&self) -> Result<(), EngineError> {
        let expect = [
            ("enable_external_access", "false"),
            ("lock_configuration", "true"),
            ("autoload_known_extensions", "false"),
            ("autoinstall_known_extensions", "false"),
            ("allow_community_extensions", "false"),
            ("allow_unsigned_extensions", "false"),
        ];
        for (k, v) in expect {
            let got = self.setting(k)?;
            if got != v {
                return Err(err(format!("DuckDB setting {k} is {got}, expected {v}")));
            }
        }
        if self
            .conn
            .execute_internal("SET enable_external_access = true")
            .is_ok()
        {
            return Err(err("DuckDB configuration is not locked"));
        }
        Ok(())
    }

    /// The DuckDB library in use.
    #[must_use]
    pub fn lib(&self) -> &DuckLib {
        &self.lib
    }

    fn allowed(&self, p: &ExternalPath) -> bool {
        self.settings.allowed_paths.iter().any(|a| a == p)
    }

    /// Registers linked CSV/Parquet sources as views. A linked file that was
    /// not approved is refused here (and DuckDB would refuse it anyway).
    pub fn register_sources(&mut self, sources: &[Source]) -> Result<(), EngineError> {
        if sources.len() > self.limits.max_sources {
            return Err(err("too many sources"));
        }
        for s in sources {
            s.validate()?;
            if let Some(p) = s.external_path()
                && !self.allowed(p)
            {
                return Err(err(format!(
                    "{} is not trusted yet; approve it in the Trust Banner",
                    p.file_name()
                )));
            }
            let local = match s.external_path() {
                Some(p) => s.with_external_path(local_path(&self.settings, p).clone()),
                None => s.clone(),
            };
            if let Some(sql) = register_view_sql(&local) {
                self.conn.execute_internal(&sql)?;
                self.registered.insert(s.id.clone(), s.clone());
            }
        }
        Ok(())
    }

    fn load_grid(&mut self, id: &Id, grid: &Grid) -> Result<ImportSummary, EngineError> {
        let table = id.source_table();
        self.conn
            .execute_internal(&ingest::create_table_sql(&table, grid))?;
        let mut app = self.conn.appender(&table)?;
        let mut buf: Vec<Option<&str>> = Vec::with_capacity(grid.columns.len());
        for row in &grid.rows {
            buf.clear();
            buf.extend(row.iter().map(Option::as_deref));
            app.row(&buf)?;
        }
        app.finish()?;
        Ok(ImportSummary {
            delimiter: grid.delimiter,
            header: grid.header,
            columns: grid
                .columns
                .iter()
                .zip(&grid.types)
                .map(|(c, t)| (c.as_str().to_owned(), t.sql().to_owned()))
                .collect(),
            rows: grid.rows.len() as u64,
        })
    }

    /// Loads pasted text as table `src_<id>`.
    pub fn import_text(
        &mut self,
        id: &Id,
        text: &str,
        delimiter: docugrid_pipeline::Delimiter,
        header: Option<bool>,
    ) -> Result<ImportSummary, EngineError> {
        let grid = ingest::parse_text(text, delimiter, header)?;
        let summary = self.load_grid(id, &grid)?;
        self.registered.insert(
            id.clone(),
            Source {
                id: id.clone(),
                display_name: "Pasted data".into(),
                kind: SourceKind::Clipboard,
            },
        );
        Ok(summary)
    }

    /// Loads an approved Excel workbook as table `src_<id>`.
    pub fn import_excel(&mut self, source: &Source) -> Result<ImportSummary, EngineError> {
        source.validate()?;
        let SourceKind::Excel {
            path,
            sheet,
            header,
        } = &source.kind
        else {
            return Err(err("not an Excel source"));
        };
        if !self.allowed(path) {
            return Err(err(format!(
                "{} is not trusted yet; approve it in the Trust Banner",
                path.file_name()
            )));
        }
        let grid = ingest::read_excel(
            std::path::Path::new(local_path(&self.settings, path).as_str()),
            sheet.as_deref(),
            *header,
        )?;
        let summary = self.load_grid(&source.id, &grid)?;
        self.registered.insert(source.id.clone(), source.clone());
        Ok(summary)
    }

    /// The path for one Parquet file in the exchange folder.
    fn exchange_file(&self, id: &Id) -> Result<(PathBuf, String), EngineError> {
        let dir = self
            .exchange
            .as_ref()
            .ok_or_else(|| err("SQL tables need the data engine's own folder"))?;
        let path = dir.join(format!("{id}.parquet"));
        let text = path.display().to_string();
        if text.contains(['\0', '\'']) {
            return Err(err("bad exchange folder"));
        }
        Ok((path, text))
    }

    /// Loads a SQL table saved in the document (Parquet bytes) as table
    /// `src_<id>`. The file only exists while DuckDB reads it.
    pub fn import_snapshot(&mut self, id: &Id, parquet: &[u8]) -> Result<(), EngineError> {
        if parquet.len() > crate::protocol::MAX_SNAPSHOT_BYTES {
            return Err(err("this SQL table is larger than 16 MB"));
        }
        if self.registered.len() >= self.limits.max_sources {
            return Err(err("too many sources"));
        }
        let (path, text) = self.exchange_file(id)?;
        std::fs::write(&path, parquet).map_err(|e| err(format!("cannot load a SQL table: {e}")))?;
        let table = docugrid_pipeline::quote_ident(&id.source_table());
        let r = self.conn.execute_internal(&format!(
            "CREATE OR REPLACE TABLE {table} AS SELECT * FROM read_parquet('{text}')"
        ));
        let _ = std::fs::remove_file(&path);
        r?;
        self.registered.insert(
            id.clone(),
            Source {
                id: id.clone(),
                display_name: "SQL table".into(),
                kind: SourceKind::Snapshot {
                    name: id.as_str().to_ascii_lowercase(),
                },
            },
        );
        Ok(())
    }

    fn compiled(
        &self,
        queries: &DataQueries,
        pipeline: &Id,
    ) -> Result<(String, Vec<Param>), EngineError> {
        queries.validate(&self.limits)?;
        let c = compile(queries, pipeline, &self.limits)?;
        for s in &c.sources {
            if !self.registered.contains_key(s) {
                return Err(err(format!("source {s} is not loaded")));
            }
        }
        self.check_views(queries, &c.views)?;
        let params = c
            .params
            .iter()
            .map(|v| match v {
                Value::Null(()) => Param::Null,
                Value::Bool(b) => Param::Bool(*b),
                Value::Int(i) => Param::Int(*i),
                Value::Float(f) => Param::Float(*f),
                Value::Text(t) => Param::Text(t.clone()),
                Value::Date(d) => Param::Text(d.date.clone()),
            })
            .collect();
        Ok((c.sql, params))
    }

    /// One page of output.
    pub fn preview(
        &self,
        queries: &DataQueries,
        pipeline: &Id,
        offset: u64,
        limit: u32,
    ) -> Result<Rows, EngineError> {
        if limit == 0 || limit > MAX_PREVIEW_ROWS {
            return Err(err("page size must be 1 to 1,000 rows"));
        }
        if offset > 1_000_000_000 {
            return Err(err("offset too large"));
        }
        let (sql, params) = self.compiled(queries, pipeline)?;
        // `limit` and `offset` are integers we format; everything else from
        // the document is a bound parameter.
        let sql = format!("SELECT * FROM ({sql}) AS page LIMIT {limit} OFFSET {offset}");
        Ok(self.conn.query_select(&sql, &params, limit as usize)?)
    }

    /// Row count of the output.
    pub fn count(&self, queries: &DataQueries, pipeline: &Id) -> Result<u64, EngineError> {
        let (sql, params) = self.compiled(queries, pipeline)?;
        let sql = format!("SELECT count(*) AS n FROM ({sql}) AS counted");
        let rows = self.conn.query_select(&sql, &params, 1)?;
        match rows.rows.first().and_then(|r| r.first()) {
            Some(crate::duck::Cell::Int(n)) => Ok(u64::try_from(*n).unwrap_or(0)),
            _ => Err(err("count returned no number")),
        }
    }

    /// All rows, or `Err(rows)` when there are more than `max_rows` (capped
    /// at [`MAX_MATERIALIZE_ROWS`]).
    pub fn materialize(
        &self,
        queries: &DataQueries,
        pipeline: &Id,
        max_rows: u64,
    ) -> Result<Result<Rows, (u64, u64)>, EngineError> {
        let limit = max_rows.clamp(1, MAX_MATERIALIZE_ROWS);
        let n = self.count(queries, pipeline)?;
        if n > limit {
            return Ok(Err((n, limit)));
        }
        let (sql, params) = self.compiled(queries, pipeline)?;
        let sql = format!("SELECT * FROM ({sql}) AS everything LIMIT {}", limit + 1);
        let rows = self.conn.query_select(&sql, &params, limit as usize + 1)?;
        if rows.rows.len() as u64 > limit {
            return Ok(Err((rows.rows.len() as u64, limit)));
        }
        Ok(Ok(rows))
    }

    /// Fills the DuckDB half of a [`SandboxReport`].
    pub fn report(&self, r: &mut SandboxReport) {
        r.external_access = self.setting("enable_external_access").unwrap_or_default();
        r.configuration_locked = self.setting("lock_configuration").unwrap_or_default();
        r.extension_autoload = format!(
            "install={} load={}",
            self.setting("autoinstall_known_extensions")
                .unwrap_or_default(),
            self.setting("autoload_known_extensions")
                .unwrap_or_default()
        );
        r.unlock_refused = self
            .conn
            .execute_internal("SET enable_external_access = true")
            .is_err();
        // duckdb_extensions() lists the extension folder on disk, which the
        // lockdown forbids; loaded_extensions stays empty in that case.
        if let Ok(rows) = self
            .conn
            .execute_internal("SELECT extension_name FROM duckdb_extensions() WHERE loaded")
        {
            r.loaded_extensions = rows
                .rows
                .into_iter()
                .filter_map(|row| match row.into_iter().next() {
                    Some(crate::duck::Cell::Text(s)) => Some(s),
                    _ => None,
                })
                .collect();
        }
    }

    /// Runs a statement through the same SELECT-only gate pipelines use.
    /// Exposed for tests that prove raw SQL is refused; no request reaches it.
    #[doc(hidden)]
    pub fn select_gate_for_tests(&self, sql: &str) -> Result<Rows, EngineError> {
        Ok(self.conn.query_select(sql, &[], 10)?)
    }

    /// Runs any statement on the locked connection, bypassing the SELECT
    /// gate. Exposed so tests can prove the lockdown holds on its own.
    #[doc(hidden)]
    pub fn raw_for_tests(&self, sql: &str) -> Result<Rows, EngineError> {
        Ok(self.conn.execute_internal(sql)?)
    }
}
