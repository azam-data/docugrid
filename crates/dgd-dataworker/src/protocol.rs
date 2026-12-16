//! The typed IPC between DocuGrid and its data worker.
//!
//! Frames are a 4-byte little-endian length followed by that many bytes of
//! JSON. Both sides parse with `deny_unknown_fields`. Pipelines travel as
//! ASTs that the worker compiles itself. The one request that carries SQL
//! text, [`Request::Sql`] (Data panel SQL, parts 4b-6a and 4b-6b), is
//! checked again in the worker by both sqlparser-rs and DuckDB's own parser
//! before anything runs, so a compromised parent still cannot hand DuckDB a
//! statement outside the allowlist: reads of Data views, and changes to the
//! document's own SQL tables.

use std::io::{Read, Write};

use docugrid_pipeline::{DataQueries, Delimiter, ExternalPath, Id, Source};
use serde::{Deserialize, Serialize};

use crate::duck::Rows;

/// Largest request frame (pasted text up to 32 MiB plus JSON overhead).
pub const MAX_REQUEST_BYTES: u32 = 48 * 1024 * 1024;
/// Largest response frame.
pub const MAX_RESPONSE_BYTES: u32 = 256 * 1024 * 1024;
/// Largest clipboard paste, in bytes.
pub const MAX_PASTE_BYTES: usize = 32 * 1024 * 1024;
/// Worker exit code after a frame that is not a valid request.
pub const PROTOCOL_VIOLATION: u8 = 4;
/// Worker exit code when `Hello` fails (DuckDB missing, hash mismatch, lock
/// not in force).
pub const START_FAILED: u8 = 3;
/// Most rows one preview page may return.
pub const MAX_PREVIEW_ROWS: u32 = 1_000;
/// Largest saved SQL table (Parquet bytes). Tables travel as hex text, so
/// twice this must fit in a request frame.
pub const MAX_SNAPSHOT_BYTES: usize = 16 * 1024 * 1024;

/// DuckDB settings the worker applies once, before locking its configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EngineSettings {
    /// DuckDB `memory_limit` in MiB (64..=448; the Job Object cap is 512 MiB).
    pub memory_limit_mib: u32,
    /// DuckDB worker threads (1..=8).
    pub threads: u32,
    /// Folder for out-of-core spilling (the worker's own sandbox folder).
    pub temp_directory: Option<String>,
    /// Largest total size of spill files, in MiB.
    pub max_temp_mib: u32,
    /// Linked files the user approved through the Trust Gate this session.
    pub allowed_paths: Vec<ExternalPath>,
    /// Private copies of approved files inside the spill folder, made by
    /// the app before the worker starts (part 4b-6c). On Windows the worker
    /// runs in an AppContainer that cannot open the user's own files, so it
    /// reads these copies instead; the app refreshes a copy when its file
    /// changes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<InputCopy>,
}

/// One approved file and the worker's private copy of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputCopy {
    /// The file the user approved (as the document names it).
    pub path: ExternalPath,
    /// The copy in the spill folder's `inputs` subfolder.
    pub copy: ExternalPath,
}

impl Default for EngineSettings {
    fn default() -> Self {
        Self {
            memory_limit_mib: 320,
            threads: 2,
            temp_directory: None,
            max_temp_mib: 8 * 1024,
            allowed_paths: Vec::new(),
            inputs: Vec::new(),
        }
    }
}

/// Parent → worker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    /// First message: load DuckDB, apply and lock settings.
    Hello {
        /// Settings.
        settings: EngineSettings,
    },
    /// Register linked CSV/Parquet sources as views (approved ones only).
    RegisterSources {
        /// Sources (pipelines are ignored).
        sources: Vec<Source>,
    },
    /// Load pasted text as source `source`.
    ImportText {
        /// Source ID.
        source: Id,
        /// The pasted text.
        text: String,
        /// Delimiter (or detect).
        delimiter: Delimiter,
        /// Header row (or detect).
        header: Option<bool>,
    },
    /// Load an approved Excel workbook (Excel source) with `calamine`.
    ImportExcel {
        /// The Excel source.
        source: Source,
    },
    /// One page of a pipeline's output.
    Preview {
        /// The document's data queries.
        queries: DataQueries,
        /// Pipeline to run.
        pipeline: Id,
        /// First row (0-based).
        offset: u64,
        /// Rows (1..=1000).
        limit: u32,
    },
    /// Row count of a pipeline's output.
    Count {
        /// The document's data queries.
        queries: DataQueries,
        /// Pipeline.
        pipeline: Id,
    },
    /// All rows, for "Send to Calc Table"; refused above `max_rows`.
    Materialize {
        /// The document's data queries.
        queries: DataQueries,
        /// Pipeline.
        pipeline: Id,
        /// Row guardrail.
        max_rows: u64,
    },
    /// Load a SQL table saved in the document (Parquet, as hex) as table
    /// `src_<id>`.
    ImportSnapshot {
        /// Source ID.
        source: Id,
        /// The Parquet bytes as lower-case hex.
        parquet: String,
    },
    /// Check and run one Data panel statement: a read, or a change to a SQL
    /// table.
    Sql {
        /// The document's data queries (the Data views SQL may read).
        queries: DataQueries,
        /// The statement.
        sql: String,
        /// Rows to return (1..=1000).
        limit: u32,
        /// Time limit in seconds (5..=300).
        timeout_secs: u32,
        /// The source ID a new SQL table gets (`CREATE TABLE`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        new_source: Option<Id>,
    },
    /// Report what the sandbox looks like from inside.
    SelfTest,
    /// Try to allocate and touch this much memory (tests the Job Object cap).
    AllocateProbe {
        /// MiB (1..=4096).
        mebibytes: u32,
    },
    /// Try to connect to `127.0.0.1:port` (tests that the network is
    /// closed). Answers [`Response::Probe`].
    NetworkProbe {
        /// A port the parent is listening on.
        port: u16,
    },
    /// Try to open a file for reading (tests that the user's files are
    /// closed). Answers [`Response::Probe`]; never returns any content.
    ReadProbe {
        /// Absolute path.
        path: String,
    },
    /// Exit cleanly.
    Shutdown,
}

/// How pasted text was understood.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportSummary {
    /// Delimiter used.
    pub delimiter: Option<char>,
    /// Whether the first row was taken as column names.
    pub header: bool,
    /// Column names and DuckDB types.
    pub columns: Vec<(String, String)>,
    /// Data rows loaded.
    pub rows: u64,
}

/// What the worker found when it inspected its own sandbox.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SandboxReport {
    /// `windows`, `linux`, ...
    pub platform: String,
    /// Mandatory integrity level (Windows: `low`, `medium`, ...).
    pub integrity_level: Option<String>,
    /// Whether the process is inside a Job Object.
    pub in_job: Option<bool>,
    /// Whether starting a child process (`cmd.exe`) was refused.
    pub child_process_blocked: Option<bool>,
    /// Whether writing into the user's Documents folder was refused.
    pub documents_write_blocked: Option<bool>,
    /// Whether the process runs in a Windows AppContainer (part 4b-6c).
    #[serde(default)]
    pub app_container: Option<bool>,
    /// DuckDB `enable_external_access` (must be `false`).
    pub external_access: String,
    /// DuckDB `lock_configuration` (must be `true`).
    pub configuration_locked: String,
    /// DuckDB `autoinstall_known_extensions` / `autoload_known_extensions`.
    pub extension_autoload: String,
    /// Whether `SET enable_external_access = true` was refused.
    pub unlock_refused: bool,
    /// Loaded extensions as DuckDB reports them.
    pub loaded_extensions: Vec<String>,
}

/// Worker → parent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Response {
    /// Answer to Hello.
    Ready {
        /// DuckDB version.
        duckdb_version: String,
        /// Verified SHA-256 of the loaded library.
        duckdb_sha256: String,
    },
    /// Done, nothing to return.
    Done,
    /// Answer to ImportText / ImportExcel.
    Imported(ImportSummary),
    /// Rows.
    Rows(Rows),
    /// A Data panel SQL result.
    SqlRows {
        /// The first rows.
        rows: Rows,
        /// All rows the statement produced.
        total: u64,
        /// Time taken, in milliseconds.
        millis: u64,
    },
    /// A Data panel SQL change to a SQL table.
    SqlChanged {
        /// The SQL table's source.
        table: Id,
        /// Rows changed (rows in the table, for `CREATE TABLE`).
        rows: u64,
        /// The table's new Parquet bytes as hex; `None` when they did not
        /// change (rename) or the table is gone (drop).
        parquet: Option<String>,
        /// Time taken, in milliseconds.
        millis: u64,
    },
    /// Answer to Count.
    Count {
        /// Rows.
        rows: u64,
    },
    /// Materialize refused: too many rows.
    TooManyRows {
        /// Rows the pipeline returns.
        rows: u64,
        /// The guardrail.
        limit: u64,
    },
    /// Answer to SelfTest.
    SelfTest(SandboxReport),
    /// Answer to AllocateProbe.
    Allocation {
        /// Whether the memory could be allocated and touched.
        allocated: bool,
    },
    /// Answer to NetworkProbe and ReadProbe.
    Probe {
        /// Whether the operating system refused.
        blocked: bool,
    },
    /// The request failed.
    Error {
        /// User-presentable message.
        message: String,
    },
}

/// Lower-case hex of `bytes`.
#[must_use]
pub fn to_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(char::from(DIGITS[usize::from(b >> 4)]));
        s.push(char::from(DIGITS[usize::from(b & 15)]));
    }
    s
}

/// Bytes from lower-case hex, or `None` if it is not that.
#[must_use]
pub fn from_hex(s: &str) -> Option<Vec<u8>> {
    fn digit(c: u8) -> Option<u8> {
        match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            _ => None,
        }
    }
    let b = s.as_bytes();
    if !b.len().is_multiple_of(2) {
        return None;
    }
    b.chunks_exact(2)
        .map(|p| Some(digit(p[0])? << 4 | digit(p[1])?))
        .collect()
}

/// IPC failure.
#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    /// The pipe closed or failed.
    #[error("pipe: {0}")]
    Io(#[from] std::io::Error),
    /// A frame larger than allowed.
    #[error("frame of {0} bytes is too large")]
    TooLarge(u32),
    /// Not valid JSON for the protocol.
    #[error("bad frame: {0}")]
    Json(String),
}

/// Writes one frame.
pub fn write_frame<T: Serialize>(w: &mut impl Write, msg: &T) -> Result<(), FrameError> {
    let body = serde_json::to_vec(msg).map_err(|e| FrameError::Json(e.to_string()))?;
    let len = u32::try_from(body.len()).map_err(|_| FrameError::TooLarge(u32::MAX))?;
    w.write_all(&len.to_le_bytes())?;
    w.write_all(&body)?;
    w.flush()?;
    Ok(())
}

/// Reads one frame of at most `max` bytes.
pub fn read_frame<T: for<'de> Deserialize<'de>>(
    r: &mut impl Read,
    max: u32,
) -> Result<T, FrameError> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len);
    if len > max {
        return Err(FrameError::TooLarge(len));
    }
    let mut body = vec![0u8; len as usize];
    r.read_exact(&mut body)?;
    serde_json::from_slice(&body).map_err(|e| FrameError::Json(e.to_string()))
}
