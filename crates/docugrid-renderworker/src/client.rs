//! The app side: a small pool of sandboxed render workers.
//!
//! [`RenderPool`] implements [`docugrid_typeset::Runner`], so the app runs
//! every layout through it. Each job gets a time limit; a worker that runs
//! past it is force-stopped (the whole process is ended, which a thread in
//! the app cannot be) and the next job starts a fresh one.

use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::OsStr;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use dgd_sandbox::{self as sandbox, Isolation, Limits, Process};
use docugrid_typeset::livehost::NOT_LAID_OUT;
use docugrid_typeset::{
    Job, JobOutput, LiveCall, LiveReply, LiveRunner, Prepared, Runner, TypesetError,
};
use typst::foundations::Bytes;

use crate::protocol::{
    ErrorKind, FontRef, FrameError, Hash, MAX_CACHE_BYTES, MAX_RESPONSE_BLOBS, MAX_RESPONSE_HEADER,
    Request, Response, SandboxReport, hash, read_message, write_message,
};

/// File name of the worker executable.
pub const WORKER_FILE_NAME: &str = if cfg!(windows) {
    "docugrid-renderworker.exe"
} else {
    "docugrid-renderworker"
};

/// Memory cap for one render worker. Layout of a long report with many
/// pictures can need a lot more than a data query.
pub const RENDER_MEMORY_BYTES: u64 = 1536 * 1024 * 1024;

/// Memory use past which the page editor's worker drops Typst's cache
/// after a call (two thirds of [`RENDER_MEMORY_BYTES`], so the kept layout
/// can't grow until the worker is stopped).
pub const LIVE_MEMORY_BYTES: u64 = RENDER_MEMORY_BYTES / 3 * 2;

/// How long a new worker may take to start and say hello.
const START_TIMEOUT: Duration = Duration::from_secs(30);

/// How much of a worker's error output to keep.
const STDERR_KEEP: usize = 16 * 1024;

/// Where DocuGrid installs the worker: next to the running executable.
///
/// # Errors
/// If the running executable's path is unknown.
pub fn default_worker_path() -> std::io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    Ok(exe
        .parent()
        .ok_or_else(|| std::io::Error::other("executable has no folder"))?
        .join(WORKER_FILE_NAME))
}

/// How to start render workers.
#[derive(Debug, Clone)]
pub struct PoolOptions {
    /// Absolute path of `docugrid-renderworker(.exe)`.
    pub exe: PathBuf,
    /// Sandbox limits for each worker.
    pub limits: Limits,
    /// Most workers running at once (at least 1).
    pub max_workers: usize,
}

impl PoolOptions {
    /// Defaults with the given executable: the render worker's own
    /// AppContainer, a 1.5 GiB memory cap, no CPU cap, two workers.
    #[must_use]
    pub fn new(exe: PathBuf) -> Self {
        Self {
            exe,
            limits: Limits {
                memory_bytes: RENDER_MEMORY_BYTES,
                cpu_percent: 100,
                app_container: true,
                profile: sandbox::RENDER_WORKER,
                ..Limits::default()
            },
            max_workers: 2,
        }
    }
}

/// How the last started worker is sandboxed, for the shield popover.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerStatus {
    /// How the worker is isolated.
    pub isolation: Isolation,
    /// Why it is not in its AppContainer, if it fell back.
    pub fallback_reason: Option<String>,
    /// Settings this Windows version refused and that were left out.
    pub relaxed: Vec<&'static str>,
    /// What the worker sees from the inside.
    pub report: SandboxReport,
    /// The memory cap.
    pub memory_bytes: u64,
}

/// A pool of render workers. Cheap to share: wrap it in an `Arc`.
#[derive(Debug)]
pub struct RenderPool {
    opts: PoolOptions,
    state: Mutex<PoolState>,
    freed: Condvar,
    status: Mutex<Option<WorkerStatus>>,
    hashes: Mutex<HashMap<(usize, usize), (Bytes, Hash)>>,
    /// The worker holding the page editor's live layout. It is taken from
    /// the pool and counts as busy until the editor closes, so the pool
    /// never runs more than `max_workers` workers in all.
    live: Mutex<Option<Conn>>,
    /// The worker that checks grammar, once it was asked for. It is one more
    /// than the pool's, so a long check never holds up a layout or export.
    grammar: Mutex<Option<Conn>>,
}

#[derive(Debug, Default)]
struct PoolState {
    idle: Vec<Conn>,
    busy: usize,
}

impl RenderPool {
    /// A pool that starts workers when they are first needed.
    ///
    /// # Errors
    /// If the worker path is not absolute.
    pub fn new(mut opts: PoolOptions) -> std::io::Result<Self> {
        if !opts.exe.is_absolute() {
            return Err(std::io::Error::other("render worker path must be absolute"));
        }
        opts.max_workers = opts.max_workers.max(1);
        Ok(Self {
            opts,
            state: Mutex::new(PoolState::default()),
            freed: Condvar::new(),
            status: Mutex::new(None),
            hashes: Mutex::new(HashMap::new()),
            live: Mutex::new(None),
            grammar: Mutex::new(None),
        })
    }

    /// Starts one worker now (if none is idle), so the first preview does
    /// not wait for it, and returns its status.
    ///
    /// # Errors
    /// If the worker cannot start.
    pub fn warm_up(&self) -> Result<WorkerStatus, TypesetError> {
        let conn = self.take()?;
        self.give_back(Some(conn));
        self.status()
            .ok_or_else(|| TypesetError::Compile(vec!["render worker did not start".into()]))
    }

    /// How the last started worker is sandboxed, if one has started.
    #[must_use]
    pub fn status(&self) -> Option<WorkerStatus> {
        self.status
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The pool's options.
    #[must_use]
    pub fn options(&self) -> &PoolOptions {
        &self.opts
    }

    /// The highest peak memory of the idle workers (for the release
    /// checks), or `None` when no worker is idle.
    pub fn peak_memory_bytes(&self) -> Option<u64> {
        let mut st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        st.idle
            .iter_mut()
            .filter_map(|c| c.process.peak_memory_bytes())
            .max()
    }

    /// Peak memory of the worker holding the page editor's live layout
    /// (for the typing speed test), or `None` when no layout is kept.
    pub fn live_peak_memory_bytes(&self) -> Option<u64> {
        self.live
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_mut()
            .and_then(|c| c.process.peak_memory_bytes())
    }

    /// Loads and calculates `xlsx` in a fresh worker of its own, then stops
    /// that worker. A spreadsheet that needs more time or memory than a
    /// worker may use is refused here, before DocuGrid loads it itself.
    ///
    /// # Errors
    /// Why the spreadsheet was refused, as a message for the user.
    pub fn check_workbook(&self, xlsx: &[u8], timeout: Duration) -> Result<(), String> {
        let mut conn = self.start().map_err(|e| e.to_string())?;
        match conn.call(&Request::CheckWorkbook, &[xlsx], timeout) {
            Ok((Response::WorkbookOk, _)) => Ok(()),
            Ok((Response::Error { messages, .. }, _)) => Err(messages.join("; ")),
            Ok(_) => Err("the render worker sent an unexpected answer".into()),
            Err(CallError::Timeout) => Err(format!(
                "the spreadsheet takes more than {} seconds to calculate",
                timeout.as_secs()
            )),
            Err(e) => Err(e.describe(&mut conn).replace(
                "the document needs more memory",
                "the spreadsheet needs more memory",
            )),
        }
        // `conn` is dropped here, which ends the worker.
    }

    /// What the grammar check finds in each of `texts`. The worker is kept,
    /// with its rules, for the next check; one that takes too long or fails
    /// is stopped, and the next check starts another.
    ///
    /// # Errors
    /// Why the check could not run, as a message for the user.
    pub fn check_grammar(
        &self,
        texts: &[&str],
        options: &docugrid_grammar::Options,
        timeout: Duration,
    ) -> Result<Vec<Vec<docugrid_grammar::Issue>>, String> {
        let mut slot = self.grammar.lock().unwrap_or_else(PoisonError::into_inner);
        let mut conn = match slot.take() {
            Some(conn) => conn,
            None => self.start().map_err(|e| e.to_string())?,
        };
        let request = Request::CheckGrammar {
            options: options.clone(),
        };
        let blobs: Vec<&[u8]> = texts.iter().map(|t| t.as_bytes()).collect();
        match conn.call(&request, &blobs, timeout) {
            Ok((Response::Grammar(found), _)) if found.len() == texts.len() => {
                *slot = Some(conn);
                Ok(found)
            }
            Ok(_) => Err("the render worker sent an unexpected answer".into()),
            // Dropping `conn` ends the worker.
            Err(e) => Err(e.describe(&mut conn)),
        }
    }

    /// Peak memory of the worker that checks grammar, or `None` when none
    /// runs.
    pub fn grammar_peak_memory_bytes(&self) -> Option<u64> {
        self.grammar
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_mut()
            .and_then(|c| c.process.peak_memory_bytes())
    }

    /// Takes an idle worker, or starts one, waiting while all are busy.
    fn take(&self) -> Result<Conn, TypesetError> {
        let mut st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if let Some(c) = st.idle.pop() {
                st.busy += 1;
                return Ok(c);
            }
            if st.busy < self.opts.max_workers {
                st.busy += 1;
                drop(st);
                return self.start().inspect_err(|_| self.give_back(None));
            }
            st = self.freed.wait(st).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Returns a worker to the pool; `None` when it was stopped.
    fn give_back(&self, conn: Option<Conn>) {
        let mut st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        st.busy = st.busy.saturating_sub(1);
        if let Some(c) = conn {
            st.idle.push(c);
        }
        drop(st);
        self.freed.notify_one();
    }

    fn start(&self) -> Result<Conn, TypesetError> {
        let fail =
            |e: String| TypesetError::Compile(vec![format!("cannot start the render worker: {e}")]);
        let mut conn = Conn::spawn(&self.opts).map_err(|e| fail(e.to_string()))?;
        let (resp, _) = conn
            .call(&Request::Hello, &[], START_TIMEOUT)
            .map_err(|e| fail(e.describe(&mut conn)))?;
        let Response::Hello {
            sandbox: report, ..
        } = resp
        else {
            return Err(fail("unexpected answer".into()));
        };
        let status = WorkerStatus {
            isolation: conn.process.isolation(),
            fallback_reason: conn.process.fallback_reason().map(str::to_owned),
            relaxed: conn.process.relaxed().to_vec(),
            report,
            memory_bytes: self.opts.limits.memory_bytes,
        };
        *self.status.lock().unwrap_or_else(PoisonError::into_inner) = Some(status);
        Ok(conn)
    }

    /// The blake3 hash of a font's data, remembered by its address (the
    /// entry keeps the data alive, so the address cannot be reused).
    fn font_hash(&self, data: &Bytes) -> Hash {
        let key = (data.as_ptr() as usize, data.len());
        let mut map = self.hashes.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, h)) = map.get(&key) {
            return h.clone();
        }
        if map.len() > 512 {
            map.clear();
        }
        let h = hash(data);
        map.insert(key, (data.clone(), h.clone()));
        h
    }

    /// The files and fonts of `prepared` by hash, and the data this worker
    /// has not been sent yet.
    fn data_for<'a>(&self, conn: &Conn, prepared: &'a Prepared) -> Result<Sending<'a>, CallError> {
        let mut data: Vec<(Hash, &[u8])> = Vec::new();
        let files: Vec<(String, Hash)> = prepared
            .files
            .iter()
            .map(|(path, bytes)| {
                let h = hash(bytes);
                data.push((h.clone(), bytes));
                (path.clone(), h)
            })
            .collect();
        let fonts: Vec<FontRef> = prepared
            .fonts
            .iter()
            .map(|f| {
                let h = self.font_hash(f.data());
                data.push((h.clone(), f.data()));
                FontRef {
                    hash: h,
                    index: f.index(),
                }
            })
            .collect();
        let mut seen = HashSet::new();
        let new: Vec<(Hash, &[u8])> = data
            .into_iter()
            .filter(|(h, _)| !conn.sent.contains(h) && seen.insert(h.clone()))
            .collect();
        let new_bytes: u64 = new.iter().map(|(_, b)| b.len() as u64).sum();
        if conn.sent_bytes + new_bytes > MAX_CACHE_BYTES {
            return Err(CallError::Full);
        }
        Ok(Sending {
            files,
            fonts,
            new,
            new_bytes,
        })
    }

    /// Runs `job` on `conn`. `prepared` is taken once the worker has it, so
    /// that a long report's markup isn't kept beside the PDF that comes
    /// back; it is still there after [`CallError::Full`].
    fn run_once(
        &self,
        conn: &mut Conn,
        prepared: &mut Option<Prepared>,
        job: &Job,
        timeout: Duration,
    ) -> Result<Response, CallError> {
        let Some(p) = prepared.as_ref() else {
            return Err(CallError::Gone("the report was sent before".into()));
        };
        let sending = self.data_for(conn, p)?;
        let mut blobs: Vec<&[u8]> = vec![p.markup.as_bytes()];
        blobs.extend(sending.new.iter().map(|(_, b)| *b));
        let req = Request::Run {
            job: job.clone(),
            new_data: sending.hashes(),
            files: sending.files.clone(),
            fonts: sending.fonts.clone(),
            figures: p.figures.clone(),
            chunks: p.chunks.clone(),
        };
        conn.send(&req, &blobs)?;
        // The worker keeps what it was sent, even if the job fails.
        sending.sent(conn);
        drop(req);
        *prepared = None;
        let (resp, out) = conn.answer(timeout)?;
        conn.last_blobs = out;
        Ok(resp)
    }

    /// One call to the live layout on `conn`.
    fn live_once(
        &self,
        conn: &mut Conn,
        prepared: Option<&Prepared>,
        call: &LiveCall,
        timeout: Duration,
    ) -> Result<(Response, Vec<Vec<u8>>), CallError> {
        let Some(prepared) = prepared else {
            let req = Request::Live {
                call: call.clone(),
                new_data: Vec::new(),
                files: Vec::new(),
                fonts: Vec::new(),
                figures: Vec::new(),
            };
            return conn.call(&req, &[], timeout);
        };
        let sending = self.data_for(conn, prepared)?;
        let mut blobs: Vec<&[u8]> = vec![prepared.markup.as_bytes()];
        blobs.extend(sending.new.iter().map(|(_, b)| *b));
        let req = Request::Live {
            call: call.clone(),
            new_data: sending.hashes(),
            files: sending.files.clone(),
            fonts: sending.fonts.clone(),
            figures: prepared.figures.clone(),
        };
        let answer = conn.call(&req, &blobs, timeout)?;
        sending.sent(conn);
        Ok(answer)
    }
}

/// What one request sends: the document's files and fonts by hash, and
/// the data the worker does not hold yet.
struct Sending<'a> {
    files: Vec<(String, Hash)>,
    fonts: Vec<FontRef>,
    new: Vec<(Hash, &'a [u8])>,
    new_bytes: u64,
}

impl Sending<'_> {
    fn hashes(&self) -> Vec<Hash> {
        self.new.iter().map(|(h, _)| h.clone()).collect()
    }

    /// Notes that the worker now holds the new data.
    fn sent(self, conn: &mut Conn) {
        conn.sent.extend(self.new.into_iter().map(|(h, _)| h));
        conn.sent_bytes += self.new_bytes;
    }
}

impl Runner for RenderPool {
    fn run(
        &self,
        prepared: Prepared,
        job: &Job,
        timeout: Duration,
    ) -> Result<JobOutput, TypesetError> {
        let deadline = Instant::now() + timeout;
        let mut conn = self.take()?;
        let mut prepared = Some(prepared);
        let mut result = self.run_once(&mut conn, &mut prepared, job, timeout);
        if matches!(result, Err(CallError::Full)) {
            // This worker holds too much old data: replace it.
            drop(conn);
            self.give_back(None);
            conn = self.take()?;
            let left = deadline.saturating_duration_since(Instant::now());
            result = self.run_once(&mut conn, &mut prepared, job, left);
        }
        match result {
            Ok(resp) => {
                let blobs = std::mem::take(&mut conn.last_blobs);
                // A group's PDFs are no use to the next job: the worker that
                // got them goes.
                let keep = !matches!(job, Job::Join { .. });
                self.give_back(keep.then_some(conn));
                to_output(job, resp, blobs)
            }
            Err(CallError::Timeout) => {
                // Force-stop: end the whole worker process.
                conn.process.kill();
                drop(conn);
                self.give_back(None);
                Err(TypesetError::Timeout(timeout))
            }
            Err(e) => {
                let message = e.describe(&mut conn);
                drop(conn);
                self.give_back(None);
                Err(failed(job, message))
            }
        }
    }
}

impl LiveRunner for RenderPool {
    fn live(
        &self,
        prepared: Option<Prepared>,
        call: LiveCall,
        timeout: Duration,
    ) -> Result<LiveReply, TypesetError> {
        let fail = |m: String| TypesetError::Compile(vec![m]);
        let mut slot = self.live.lock().unwrap_or_else(PoisonError::into_inner);
        let update = matches!(call, LiveCall::Update { .. });
        let mut conn = match slot.take() {
            Some(conn) => conn,
            // A new worker holds no layout: only an update can start one.
            None if !update => return Err(fail(NOT_LAID_OUT.into())),
            None => self.take()?,
        };
        let deadline = Instant::now() + timeout;
        let mut result = self.live_once(&mut conn, prepared.as_ref(), &call, timeout);
        if matches!(result, Err(CallError::Full)) {
            drop(conn);
            self.give_back(None);
            conn = self.take()?;
            let left = deadline.saturating_duration_since(Instant::now());
            result = self.live_once(&mut conn, prepared.as_ref(), &call, left);
        }
        match result {
            Ok((resp, blobs)) => {
                *slot = Some(conn);
                live_reply(resp, blobs)
            }
            Err(CallError::Timeout) => {
                conn.process.kill();
                drop(conn);
                self.give_back(None);
                Err(TypesetError::Timeout(timeout))
            }
            Err(e) => {
                let message = e.describe(&mut conn);
                drop(conn);
                self.give_back(None);
                Err(fail(message))
            }
        }
    }

    fn end_live(&self) {
        let conn = self
            .live
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(mut conn) = conn {
            let _ = conn.call(&Request::Shutdown, &[], Duration::from_secs(2));
            drop(conn);
            self.give_back(None);
        }
    }
}

/// The live layout's answer from the worker's message.
fn live_reply(resp: Response, blobs: Vec<Vec<u8>>) -> Result<LiveReply, TypesetError> {
    let wrong =
        || TypesetError::Compile(vec!["the render worker sent an unexpected answer".into()]);
    match resp {
        Response::Live(LiveReply::Svgs(_)) => blobs
            .into_iter()
            .map(String::from_utf8)
            .collect::<Result<Vec<_>, _>>()
            .map(LiveReply::Svgs)
            .map_err(|_| wrong()),
        Response::Live(reply) => Ok(reply),
        Response::Error { messages, .. } => Err(TypesetError::Compile(messages)),
        _ => Err(wrong()),
    }
}

impl Drop for RenderPool {
    fn drop(&mut self) {
        for kept in [&mut self.live, &mut self.grammar] {
            let kept = kept.get_mut().unwrap_or_else(PoisonError::into_inner);
            if let Some(mut c) = kept.take() {
                let _ = c.call(&Request::Shutdown, &[], Duration::from_secs(2));
            }
        }
        let st = self.state.get_mut().unwrap_or_else(PoisonError::into_inner);
        for mut c in st.idle.drain(..) {
            let _ = c.call(&Request::Shutdown, &[], Duration::from_secs(2));
        }
    }
}

fn failed(job: &Job, message: String) -> TypesetError {
    if job.is_export() {
        TypesetError::Export(vec![message])
    } else {
        TypesetError::Compile(vec![message])
    }
}

fn to_output(job: &Job, resp: Response, blobs: Vec<Vec<u8>>) -> Result<JobOutput, TypesetError> {
    let wrong = || failed(job, "the render worker sent an unexpected answer".into());
    let out = match (job, resp) {
        (_, Response::Error { kind, messages }) => {
            return Err(match kind {
                ErrorKind::Compile => TypesetError::Compile(messages),
                ErrorKind::Export => TypesetError::Export(messages),
                ErrorKind::Request => {
                    failed(job, format!("render worker: {}", messages.join("; ")))
                }
            });
        }
        (
            Job::Pdf { .. } | Job::Join { .. },
            Response::Pdf {
                pages,
                warnings,
                layers,
            },
        ) => {
            let [pdf]: [Vec<u8>; 1] = blobs.try_into().map_err(|_| wrong())?;
            JobOutput::Pdf {
                pdf,
                pages,
                warnings,
                layers,
            }
        }
        (Job::Preview { .. }, Response::Preview { page_count }) => {
            let pages = blobs
                .into_iter()
                .map(String::from_utf8)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| wrong())?;
            JobOutput::Preview { pages, page_count }
        }
        (Job::Part { .. }, Response::Part(part)) => {
            let [pdf]: [Vec<u8>; 1] = blobs.try_into().map_err(|_| wrong())?;
            JobOutput::Part { pdf, part }
        }
        (Job::PageMap, Response::PageMap(map)) => JobOutput::PageMap(map),
        (Job::UsedFonts, Response::UsedFonts(list)) => JobOutput::UsedFonts(list),
        _ => return Err(wrong()),
    };
    Ok(out)
}

/// Why a call to a worker failed.
#[derive(Debug)]
enum CallError {
    /// No answer in time.
    Timeout,
    /// The worker cannot take more data.
    Full,
    /// The worker went away or broke the protocol.
    Gone(String),
}

impl CallError {
    /// A message for the user, with the worker's exit code and error output.
    fn describe(&self, conn: &mut Conn) -> String {
        match self {
            Self::Timeout => "the render worker did not answer in time".into(),
            Self::Full => "too much font and picture data".into(),
            Self::Gone(why) => {
                let code = conn
                    .process
                    .wait_timeout(Duration::from_secs(2))
                    .ok()
                    .flatten();
                let tail = conn.stderr_tail();
                let memory = tail.contains("memory allocation")
                    || code.is_some_and(|c| c as u32 == 0xC000_0017 || c as u32 == 0xC000_012D);
                if memory {
                    format!(
                        "the document needs more memory than the render worker may use ({} MB)",
                        conn.memory_bytes / (1024 * 1024)
                    )
                } else {
                    let mut m = format!("the render worker stopped unexpectedly ({why}");
                    if let Some(c) = code {
                        m.push_str(&format!(", exit code {c}"));
                    }
                    m.push(')');
                    if let Some(line) = tail.lines().rev().find(|l| !l.trim().is_empty()) {
                        m.push_str(": ");
                        m.push_str(line.trim());
                    }
                    m
                }
            }
        }
    }
}

type Message = Result<(Response, Vec<Vec<u8>>), FrameError>;

/// One running worker.
#[derive(Debug)]
struct Conn {
    stdin: std::io::PipeWriter,
    rx: Receiver<Message>,
    process: Process,
    stderr: Arc<Mutex<VecDeque<u8>>>,
    workdir: PathBuf,
    sent: HashSet<Hash>,
    sent_bytes: u64,
    last_blobs: Vec<Vec<u8>>,
    memory_bytes: u64,
}

impl Conn {
    fn spawn(opts: &PoolOptions) -> std::io::Result<Self> {
        let workdir = sandbox::create_work_dir(&opts.limits.profile)?;
        let spawned = sandbox::spawn(&opts.exe, &[OsStr::new("--worker")], &opts.limits, &workdir)
            .inspect_err(|_| {
                let _ = std::fs::remove_dir_all(&workdir);
            })?;
        let (tx, rx) = channel();
        let mut out = std::io::BufReader::new(spawned.stdout);
        std::thread::Builder::new()
            .name("renderworker-read".into())
            .spawn(move || {
                loop {
                    let m: Message =
                        read_message(&mut out, MAX_RESPONSE_HEADER, MAX_RESPONSE_BLOBS);
                    let stop = m.is_err();
                    if tx.send(m).is_err() || stop {
                        break;
                    }
                }
            })?;
        let stderr = Arc::new(Mutex::new(VecDeque::new()));
        let tail = Arc::clone(&stderr);
        let mut err = spawned.stderr;
        std::thread::Builder::new()
            .name("renderworker-stderr".into())
            .spawn(move || {
                use std::io::Read;
                let mut buf = [0u8; 4096];
                while let Ok(n) = err.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    let mut t = tail.lock().unwrap_or_else(PoisonError::into_inner);
                    t.extend(&buf[..n]);
                    let extra = t.len().saturating_sub(STDERR_KEEP);
                    t.drain(..extra);
                }
            })?;
        Ok(Self {
            stdin: spawned.stdin,
            rx,
            process: spawned.process,
            stderr,
            workdir,
            sent: HashSet::new(),
            sent_bytes: 0,
            last_blobs: Vec::new(),
            memory_bytes: opts.limits.memory_bytes,
        })
    }

    fn call(
        &mut self,
        req: &Request,
        blobs: &[&[u8]],
        timeout: Duration,
    ) -> Result<(Response, Vec<Vec<u8>>), CallError> {
        self.send(req, blobs)?;
        self.answer(timeout)
    }

    fn send(&mut self, req: &Request, blobs: &[&[u8]]) -> Result<(), CallError> {
        let mut w = std::io::BufWriter::new(&mut self.stdin);
        write_message(&mut w, req, blobs)
            .and_then(|()| {
                use std::io::Write;
                w.flush().map_err(FrameError::Io)
            })
            .map_err(|e| CallError::Gone(format!("cannot send: {e}")))
    }

    /// The worker's answer to what was sent last.
    fn answer(&mut self, timeout: Duration) -> Result<(Response, Vec<Vec<u8>>), CallError> {
        match self.rx.recv_timeout(timeout) {
            Ok(Ok(m)) => Ok(m),
            Ok(Err(e)) => Err(CallError::Gone(e.to_string())),
            Err(RecvTimeoutError::Timeout) => Err(CallError::Timeout),
            Err(RecvTimeoutError::Disconnected) => Err(CallError::Gone("no answer".into())),
        }
    }

    fn stderr_tail(&self) -> String {
        let t = self.stderr.lock().unwrap_or_else(PoisonError::into_inner);
        String::from_utf8_lossy(&t.iter().copied().collect::<Vec<u8>>()).into_owned()
    }
}

impl Drop for Conn {
    fn drop(&mut self) {
        self.process.kill();
        let _ = self.process.wait_timeout(Duration::from_secs(2));
        let _ = std::fs::remove_dir_all(&self.workdir);
    }
}
