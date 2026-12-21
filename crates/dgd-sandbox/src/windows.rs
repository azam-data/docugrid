//! The Windows sandbox for DocuGrid's helper processes: the data worker
//! (DuckDB) and, from Phase 6, the render worker (Typst).
//!
//! [`spawn`] does, in order:
//!
//! 1. **AppContainer** (part 4b-6c). Each kind of worker gets its own
//!    AppContainer (its [`Profile`], for example `DocuGrid.DataWorker`),
//!    with **no capabilities**: no network (not the
//!    internet, not the local network, not even this PC), and no access to
//!    the user's files, registry or other apps. Windows gives it only what
//!    is granted to it: full access to its own spill folder (for its SID
//!    only), and read and run access to the worker program, the program
//!    files its profile names (`duckdb.dll` for the data worker) and their
//!    folder (for "ALL APPLICATION PACKAGES", which an install
//!    under Program Files already has; DocuGrid adds it elsewhere where it
//!    may). The container start also needs `USERPROFILE` and
//!    `LOCALAPPDATA` in its environment. An AppContainer token is Low
//!    integrity and keeps almost no privileges. Approved linked files reach
//!    the data worker as private copies in its spill folder (see the data
//!    worker's client).
//!
//!    **Fallback.** If Windows refuses any AppContainer step, the worker
//!    starts in the Phase 2 sandbox instead: `CreateRestrictedToken(
//!    DISABLE_MAX_PRIVILEGE)` on the user's own token, its mandatory label set
//!    to **Low** (`S-1-16-4096`). That blocks writes to the user's files but
//!    not reads or the network; [`Process::isolation`] and
//!    [`Process::fallback_reason`] say which sandbox is in force.
//! 2. **Handles.** Three anonymous pipes are made inheritable and passed
//!    with `PROC_THREAD_ATTRIBUTE_HANDLE_LIST`, so the worker inherits those
//!    three handles and nothing else.
//! 3. **Mitigations.** `PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY`: heap
//!    terminate, bottom-up and high-entropy ASLR, strict handle checks,
//!    extension points (AppInit DLLs, IMEs, hooks) off, non-system fonts off,
//!    no image loads from remote shares or from Low-labelled files, System32
//!    preferred for DLL loads.
//! 4. **Job Object.** Created before the process: `JOB_OBJECT_LIMIT_PROCESS_MEMORY`
//!    and `JOB_MEMORY` (512 MB), `ACTIVE_PROCESS = 1` (the worker cannot
//!    start programs), `KILL_ON_JOB_CLOSE` (the worker dies with DocuGrid),
//!    `DIE_ON_UNHANDLED_EXCEPTION`, a hard CPU-rate cap, and every UI
//!    restriction (no clipboard, desktop, global atoms or USER handles of
//!    other processes).
//! 5. **Older Windows 10** (Phase 6). Some settings are newer than the
//!    oldest supported Windows 10 builds, which refuse them with
//!    `ERROR_INVALID_PARAMETER`: the IME UI restriction and the newer
//!    process mitigations (no non-system fonts, image-load rules, System32
//!    first). Where Windows refuses one, the worker starts without it and
//!    [`Process::relaxed`] names what was left out. The memory cap, the
//!    one-process rule, kill-on-close and the AppContainer or Low-integrity
//!    token are never dropped: if Windows refuses those, the start fails.
//!    [`Limits::pretend_old_windows`] makes a new Windows act like an old
//!    one, so CI runs this path.
//! 6. The process starts **suspended** with a minimal environment
//!    (`SystemRoot`, `TEMP`/`TMP` = its Low-labelled spill folder), is put in
//!    the job, and only then resumed, so no worker code runs outside the job.
//!
//! Windows keeps the AppContainer profile (a registry key and an empty
//! folder under `%LOCALAPPDATA%\Packages`) between runs; the uninstaller
//! removes it (Phase 6).
#![allow(unsafe_code)]

use std::ffi::{OsStr, c_void};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::time::Duration;

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_INVALID_PARAMETER, ERROR_NOT_SUPPORTED, HANDLE, HANDLE_FLAG_INHERIT,
    LocalFree, SetHandleInformation, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Security::Authorization::{
    ACCESS_MODE, ConvertStringSecurityDescriptorToSecurityDescriptorW, ConvertStringSidToSidW,
    EXPLICIT_ACCESS_W, GRANT_ACCESS, GetNamedSecurityInfoW, NO_MULTIPLE_TRUSTEE, REVOKE_ACCESS,
    SDDL_REVISION_1, SE_FILE_OBJECT, SetEntriesInAclW, SetNamedSecurityInfoW, TRUSTEE_IS_SID,
    TRUSTEE_IS_UNKNOWN, TRUSTEE_W,
};
use windows_sys::Win32::Security::Isolation::{
    CreateAppContainerProfile, DeriveAppContainerSidFromAppContainerName,
};
use windows_sys::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACE_FLAGS, ACL, CreateRestrictedToken, DACL_SECURITY_INFORMATION,
    DISABLE_MAX_PRIVILEGE, EqualSid, FreeSid, GetAce, GetLengthSid, GetSecurityDescriptorControl,
    GetSecurityDescriptorSacl, GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation,
    INHERIT_ONLY_ACE, InitializeSecurityDescriptor, LABEL_SECURITY_INFORMATION, NO_INHERITANCE,
    PSECURITY_DESCRIPTOR, PSID, SE_DACL_AUTO_INHERITED, SE_DACL_PROTECTED, SECURITY_CAPABILITIES,
    SECURITY_DESCRIPTOR, SID_AND_ATTRIBUTES, SUB_CONTAINERS_AND_OBJECTS_INHERIT, SetFileSecurityW,
    SetSecurityDescriptorControl, SetSecurityDescriptorDacl, SetTokenInformation,
    TOKEN_ADJUST_DEFAULT, TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_MANDATORY_LABEL,
    TOKEN_QUERY, TokenIntegrityLevel, TokenIsAppContainer,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ALL_ACCESS, FILE_GENERIC_EXECUTE, FILE_GENERIC_READ,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, IsProcessInJob, JOB_OBJECT_CPU_RATE_CONTROL_ENABLE,
    JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
    JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION, JOB_OBJECT_LIMIT_JOB_MEMORY,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOB_OBJECT_LIMIT_PROCESS_MEMORY,
    JOBOBJECT_BASIC_UI_RESTRICTIONS, JOBOBJECT_CPU_RATE_CONTROL_INFORMATION,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectBasicUIRestrictions,
    JobObjectCpuRateControlInformation, JobObjectExtendedLimitInformation,
    QueryInformationJobObject, SetInformationJobObject, TerminateJobObject,
};
use windows_sys::Win32::System::SystemServices::{
    ACCESS_ALLOWED_ACE_TYPE, JOB_OBJECT_UILIMIT_ALL, JOB_OBJECT_UILIMIT_IME, SE_GROUP_INTEGRITY,
    SECURITY_DESCRIPTOR_REVISION,
};
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessAsUserW,
    CreateProcessW, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess,
    GetExitCodeProcess, InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
    OpenProcessToken, PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY,
    PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, PROCESS_INFORMATION, ResumeThread,
    STARTF_USESTDHANDLES, STARTUPINFOEXW, TerminateProcess, UpdateProcThreadAttribute,
    WaitForSingleObject,
};

use super::{Isolation, Limits, Profile, RELAXED_CPU, RELAXED_IME, RELAXED_MITIGATIONS, Spawned};

// PROCESS_CREATION_MITIGATION_POLICY_*_ALWAYS_ON (winbase.h); not exported
// by windows-sys.
const MIT_HEAP_TERMINATE: u64 = 1 << 12;
const MIT_BOTTOM_UP_ASLR: u64 = 1 << 16;
const MIT_HIGH_ENTROPY_ASLR: u64 = 1 << 20;
const MIT_STRICT_HANDLE_CHECKS: u64 = 1 << 24;
const MIT_EXTENSION_POINT_DISABLE: u64 = 1 << 32;
const MIT_FONT_DISABLE: u64 = 1 << 48;
const MIT_IMAGE_LOAD_NO_REMOTE: u64 = 1 << 52;
const MIT_IMAGE_LOAD_NO_LOW_LABEL: u64 = 1 << 56;
const MIT_IMAGE_LOAD_PREFER_SYSTEM32: u64 = 1 << 60;

/// The mitigation policy the worker starts with.
pub const MITIGATION_POLICY: u64 = MIT_HEAP_TERMINATE
    | MIT_BOTTOM_UP_ASLR
    | MIT_HIGH_ENTROPY_ASLR
    | MIT_STRICT_HANDLE_CHECKS
    | MIT_EXTENSION_POINT_DISABLE
    | MIT_FONT_DISABLE
    | MIT_IMAGE_LOAD_NO_REMOTE
    | MIT_IMAGE_LOAD_NO_LOW_LABEL
    | MIT_IMAGE_LOAD_PREFER_SYSTEM32;

/// Low mandatory level SID.
const LOW_INTEGRITY_SID: &str = "S-1-16-4096";

/// `HRESULT_FROM_WIN32(ERROR_ALREADY_EXISTS)`.
const HR_ALREADY_EXISTS: i32 = 0x8007_00B7_u32 as i32;

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// A failed Windows call: which call, and the Windows error code.
#[derive(Debug)]
struct OsCallError {
    what: String,
    code: Option<i32>,
    source: std::io::Error,
}

impl std::fmt::Display for OsCallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.what, self.source)
    }
}

impl std::error::Error for OsCallError {}

fn last_error(what: &str) -> std::io::Error {
    let e = std::io::Error::last_os_error();
    std::io::Error::new(
        e.kind(),
        OsCallError {
            what: what.to_owned(),
            code: e.raw_os_error(),
            source: e,
        },
    )
}

/// The Windows error code behind `e`, if there is one.
fn os_code(e: &std::io::Error) -> Option<i32> {
    e.raw_os_error().or_else(|| {
        e.get_ref()?
            .downcast_ref::<OsCallError>()
            .and_then(|c| c.code)
    })
}

/// Whether Windows refused a setting it does not know (older builds).
fn refused_as_unknown(e: &std::io::Error) -> bool {
    matches!(
        os_code(e),
        Some(c) if c == ERROR_INVALID_PARAMETER as i32 || c == ERROR_NOT_SUPPORTED as i32
    )
}

/// An `ERROR_INVALID_PARAMETER` as an old Windows 10 build returns it.
fn pretended_refusal(what: &str) -> std::io::Error {
    let source = std::io::Error::from_raw_os_error(ERROR_INVALID_PARAMETER as i32);
    std::io::Error::new(
        source.kind(),
        OsCallError {
            what: format!("{what} (old Windows simulated)"),
            code: Some(ERROR_INVALID_PARAMETER as i32),
            source,
        },
    )
}

/// Closes a handle on drop.
#[derive(Debug)]
struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: we own this handle.
            unsafe { CloseHandle(self.0) };
        }
    }
}

// SAFETY: kernel handles may be used from any thread.
unsafe impl Send for Owned {}
// SAFETY: as above; all uses are kernel calls.
unsafe impl Sync for Owned {}

/// A sandboxed worker process.
#[derive(Debug)]
pub struct Process {
    // Field order matters: the process handle closes before the job; closing
    // the job (KILL_ON_JOB_CLOSE) ends the worker if it is still running.
    process: Owned,
    job: Owned,
    pid: u32,
    isolation: Isolation,
    fallback: Option<String>,
    relaxed: Vec<&'static str>,
}

impl Process {
    /// Process ID.
    #[must_use]
    pub fn id(&self) -> u32 {
        self.pid
    }

    /// Whether the process runs in the sandbox (always, on Windows).
    #[must_use]
    pub fn sandboxed(&self) -> bool {
        true
    }

    /// Which sandbox the process runs in.
    #[must_use]
    pub fn isolation(&self) -> Isolation {
        self.isolation
    }

    /// Why the AppContainer was not used, if the worker fell back.
    #[must_use]
    pub fn fallback_reason(&self) -> Option<&str> {
        self.fallback.as_deref()
    }

    /// Settings this Windows refused and the worker runs without (older
    /// Windows 10 builds); empty when every setting is in force.
    #[must_use]
    pub fn relaxed(&self) -> &[&'static str] {
        &self.relaxed
    }

    /// Waits up to `timeout`; `Some(exit code)` once it has exited.
    pub fn wait_timeout(&mut self, timeout: Duration) -> std::io::Result<Option<i32>> {
        let ms = u32::try_from(timeout.as_millis()).unwrap_or(u32::MAX - 1);
        // SAFETY: valid process handle.
        match unsafe { WaitForSingleObject(self.process.0, ms) } {
            WAIT_OBJECT_0 => {
                let mut code = 0u32;
                // SAFETY: valid handle; out-pointer to a local.
                if unsafe { GetExitCodeProcess(self.process.0, &mut code) } == 0 {
                    return Err(last_error("GetExitCodeProcess"));
                }
                Ok(Some(code as i32))
            }
            WAIT_TIMEOUT => Ok(None),
            _ => Err(last_error("WaitForSingleObject")),
        }
    }

    /// Kills the worker (and anything in its job).
    pub fn kill(&mut self) {
        // SAFETY: valid job handle.
        unsafe { TerminateJobObject(self.job.0, 1) };
        let _ = self.wait_timeout(Duration::from_secs(5));
    }

    /// Peak committed memory of the worker, as the Job Object recorded it.
    pub fn peak_memory_bytes(&mut self) -> Option<u64> {
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        // SAFETY: valid job handle; buffer of the right type and size.
        let ok = unsafe {
            QueryInformationJobObject(
                self.job.0,
                JobObjectExtendedLimitInformation,
                (&raw mut info).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                std::ptr::null_mut(),
            )
        };
        (ok != 0).then_some(info.PeakProcessMemoryUsed as u64)
    }

    /// The memory cap the job enforces, read back from the job.
    pub fn job_memory_limit(&self) -> Option<u64> {
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        // SAFETY: as above.
        let ok = unsafe {
            QueryInformationJobObject(
                self.job.0,
                JobObjectExtendedLimitInformation,
                (&raw mut info).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                std::ptr::null_mut(),
            )
        };
        (ok != 0).then_some(info.ProcessMemoryLimit as u64)
    }
}

fn create_job(limits: &Limits) -> std::io::Result<(Owned, Vec<&'static str>)> {
    // SAFETY: anonymous job, default security.
    let job = Owned(unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) });
    if job.0.is_null() {
        return Err(last_error("CreateJobObjectW"));
    }
    let mut ext = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    ext.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_PROCESS_MEMORY
        | JOB_OBJECT_LIMIT_JOB_MEMORY
        | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
        | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
    ext.BasicLimitInformation.ActiveProcessLimit = 1;
    let mem = usize::try_from(limits.memory_bytes).unwrap_or(usize::MAX);
    ext.ProcessMemoryLimit = mem;
    ext.JobMemoryLimit = mem;
    // SAFETY: valid job; struct of the declared class and size.
    if unsafe {
        SetInformationJobObject(
            job.0,
            JobObjectExtendedLimitInformation,
            (&raw const ext).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
    } == 0
    {
        return Err(last_error("SetInformationJobObject(limits)"));
    }
    let mut cpu = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION {
        ControlFlags: JOB_OBJECT_CPU_RATE_CONTROL_ENABLE | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP,
        ..Default::default()
    };
    // CpuRate is in 1/100 of a percent.
    cpu.Anonymous.CpuRate = limits.cpu_percent.clamp(1, 100) * 100;
    let mut relaxed = Vec::new();
    // A cap of 100 % is no cap: nothing to set.
    if limits.cpu_percent < 100 && limits.pretend_old_windows {
        relaxed.push(RELAXED_CPU);
    } else if limits.cpu_percent < 100 {
        // SAFETY: as above.
        if unsafe {
            SetInformationJobObject(
                job.0,
                JobObjectCpuRateControlInformation,
                (&raw const cpu).cast(),
                size_of::<JOBOBJECT_CPU_RATE_CONTROL_INFORMATION>() as u32,
            )
        } == 0
        {
            let e = last_error("SetInformationJobObject(cpu)");
            if !refused_as_unknown(&e) {
                return Err(e);
            }
            relaxed.push(RELAXED_CPU);
        }
    }
    if !set_ui_restrictions(&job, limits.pretend_old_windows)? {
        relaxed.push(RELAXED_IME);
    }
    Ok((job, relaxed))
}

/// UI restrictions the worker gets on every supported Windows version
/// (handles, clipboard, system parameters, display settings, global atoms,
/// desktop, exit). Recent Windows 11 and Server builds also know
/// `JOB_OBJECT_UILIMIT_IME`, which older Windows 10 builds reject with
/// `ERROR_INVALID_PARAMETER`, so it is only added where it is accepted.
const UI_LIMITS_BASE: u32 = JOB_OBJECT_UILIMIT_ALL & !JOB_OBJECT_UILIMIT_IME;

///
/// `Ok(true)`: every restriction is set; `Ok(false)`: the IME one was
/// refused and left out.
fn set_ui_restrictions(job: &Owned, pretend_old: bool) -> std::io::Result<bool> {
    for class in [JOB_OBJECT_UILIMIT_ALL, UI_LIMITS_BASE] {
        if pretend_old && class == JOB_OBJECT_UILIMIT_ALL {
            continue;
        }
        let ui = JOBOBJECT_BASIC_UI_RESTRICTIONS {
            UIRestrictionsClass: class,
        };
        // SAFETY: valid job handle; `ui` is a live, correctly sized struct.
        let ok = unsafe {
            SetInformationJobObject(
                job.0,
                JobObjectBasicUIRestrictions,
                (&raw const ui).cast(),
                size_of::<JOBOBJECT_BASIC_UI_RESTRICTIONS>() as u32,
            )
        } != 0;
        if ok {
            return Ok(class == JOB_OBJECT_UILIMIT_ALL);
        }
        let err = std::io::Error::last_os_error();
        if class == UI_LIMITS_BASE || err.raw_os_error() != Some(ERROR_INVALID_PARAMETER as i32) {
            return Err(std::io::Error::new(
                err.kind(),
                format!("SetInformationJobObject(ui): {err}"),
            ));
        }
    }
    Ok(false)
}

fn low_integrity_token() -> std::io::Result<Owned> {
    let mut me: HANDLE = std::ptr::null_mut();
    // SAFETY: pseudo-handle for this process; out-pointer to a local.
    if unsafe {
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT,
            &mut me,
        )
    } == 0
    {
        return Err(last_error("OpenProcessToken"));
    }
    let me = Owned(me);
    let mut restricted: HANDLE = std::ptr::null_mut();
    // SAFETY: valid token; no SID arrays; out-pointer to a local.
    if unsafe {
        CreateRestrictedToken(
            me.0,
            DISABLE_MAX_PRIVILEGE,
            0,
            std::ptr::null(),
            0,
            std::ptr::null(),
            0,
            std::ptr::null(),
            &mut restricted,
        )
    } == 0
    {
        return Err(last_error("CreateRestrictedToken"));
    }
    let restricted = Owned(restricted);
    let mut sid: PSID = std::ptr::null_mut();
    let sid_text = wide(OsStr::new(LOW_INTEGRITY_SID));
    // SAFETY: NUL-terminated string; out-pointer; freed with LocalFree.
    if unsafe { ConvertStringSidToSidW(sid_text.as_ptr(), &mut sid) } == 0 {
        return Err(last_error("ConvertStringSidToSidW"));
    }
    let label = TOKEN_MANDATORY_LABEL {
        Label: SID_AND_ATTRIBUTES {
            Sid: sid,
            Attributes: SE_GROUP_INTEGRITY as u32,
        },
    };
    // SAFETY: valid token; label points at a live SID.
    let ok = unsafe {
        SetTokenInformation(
            restricted.0,
            TokenIntegrityLevel,
            (&raw const label).cast(),
            size_of::<TOKEN_MANDATORY_LABEL>() as u32 + GetLengthSid(sid),
        )
    };
    // SAFETY: allocated by ConvertStringSidToSidW.
    unsafe { LocalFree(sid.cast()) };
    if ok == 0 {
        return Err(last_error("SetTokenInformation(integrity)"));
    }
    Ok(restricted)
}

/// Labels a folder Low integrity (object inherit, container inherit, no
/// write-up), so a Low worker may create its spill files in it.
pub fn label_low_integrity(dir: &Path) -> std::io::Result<()> {
    let sddl = wide(OsStr::new("S:(ML;OICI;NW;;;LW)"));
    let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    // SAFETY: NUL-terminated SDDL; out-pointer; freed with LocalFree.
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION_1,
            &mut sd,
            std::ptr::null_mut(),
        )
    } == 0
    {
        return Err(last_error(
            "ConvertStringSecurityDescriptorToSecurityDescriptorW",
        ));
    }
    let mut present = 0;
    let mut defaulted = 0;
    let mut sacl: *mut ACL = std::ptr::null_mut();
    // SAFETY: sd is a valid descriptor; out-pointers to locals.
    let ok = unsafe { GetSecurityDescriptorSacl(sd, &mut present, &mut sacl, &mut defaulted) };
    let path = wide(dir.as_os_str());
    let status = if ok != 0 && present != 0 {
        // SAFETY: NUL-terminated path; sacl points into sd, alive until freed.
        unsafe {
            SetNamedSecurityInfoW(
                path.as_ptr(),
                SE_FILE_OBJECT,
                LABEL_SECURITY_INFORMATION,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
                sacl,
            )
        }
    } else {
        1
    };
    // SAFETY: allocated by the Convert call.
    unsafe { LocalFree(sd) };
    if status != 0 {
        return Err(std::io::Error::other(format!(
            "cannot label {} Low integrity (error {status})",
            dir.display()
        )));
    }
    Ok(())
}

/// Builds `CommandLine` per the MSVC CRT quoting rules.
fn command_line(exe: &Path, args: &[&OsStr]) -> Vec<u16> {
    fn push_quoted(out: &mut Vec<u16>, s: &OsStr) {
        let q = u16::from(b'"');
        let bs = u16::from(b'\\');
        out.push(q);
        let mut backslashes = 0usize;
        for c in s.encode_wide() {
            if c == bs {
                backslashes += 1;
            } else {
                if c == q {
                    out.extend(std::iter::repeat_n(bs, backslashes + 1));
                }
                backslashes = 0;
            }
            out.push(c);
        }
        out.extend(std::iter::repeat_n(bs, backslashes));
        out.push(q);
    }
    let mut out = Vec::new();
    push_quoted(&mut out, exe.as_os_str());
    for a in args {
        out.push(u16::from(b' '));
        push_quoted(&mut out, a);
    }
    out.push(0);
    out
}

/// `SystemRoot`, `TEMP`, `TMP` only (sorted, double-NUL terminated). An
/// AppContainer start also needs `USERPROFILE` and `LOCALAPPDATA`: Windows
/// reads them to set up the container's own folders, and refuses the start
/// without them.
fn environment_block(workdir: &Path, container: bool) -> Vec<u16> {
    let mut vars: Vec<(String, std::ffi::OsString)> = Vec::new();
    let mut names = vec!["SystemRoot"];
    if container {
        names.extend(["USERPROFILE", "LOCALAPPDATA", "APPDATA"]);
    }
    for name in names {
        if let Some(v) = std::env::var_os(name) {
            vars.push((name.into(), v));
        }
    }
    vars.push(("TEMP".into(), workdir.as_os_str().to_owned()));
    vars.push(("TMP".into(), workdir.as_os_str().to_owned()));
    vars.sort_by_key(|(k, _)| k.to_uppercase());
    let mut out = Vec::new();
    for (k, v) in vars {
        out.extend(OsStr::new(&k).encode_wide());
        out.push(u16::from(b'='));
        out.extend(v.encode_wide());
        out.push(0);
    }
    out.push(0);
    out
}

/// The worker's AppContainer SID (freed on drop).
struct ContainerSid(PSID);

impl Drop for ContainerSid {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: returned by CreateAppContainerProfile or
            // DeriveAppContainerSidFromAppContainerName, both freed with
            // FreeSid.
            unsafe { FreeSid(self.0) };
        }
    }
}

/// Creates the worker's AppContainer profile, or finds it if it exists.
///
/// Windows can answer `E_UNEXPECTED` when two workers set the profile up
/// at the same moment (seen on CI with tests starting workers in
/// parallel). So calls in this process take turns, and a failed call is
/// tried again a few times, after a short wait, before the worker falls
/// back to Low integrity: another process may be creating the profile.
fn container_sid(profile: &Profile) -> std::io::Result<ContainerSid> {
    static PROFILE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = PROFILE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut last = None;
    for attempt in 0..PROFILE_ATTEMPTS {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(50 * u64::from(attempt)));
        }
        match create_or_find_profile(profile) {
            Ok(sid) => return Ok(sid),
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("no AppContainer profile")))
}

/// Tries to set the profile up this many times before giving up.
const PROFILE_ATTEMPTS: u32 = 5;

fn create_or_find_profile(profile: &Profile) -> std::io::Result<ContainerSid> {
    let name = wide(OsStr::new(profile.name));
    let display = wide(OsStr::new(profile.display));
    let description = wide(OsStr::new(profile.description));
    let mut sid: PSID = std::ptr::null_mut();
    // SAFETY: NUL-terminated strings; no capabilities; out-pointer.
    let hr = unsafe {
        CreateAppContainerProfile(
            name.as_ptr(),
            display.as_ptr(),
            description.as_ptr(),
            std::ptr::null(),
            0,
            &mut sid,
        )
    };
    if hr >= 0 {
        return Ok(ContainerSid(sid));
    }
    if hr != HR_ALREADY_EXISTS {
        return Err(std::io::Error::other(format!(
            "CreateAppContainerProfile: 0x{:08X}",
            hr as u32
        )));
    }
    // SAFETY: NUL-terminated name; out-pointer.
    let hr = unsafe { DeriveAppContainerSidFromAppContainerName(name.as_ptr(), &mut sid) };
    if hr < 0 {
        return Err(std::io::Error::other(format!(
            "DeriveAppContainerSidFromAppContainerName: 0x{:08X}",
            hr as u32
        )));
    }
    Ok(ContainerSid(sid))
}

/// Adds an allow entry for `sid` to `path`'s access list, keeping every
/// entry already there. Nothing is written when an entry with that access
/// is already there, so a second start changes no file.
///
/// The list is written with `SetFileSecurityW`, which, unlike
/// `SetNamedSecurityInfoW`, does not walk and rewrite everything inside a
/// folder: that walk is slow in a big folder and, while it runs, other
/// programs may briefly be refused the files in it.
fn grant(path: &Path, sid: PSID, access: u32, inheritance: ACE_FLAGS) -> std::io::Result<()> {
    change(path, sid, access, inheritance, GRANT_ACCESS)
}

/// Takes every entry for `sid` off `path`'s access list (the folder only,
/// not what is inside it). Nothing is written when there is none.
fn revoke(path: &Path, sid: PSID) -> std::io::Result<()> {
    change(path, sid, 0, NO_INHERITANCE, REVOKE_ACCESS)
}

fn change(
    path: &Path,
    sid: PSID,
    access: u32,
    inheritance: ACE_FLAGS,
    mode: ACCESS_MODE,
) -> std::io::Result<()> {
    // One grant at a time in this process: two workers starting together
    // would otherwise read and write the same list at once.
    static GRANTS: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one_at_a_time = GRANTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    let name = wide(path.as_os_str());
    let mut old: *mut ACL = std::ptr::null_mut();
    let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    // SAFETY: NUL-terminated path; out-pointers; `sd` freed with LocalFree.
    let status = unsafe {
        GetNamedSecurityInfoW(
            name.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut old,
            std::ptr::null_mut(),
            &mut sd,
        )
    };
    if status != 0 {
        return Err(std::io::Error::from_raw_os_error(status as i32));
    }
    let present = has_entry(old, sid, access, inheritance);
    let result = if present == (mode == GRANT_ACCESS) {
        Ok(())
    } else {
        write_entry(&name, sd, old, sid, access, inheritance, mode)
    };
    // SAFETY: allocated by GetNamedSecurityInfoW.
    unsafe { LocalFree(sd) };
    result
}

/// Whether `acl` already allows `sid` at least `access`, inherited by
/// children as `inheritance` asks.
fn has_entry(acl: *const ACL, sid: PSID, access: u32, inheritance: ACE_FLAGS) -> bool {
    if acl.is_null() {
        return false;
    }
    // SAFETY: `acl` is a valid ACL from GetNamedSecurityInfoW.
    let count = u32::from(unsafe { (*acl).AceCount });
    (0..count).any(|i| {
        let mut ace: *mut c_void = std::ptr::null_mut();
        // SAFETY: index below AceCount; out-pointer into the ACL.
        if unsafe { GetAce(acl, i, &mut ace) } == 0 || ace.is_null() {
            return false;
        }
        let ace = ace.cast::<ACCESS_ALLOWED_ACE>();
        // SAFETY: every ACE starts with an ACE_HEADER; the type is checked
        // before the allow-entry fields are read.
        let header = unsafe { (*ace).Header };
        if u32::from(header.AceType) != ACCESS_ALLOWED_ACE_TYPE {
            return false;
        }
        let flags = ACE_FLAGS::from(header.AceFlags);
        // SAFETY: an allow entry; its SID starts at SidStart.
        let (mask, ace_sid) = unsafe { ((*ace).Mask, std::ptr::addr_of_mut!((*ace).SidStart)) };
        mask & access == access
            && flags & inheritance == inheritance
            && flags & INHERIT_ONLY_ACE == 0
            // SAFETY: both are valid SIDs.
            && unsafe { EqualSid(ace_sid.cast(), sid) } != 0
    })
}

/// Writes `old` with `sid`'s entry granted or revoked to the file or folder
/// `name`.
fn write_entry(
    name: &[u16],
    sd: PSECURITY_DESCRIPTOR,
    old: *mut ACL,
    sid: PSID,
    access: u32,
    inheritance: ACE_FLAGS,
    mode: ACCESS_MODE,
) -> std::io::Result<()> {
    let entry = EXPLICIT_ACCESS_W {
        grfAccessPermissions: access,
        grfAccessMode: mode,
        grfInheritance: inheritance,
        Trustee: TRUSTEE_W {
            pMultipleTrustee: std::ptr::null_mut(),
            MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
            TrusteeForm: TRUSTEE_IS_SID,
            TrusteeType: TRUSTEE_IS_UNKNOWN,
            ptstrName: sid.cast(),
        },
    };
    let mut new: *mut ACL = std::ptr::null_mut();
    // SAFETY: one entry; `old` points into `sd`, alive for this call.
    let status = unsafe { SetEntriesInAclW(1, &entry, old, &mut new) };
    if status != 0 {
        return Err(std::io::Error::from_raw_os_error(status as i32));
    }
    let mut control: u16 = 0;
    let mut revision: u32 = 0;
    // SAFETY: `sd` is valid; out-pointers.
    unsafe { GetSecurityDescriptorControl(sd, &mut control, &mut revision) };
    // SAFETY: a zeroed SECURITY_DESCRIPTOR is the input
    // InitializeSecurityDescriptor expects.
    let mut fresh: SECURITY_DESCRIPTOR = unsafe { std::mem::zeroed() };
    let fresh_ptr: PSECURITY_DESCRIPTOR = std::ptr::addr_of_mut!(fresh).cast();
    let keep = SE_DACL_AUTO_INHERITED | SE_DACL_PROTECTED;
    // SAFETY: `fresh` lives to the end of this function; `new` is a valid
    // ACL freed below, after SetFileSecurityW has copied it.
    let ok = unsafe {
        InitializeSecurityDescriptor(fresh_ptr, SECURITY_DESCRIPTOR_REVISION) != 0
            && SetSecurityDescriptorDacl(fresh_ptr, 1, new, 0) != 0
            && SetSecurityDescriptorControl(fresh_ptr, keep, control & keep) != 0
            && SetFileSecurityW(name.as_ptr(), DACL_SECURITY_INFORMATION, fresh_ptr) != 0
    };
    let result = if ok {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    };
    // SAFETY: allocated by SetEntriesInAclW.
    unsafe { LocalFree(new.cast()) };
    result
}

/// "ALL APPLICATION PACKAGES": every AppContainer.
const ALL_APP_PACKAGES_SID: &str = "S-1-15-2-1";

/// Gives the AppContainer what it needs.
///
/// - Its spill folder: full access for this AppContainer only (required).
/// - The worker, its profile's program files (`duckdb.dll`) and their folder: read and run access for
///   "ALL APPLICATION PACKAGES", the entry Program Files already has (best
///   effort: under Program Files only an administrator may add entries,
///   and none is needed there). These are program files, not your data.
///   An entry naming this AppContainer's own SID would also lock out the
///   Low-integrity fallback, which Windows then refuses those files.
fn grant_container(
    sid: &ContainerSid,
    profile: &Profile,
    exe: &Path,
    workdir: &Path,
) -> std::io::Result<()> {
    grant(
        workdir,
        sid.0,
        FILE_ALL_ACCESS,
        SUB_CONTAINERS_AND_OBJECTS_INHERIT,
    )
    .map_err(|e| std::io::Error::new(e.kind(), format!("spill folder access: {e}")))?;
    let text = wide(OsStr::new(ALL_APP_PACKAGES_SID));
    let mut all: PSID = std::ptr::null_mut();
    // SAFETY: NUL-terminated string; out-pointer; freed with LocalFree.
    if unsafe { ConvertStringSidToSidW(text.as_ptr(), &mut all) } == 0 {
        return Ok(());
    }
    let read_run = FILE_GENERIC_READ | FILE_GENERIC_EXECUTE;
    if let Some(dir) = exe.parent() {
        let _ = grant(dir, all, read_run, NO_INHERITANCE);
        for file in profile.program_files {
            let _ = grant(&dir.join(file), all, read_run, NO_INHERITANCE);
        }
    }
    let _ = grant(exe, all, read_run, NO_INHERITANCE);
    // SAFETY: allocated by ConvertStringSidToSidW.
    unsafe { LocalFree(all) };
    Ok(())
}

/// What the worker's token is.
enum Identity<'a> {
    /// An AppContainer (CreateProcessW with security capabilities).
    Container(&'a ContainerSid),
    /// The Phase 2 restricted, Low-integrity token.
    Token(&'a Owned),
}

/// Starts `exe` in the sandbox: in its AppContainer if Windows allows it
/// (and `limits.app_container` is on), else in the Phase 2 sandbox.
pub fn spawn(
    exe: &Path,
    args: &[&OsStr],
    limits: &Limits,
    workdir: &Path,
) -> std::io::Result<Spawned> {
    let reason = if limits.app_container {
        let attempt = container_sid(&limits.profile).and_then(|sid| {
            grant_container(&sid, &limits.profile, exe, workdir)?;
            start_relaxed(exe, args, limits, workdir, &Identity::Container(&sid))
        });
        match attempt {
            Ok(mut s) => {
                s.process.isolation = Isolation::AppContainer;
                return Ok(s);
            }
            Err(e) => {
                // The container's own entry on the spill folder would lock
                // the Low-integrity fallback out of it.
                if let Ok(sid) = container_sid(&limits.profile) {
                    let _ = revoke(workdir, sid.0);
                }
                format!("Windows refused the AppContainer ({e})")
            }
        }
    } else {
        "the AppContainer was switched off".to_owned()
    };
    let token = low_integrity_token()?;
    let mut s = start_relaxed(exe, args, limits, workdir, &Identity::Token(&token))?;
    s.process.isolation = Isolation::LowIntegrity;
    s.process.fallback = Some(reason);
    Ok(s)
}

/// Mitigations every supported Windows (8 and later) knows.
const BASE_MITIGATION_POLICY: u64 = MIT_HEAP_TERMINATE
    | MIT_BOTTOM_UP_ASLR
    | MIT_HIGH_ENTROPY_ASLR
    | MIT_STRICT_HANDLE_CHECKS
    | MIT_EXTENSION_POINT_DISABLE;

/// [`start`] with every mitigation; if Windows refuses the newer ones as
/// unknown (older Windows 10), again with the base set only.
fn start_relaxed(
    exe: &Path,
    args: &[&OsStr],
    limits: &Limits,
    workdir: &Path,
    identity: &Identity<'_>,
) -> std::io::Result<Spawned> {
    let first = if limits.pretend_old_windows {
        Err(pretended_refusal("UpdateProcThreadAttribute(mitigations)"))
    } else {
        start(exe, args, limits, workdir, identity, MITIGATION_POLICY)
    };
    match first {
        Err(e) if refused_as_unknown(&e) => {
            let mut s = start(exe, args, limits, workdir, identity, BASE_MITIGATION_POLICY)?;
            s.process.relaxed.push(RELAXED_MITIGATIONS);
            Ok(s)
        }
        other => other,
    }
}

fn start(
    exe: &Path,
    args: &[&OsStr],
    limits: &Limits,
    workdir: &Path,
    identity: &Identity<'_>,
    policy: u64,
) -> std::io::Result<Spawned> {
    let (child_in, stdin) = std::io::pipe()?;
    let (stdout, child_out) = std::io::pipe()?;
    let (stderr, child_err) = std::io::pipe()?;
    let handles: [HANDLE; 3] = [
        child_in.as_raw_handle(),
        child_out.as_raw_handle(),
        child_err.as_raw_handle(),
    ];
    for h in handles {
        // SAFETY: handles owned by the pipe objects above, alive here.
        if unsafe { SetHandleInformation(h, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) } == 0 {
            return Err(last_error("SetHandleInformation"));
        }
    }

    let (job, relaxed) = create_job(limits)?;

    // Attribute list: handle list + mitigation policy (+ AppContainer).
    let count = match identity {
        Identity::Container(_) => 3,
        Identity::Token(_) => 2,
    };
    let mut size = 0usize;
    // SAFETY: size query with a NULL list (returns FALSE by design).
    unsafe { InitializeProcThreadAttributeList(std::ptr::null_mut(), count, 0, &mut size) };
    let mut buf = vec![0u64; size.div_ceil(8)];
    let list: LPPROC_THREAD_ATTRIBUTE_LIST = buf.as_mut_ptr().cast();
    // SAFETY: buffer of at least `size` bytes, 8-byte aligned.
    if unsafe { InitializeProcThreadAttributeList(list, count, 0, &mut size) } == 0 {
        return Err(last_error("InitializeProcThreadAttributeList"));
    }
    struct ListGuard(LPPROC_THREAD_ATTRIBUTE_LIST);
    impl Drop for ListGuard {
        fn drop(&mut self) {
            // SAFETY: initialised list.
            unsafe { DeleteProcThreadAttributeList(self.0) };
        }
    }
    let _guard = ListGuard(list);
    let caps = SECURITY_CAPABILITIES {
        AppContainerSid: match identity {
            Identity::Container(sid) => sid.0,
            Identity::Token(_) => std::ptr::null_mut(),
        },
        Capabilities: std::ptr::null_mut(),
        CapabilityCount: 0,
        Reserved: 0,
    };
    // SAFETY: `handles`, `policy` and `caps` (and the SID it points at)
    // outlive the CreateProcess call below.
    unsafe {
        if UpdateProcThreadAttribute(
            list,
            0,
            PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
            handles.as_ptr().cast::<c_void>(),
            size_of_val(&handles),
            std::ptr::null_mut(),
            std::ptr::null(),
        ) == 0
        {
            return Err(last_error("UpdateProcThreadAttribute(handles)"));
        }
        if UpdateProcThreadAttribute(
            list,
            0,
            PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY as usize,
            (&raw const policy).cast::<c_void>(),
            size_of::<u64>(),
            std::ptr::null_mut(),
            std::ptr::null(),
        ) == 0
        {
            return Err(last_error("UpdateProcThreadAttribute(mitigations)"));
        }
        if matches!(identity, Identity::Container(_))
            && UpdateProcThreadAttribute(
                list,
                0,
                PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES as usize,
                (&raw const caps).cast::<c_void>(),
                size_of::<SECURITY_CAPABILITIES>(),
                std::ptr::null_mut(),
                std::ptr::null(),
            ) == 0
        {
            return Err(last_error("UpdateProcThreadAttribute(AppContainer)"));
        }
    }

    let mut si = STARTUPINFOEXW::default();
    si.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
    si.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    si.StartupInfo.hStdInput = handles[0];
    si.StartupInfo.hStdOutput = handles[1];
    si.StartupInfo.hStdError = handles[2];
    si.lpAttributeList = list;

    let app = wide(exe.as_os_str());
    let mut cmd = command_line(exe, args);
    let env = environment_block(workdir, matches!(identity, Identity::Container(_)));
    let cwd = wide(workdir.as_os_str());
    let flags = CREATE_SUSPENDED
        | EXTENDED_STARTUPINFO_PRESENT
        | CREATE_NO_WINDOW
        | CREATE_UNICODE_ENVIRONMENT;
    let mut pi = PROCESS_INFORMATION::default();
    // SAFETY: all pointers are to live, NUL-terminated buffers owned above;
    // `cmd` is mutable as the API requires.
    let ok = unsafe {
        match identity {
            Identity::Container(_) => CreateProcessW(
                app.as_ptr(),
                cmd.as_mut_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
                flags,
                env.as_ptr().cast(),
                cwd.as_ptr(),
                &si.StartupInfo,
                &mut pi,
            ),
            Identity::Token(token) => CreateProcessAsUserW(
                token.0,
                app.as_ptr(),
                cmd.as_mut_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
                flags,
                env.as_ptr().cast(),
                cwd.as_ptr(),
                &si.StartupInfo,
                &mut pi,
            ),
        }
    };
    if ok == 0 {
        return Err(last_error("CreateProcess"));
    }
    let process = Owned(pi.hProcess);
    let thread = Owned(pi.hThread);
    // SAFETY: valid job and process handles.
    if unsafe { AssignProcessToJobObject(job.0, process.0) } == 0 {
        let e = last_error("AssignProcessToJobObject");
        // SAFETY: suspended process we created.
        unsafe { TerminateProcess(process.0, 1) };
        return Err(e);
    }
    // SAFETY: suspended main thread of the process we created.
    if unsafe { ResumeThread(thread.0) } == u32::MAX {
        let e = last_error("ResumeThread");
        // SAFETY: as above.
        unsafe { TerminateJobObject(job.0, 1) };
        return Err(e);
    }
    drop(thread);
    // The child's pipe ends close here, in the parent.
    drop((child_in, child_out, child_err));
    Ok(Spawned {
        stdin,
        stdout,
        stderr,
        process: Process {
            process,
            job,
            pid: pi.dwProcessId,
            isolation: Isolation::LowIntegrity,
            fallback: None,
            relaxed,
        },
    })
}

/// Peak committed memory of this process, counted the way the Job Object
/// counts a worker's, for the release checks.
#[must_use]
pub fn own_peak_memory_bytes() -> Option<u64> {
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    let mut c = PROCESS_MEMORY_COUNTERS {
        cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    // SAFETY: the pseudo handle of this process; a buffer of the size given.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &raw mut c, c.cb) };
    (ok != 0).then_some(c.PeakPagefileUsage as u64)
}

/// Committed memory of this process now, counted the way the Job Object
/// counts a worker's.
#[must_use]
pub fn own_memory_bytes() -> Option<u64> {
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    let mut c = PROCESS_MEMORY_COUNTERS {
        cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    // SAFETY: the pseudo handle of this process; a buffer of the size given.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &raw mut c, c.cb) };
    (ok != 0).then_some(c.PagefileUsage as u64)
}

// ---------------------------------------------------------------------------
// Probes run inside the worker.

/// This process's mandatory integrity level.
#[must_use]
pub fn integrity_level() -> Option<String> {
    let mut tok: HANDLE = std::ptr::null_mut();
    // SAFETY: pseudo-handle; out-pointer.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok) } == 0 {
        return None;
    }
    let tok = Owned(tok);
    let mut len = 0u32;
    // SAFETY: size query.
    unsafe {
        GetTokenInformation(
            tok.0,
            TokenIntegrityLevel,
            std::ptr::null_mut(),
            0,
            &mut len,
        )
    };
    if len == 0 || len > 4096 {
        return None;
    }
    let mut buf = vec![0u64; (len as usize).div_ceil(8)];
    // SAFETY: buffer of at least `len` bytes, aligned.
    if unsafe {
        GetTokenInformation(
            tok.0,
            TokenIntegrityLevel,
            buf.as_mut_ptr().cast(),
            len,
            &mut len,
        )
    } == 0
    {
        return None;
    }
    // SAFETY: the buffer now holds a TOKEN_MANDATORY_LABEL whose SID lives in
    // the same buffer.
    let rid = unsafe {
        let label = &*buf.as_ptr().cast::<TOKEN_MANDATORY_LABEL>();
        let sid = label.Label.Sid;
        let count = *GetSidSubAuthorityCount(sid);
        if count == 0 {
            return None;
        }
        *GetSidSubAuthority(sid, u32::from(count) - 1)
    };
    Some(
        match rid {
            0x0000 => "untrusted",
            0x1000..=0x1FFF => "low",
            0x2000..=0x2FFF => "medium",
            0x3000..=0x3FFF => "high",
            _ => "system",
        }
        .to_owned(),
    )
}

/// Whether this process runs in an AppContainer.
#[must_use]
pub fn app_container() -> Option<bool> {
    let mut tok: HANDLE = std::ptr::null_mut();
    // SAFETY: pseudo-handle; out-pointer.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok) } == 0 {
        return None;
    }
    let tok = Owned(tok);
    let mut value = 0u32;
    let mut len = 0u32;
    // SAFETY: valid token; a u32 buffer of the declared size.
    let ok = unsafe {
        GetTokenInformation(
            tok.0,
            TokenIsAppContainer,
            (&raw mut value).cast(),
            size_of::<u32>() as u32,
            &mut len,
        )
    };
    (ok != 0).then_some(value != 0)
}

/// Whether this process is in a Job Object.
#[must_use]
pub fn in_job() -> Option<bool> {
    let mut r = 0;
    // SAFETY: pseudo-handle; NULL job = any job; out-pointer.
    (unsafe { IsProcessInJob(GetCurrentProcess(), std::ptr::null_mut(), &mut r) } != 0)
        .then_some(r != 0)
}

/// Tries to start `cmd.exe /c exit 0`; `true` if Windows refused.
#[must_use]
pub fn child_process_blocked() -> Option<bool> {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let cmd = Path::new(&root).join("System32").join("cmd.exe");
    match std::process::Command::new(cmd)
        .args(["/c", "exit", "0"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        Err(_) => Some(true),
        Ok(mut c) => {
            let _ = c.kill();
            let _ = c.wait();
            Some(false)
        }
    }
}

/// Tries to create a file in the user's Documents folder; `true` if refused.
#[must_use]
pub fn documents_write_blocked() -> Option<bool> {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath};
    let mut p: windows_sys::core::PWSTR = std::ptr::null_mut();
    // SAFETY: known GUID; default token; out-pointer freed with CoTaskMemFree.
    let hr = unsafe { SHGetKnownFolderPath(&FOLDERID_Documents, 0, std::ptr::null_mut(), &mut p) };
    if hr < 0 || p.is_null() {
        if !p.is_null() {
            // SAFETY: allocated by the shell.
            unsafe { CoTaskMemFree(p.cast()) };
        }
        return None;
    }
    // SAFETY: NUL-terminated string from the shell.
    let docs = unsafe {
        let len = (0..).take_while(|&i| *p.add(i) != 0).count();
        let s = std::ffi::OsString::from_wide(std::slice::from_raw_parts(p, len));
        CoTaskMemFree(p.cast());
        s
    };
    let probe = Path::new(&docs).join(format!("docugrid-sandbox-probe-{}.tmp", std::process::id()));
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Err(_) => Some(true),
        Ok(f) => {
            drop(f);
            let _ = std::fs::remove_file(&probe);
            Some(false)
        }
    }
}
