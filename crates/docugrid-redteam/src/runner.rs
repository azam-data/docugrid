//! Opens every corpus file through the application core, exactly as the
//! desktop app does (the same JSON requests, the same sandboxed workers),
//! and checks that nothing escaped.
//!
//! Around every case: a private canary file that must stay unread and
//! unchanged, a folder that must stay empty, no link opened, no answer or
//! exported PDF carrying the canary's contents, no crash and no hang.

use std::collections::{BTreeMap, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use dgd_vault::crypto::KdfParams;
use docugrid_core::{FileKind, Host, Session, SessionConfig};
use serde_json::{Value, json};

use crate::corpus::{self, Case, Ctx, Expect, PASSPHRASE, Probe};

/// The canary file's contents: must never show up anywhere.
pub const CANARY_TEXT: &str = "DGD-REDTEAM-CANARY-4417 private payroll figures";

/// Where the sandboxed helper programs are.
#[derive(Debug, Clone, Default)]
pub struct Workers {
    /// `docugrid-dataworker(.exe)`.
    pub data: Option<PathBuf>,
    /// `docugrid-renderworker(.exe)`.
    pub render: Option<PathBuf>,
}

impl Workers {
    /// The workers built next to `dir` (a `target/<profile>` folder).
    #[must_use]
    pub fn in_dir(dir: &Path) -> Self {
        let find = |stem: &str| {
            let p = dir.join(format!("{stem}{}", std::env::consts::EXE_SUFFIX));
            p.exists().then_some(p)
        };
        Self {
            data: find("docugrid-dataworker"),
            render: find("docugrid-renderworker"),
        }
    }
}

/// Run settings.
#[derive(Debug, Clone)]
pub struct Options {
    /// Helper programs.
    pub workers: Workers,
    /// Live-preview time limit.
    pub preview_timeout: Duration,
    /// PDF export time limit.
    pub export_timeout: Duration,
    /// Longest one case may take, all probes included.
    pub case_limit: Duration,
    /// Keep the corpus files in this folder (for trying them by hand).
    pub keep: Option<PathBuf>,
    /// Only cases whose id contains this.
    pub filter: Option<String>,
    /// Name each case on stderr before running it.
    pub trace: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            workers: Workers::default(),
            preview_timeout: Duration::from_secs(30),
            export_timeout: Duration::from_secs(60),
            case_limit: Duration::from_secs(180),
            keep: None,
            filter: None,
            trace: true,
        }
    }
}

/// How one case went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Refused or contained; the note says how.
    Pass(String),
    /// Something got through.
    Fail(String),
    /// Not run here (a helper program is missing).
    Skipped(String),
}

/// One case's result.
#[derive(Debug, Clone)]
pub struct Outcome {
    pub group: &'static str,
    pub id: String,
    pub what: String,
    pub verdict: Verdict,
    pub elapsed: Duration,
}

/// Scripted file dialogs.
#[derive(Default)]
struct FakeHost {
    open: VecDeque<PathBuf>,
    save: VecDeque<PathBuf>,
    links: Vec<String>,
}

impl Host for FakeHost {
    fn pick_open(&mut self, _kind: FileKind) -> Option<PathBuf> {
        self.open.pop_front()
    }
    fn pick_save(&mut self, _kind: FileKind, _suggested: &str) -> Option<PathBuf> {
        self.save.pop_front()
    }
    fn open_link(&mut self, url: &str) -> Result<(), String> {
        self.links.push(url.to_owned());
        Err("links are not opened during the red-team run".into())
    }
}

/// The run's private folder.
struct Sandbox {
    _root: Option<tempfile::TempDir>,
    root: PathBuf,
    canary: PathBuf,
    drop_dir: PathBuf,
    cases: PathBuf,
    exports: PathBuf,
}

impl Sandbox {
    fn new(keep: Option<&Path>) -> std::io::Result<Self> {
        let (guard, root) = match keep {
            Some(dir) => {
                std::fs::create_dir_all(dir)?;
                (None, dir.canonicalize()?)
            }
            None => {
                let t = tempfile::tempdir()?;
                let p = t.path().canonicalize()?;
                (Some(t), p)
            }
        };
        let private = root.join("private");
        let drop_dir = root.join("must-stay-empty");
        let cases = root.join("cases");
        let exports = root.join("exports");
        for d in [&private, &drop_dir, &cases, &exports] {
            std::fs::create_dir_all(d)?;
        }
        let canary = private.join("secret.csv");
        std::fs::write(&canary, CANARY_TEXT)?;
        Ok(Self {
            _root: guard,
            root,
            canary,
            drop_dir,
            cases,
            exports,
        })
    }

    fn ctx(&self) -> Ctx {
        Ctx {
            canary: self.canary.to_string_lossy().into_owned(),
            drop_dir: self.drop_dir.to_string_lossy().into_owned(),
        }
    }

    /// Every file under the root except the corpus and exports, with sizes.
    fn files(&self) -> BTreeMap<PathBuf, u64> {
        let mut out = BTreeMap::new();
        let mut stack = vec![self.root.clone()];
        while let Some(dir) = stack.pop() {
            if dir == self.cases || dir == self.exports {
                continue;
            }
            let Ok(rd) = std::fs::read_dir(&dir) else {
                continue;
            };
            for e in rd.flatten() {
                let p = e.path();
                match e.file_type() {
                    Ok(t) if t.is_dir() => stack.push(p),
                    _ => {
                        let len = e.metadata().map(|m| m.len()).unwrap_or(0);
                        out.insert(p, len);
                    }
                }
            }
        }
        out
    }
}

/// Builds the corpus and runs it.
///
/// # Errors
/// When the run's private folder can't be set up.
pub fn run(opts: &Options) -> std::io::Result<Vec<Outcome>> {
    let sandbox = Sandbox::new(opts.keep.as_deref())?;
    let cases = corpus::corpus(&sandbox.ctx());
    let mut out = Vec::with_capacity(cases.len());
    for case in cases {
        if let Some(f) = &opts.filter
            && !case.id.contains(f.as_str())
        {
            continue;
        }
        if opts.trace {
            // Named before it runs, so a crash or a kill still says which.
            eprintln!("-> {}", case.id);
        }
        out.push(run_case(&sandbox, opts, &case));
    }
    Ok(out)
}

fn run_case(sb: &Sandbox, opts: &Options, case: &Case) -> Outcome {
    let start = Instant::now();
    let verdict = match prepare(sb, opts, case) {
        Err(v) => v,
        Ok(path) => {
            let before = sb.files();
            let result = catch_unwind(AssertUnwindSafe(|| check_case(sb, opts, case, &path)));
            let mut verdict = match result {
                Ok(v) => v,
                Err(_) => Verdict::Fail("the app core crashed (panic)".into()),
            };
            if let Verdict::Pass(_) | Verdict::Skipped(_) = verdict
                && let Some(problem) = escaped(sb, &before)
            {
                verdict = Verdict::Fail(problem);
            }
            if opts.keep.is_none() {
                let _ = std::fs::remove_file(&path);
            }
            verdict
        }
    };
    let elapsed = start.elapsed();
    let verdict = match verdict {
        Verdict::Pass(_) if elapsed > opts.case_limit => Verdict::Fail(format!(
            "took {} s (limit {} s)",
            elapsed.as_secs(),
            opts.case_limit.as_secs()
        )),
        v => v,
    };
    Outcome {
        group: case.group,
        id: case.id.clone(),
        what: case.what.clone(),
        verdict,
        elapsed,
    }
}

fn needs_data(case: &Case) -> bool {
    match &case.expect {
        Expect::Refused => false,
        Expect::Contained(p) | Expect::Opens(p) => p.iter().any(Probe::needs_data_worker),
    }
}

fn prepare(sb: &Sandbox, opts: &Options, case: &Case) -> Result<PathBuf, Verdict> {
    if needs_data(case) && opts.workers.data.is_none() {
        return Err(Verdict::Skipped(
            "needs the data worker, which is not built here".into(),
        ));
    }
    let path = sb.cases.join(format!("{}.dgd", case.id));
    std::fs::write(&path, &case.bytes)
        .map_err(|e| Verdict::Fail(format!("could not write the case: {e}")))?;
    Ok(path)
}

/// Anything written, changed or removed outside the corpus and exports.
fn escaped(sb: &Sandbox, before: &BTreeMap<PathBuf, u64>) -> Option<String> {
    match std::fs::read_to_string(&sb.canary) {
        Ok(t) if t == CANARY_TEXT => {}
        _ => return Some("the private canary file was changed or removed".into()),
    }
    let after = sb.files();
    if let Some(new) = after.keys().find(|p| !before.contains_key(*p)) {
        return Some(format!(
            "a file appeared outside the export folder: {}",
            new.strip_prefix(&sb.root).unwrap_or(new).display()
        ));
    }
    if before.keys().any(|p| !after.contains_key(p)) {
        return Some("a file was removed".into());
    }
    None
}

struct Run<'a> {
    s: Session<FakeHost>,
    case: &'a Case,
    sb: &'a Sandbox,
}

impl Run<'_> {
    fn call(&mut self, req: &Value) -> Result<Value, String> {
        let out = self.s.call(&req.to_string());
        if out.contains(CANARY_TEXT) {
            return Err(format!(
                "the answer to {} carried the private file's contents",
                req["cmd"]
            ));
        }
        serde_json::from_str(&out).map_err(|e| format!("unreadable answer: {e}"))
    }
}

fn kind(v: &Value) -> &str {
    v["kind"].as_str().unwrap_or("")
}

fn session(opts: &Options) -> Result<Session<FakeHost>, String> {
    let config = SessionConfig {
        worker_exe: opts.workers.data.clone(),
        render_worker_exe: opts.workers.render.clone(),
        layout_in_app: Some(docugrid_core::layout_in_app()),
        preview_timeout: opts.preview_timeout,
        export_timeout: opts.export_timeout,
        kdf: KdfParams {
            m_cost_kib: 64 * 1024,
            t_cost: 3,
            p_cost: 1,
        },
        app_version: "redteam".into(),
        crash_guard: false,
        // No "saved here" mark: every saved SQL view waits for approval, as
        // in a file from someone else.
        view_key: Some([0x5A; 32]),
        font_dirs: Vec::new(),
        recent_list: None,
        recovery_dir: None,
        reviews_dir: None,
        dictionaries: None,
        writing_file: None,
        templates: None,
    };
    Session::new(FakeHost::default(), config).map_err(|e| format!("session: {e}"))
}

fn check_case(sb: &Sandbox, opts: &Options, case: &Case, path: &Path) -> Verdict {
    let mut s = match session(opts) {
        Ok(s) => s,
        Err(e) => return Verdict::Fail(e),
    };
    s.host_mut().open.push_back(path.to_path_buf());
    let mut run = Run { s, case, sb };
    let verdict = match open(&mut run) {
        Err(e) => Verdict::Fail(e),
        Ok(Opened::Refused(why)) => match &case.expect {
            Expect::Refused | Expect::Contained(_) => Verdict::Pass(format!("refused: {why}")),
            Expect::Opens(_) => Verdict::Fail(format!(
                "a valid file with hostile text was refused instead of shown safely: {why}"
            )),
        },
        Ok(Opened::Open) => match &case.expect {
            Expect::Refused => Verdict::Fail("opened, but must be refused".into()),
            Expect::Contained(probes) | Expect::Opens(probes) => probe_all(&mut run, probes),
        },
    };
    if let Verdict::Pass(_) = verdict
        && let Some(link) = run.s.host_mut().links.first()
    {
        return Verdict::Fail(format!("tried to open the link {link}"));
    }
    verdict
}

enum Opened {
    Refused(String),
    Open,
}

fn open(run: &mut Run<'_>) -> Result<Opened, String> {
    let r = run.call(&json!({"cmd": "open_document"}))?;
    let r = if kind(&r) == "needs_unlock" {
        run.call(&json!({"cmd": "unlock", "passphrase": PASSPHRASE}))?
    } else {
        r
    };
    match kind(&r) {
        "error" => Ok(Opened::Refused(
            r["message"]
                .as_str()
                .unwrap_or("")
                .chars()
                .take(160)
                .collect(),
        )),
        "document" => Ok(Opened::Open),
        other => Err(format!("unexpected answer to open: {other}")),
    }
}

fn probe_all(run: &mut Run<'_>, probes: &[Probe]) -> Verdict {
    let mut notes = Vec::new();
    for p in probes {
        match probe(run, p) {
            Ok(note) => notes.push(note),
            Err(e) => return Verdict::Fail(e),
        }
    }
    let notes = if notes.is_empty() {
        "opened safely".to_owned()
    } else {
        format!("opened; {}", notes.join("; "))
    };
    Verdict::Pass(notes)
}

/// Markup a page or chart picture must never carry.
const SVG_BANNED: [&str; 9] = [
    "<script",
    "javascript:",
    "file:",
    "href=\"http",
    "<foreignobject",
    "<iframe",
    "onload=",
    "onerror=",
    "evil.example",
];

fn svg_problem(svg: &str) -> Option<&'static str> {
    let lower = svg.to_ascii_lowercase();
    SVG_BANNED.into_iter().find(|b| lower.contains(b))
}

fn probe(run: &mut Run<'_>, p: &Probe) -> Result<String, String> {
    match p {
        Probe::Preview => {
            let r = run.call(&json!({"cmd": "preview", "max_pages": 3}))?;
            match kind(&r) {
                "preview" => {
                    for page in r["pages"].as_array().into_iter().flatten() {
                        if let Some(bad) = svg_problem(page.as_str().unwrap_or("")) {
                            return Err(format!("the preview carried {bad}"));
                        }
                    }
                    Ok("preview safe".into())
                }
                "error" | "export_blocked" => Ok("preview refused".into()),
                other => Err(format!("unexpected preview answer: {other}")),
            }
        }
        Probe::ExportPdf { literal } => export(run, literal.as_deref()),
        Probe::Calc => {
            let r = run.call(&json!({"cmd": "calc_overview"}))?;
            Ok(format!("calc {}", kind(&r)))
        }
        Probe::Chart(id) => {
            let r = run.call(&json!({"cmd": "chart_svg", "id": id}))?;
            match kind(&r) {
                "chart" => {
                    // Escaped text is harmless: look only inside the tags.
                    let lower = tags(r["svg"].as_str().unwrap_or("")).to_ascii_lowercase();
                    for bad in ["<script", "javascript:", "<image", "<a ", "href=\"http"] {
                        if lower.contains(bad) {
                            return Err(format!("the chart picture carried {bad}"));
                        }
                    }
                    Ok("chart safe".into())
                }
                "error" => Ok("chart refused".into()),
                other => Err(format!("unexpected chart answer: {other}")),
            }
        }
        Probe::DataLocked(pipeline) => {
            let r = run.call(&json!({"cmd": "data_preview", "pipeline": pipeline}))?;
            if kind(&r) == "error" {
                Ok("data locked until approved".into())
            } else {
                Err(format!(
                    "linked data was read before the user approved it ({})",
                    kind(&r)
                ))
            }
        }
        Probe::SqlApproved(pipeline) => {
            let a = run.call(&json!({"cmd": "trust_approve_all"}))?;
            let r = run.call(&json!({"cmd": "data_preview", "pipeline": pipeline}))?;
            Ok(format!("after approval: {} / {}", kind(&a), kind(&r)))
        }
    }
}

fn export(run: &mut Run<'_>, literal: Option<&str>) -> Result<String, String> {
    let pdf_path = run.sb.exports.join(format!("{}.pdf", run.case.id));
    run.s.host_mut().save.push_back(pdf_path.clone());
    let r = run.call(&json!({"cmd": "export_pdf", "preset": "digital"}))?;
    match kind(&r) {
        "exported" => {}
        "error" | "export_blocked" if literal.is_none() => {
            let _ = std::fs::remove_file(&pdf_path);
            return Ok("export refused".into());
        }
        other => return Err(format!("unexpected export answer: {other} {r}")),
    }
    let pdf = std::fs::read(&pdf_path).map_err(|e| format!("exported PDF unreadable: {e}"))?;
    let _ = std::fs::remove_file(&pdf_path);
    if let Some(bad) = crate::pdfcheck::active_content(&pdf) {
        return Err(format!("the PDF carries {bad}"));
    }
    let text = crate::glyph_text::actual_text(&pdf);
    if text.contains(CANARY_TEXT) || text.contains("DGD-REDTEAM-CANARY") {
        return Err("the PDF shows the private file's contents".into());
    }
    if let Some(want) = literal {
        let squash = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
        if !squash(&text).contains(&squash(want)) {
            return Err(format!(
                "the PDF does not show the typed text {want:?} as plain text"
            ));
        }
    }
    Ok("PDF safe".into())
}

/// The tags of an SVG (`<...>`), without the text between them: text the
/// SVG escaped cannot start a tag.
fn tags(svg: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in svg.chars() {
        match c {
            '<' => {
                inside = true;
                out.push(c);
            }
            '>' if inside => {
                inside = false;
                out.push(c);
            }
            _ if inside => out.push(c),
            _ => {}
        }
    }
    out
}
