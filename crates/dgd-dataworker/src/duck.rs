//! Minimal DuckDB C API binding, loaded at run time from a hash-verified
//! library (blueprint §4.1 "Windows DLL Side-Loading Defense").
//!
//! DocuGrid does not link `duckdb.lib` at build time: an import-table
//! dependency would let Windows resolve `duckdb.dll` through its normal search
//! order before any of our code runs. Instead [`DuckLib::load_verified`]:
//!
//! 1. (Windows) restricts the process DLL search path with
//!    `SetDefaultDllDirectories(APPLICATION_DIR | SYSTEM32)`;
//! 2. opens the library file by **absolute path**, with sharing that forbids
//!    writes, renames and deletes while it is open, and hashes it with SHA-256;
//! 3. refuses it unless the hash equals the value compiled into DocuGrid;
//! 4. loads that same path with `LoadLibraryExW(... SEARCH_DLL_LOAD_DIR |
//!    SEARCH_SYSTEM32)` while the file is still held open, so it cannot be
//!    swapped between the check and the load;
//! 5. resolves every function it needs up front and fails closed if any is
//!    missing.
//!
//! On Linux (development and CI only) the same check runs, then `dlopen`.
//! Linux has no share-mode lock, so a swap between check and load is not
//! prevented there; Linux is not a shipping platform.
//!
//! This module is one of the few in the workspace allowed to use `unsafe`.
//! Each `unsafe` block calls a DuckDB or OS function with pointers that this
//! module owns and keeps alive for the duration of the call.
#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char, c_void};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sha2::{Digest, Sha256};

/// DuckDB release DocuGrid is built and tested against.
pub const DUCKDB_VERSION: &str = "v1.5.4";

/// SHA-256 of `duckdb.dll` from `libduckdb-windows-amd64.zip`, DuckDB v1.5.4.
pub const DUCKDB_SHA256_WINDOWS_X64: &str =
    "16c1ea3802c81ebfe68778e65bf7742222487c8d6f8f1f2e5dd86857ea75c6ee";
/// SHA-256 of `libduckdb.so` from `libduckdb-linux-amd64.zip`, DuckDB v1.5.4
/// (development and CI only).
pub const DUCKDB_SHA256_LINUX_X64: &str =
    "d7f30ef2ef4b813edb94ce82906329cc689672624a4161617ea33431040ce174";

/// File name of the DuckDB library on this platform.
pub const LIBRARY_FILE_NAME: &str = if cfg!(windows) {
    "duckdb.dll"
} else if cfg!(target_os = "macos") {
    "libduckdb.dylib"
} else {
    "libduckdb.so"
};

/// The SHA-256 this build accepts for this platform's library, if any.
#[must_use]
pub fn expected_sha256() -> Option<&'static str> {
    if cfg!(all(windows, target_arch = "x86_64")) {
        Some(DUCKDB_SHA256_WINDOWS_X64)
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some(DUCKDB_SHA256_LINUX_X64)
    } else {
        None
    }
}

/// The library location DocuGrid uses: next to the running executable.
pub fn default_library_path() -> Result<PathBuf, DuckError> {
    let exe = std::env::current_exe().map_err(|e| DuckError::Load(format!("current_exe: {e}")))?;
    let dir = exe
        .parent()
        .ok_or_else(|| DuckError::Load("executable has no folder".into()))?;
    Ok(dir.join(LIBRARY_FILE_NAME))
}

/// Errors from loading or using DuckDB.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum DuckError {
    /// The library file is missing, unreadable or fails to load.
    #[error("cannot load DuckDB: {0}")]
    Load(String),
    /// The library's SHA-256 does not match the pinned value.
    #[error("DuckDB library hash mismatch: expected {expected}, found {found}")]
    HashMismatch {
        /// Pinned hash.
        expected: String,
        /// Hash of the file on disk.
        found: String,
    },
    /// DuckDB refused an operation.
    #[error("{0}")]
    Db(String),
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(s, "{b:02x}");
    }
    s
}

/// SHA-256 of a file, as lower-case hex.
pub fn sha256_file(path: &Path) -> Result<String, DuckError> {
    let mut f = open_locked(path)?;
    hash_reader(&mut f)
}

fn hash_reader(r: &mut impl std::io::Read) -> Result<String, DuckError> {
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = r
            .read(&mut buf)
            .map_err(|e| DuckError::Load(format!("read: {e}")))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

/// Opens a file so that, on Windows, nobody can write, rename or delete it
/// while the handle is open.
fn open_locked(path: &Path) -> Result<std::fs::File, DuckError> {
    let mut o = std::fs::OpenOptions::new();
    o.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        o.share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ);
    }
    o.open(path)
        .map_err(|e| DuckError::Load(format!("open {}: {e}", path.display())))
}

/// Restricts where this process loads DLLs from (application folder and
/// System32 only). Call once at start-up in every DocuGrid process. Returns
/// whether the restriction is in force (always `false` off Windows).
pub fn harden_dll_search_path() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::LibraryLoader::{
            LOAD_LIBRARY_SEARCH_APPLICATION_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
            SetDefaultDllDirectories, SetDllDirectoryW,
        };
        // SAFETY: plain flag arguments; an empty string removes the current
        // directory from the legacy search order.
        unsafe {
            let empty: [u16; 1] = [0];
            SetDllDirectoryW(empty.as_ptr());
            SetDefaultDllDirectories(
                LOAD_LIBRARY_SEARCH_APPLICATION_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            ) != 0
        }
    }
    #[cfg(not(windows))]
    {
        false
    }
}

// ---------------------------------------------------------------------------
// Raw C API types
// ---------------------------------------------------------------------------

type Handle = *mut c_void;
type State = i32;
const SUCCESS: State = 0;

/// `duckdb_result` (48 bytes on 64-bit targets). Only DuckDB reads its fields.
#[repr(C)]
struct RawResult {
    deprecated_column_count: u64,
    deprecated_row_count: u64,
    deprecated_rows_changed: u64,
    deprecated_columns: *mut c_void,
    deprecated_error_message: *mut c_char,
    internal_data: *mut c_void,
}

impl RawResult {
    fn zeroed() -> Self {
        Self {
            deprecated_column_count: 0,
            deprecated_row_count: 0,
            deprecated_rows_changed: 0,
            deprecated_columns: std::ptr::null_mut(),
            deprecated_error_message: std::ptr::null_mut(),
            internal_data: std::ptr::null_mut(),
        }
    }
}

macro_rules! api {
    ($( $field:ident = $sym:literal : fn($($arg:ty),*) $(-> $ret:ty)?; )*) => {
        #[allow(clippy::type_complexity)]
        struct Api {
            $( $field: unsafe extern "C" fn($($arg),*) $(-> $ret)?, )*
        }

        impl Api {
            fn resolve(lib: &OsLibrary) -> Result<Self, DuckError> {
                Ok(Self {
                    $( $field: {
                        let p = lib.symbol(concat!($sym, "\0"))?;
                        // SAFETY: the symbol is the named DuckDB C API
                        // function, whose C signature is the one declared
                        // here (checked against duckdb.h of DUCKDB_VERSION).
                        unsafe {
                            std::mem::transmute::<*mut c_void, unsafe extern "C" fn($($arg),*) $(-> $ret)?>(p)
                        }
                    }, )*
                })
            }
        }
    };
}

api! {
    library_version = "duckdb_library_version": fn() -> *const c_char;
    create_config = "duckdb_create_config": fn(*mut Handle) -> State;
    set_config = "duckdb_set_config": fn(Handle, *const c_char, *const c_char) -> State;
    destroy_config = "duckdb_destroy_config": fn(*mut Handle);
    open_ext = "duckdb_open_ext": fn(*const c_char, *mut Handle, Handle, *mut *mut c_char) -> State;
    close = "duckdb_close": fn(*mut Handle);
    connect = "duckdb_connect": fn(Handle, *mut Handle) -> State;
    disconnect = "duckdb_disconnect": fn(*mut Handle);
    query = "duckdb_query": fn(Handle, *const c_char, *mut RawResult) -> State;
    destroy_result = "duckdb_destroy_result": fn(*mut RawResult);
    result_error = "duckdb_result_error": fn(*mut RawResult) -> *const c_char;
    column_count = "duckdb_column_count": fn(*mut RawResult) -> u64;
    row_count = "duckdb_row_count": fn(*mut RawResult) -> u64;
    column_name = "duckdb_column_name": fn(*mut RawResult, u64) -> *const c_char;
    column_type = "duckdb_column_type": fn(*mut RawResult, u64) -> i32;
    value_is_null = "duckdb_value_is_null": fn(*mut RawResult, u64, u64) -> bool;
    value_varchar = "duckdb_value_varchar": fn(*mut RawResult, u64, u64) -> *mut c_char;
    free = "duckdb_free": fn(*mut c_void);
    prepare = "duckdb_prepare": fn(Handle, *const c_char, *mut Handle) -> State;
    prepare_error = "duckdb_prepare_error": fn(Handle) -> *const c_char;
    destroy_prepare = "duckdb_destroy_prepare": fn(*mut Handle);
    nparams = "duckdb_nparams": fn(Handle) -> u64;
    prepared_statement_type = "duckdb_prepared_statement_type": fn(Handle) -> i32;
    bind_boolean = "duckdb_bind_boolean": fn(Handle, u64, bool) -> State;
    bind_int64 = "duckdb_bind_int64": fn(Handle, u64, i64) -> State;
    bind_double = "duckdb_bind_double": fn(Handle, u64, f64) -> State;
    bind_varchar = "duckdb_bind_varchar": fn(Handle, u64, *const c_char) -> State;
    bind_null = "duckdb_bind_null": fn(Handle, u64) -> State;
    execute_prepared = "duckdb_execute_prepared": fn(Handle, *mut RawResult) -> State;
    extract_statements = "duckdb_extract_statements": fn(Handle, *const c_char, *mut Handle) -> u64;
    destroy_extracted = "duckdb_destroy_extracted": fn(*mut Handle);
    appender_create = "duckdb_appender_create": fn(Handle, *const c_char, *const c_char, *mut Handle) -> State;
    appender_error = "duckdb_appender_error": fn(Handle) -> *const c_char;
    append_varchar = "duckdb_append_varchar": fn(Handle, *const c_char) -> State;
    append_null = "duckdb_append_null": fn(Handle) -> State;
    appender_end_row = "duckdb_appender_end_row": fn(Handle) -> State;
    appender_close = "duckdb_appender_close": fn(Handle) -> State;
    appender_destroy = "duckdb_appender_destroy": fn(*mut Handle) -> State;
    interrupt = "duckdb_interrupt": fn(Handle);
    get_table_names = "duckdb_get_table_names": fn(Handle, *const c_char, bool) -> Handle;
    get_list_size = "duckdb_get_list_size": fn(Handle) -> u64;
    get_list_child = "duckdb_get_list_child": fn(Handle, u64) -> Handle;
    get_varchar = "duckdb_get_varchar": fn(Handle) -> *mut c_char;
    destroy_value = "duckdb_destroy_value": fn(*mut Handle);
}

// ---------------------------------------------------------------------------
// OS library handle
// ---------------------------------------------------------------------------

struct OsLibrary {
    handle: *mut c_void,
}

// SAFETY: a module handle is a process-wide value usable from any thread.
unsafe impl Send for OsLibrary {}
// SAFETY: as above; symbol lookup is thread-safe on Windows and glibc.
unsafe impl Sync for OsLibrary {}

impl OsLibrary {
    #[cfg(windows)]
    fn open(path: &Path) -> Result<Self, DuckError> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::System::LibraryLoader::{
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
        };
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: `wide` is NUL-terminated and outlives the call.
        let h = unsafe {
            LoadLibraryExW(
                wide.as_ptr(),
                std::ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        };
        if h.is_null() {
            return Err(DuckError::Load(format!(
                "LoadLibraryExW failed: {}",
                std::io::Error::last_os_error()
            )));
        }
        Ok(Self { handle: h })
    }

    #[cfg(unix)]
    fn open(path: &Path) -> Result<Self, DuckError> {
        use std::os::unix::ffi::OsStrExt;
        let c = CString::new(path.as_os_str().as_bytes())
            .map_err(|_| DuckError::Load("path contains NUL".into()))?;
        // SAFETY: `c` is NUL-terminated and outlives the call.
        let h = unsafe { libc::dlopen(c.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
        if h.is_null() {
            // SAFETY: dlerror returns a thread-local string or NULL.
            let msg = unsafe {
                let e = libc::dlerror();
                if e.is_null() {
                    "dlopen failed".to_owned()
                } else {
                    CStr::from_ptr(e).to_string_lossy().into_owned()
                }
            };
            return Err(DuckError::Load(msg));
        }
        Ok(Self { handle: h })
    }

    fn symbol(&self, name_nul: &str) -> Result<*mut c_void, DuckError> {
        #[cfg(windows)]
        // SAFETY: valid module handle; NUL-terminated ASCII name.
        let p = unsafe {
            windows_sys::Win32::System::LibraryLoader::GetProcAddress(
                self.handle,
                name_nul.as_ptr(),
            )
            .map_or(std::ptr::null_mut(), |f| f as *mut c_void)
        };
        #[cfg(unix)]
        // SAFETY: valid dlopen handle; NUL-terminated name.
        let p = unsafe { libc::dlsym(self.handle, name_nul.as_ptr().cast()) };
        if p.is_null() {
            return Err(DuckError::Load(format!(
                "DuckDB function {} not found",
                name_nul.trim_end_matches('\0')
            )));
        }
        Ok(p)
    }
}

// The library stays loaded for the life of the process: DuckDB starts
// background threads that must not outlive their code.

// ---------------------------------------------------------------------------
// Safe wrappers
// ---------------------------------------------------------------------------

/// A loaded, hash-verified DuckDB library.
#[derive(Clone)]
pub struct DuckLib {
    inner: Arc<LibInner>,
}

struct LibInner {
    _lib: OsLibrary,
    api: Api,
    path: PathBuf,
    sha256: String,
}

impl fmt::Debug for DuckLib {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DuckLib")
            .field("path", &self.inner.path)
            .field("sha256", &self.inner.sha256)
            .finish_non_exhaustive()
    }
}

impl DuckLib {
    /// Loads the library at `path` (must be absolute) only if its SHA-256
    /// equals `expected_sha256_hex`.
    pub fn load_verified(path: &Path, expected_sha256_hex: &str) -> Result<Self, DuckError> {
        if !path.is_absolute() {
            return Err(DuckError::Load("the DuckDB path must be absolute".into()));
        }
        harden_dll_search_path();
        // Keep the file open (and, on Windows, locked against changes) until
        // the loader has mapped it.
        let mut held = open_locked(path)?;
        let found = hash_reader(&mut held)?;
        let expected = expected_sha256_hex.to_ascii_lowercase();
        if found != expected {
            return Err(DuckError::HashMismatch { expected, found });
        }
        let lib = OsLibrary::open(path)?;
        drop(held);
        let api = Api::resolve(&lib)?;
        Ok(Self {
            inner: Arc::new(LibInner {
                _lib: lib,
                api,
                path: path.to_owned(),
                sha256: found,
            }),
        })
    }

    /// Loads the library next to the executable, checked against this
    /// platform's pinned hash.
    pub fn load_default() -> Result<Self, DuckError> {
        let expected = expected_sha256()
            .ok_or_else(|| DuckError::Load("no pinned DuckDB build for this platform".into()))?;
        Self::load_verified(&default_library_path()?, expected)
    }

    /// DuckDB's own version string.
    #[must_use]
    pub fn version(&self) -> String {
        // SAFETY: returns a static NUL-terminated string.
        unsafe { cstr((self.inner.api.library_version)()) }
    }

    /// The verified hash.
    #[must_use]
    pub fn sha256(&self) -> &str {
        &self.inner.sha256
    }

    /// The loaded path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.inner.path
    }

    /// Opens an in-memory database with exactly these settings, applied in
    /// order before the database starts.
    pub fn open_in_memory(&self, settings: &[(String, String)]) -> Result<Database, DuckError> {
        let api = &self.inner.api;
        let mut config: Handle = std::ptr::null_mut();
        // SAFETY: out-pointer to a local.
        if unsafe { (api.create_config)(&mut config) } != SUCCESS {
            // SAFETY: destroy is required even on failure.
            unsafe { (api.destroy_config)(&mut config) };
            return Err(DuckError::Db("cannot create DuckDB config".into()));
        }
        let guard = ConfigGuard { api, config };
        for (k, v) in settings {
            let (ck, cv) = (c_string(k)?, c_string(v)?);
            // SAFETY: valid config, NUL-terminated strings alive for the call.
            if unsafe { (api.set_config)(guard.config, ck.as_ptr(), cv.as_ptr()) } != SUCCESS {
                return Err(DuckError::Db(format!("DuckDB refused setting {k}")));
            }
        }
        let mut db: Handle = std::ptr::null_mut();
        let mut err: *mut c_char = std::ptr::null_mut();
        let path = c_string(":memory:")?;
        // SAFETY: out-pointers to locals; config valid.
        let st = unsafe { (api.open_ext)(path.as_ptr(), &mut db, guard.config, &mut err) };
        if st != SUCCESS {
            // SAFETY: `err` is NULL or a DuckDB allocation freed with duckdb_free.
            let msg = unsafe {
                let m = cstr(err);
                if !err.is_null() {
                    (api.free)(err.cast());
                }
                m
            };
            return Err(DuckError::Db(format!("cannot open DuckDB: {msg}")));
        }
        Ok(Database {
            lib: self.clone(),
            db,
        })
    }
}

struct ConfigGuard<'a> {
    api: &'a Api,
    config: Handle,
}

impl Drop for ConfigGuard<'_> {
    fn drop(&mut self) {
        // SAFETY: config was created by create_config.
        unsafe { (self.api.destroy_config)(&mut self.config) };
    }
}

fn c_string(s: &str) -> Result<CString, DuckError> {
    CString::new(s).map_err(|_| DuckError::Db("text contains NUL".into()))
}

/// Copies a C string; NULL becomes "".
///
/// # Safety
/// `p` is NULL or a valid NUL-terminated string.
unsafe fn cstr(p: *const c_char) -> String {
    if p.is_null() {
        String::new()
    } else {
        // SAFETY: guaranteed by the caller.
        unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
    }
}

/// An open DuckDB database.
pub struct Database {
    lib: DuckLib,
    db: Handle,
}

impl fmt::Debug for Database {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Database").finish_non_exhaustive()
    }
}

impl Drop for Database {
    fn drop(&mut self) {
        // SAFETY: db was opened by open_ext; connections hold a DuckLib clone,
        // and DuckDB keeps the instance alive until its last connection closes.
        unsafe { (self.lib.inner.api.close)(&mut self.db) };
    }
}

impl Database {
    /// Opens a connection.
    pub fn connect(&self) -> Result<Connection, DuckError> {
        let mut conn: Handle = std::ptr::null_mut();
        // SAFETY: db valid; out-pointer to a local.
        if unsafe { (self.lib.inner.api.connect)(self.db, &mut conn) } != SUCCESS {
            return Err(DuckError::Db("cannot connect".into()));
        }
        Ok(Connection {
            lib: self.lib.clone(),
            conn,
        })
    }
}

/// A DuckDB connection. Not shared between threads.
pub struct Connection {
    lib: DuckLib,
    conn: Handle,
}

impl fmt::Debug for Connection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Connection").finish_non_exhaustive()
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        // SAFETY: conn came from connect.
        unsafe { (self.lib.inner.api.disconnect)(&mut self.conn) };
    }
}

/// Stops the query running on one connection from another thread.
pub struct Interrupter {
    lib: DuckLib,
    conn: Handle,
}

// SAFETY: `duckdb_interrupt` only sets an atomic flag on the connection's
// client context and is documented as callable from any thread. The handle
// stays valid because the engine joins the watchdog before the connection
// can be dropped.
unsafe impl Send for Interrupter {}

impl fmt::Debug for Interrupter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Interrupter").finish_non_exhaustive()
    }
}

impl Interrupter {
    /// Asks DuckDB to stop the running query.
    pub fn interrupt(&self) {
        // SAFETY: see the Send impl.
        unsafe { (self.lib.inner.api.interrupt)(self.conn) };
    }
}

/// DuckDB statement kinds this crate distinguishes.
pub const STATEMENT_SELECT: i32 = 1;

/// One bound parameter value.
#[derive(Debug, Clone, PartialEq)]
pub enum Param {
    /// NULL.
    Null,
    /// BOOLEAN.
    Bool(bool),
    /// BIGINT.
    Int(i64),
    /// DOUBLE.
    Float(f64),
    /// VARCHAR.
    Text(String),
}

/// A result cell.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum Cell {
    /// NULL / empty.
    Null(()),
    /// Boolean.
    Bool(bool),
    /// Integer.
    Int(i64),
    /// Other number.
    Number(f64),
    /// Text (also dates, times and other types, as DuckDB formats them).
    Text(String),
}

/// A materialized result.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Rows {
    /// Column names.
    pub columns: Vec<String>,
    /// Column types (DuckDB type names).
    pub types: Vec<String>,
    /// Row-major cells.
    pub rows: Vec<Vec<Cell>>,
}

struct ResultGuard<'a> {
    api: &'a Api,
    raw: RawResult,
}

impl Drop for ResultGuard<'_> {
    fn drop(&mut self) {
        // SAFETY: destroy_result is required after every query/execute.
        unsafe { (self.api.destroy_result)(&mut self.raw) };
    }
}

impl Connection {
    fn api(&self) -> &Api {
        &self.lib.inner.api
    }

    /// Runs SQL text that DocuGrid itself generated (worker start-up and
    /// source registration). Never called with user text.
    pub fn execute_internal(&self, sql: &str) -> Result<Rows, DuckError> {
        let c = c_string(sql)?;
        let mut g = ResultGuard {
            api: self.api(),
            raw: RawResult::zeroed(),
        };
        // SAFETY: valid connection; NUL-terminated SQL; out-pointer to guard.
        let st = unsafe { (self.api().query)(self.conn, c.as_ptr(), &mut g.raw) };
        if st != SUCCESS {
            // SAFETY: result_error reads the failed result.
            return Err(DuckError::Db(unsafe {
                cstr((self.api().result_error)(&mut g.raw))
            }));
        }
        self.read(&mut g, usize::MAX)
    }

    /// Number of statements DuckDB parses from `sql`, or an error.
    pub fn count_statements(&self, sql: &str) -> Result<u64, DuckError> {
        let c = c_string(sql)?;
        let mut ex: Handle = std::ptr::null_mut();
        // SAFETY: valid connection; out-pointer; destroyed below.
        let n = unsafe { (self.api().extract_statements)(self.conn, c.as_ptr(), &mut ex) };
        // SAFETY: must be destroyed even when zero statements were extracted.
        unsafe { (self.api().destroy_extracted)(&mut ex) };
        Ok(n)
    }

    /// Prepares one statement, refuses anything that is not a single `SELECT`,
    /// binds `params` and returns at most `max_rows` rows.
    pub fn query_select(
        &self,
        sql: &str,
        params: &[Param],
        max_rows: usize,
    ) -> Result<Rows, DuckError> {
        // DuckDB rewrites some statements (`PRAGMA x`, `CALL f()`) into
        // SELECTs, so the statement type alone is not enough: the text must
        // also be the shape DocuGrid generates.
        if !(sql.starts_with("SELECT ") || sql.starts_with("WITH ")) {
            return Err(DuckError::Db("only SELECT statements may run".into()));
        }
        if self.count_statements(sql)? != 1 {
            return Err(DuckError::Db("exactly one statement is allowed".into()));
        }
        self.prepared(sql, params, max_rows, |t| t == STATEMENT_SELECT)
            .map(|(rows, _)| rows)
    }

    /// Runs one statement DocuGrid generated with bound values (a
    /// `CREATE TEMP TABLE ... AS` over a compiled pipeline). Never user text.
    pub fn execute_internal_with(&self, sql: &str, params: &[Param]) -> Result<(), DuckError> {
        if self.count_statements(sql)? != 1 {
            return Err(DuckError::Db("exactly one statement is allowed".into()));
        }
        self.prepared(sql, params, 0, |_| true).map(|_| ())
    }

    /// Runs Data panel SQL that both checks already passed: it must prepare
    /// as one `SELECT` with no placeholders. Returns at most `max_rows` rows
    /// and the full row count.
    pub fn query_user_select(&self, sql: &str, max_rows: usize) -> Result<(Rows, u64), DuckError> {
        if self.count_statements(sql)? != 1 {
            return Err(DuckError::Db("exactly one statement is allowed".into()));
        }
        self.prepared(sql, &[], max_rows, |t| t == STATEMENT_SELECT)
    }

    /// Runs a Data panel change to a SQL table that both checks already
    /// passed: it must prepare as one statement of type `expected` with no
    /// placeholders. Returns the rows DuckDB reports changed (0 for DDL).
    pub fn execute_user_change(&self, sql: &str, expected: i32) -> Result<u64, DuckError> {
        if self.count_statements(sql)? != 1 {
            return Err(DuckError::Db("exactly one statement is allowed".into()));
        }
        let (rows, _) = self.prepared(sql, &[], 1, |t| t == expected)?;
        Ok(match rows.rows.first().and_then(|r| r.first()) {
            Some(Cell::Int(n)) if expected != 7 && expected != 9 => u64::try_from(*n).unwrap_or(0),
            _ => 0,
        })
    }

    /// The tables DuckDB's own parser finds in `sql` (qualified, as DuckDB
    /// writes them), or `None` when it cannot tell.
    pub fn table_names(&self, sql: &str) -> Result<Option<Vec<String>>, DuckError> {
        let api = self.api();
        let c = c_string(sql)?;
        // SAFETY: valid connection; NUL-terminated SQL. The value is a
        // VARCHAR list owned by us and destroyed below.
        let mut v = unsafe { (api.get_table_names)(self.conn, c.as_ptr(), true) };
        if v.is_null() {
            return Ok(None);
        }
        let mut out = Vec::new();
        // SAFETY: `v` is a live list value; indices are below its size; each
        // child and string is freed as DuckDB documents.
        unsafe {
            let n = (api.get_list_size)(v);
            for i in 0..n {
                let mut child = (api.get_list_child)(v, i);
                if child.is_null() {
                    (api.destroy_value)(&mut v);
                    return Ok(None);
                }
                let p = (api.get_varchar)(child);
                out.push(cstr(p));
                if !p.is_null() {
                    (api.free)(p.cast());
                }
                (api.destroy_value)(&mut child);
            }
            (api.destroy_value)(&mut v);
        }
        Ok(Some(out))
    }

    /// A handle another thread can use to stop the query running on this
    /// connection (the SQL time limit).
    #[must_use]
    pub fn interrupter(&self) -> Interrupter {
        Interrupter {
            lib: self.lib.clone(),
            conn: self.conn,
        }
    }

    fn prepared(
        &self,
        sql: &str,
        params: &[Param],
        max_rows: usize,
        type_ok: impl Fn(i32) -> bool,
    ) -> Result<(Rows, u64), DuckError> {
        let api = self.api();
        let c = c_string(sql)?;
        let mut stmt: Handle = std::ptr::null_mut();
        struct StmtGuard<'a>(&'a Api, Handle);
        impl Drop for StmtGuard<'_> {
            fn drop(&mut self) {
                // SAFETY: required even if prepare failed.
                unsafe { (self.0.destroy_prepare)(&mut self.1) };
            }
        }
        // SAFETY: valid connection; out-pointer.
        let st = unsafe { (api.prepare)(self.conn, c.as_ptr(), &mut stmt) };
        let guard = StmtGuard(api, stmt);
        if st != SUCCESS {
            // SAFETY: prepare_error reads the statement.
            return Err(DuckError::Db(unsafe { cstr((api.prepare_error)(guard.1)) }));
        }
        // SAFETY: statement prepared.
        if !type_ok(unsafe { (api.prepared_statement_type)(guard.1) }) {
            return Err(DuckError::Db(
                "DuckDB reads this as a different kind of statement".into(),
            ));
        }
        // SAFETY: statement prepared.
        let n = unsafe { (api.nparams)(guard.1) };
        if n != params.len() as u64 {
            return Err(DuckError::Db(format!(
                "statement expects {n} values, {} given",
                params.len()
            )));
        }
        for (i, p) in params.iter().enumerate() {
            let idx = i as u64 + 1;
            // SAFETY: statement prepared; index in 1..=n; strings alive for the call.
            let st = unsafe {
                match p {
                    Param::Null => (api.bind_null)(guard.1, idx),
                    Param::Bool(b) => (api.bind_boolean)(guard.1, idx, *b),
                    Param::Int(v) => (api.bind_int64)(guard.1, idx, *v),
                    Param::Float(v) => (api.bind_double)(guard.1, idx, *v),
                    Param::Text(s) => {
                        let cs = c_string(s)?;
                        (api.bind_varchar)(guard.1, idx, cs.as_ptr())
                    }
                }
            };
            if st != SUCCESS {
                return Err(DuckError::Db(format!("cannot bind value {idx}")));
            }
        }
        let mut g = ResultGuard {
            api,
            raw: RawResult::zeroed(),
        };
        // SAFETY: statement prepared and bound; out-pointer to guard.
        let st = unsafe { (api.execute_prepared)(guard.1, &mut g.raw) };
        if st != SUCCESS {
            // SAFETY: reads the failed result.
            return Err(DuckError::Db(unsafe {
                cstr((api.result_error)(&mut g.raw))
            }));
        }
        // SAFETY: successful, live result.
        let total = unsafe { (api.row_count)(&mut g.raw) };
        Ok((self.read(&mut g, max_rows)?, total))
    }

    fn read(&self, g: &mut ResultGuard<'_>, max_rows: usize) -> Result<Rows, DuckError> {
        let api = self.api();
        let raw: *mut RawResult = &mut g.raw;
        // SAFETY: `raw` is a successful, live result for all calls below;
        // indices stay within the counts DuckDB reports.
        unsafe {
            let ncols = (api.column_count)(raw);
            let nrows = (api.row_count)(raw).min(max_rows as u64);
            let mut columns = Vec::with_capacity(ncols as usize);
            let mut types = Vec::with_capacity(ncols as usize);
            let mut kinds = Vec::with_capacity(ncols as usize);
            for c in 0..ncols {
                columns.push(cstr((api.column_name)(raw, c)));
                let t = (api.column_type)(raw, c);
                kinds.push(t);
                types.push(type_name(t).to_owned());
            }
            let mut rows = Vec::with_capacity(nrows as usize);
            for r in 0..nrows {
                let mut row = Vec::with_capacity(ncols as usize);
                for (c, &kind) in kinds.iter().enumerate() {
                    let c = c as u64;
                    if (api.value_is_null)(raw, c, r) {
                        row.push(Cell::Null(()));
                        continue;
                    }
                    let p = (api.value_varchar)(raw, c, r);
                    let s = cstr(p);
                    if !p.is_null() {
                        (api.free)(p.cast());
                    }
                    row.push(to_cell(kind, s));
                }
                rows.push(row);
            }
            Ok(Rows {
                columns,
                types,
                rows,
            })
        }
    }

    /// Creates an appender for table `table` (in the default schema).
    pub fn appender(&self, table: &str) -> Result<Appender<'_>, DuckError> {
        let t = c_string(table)?;
        let mut a: Handle = std::ptr::null_mut();
        // SAFETY: valid connection; NULL schema = default; out-pointer.
        let st = unsafe {
            (self.api().appender_create)(self.conn, std::ptr::null(), t.as_ptr(), &mut a)
        };
        let app = Appender { conn: self, app: a };
        if st != SUCCESS {
            return Err(DuckError::Db(app.error()));
        }
        Ok(app)
    }
}

/// Bulk row appender (used for pasted data and Excel sheets).
pub struct Appender<'c> {
    conn: &'c Connection,
    app: Handle,
}

impl fmt::Debug for Appender<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Appender").finish_non_exhaustive()
    }
}

impl Appender<'_> {
    fn error(&self) -> String {
        // SAFETY: appender handle (possibly invalidated, still readable).
        unsafe { cstr((self.conn.api().appender_error)(self.app)) }
    }

    /// Appends one row; `None` is NULL. DuckDB casts text to the column type.
    pub fn row(&mut self, values: &[Option<&str>]) -> Result<(), DuckError> {
        let api = self.conn.api();
        for v in values {
            // SAFETY: live appender; strings alive for the call.
            let st = unsafe {
                match v {
                    None => (api.append_null)(self.app),
                    Some(s) => {
                        let c = c_string(s)?;
                        (api.append_varchar)(self.app, c.as_ptr())
                    }
                }
            };
            if st != SUCCESS {
                return Err(DuckError::Db(self.error()));
            }
        }
        // SAFETY: live appender.
        if unsafe { (api.appender_end_row)(self.app) } != SUCCESS {
            return Err(DuckError::Db(self.error()));
        }
        Ok(())
    }

    /// Flushes and closes.
    pub fn finish(mut self) -> Result<(), DuckError> {
        let api = self.conn.api();
        // SAFETY: live appender.
        let st = unsafe { (api.appender_close)(self.app) };
        let err = (st != SUCCESS).then(|| self.error());
        // SAFETY: destroy after close; set to NULL so Drop does nothing.
        unsafe { (api.appender_destroy)(&mut self.app) };
        self.app = std::ptr::null_mut();
        err.map_or(Ok(()), |e| Err(DuckError::Db(e)))
    }
}

impl Drop for Appender<'_> {
    fn drop(&mut self) {
        if !self.app.is_null() {
            // SAFETY: appender created by appender_create.
            unsafe { (self.conn.api().appender_destroy)(&mut self.app) };
        }
    }
}

fn type_name(t: i32) -> &'static str {
    match t {
        1 => "BOOLEAN",
        2 => "TINYINT",
        3 => "SMALLINT",
        4 => "INTEGER",
        5 => "BIGINT",
        6 => "UTINYINT",
        7 => "USMALLINT",
        8 => "UINTEGER",
        9 => "UBIGINT",
        10 => "FLOAT",
        11 => "DOUBLE",
        12 | 20 | 21 | 22 => "TIMESTAMP",
        31 => "TIMESTAMP WITH TIME ZONE",
        13 => "DATE",
        14 | 30 | 39 => "TIME",
        15 => "INTERVAL",
        16 => "HUGEINT",
        32 => "UHUGEINT",
        17 => "VARCHAR",
        18 => "BLOB",
        19 => "DECIMAL",
        23 => "ENUM",
        24 => "LIST",
        25 => "STRUCT",
        26 => "MAP",
        33 => "ARRAY",
        27 => "UUID",
        36 => "NULL",
        _ => "OTHER",
    }
}

fn to_cell(kind: i32, s: String) -> Cell {
    match kind {
        1 => Cell::Bool(s == "true"),
        2..=9 | 16 | 32 => s
            .parse::<i64>()
            .map(Cell::Int)
            .or_else(|_| s.parse::<f64>().map(Cell::Number))
            .unwrap_or(Cell::Text(s)),
        10 | 11 | 19 => match s.parse::<f64>() {
            Ok(f) if f.is_finite() => Cell::Number(f),
            _ => Cell::Text(s),
        },
        _ => Cell::Text(s),
    }
}
