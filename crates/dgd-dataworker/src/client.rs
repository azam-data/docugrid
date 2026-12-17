//! The app side: start the worker in its sandbox and talk to it.

use std::collections::VecDeque;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use docugrid_pipeline::ExternalPath;

use crate::protocol::{
    EngineSettings, FrameError, InputCopy, MAX_RESPONSE_BYTES, Request, Response, read_frame,
    write_frame,
};
use crate::sandbox::{self, Limits, Process};

/// File name of the worker executable.
pub const WORKER_FILE_NAME: &str = if cfg!(windows) {
    "docugrid-dataworker.exe"
} else {
    "docugrid-dataworker"
};

/// Where DocuGrid installs the worker: next to the running executable.
pub fn default_worker_path() -> std::io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    Ok(exe
        .parent()
        .ok_or_else(|| std::io::Error::other("executable has no folder"))?
        .join(WORKER_FILE_NAME))
}

/// How to start a worker.
#[derive(Debug, Clone)]
pub struct WorkerOptions {
    /// Absolute path of `docugrid-dataworker(.exe)`.
    pub exe: PathBuf,
    /// Process limits (Windows Job Object).
    pub limits: Limits,
    /// DuckDB settings; `temp_directory` is replaced by the worker's own
    /// spill folder.
    pub settings: EngineSettings,
    /// Longest wait for any one answer before the worker is killed.
    pub timeout: Duration,
}

impl WorkerOptions {
    /// Defaults with the given executable.
    #[must_use]
    pub fn new(exe: PathBuf) -> Self {
        Self {
            exe,
            limits: Limits::default(),
            settings: EngineSettings::default(),
            timeout: Duration::from_secs(120),
        }
    }
}

/// Client-side failure.
#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    /// The worker could not be started.
    #[error("cannot start the data worker: {0}")]
    Start(String),
    /// The worker did not answer in time and was stopped.
    #[error("the data worker took longer than {0:?} and was stopped")]
    Timeout(Duration),
    /// The worker exited or broke the protocol.
    #[error("the data worker stopped unexpectedly (exit code {code:?}){detail}")]
    Crashed {
        /// Exit code, if known.
        code: Option<i32>,
        /// Last lines of its error output, prefixed with ": ".
        detail: String,
    },
    /// The worker answered with an error.
    #[error("{0}")]
    Worker(String),
}

/// A running, sandboxed worker.
#[derive(Debug)]
pub struct Worker {
    stdin: Option<std::io::PipeWriter>,
    rx: Receiver<Result<Response, FrameError>>,
    process: Process,
    stderr: Arc<Mutex<VecDeque<u8>>>,
    spill: PathBuf,
    timeout: Duration,
    duckdb_version: String,
    duckdb_sha256: String,
    inputs: Vec<LocalCopy>,
}

/// One approved file, its private copy, and the size and time it had when
/// it was last copied.
#[derive(Debug)]
struct LocalCopy {
    wire: InputCopy,
    stamp: Option<(u64, std::time::SystemTime)>,
}

fn stamp(path: &Path) -> Option<(u64, std::time::SystemTime)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()?))
}

/// Copies `from` over `to` through a temporary name, so the worker never
/// sees a half-written copy.
fn copy_over(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut tmp = to.as_os_str().to_owned();
    tmp.push(".new");
    let tmp = PathBuf::from(tmp);
    std::fs::copy(from, &tmp)?;
    std::fs::rename(&tmp, to).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// The copy's file name: a number and the original's last extension (DuckDB
/// reads `.gz` by its name), never the original name.
fn copy_name(n: usize, original: &ExternalPath) -> String {
    let ext: String = original
        .file_name()
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .filter(|e| !e.is_empty() && e.len() <= 8 && e.bytes().all(|b| b.is_ascii_alphanumeric()))
        .unwrap_or_else(|| "dat".into());
    format!("{n:03}.{ext}")
}

/// Copies every approved file that exists into `spill/inputs`. A file that
/// is missing, or whose copy path is not a valid path, keeps its own path
/// (and the worker reports it as unreadable when it is used).
fn make_copies(spill: &Path, approved: &[ExternalPath]) -> std::io::Result<Vec<LocalCopy>> {
    let dir = spill.join("inputs");
    std::fs::create_dir_all(&dir)?;
    let mut out = Vec::new();
    for (n, path) in approved.iter().enumerate() {
        let original = Path::new(path.as_str());
        let Some(st) = stamp(original) else { continue };
        let target = dir.join(copy_name(n, path));
        let Some(copy) = target.to_str().and_then(|t| ExternalPath::new(t).ok()) else {
            continue;
        };
        copy_over(original, &target).map_err(|e| {
            std::io::Error::new(e.kind(), format!("cannot read {}: {e}", path.file_name()))
        })?;
        out.push(LocalCopy {
            wire: InputCopy {
                path: path.clone(),
                copy,
            },
            stamp: Some(st),
        });
    }
    Ok(out)
}

const STDERR_KEEP: usize = 64 * 1024;

impl Worker {
    /// Starts a worker and waits for DuckDB to load and lock.
    pub fn start(mut opts: WorkerOptions) -> Result<Self, ClientError> {
        if !opts.exe.is_absolute() {
            return Err(ClientError::Start("worker path must be absolute".into()));
        }
        let spill = sandbox::create_spill_dir().map_err(|e| ClientError::Start(e.to_string()))?;
        opts.settings.temp_directory = Some(spill.to_string_lossy().into_owned());
        let spawned = sandbox::spawn(&opts.exe, &[OsStr::new("--worker")], &opts.limits, &spill)
            .map_err(|e| {
                let _ = std::fs::remove_dir_all(&spill);
                ClientError::Start(e.to_string())
            })?;
        let (tx, rx) = channel();
        let mut out = spawned.stdout;
        std::thread::Builder::new()
            .name("dataworker-read".into())
            .spawn(move || {
                loop {
                    let r = read_frame::<Response>(&mut out, MAX_RESPONSE_BYTES);
                    let stop = r.is_err();
                    if tx.send(r).is_err() || stop {
                        break;
                    }
                }
            })
            .map_err(|e| ClientError::Start(e.to_string()))?;
        let stderr = Arc::new(Mutex::new(VecDeque::new()));
        let tail = Arc::clone(&stderr);
        let mut err = spawned.stderr;
        std::thread::Builder::new()
            .name("dataworker-stderr".into())
            .spawn(move || {
                use std::io::Read;
                let mut buf = [0u8; 4096];
                while let Ok(n) = err.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    if let Ok(mut t) = tail.lock() {
                        t.extend(&buf[..n]);
                        let extra = t.len().saturating_sub(STDERR_KEEP);
                        t.drain(..extra);
                    }
                }
            })
            .map_err(|e| ClientError::Start(e.to_string()))?;
        let mut w = Self {
            stdin: Some(spawned.stdin),
            rx,
            process: spawned.process,
            stderr,
            spill,
            timeout: opts.timeout,
            duckdb_version: String::new(),
            duckdb_sha256: String::new(),
            inputs: Vec::new(),
        };
        w.inputs = make_copies(&w.spill, &opts.settings.allowed_paths)
            .map_err(|e| ClientError::Start(e.to_string()))?;
        opts.settings.inputs = w.inputs.iter().map(|c| c.wire.clone()).collect();
        match w.request(&Request::Hello {
            settings: opts.settings,
        })? {
            Response::Ready {
                duckdb_version,
                duckdb_sha256,
            } => {
                w.duckdb_version = duckdb_version;
                w.duckdb_sha256 = duckdb_sha256;
                Ok(w)
            }
            other => Err(ClientError::Start(format!("unexpected answer {other:?}"))),
        }
    }

    /// DuckDB version the worker loaded.
    #[must_use]
    pub fn duckdb_version(&self) -> &str {
        &self.duckdb_version
    }

    /// SHA-256 of the DuckDB library the worker verified and loaded.
    #[must_use]
    pub fn duckdb_sha256(&self) -> &str {
        &self.duckdb_sha256
    }

    /// Worker process ID.
    #[must_use]
    pub fn pid(&self) -> u32 {
        self.process.id()
    }

    /// Whether the worker runs in the OS sandbox (Windows).
    #[must_use]
    pub fn sandboxed(&self) -> bool {
        self.process.sandboxed()
    }

    /// How the worker is isolated (see [`sandbox::Isolation`]).
    #[must_use]
    pub fn isolation(&self) -> sandbox::Isolation {
        self.process.isolation()
    }

    /// Why the worker is not in an AppContainer, if it fell back.
    #[must_use]
    pub fn fallback_reason(&self) -> Option<&str> {
        self.process.fallback_reason()
    }

    /// Sandbox settings this Windows version refused and that were left
    /// out (older Windows 10 builds).
    #[must_use]
    pub fn relaxed(&self) -> &[&'static str] {
        self.process.relaxed()
    }

    /// Refreshes the private copy of every approved file that changed since
    /// it was copied; a file that is gone loses its copy too, so reads fail
    /// as they would on the file itself.
    fn sync_inputs(&mut self) -> Result<(), ClientError> {
        for c in &mut self.inputs {
            let original = Path::new(c.wire.path.as_str());
            let now = stamp(original);
            if now == c.stamp {
                continue;
            }
            let copy = Path::new(c.wire.copy.as_str());
            match now {
                None => {
                    let _ = std::fs::remove_file(copy);
                }
                Some(_) => copy_over(original, copy).map_err(|e| {
                    ClientError::Worker(format!("cannot read {}: {e}", c.wire.path.file_name()))
                })?,
            }
            c.stamp = now;
        }
        Ok(())
    }

    /// Worker messages name the private copies; show the user's own paths.
    fn user_paths(&self, mut message: String) -> String {
        for c in &self.inputs {
            message = message.replace(c.wire.copy.as_str(), c.wire.path.as_str());
        }
        message
    }

    /// The worker's spill folder.
    #[must_use]
    pub fn spill_dir(&self) -> &Path {
        &self.spill
    }

    /// Peak memory the worker used so far.
    pub fn peak_memory_bytes(&mut self) -> Option<u64> {
        self.process.peak_memory_bytes()
    }

    /// The memory cap the Job Object enforces (Windows).
    #[cfg(windows)]
    #[must_use]
    pub fn job_memory_limit(&self) -> Option<u64> {
        self.process.job_memory_limit()
    }

    fn stderr_tail(&self) -> String {
        let t = self
            .stderr
            .lock()
            .map(|t| t.iter().copied().collect::<Vec<u8>>());
        let s = String::from_utf8_lossy(&t.unwrap_or_default())
            .trim()
            .to_owned();
        if s.is_empty() {
            String::new()
        } else {
            let lines: Vec<&str> = s.lines().rev().take(5).collect();
            format!(
                ": {}",
                lines.into_iter().rev().collect::<Vec<_>>().join(" / ")
            )
        }
    }

    fn crashed(&mut self) -> ClientError {
        let code = self
            .process
            .wait_timeout(Duration::from_secs(2))
            .ok()
            .flatten();
        // Give the stderr thread a moment to drain.
        std::thread::sleep(Duration::from_millis(50));
        ClientError::Crashed {
            code,
            detail: self.stderr_tail(),
        }
    }

    /// Sends a request and waits for its answer. A worker error becomes
    /// [`ClientError::Worker`]; a timeout kills the worker.
    pub fn request(&mut self, req: &Request) -> Result<Response, ClientError> {
        let t = self.timeout;
        self.request_within(req, t)
    }

    /// Like [`Worker::request`], with its own time limit. Data panel SQL
    /// waits its own limit plus 5 seconds: the worker interrupts the query at
    /// its limit, and if it still has not answered the worker is killed.
    pub fn request_within(
        &mut self,
        req: &Request,
        timeout: Duration,
    ) -> Result<Response, ClientError> {
        if self.stdin.is_none() {
            return Err(ClientError::Crashed {
                code: None,
                detail: ": already stopped".into(),
            });
        }
        self.sync_inputs()?;
        let Some(stdin) = self.stdin.as_mut() else {
            return Err(self.crashed());
        };
        if write_frame(stdin, req).is_err() {
            return Err(self.crashed());
        }
        match self.rx.recv_timeout(timeout) {
            Ok(Ok(Response::Error { message })) => {
                Err(ClientError::Worker(self.user_paths(message)))
            }
            Ok(Ok(r)) => Ok(r),
            Ok(Err(_)) | Err(RecvTimeoutError::Disconnected) => Err(self.crashed()),
            Err(RecvTimeoutError::Timeout) => {
                self.process.kill();
                self.stdin = None;
                Err(ClientError::Timeout(timeout))
            }
        }
    }

    /// Asks the worker to exit, then makes sure it has.
    pub fn shutdown(mut self) -> Option<i32> {
        if let Some(mut s) = self.stdin.take() {
            let _ = write_frame(&mut s, &Request::Shutdown);
        }
        match self.process.wait_timeout(Duration::from_secs(5)) {
            Ok(Some(code)) => Some(code),
            _ => {
                self.process.kill();
                None
            }
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stdin = None;
        if !matches!(
            self.process.wait_timeout(Duration::from_millis(500)),
            Ok(Some(_))
        ) {
            self.process.kill();
        }
        let _ = std::fs::remove_dir_all(&self.spill);
    }
}
