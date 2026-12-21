//! Starting a DocuGrid helper process (a "worker") in a sandbox, and
//! inspecting the sandbox from inside.
//!
//! Two workers use it: the data worker (DuckDB, Phase 2) and the render
//! worker (Typst, Phase 6). Each has its own [`Profile`]: its own Windows
//! AppContainer and the program files it may run.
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
    integrity_level, own_memory_bytes, own_peak_memory_bytes, spawn,
};
#[cfg(windows)]
pub use windows::{
    Process, app_container, child_process_blocked, documents_write_blocked, in_job,
    integrity_level, own_memory_bytes, own_peak_memory_bytes, spawn,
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

/// Which worker a sandbox is for: its Windows AppContainer and the program
/// files next to the worker that it may read and run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Profile {
    /// AppContainer name (at most 64 characters, no spaces).
    pub name: &'static str,
    /// Name Windows shows for the AppContainer.
    pub display: &'static str,
    /// Description Windows keeps with the AppContainer.
    pub description: &'static str,
    /// Files in the worker's folder it needs besides itself (read and run).
    pub program_files: &'static [&'static str],
    /// Name of its private work folders (`%LOCALAPPDATA%\DocuGrid\<name>`).
    pub work_folder: &'static str,
}

/// The data worker (DuckDB).
pub const DATA_WORKER: Profile = Profile {
    name: "DocuGrid.DataWorker",
    display: "DocuGrid data worker",
    description: "Runs DocuGrid's data engine with no network and no access to your files",
    program_files: &["duckdb.dll"],
    work_folder: "dataworker",
};

/// The render worker (Typst layout, PDF and preview pages).
pub const RENDER_WORKER: Profile = Profile {
    name: "DocuGrid.RenderWorker",
    display: "DocuGrid render worker",
    description: "Lays out DocuGrid documents with no network and no access to your files",
    program_files: &[],
    work_folder: "renderworker",
};

/// What `Process::relaxed` says when an older Windows refused the CPU cap.
pub const RELAXED_CPU: &str = "CPU cap";
/// What `Process::relaxed` says when an older Windows refused the IME UI
/// restriction.
pub const RELAXED_IME: &str = "IME UI restriction";
/// What `Process::relaxed` says when an older Windows refused the newer
/// process mitigations.
pub const RELAXED_MITIGATIONS: &str =
    "newer process mitigations (non-system fonts, image-load rules, System32 first)";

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
    /// Which worker this is.
    pub profile: Profile,
    /// Test hook: act as if this Windows were an old Windows 10 build that
    /// refuses the newer settings, so the fallback that drops them runs on
    /// a new Windows too. Never set in the app.
    #[doc(hidden)]
    pub pretend_old_windows: bool,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            memory_bytes: DEFAULT_MEMORY_BYTES,
            cpu_percent: DEFAULT_CPU_PERCENT,
            app_container: true,
            profile: DATA_WORKER,
            pretend_old_windows: false,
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

/// A fresh, private spill folder for one data worker (see
/// [`create_work_dir`]).
pub fn create_spill_dir() -> std::io::Result<PathBuf> {
    create_work_dir(&DATA_WORKER)
}

/// A fresh, private work folder for one worker. On Windows it is created
/// under `%LOCALAPPDATA%\DocuGrid\<work folder>\` and labelled Low integrity
/// so the worker may write there (and nowhere else in the profile).
pub fn create_work_dir(profile: &Profile) -> std::io::Result<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("DocuGrid")
            .join(profile.work_folder)
    } else {
        std::env::temp_dir().join(format!("docugrid-{}", profile.work_folder))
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
