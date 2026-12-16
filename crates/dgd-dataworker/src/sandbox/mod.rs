//! Starting the worker in a sandbox, and inspecting the sandbox from inside.
//!
//! **Windows** (the shipping platform), see [`windows`]: the worker runs in
//! an **AppContainer** with no capabilities (part 4b-6c): no network, not
//! even to this PC, and no access to the user's files, only to its own spill
//! folder and the program files it needs. If Windows cannot start it there,
//! it falls back to the Phase 2 sandbox: a restricted copy of the user's
//! token (all privileges removed) at **Low** integrity. Either way it runs
//! inside a Job Object that caps memory, CPU and process count and
//! kills the worker when DocuGrid closes, with process mitigation policies
//! on, and inherits only its three pipe handles.
//!
//! **Linux** is for development and CI only: the worker is an ordinary child
//! process with a cleared environment. There is no memory cap; tests read
//! the peak resident size (`VmHWM`) instead.

use std::path::PathBuf;

#[cfg(not(windows))]
mod unix;
#[cfg(windows)]
pub mod windows;

#[cfg(not(windows))]
pub use unix::{
    Process, app_container, child_process_blocked, documents_write_blocked, in_job,
    integrity_level, spawn,
};
#[cfg(windows)]
pub use windows::{
    Process, app_container, child_process_blocked, documents_write_blocked, in_job,
    integrity_level, spawn,
};

/// How the worker process is isolated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Isolation {
    /// Windows AppContainer with no capabilities, Low integrity, Job Object.
    AppContainer,
    /// The Phase 2 sandbox (restricted token, Low integrity, Job Object):
    /// used when Windows refuses the AppContainer.
    LowIntegrity,
    /// No sandbox (Linux and macOS development builds).
    None,
}

impl Isolation {
    /// Short English label for the status panel.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::AppContainer => "AppContainer (no network, no access to your files)",
            Self::LowIntegrity => "Low integrity (fallback: network not blocked)",
            Self::None => "none (development build)",
        }
    }
}

/// Job Object memory cap (blueprint §4.1: 512 MB).
pub const DEFAULT_MEMORY_BYTES: u64 = 512 * 1024 * 1024;
/// Job Object CPU cap, percent of all cores.
pub const DEFAULT_CPU_PERCENT: u32 = 50;

/// Limits for the worker process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Committed-memory cap for the process (and the job).
    pub memory_bytes: u64,
    /// Hard CPU cap, 1..=100 percent of the machine.
    pub cpu_percent: u32,
    /// Start the worker in its AppContainer (Windows; on by default). Tests
    /// switch it off to check the fallback sandbox.
    pub app_container: bool,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            memory_bytes: DEFAULT_MEMORY_BYTES,
            cpu_percent: DEFAULT_CPU_PERCENT,
            app_container: true,
        }
    }
}

/// A started worker: its pipes and its process.
#[derive(Debug)]
pub struct Spawned {
    /// The worker's stdin.
    pub stdin: std::io::PipeWriter,
    /// The worker's stdout.
    pub stdout: std::io::PipeReader,
    /// The worker's stderr.
    pub stderr: std::io::PipeReader,
    /// The process.
    pub process: Process,
}

/// A fresh, private spill folder for one worker. On Windows it is created
/// under `%LOCALAPPDATA%\DocuGrid\dataworker\` and labelled Low integrity so
/// the worker may write there (and nowhere else in the profile).
pub fn create_spill_dir() -> std::io::Result<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("DocuGrid")
            .join("dataworker")
    } else {
        std::env::temp_dir().join("docugrid-dataworker")
    };
    let mut nonce = [0u8; 8];
    getrandom::fill(&mut nonce).map_err(|e| std::io::Error::other(e.to_string()))?;
    let name: String = nonce.iter().map(|b| format!("{b:02x}")).collect();
    let dir = base.join(format!("{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    #[cfg(windows)]
    windows::label_low_integrity(&dir)?;
    Ok(dir)
}
