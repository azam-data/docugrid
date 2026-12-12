//! Crash-dump suppression while an encrypted document is open
//! (blueprint §4.3 "disable Windows Error Reporting crash dumps").
//!
//! Engaging the guard (reference counted, so several open documents share it):
//!
//! * **Windows**: `WerSetFlags(WER_FAULT_REPORTING_FLAG_NOHEAP |
//!   WER_FAULT_REPORTING_NO_UI)` so a Windows Error Reporting report never
//!   carries heap memory (where decrypted text and keys live);
//!   `SetErrorMode(SEM_NOGPFAULTERRORBOX | SEM_FAILCRITICALERRORS)`; an
//!   unhandled-exception filter and a panic hook that terminate the process
//!   immediately, before WER can snapshot it.
//! * **Linux/macOS**: `prctl(PR_SET_DUMPABLE, 0)` (Linux) and
//!   `RLIMIT_CORE = 0`.
//!
//! The previous state is restored when the last guard drops.
//!
//! Limits (stated in `docs/phase-1.md`): a machine-wide `LocalDumps` policy set
//! by an administrator, a kernel debugger, or a process that already has debug
//! rights over DocuGrid can still read its memory. Those are outside what an
//! unprivileged app can control.
#![allow(unsafe_code)]

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What the guard managed to switch on (reported by the self-check tool).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CrashDumpProtection {
    /// WER heap capture and UI were disabled (Windows only).
    pub wer_heap_excluded: bool,
    /// Fault dialogs suppressed (`SetErrorMode`, Windows only).
    pub fault_dialogs_suppressed: bool,
    /// Unhandled exceptions and panics terminate the process immediately.
    pub terminate_on_crash: bool,
    /// Core dumps disabled (`PR_SET_DUMPABLE` / `RLIMIT_CORE`, Unix only).
    pub core_dumps_disabled: bool,
}

static ENGAGED: AtomicUsize = AtomicUsize::new(0);
static STATE: Mutex<Option<sys::Saved>> = Mutex::new(None);

/// RAII guard: crash dumps stay suppressed while at least one guard lives.
#[derive(Debug)]
#[must_use = "protection ends when the guard is dropped"]
pub struct CrashDumpGuard {
    protection: CrashDumpProtection,
}

impl CrashDumpGuard {
    /// Engages crash-dump suppression (or joins an existing engagement).
    pub fn engage() -> Self {
        let mut state = STATE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let protection = if ENGAGED.fetch_add(1, Ordering::SeqCst) == 0 {
            let (saved, protection) = sys::engage();
            *state = Some(saved);
            protection
        } else {
            state.as_ref().map(|s| s.protection).unwrap_or_default()
        };
        install_panic_hook();
        Self { protection }
    }

    /// What is actually in force.
    #[must_use]
    pub fn protection(&self) -> CrashDumpProtection {
        self.protection
    }

    /// Whether any guard is currently engaged.
    #[must_use]
    pub fn is_engaged() -> bool {
        ENGAGED.load(Ordering::SeqCst) > 0
    }
}

impl Drop for CrashDumpGuard {
    fn drop(&mut self) {
        let mut state = STATE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if ENGAGED.fetch_sub(1, Ordering::SeqCst) == 1
            && let Some(saved) = state.take()
        {
            sys::restore(saved);
        }
    }
}

/// While engaged, a panic ends the process at once instead of unwinding or
/// aborting through the platform crash reporter (Rust's abort on Windows uses
/// `__fastfail`, which goes straight to WER and skips exception filters).
fn install_panic_hook() {
    static INSTALLED: std::sync::Once = std::sync::Once::new();
    INSTALLED.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if CrashDumpGuard::is_engaged() {
                // Message only: no payload, which might hold document text.
                eprintln!("DocuGrid stopped after an internal error; encrypted document closed.");
                sys::terminate_now();
            }
            previous(info);
        }));
    });
}

#[cfg(windows)]
mod sys {
    use super::CrashDumpProtection;
    use windows_sys::Win32::System::Diagnostics::Debug::{
        EXCEPTION_POINTERS, LPTOP_LEVEL_EXCEPTION_FILTER, SEM_FAILCRITICALERRORS,
        SEM_NOGPFAULTERRORBOX, SetErrorMode, SetUnhandledExceptionFilter,
    };
    use windows_sys::Win32::System::ErrorReporting::{
        WER_FAULT_REPORTING_FLAG_NOHEAP, WER_FAULT_REPORTING_NO_UI, WerGetFlags, WerSetFlags,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};

    /// Exit code used when the guard kills the process ("DGD" in ASCII).
    const EXIT_CODE: u32 = 0x0044_4744;

    #[derive(Debug)]
    pub(super) struct Saved {
        pub(super) protection: CrashDumpProtection,
        error_mode: u32,
        wer_flags: Option<u32>,
        filter: LPTOP_LEVEL_EXCEPTION_FILTER,
    }

    unsafe extern "system" fn terminate_filter(_info: *const EXCEPTION_POINTERS) -> i32 {
        terminate_now();
    }

    pub(super) fn terminate_now() -> ! {
        // SAFETY: terminating our own process; the pseudo-handle is always valid.
        unsafe {
            TerminateProcess(GetCurrentProcess(), EXIT_CODE);
        }
        std::process::exit(1)
    }

    pub(super) fn engage() -> (Saved, CrashDumpProtection) {
        let mut protection = CrashDumpProtection::default();
        // SAFETY: plain Win32 calls on our own process; no pointers retained
        // except the filter, which is a 'static function.
        unsafe {
            let mut flags = 0u32;
            let wer_flags = if WerGetFlags(GetCurrentProcess(), &mut flags) >= 0 {
                Some(flags)
            } else {
                None
            };
            let wanted = flags | WER_FAULT_REPORTING_FLAG_NOHEAP | WER_FAULT_REPORTING_NO_UI;
            protection.wer_heap_excluded = WerSetFlags(wanted) >= 0;

            let error_mode = SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
            SetErrorMode(error_mode | SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
            protection.fault_dialogs_suppressed = true;

            let filter = SetUnhandledExceptionFilter(Some(terminate_filter));
            protection.terminate_on_crash = true;
            (
                Saved {
                    protection,
                    error_mode,
                    wer_flags,
                    filter,
                },
                protection,
            )
        }
    }

    pub(super) fn restore(saved: Saved) {
        // SAFETY: restoring values previously returned by the same APIs.
        unsafe {
            SetUnhandledExceptionFilter(saved.filter);
            SetErrorMode(saved.error_mode);
            if let Some(flags) = saved.wer_flags {
                WerSetFlags(flags);
            }
        }
    }
}

#[cfg(unix)]
mod sys {
    use super::CrashDumpProtection;

    #[derive(Debug)]
    pub(super) struct Saved {
        pub(super) protection: CrashDumpProtection,
        core_limit: Option<libc::rlimit>,
        #[cfg(target_os = "linux")]
        dumpable: Option<libc::c_int>,
    }

    pub(super) fn terminate_now() -> ! {
        // SAFETY: _exit never returns and skips atexit handlers / core dumps.
        unsafe { libc::_exit(1) }
    }

    pub(super) fn engage() -> (Saved, CrashDumpProtection) {
        let mut protection = CrashDumpProtection {
            terminate_on_crash: true,
            ..CrashDumpProtection::default()
        };
        // SAFETY: getrlimit/setrlimit/prctl on our own process with valid pointers.
        unsafe {
            let mut old = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            let core_limit = (libc::getrlimit(libc::RLIMIT_CORE, &mut old) == 0).then_some(old);
            let zero = libc::rlimit {
                rlim_cur: 0,
                rlim_max: old.rlim_max,
            };
            let rlimit_ok = libc::setrlimit(libc::RLIMIT_CORE, &zero) == 0;
            #[cfg(target_os = "linux")]
            {
                let dumpable = libc::prctl(libc::PR_GET_DUMPABLE);
                let dumpable = (dumpable >= 0).then_some(dumpable);
                let prctl_ok = libc::prctl(libc::PR_SET_DUMPABLE, 0) == 0;
                protection.core_dumps_disabled = rlimit_ok && prctl_ok;
                (
                    Saved {
                        protection,
                        core_limit,
                        dumpable,
                    },
                    protection,
                )
            }
            #[cfg(not(target_os = "linux"))]
            {
                protection.core_dumps_disabled = rlimit_ok;
                (
                    Saved {
                        protection,
                        core_limit,
                    },
                    protection,
                )
            }
        }
    }

    pub(super) fn restore(saved: Saved) {
        // SAFETY: restoring previously read values on our own process.
        unsafe {
            if let Some(limit) = saved.core_limit {
                libc::setrlimit(libc::RLIMIT_CORE, &limit);
            }
            #[cfg(target_os = "linux")]
            if let Some(d) = saved.dumpable {
                libc::prctl(
                    libc::PR_SET_DUMPABLE,
                    libc::c_ulong::try_from(d).unwrap_or(1),
                );
            }
        }
    }
}

#[cfg(not(any(windows, unix)))]
mod sys {
    use super::CrashDumpProtection;
    #[derive(Debug)]
    pub(super) struct Saved {
        pub(super) protection: CrashDumpProtection,
    }
    pub(super) fn terminate_now() -> ! {
        std::process::abort()
    }
    pub(super) fn engage() -> (Saved, CrashDumpProtection) {
        let p = CrashDumpProtection::default();
        (Saved { protection: p }, p)
    }
    pub(super) fn restore(_saved: Saved) {}
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn guard_is_reference_counted() {
        assert!(!CrashDumpGuard::is_engaged());
        let a = CrashDumpGuard::engage();
        let b = CrashDumpGuard::engage();
        assert!(CrashDumpGuard::is_engaged());
        #[cfg(target_os = "linux")]
        assert!(a.protection().core_dumps_disabled);
        assert_eq!(a.protection(), b.protection());
        drop(a);
        assert!(CrashDumpGuard::is_engaged());
        drop(b);
        assert!(!CrashDumpGuard::is_engaged());
    }
}
