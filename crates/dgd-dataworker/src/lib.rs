//! The DocuGrid data worker: DuckDB in a separate, low-privilege process.
//!
//! The desktop app never links DuckDB. It starts `docugrid-dataworker.exe`
//! through [`client::Worker`], which on Windows puts the child in a Job
//! Object (512 MB, CPU cap, one process, kill on close) with a restricted,
//! Low-integrity token. The worker loads `duckdb.dll` by absolute path after
//! checking its SHA-256, opens an in-memory database with external access
//! off and the configuration locked, and accepts only typed requests: the
//! Visual Pipeline AST, never SQL text.

pub mod client;
pub mod duck;
pub mod engine;
#[cfg(feature = "fixtures")]
pub mod fixtures;
pub mod ingest;
pub mod protocol;
pub use dgd_sandbox as sandbox;
pub mod worker;
