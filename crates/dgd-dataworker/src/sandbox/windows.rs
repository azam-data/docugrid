//! The Windows sandbox for the data worker.
//!
//! [`spawn`] does, in order:
//!
//! 1. **Token.** `CreateRestrictedToken(DISABLE_MAX_PRIVILEGE)` on the
//!    user's own token (every privilege but `SeChangeNotify` removed), then
//!    sets its mandatory label to **Low** (`S-1-16-4096`). A Low process can
//!    read the user's files (DuckDB still needs `allowed_paths` to read any)
//!    but cannot write to anything labelled Medium: Documents, Desktop, the
//!    registry under HKCU, other processes.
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
//! 5. The process starts **suspended** with a minimal environment
//!    (`SystemRoot`, `TEMP`/`TMP` = its Low-labelled spill folder), is put in
//!    the job, and only then resumed, so no worker code runs outside the job.
//!
//! What it does not block: network access (a Job Object cannot, and
//! `duckdb.dll` imports Winsock); reading files the user can read. DuckDB's
//! own lockdown covers both for DuckDB; see `docs/phase-2.md`.
#![allow(unsafe_code)]

use std::ffi::{OsStr, c_void};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::time::Duration;

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_INVALID_PARAMETER, HANDLE, HANDLE_FLAG_INHERIT, LocalFree,
    SetHandleInformation, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, ConvertStringSidToSidW, SDDL_REVISION_1,
    SE_FILE_OBJECT, SetNamedSecurityInfoW,
};
use windows_sys::Win32::Security::{
    ACL, CreateRestrictedToken, DISABLE_MAX_PRIVILEGE, GetLengthSid, GetSecurityDescriptorSacl,
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, LABEL_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, PSID, SID_AND_ATTRIBUTES, SetTokenInformation, TOKEN_ADJUST_DEFAULT,
    TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TokenIntegrityLevel,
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
    JOB_OBJECT_UILIMIT_ALL, JOB_OBJECT_UILIMIT_IME, SE_GROUP_INTEGRITY,
};
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessAsUserW,
    DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess,
    GetExitCodeProcess, InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
    OpenProcessToken, PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY,
    PROCESS_INFORMATION, ResumeThread, STARTF_USESTDHANDLES, STARTUPINFOEXW, TerminateProcess,
    UpdateProcThreadAttribute, WaitForSingleObject,
};

use super::{Limits, Spawned};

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

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

fn last_error(what: &str) -> std::io::Error {
    let e = std::io::Error::last_os_error();
    std::io::Error::new(e.kind(), format!("{what}: {e}"))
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

fn create_job(limits: &Limits) -> std::io::Result<Owned> {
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
        return Err(last_error("SetInformationJobObject(cpu)"));
    }
    set_ui_restrictions(&job)?;
    Ok(job)
}

/// UI restrictions the worker gets on every supported Windows version
/// (handles, clipboard, system parameters, display settings, global atoms,
/// desktop, exit). Recent Windows 11 and Server builds also know
/// `JOB_OBJECT_UILIMIT_IME`, which older Windows 10 builds reject with
/// `ERROR_INVALID_PARAMETER`, so it is only added where it is accepted.
const UI_LIMITS_BASE: u32 = JOB_OBJECT_UILIMIT_ALL & !JOB_OBJECT_UILIMIT_IME;

fn set_ui_restrictions(job: &Owned) -> std::io::Result<()> {
    for class in [JOB_OBJECT_UILIMIT_ALL, UI_LIMITS_BASE] {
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
            return Ok(());
        }
        let err = std::io::Error::last_os_error();
        if class == UI_LIMITS_BASE || err.raw_os_error() != Some(ERROR_INVALID_PARAMETER as i32) {
            return Err(std::io::Error::new(
                err.kind(),
                format!("SetInformationJobObject(ui): {err}"),
            ));
        }
    }
    Ok(())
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

/// `SystemRoot`, `TEMP`, `TMP` only (sorted, double-NUL terminated).
fn environment_block(workdir: &Path) -> Vec<u16> {
    let mut vars: Vec<(String, std::ffi::OsString)> = Vec::new();
    if let Some(sr) = std::env::var_os("SystemRoot") {
        vars.push(("SystemRoot".into(), sr));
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

/// Starts `exe` in the sandbox.
pub fn spawn(
    exe: &Path,
    args: &[&OsStr],
    limits: &Limits,
    workdir: &Path,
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

    let job = create_job(limits)?;
    let token = low_integrity_token()?;

    // Attribute list: handle list + mitigation policy.
    let mut size = 0usize;
    // SAFETY: size query with a NULL list (returns FALSE by design).
    unsafe { InitializeProcThreadAttributeList(std::ptr::null_mut(), 2, 0, &mut size) };
    let mut buf = vec![0u64; size.div_ceil(8)];
    let list: LPPROC_THREAD_ATTRIBUTE_LIST = buf.as_mut_ptr().cast();
    // SAFETY: buffer of at least `size` bytes, 8-byte aligned.
    if unsafe { InitializeProcThreadAttributeList(list, 2, 0, &mut size) } == 0 {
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
    let policy: u64 = MITIGATION_POLICY;
    // SAFETY: `handles` and `policy` outlive CreateProcessAsUserW below.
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
    let env = environment_block(workdir);
    let cwd = wide(workdir.as_os_str());
    let mut pi = PROCESS_INFORMATION::default();
    // SAFETY: all pointers are to live, NUL-terminated buffers owned above;
    // `cmd` is mutable as the API requires.
    let ok = unsafe {
        CreateProcessAsUserW(
            token.0,
            app.as_ptr(),
            cmd.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
            CREATE_SUSPENDED
                | EXTENDED_STARTUPINFO_PRESENT
                | CREATE_NO_WINDOW
                | CREATE_UNICODE_ENVIRONMENT,
            env.as_ptr().cast(),
            cwd.as_ptr(),
            &si.StartupInfo,
            &mut pi,
        )
    };
    if ok == 0 {
        return Err(last_error("CreateProcessAsUserW"));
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
        },
    })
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
