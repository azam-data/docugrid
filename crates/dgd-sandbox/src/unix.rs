//! Development-only worker start-up on Linux and macOS (no sandbox).

use std::ffi::OsStr;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use super::{Limits, Spawned};

/// A worker process (unsandboxed).
#[derive(Debug)]
pub struct Process {
    child: Child,
    peak: u64,
}

impl Process {
    /// Process ID.
    #[must_use]
    pub fn id(&self) -> u32 {
        self.child.id()
    }

    /// Whether the process runs in a sandbox (never, here).
    #[must_use]
    pub fn sandboxed(&self) -> bool {
        false
    }

    /// How the process is isolated (not at all, here).
    #[must_use]
    pub fn isolation(&self) -> super::Isolation {
        super::Isolation::None
    }

    /// Why the AppContainer was not used (it does not exist here).
    #[must_use]
    pub fn fallback_reason(&self) -> Option<&str> {
        None
    }

    /// Settings left out on an older Windows (none, here).
    #[must_use]
    pub fn relaxed(&self) -> &[&'static str] {
        &[]
    }

    /// Waits up to `timeout`; `Some(exit code)` once it has exited.
    pub fn wait_timeout(&mut self, timeout: Duration) -> std::io::Result<Option<i32>> {
        let end = Instant::now() + timeout;
        loop {
            self.sample();
            if let Some(st) = self.child.try_wait()? {
                return Ok(Some(st.code().unwrap_or(-1)));
            }
            if Instant::now() >= end {
                return Ok(None);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Kills the process.
    pub fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    fn sample(&mut self) {
        if let Ok(s) = std::fs::read_to_string(format!("/proc/{}/status", self.child.id()))
            && let Some(kb) = s
                .lines()
                .find_map(|l| l.strip_prefix("VmHWM:"))
                .and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<u64>().ok())
        {
            self.peak = self.peak.max(kb * 1024);
        }
    }

    /// Peak resident memory seen so far (Linux: `VmHWM`), if known.
    pub fn peak_memory_bytes(&mut self) -> Option<u64> {
        self.sample();
        (self.peak > 0).then_some(self.peak)
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            self.kill();
        }
    }
}

/// Peak memory of this process (Linux: `VmHWM`), for the release checks.
#[must_use]
pub fn own_peak_memory_bytes() -> Option<u64> {
    let s = std::fs::read_to_string("/proc/self/status").ok()?;
    let kb = s
        .lines()
        .find_map(|l| l.strip_prefix("VmHWM:"))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<u64>().ok())?;
    Some(kb * 1024)
}

/// Memory this process uses now (Linux: resident, `VmRSS`).
#[must_use]
pub fn own_memory_bytes() -> Option<u64> {
    let s = std::fs::read_to_string("/proc/self/status").ok()?;
    let kb = s
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<u64>().ok())?;
    Some(kb * 1024)
}

/// Starts `exe` with a cleared environment. `_limits` is not enforced here.
pub fn spawn(
    exe: &Path,
    args: &[&OsStr],
    _limits: &Limits,
    workdir: &Path,
) -> std::io::Result<Spawned> {
    let (child_in, stdin) = std::io::pipe()?;
    let (stdout, child_out) = std::io::pipe()?;
    let (stderr, child_err) = std::io::pipe()?;
    let child = Command::new(exe)
        .args(args)
        .env_clear()
        .env("TMPDIR", workdir)
        .current_dir(workdir)
        .stdin(Stdio::from(child_in))
        .stdout(Stdio::from(child_out))
        .stderr(Stdio::from(child_err))
        .spawn()?;
    Ok(Spawned {
        stdin,
        stdout,
        stderr,
        process: Process { child, peak: 0 },
    })
}

/// Integrity level (Windows only).
#[must_use]
pub fn integrity_level() -> Option<String> {
    None
}

/// Job membership (Windows only).
#[must_use]
pub fn in_job() -> Option<bool> {
    None
}

/// Child-process probe (Windows only).
#[must_use]
pub fn child_process_blocked() -> Option<bool> {
    None
}

/// Documents-folder write probe (Windows only).
#[must_use]
pub fn documents_write_blocked() -> Option<bool> {
    None
}

/// AppContainer membership (Windows only).
#[must_use]
pub fn app_container() -> Option<bool> {
    None
}
