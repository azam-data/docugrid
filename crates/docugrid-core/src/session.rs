//! One open document and everything around it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use dgd_dataworker::client::{Worker, WorkerOptions};
use dgd_dataworker::duck::{Cell, Rows};
use dgd_dataworker::protocol::{Request as WorkerRequest, Response as WorkerResponse};
use dgd_dataworker::sandbox::Isolation;
use dgd_vault::crypto::{
    CrashDumpGuard, KdfParams, Keyfile, MasterKey, Passphrase, generate_passphrase,
    memory_lock_supported,
};
use dgd_vault::{
    ContainerKind, Credentials, Expect, Opened, Package, Protection, VaultError, VaultLimits, open,
    read_limited, write_atomic,
};
use docugrid_ast::{
    Block, BlockContent, Command, DEFAULT_HISTORY_LIMIT, Document, FindOptions, History, Inline,
    ListItem, MarksChange, SpacingChange, Sparkline, Transaction,
};
use docugrid_calc::{CalcWorkbook, CellInput, TableSpec};
use docugrid_charts::{Axis, ChartBinding, ChartSet, ChartSpec, Series};
use docugrid_media::{AssetStore, ExportPreset, Format, ImportOptions};
use docugrid_pipeline::{
    DATA_QUERIES_VERSION, DataQueries, Delimiter, ExternalPath, Id, Input as PipelineInput,
    Limits as PipelineLimits, Pipeline, Source, SourceKind, TrustGate,
};
use docugrid_renderworker::client::{PoolOptions, RenderPool};
use docugrid_typeset::{FigureCache, LiveCall, LiveRunner, Runner};
use docugrid_typeset::{Input, Layer, Theme, TypesetError};

#[path = "calc_ops.rs"]
mod calc_ops;
#[path = "change_ops.rs"]
mod change_ops;
#[path = "chart_ops.rs"]
mod chart_ops;
#[path = "cite_ops.rs"]
mod cite_ops;
#[path = "data_ops.rs"]
mod data_ops;
#[path = "documents_ops.rs"]
mod documents_ops;
#[path = "dry_run.rs"]
mod dry_run;
#[path = "equation_ops.rs"]
mod equation_ops;
#[path = "export_ops.rs"]
mod export_ops;
#[path = "figure_ops.rs"]
mod figure_ops;
#[path = "find_ops.rs"]
mod find_ops;
#[path = "frame_ops.rs"]
mod frame_ops;
#[path = "hidden_ops.rs"]
mod hidden_ops;
#[path = "insert_ops.rs"]
mod insert_ops;
#[path = "live_ops.rs"]
mod live_ops;
#[path = "merge_ops.rs"]
mod merge_ops;
#[path = "names_ops.rs"]
mod names_ops;
#[path = "outline_ops.rs"]
mod outline_ops;
#[path = "paste_ops.rs"]
mod paste_ops;
use paste_ops::{Clip, PasteTo};
#[path = "pivot_ops.rs"]
mod pivot_ops;
use pivot_ops::PivotAsk;
#[path = "known_ops.rs"]
mod known_ops;
#[path = "print_ops.rs"]
mod print_ops;
#[path = "proof_ops.rs"]
mod proof_ops;
#[path = "safety_ops.rs"]
mod safety_ops;
#[path = "saved_ops.rs"]
mod saved_ops;
#[path = "settings_ops.rs"]
mod settings_ops;
#[path = "signback_ops.rs"]
mod signback_ops;
#[path = "sql_ops.rs"]
mod sql_ops;
#[path = "template_ops.rs"]
mod template_ops;
#[path = "text_ops.rs"]
mod text_ops;
#[path = "theme_ops.rs"]
mod theme_ops;
#[path = "timeline.rs"]
mod timeline;
#[path = "told.rs"]
mod told;
#[path = "typed_ops.rs"]
mod typed_ops;
#[path = "versions_ops.rs"]
mod versions_ops;

pub use typed_ops::{TypedBefore, TypedFigures};

use docugrid_typeset::pcfonts::{self, DocFonts, Embedding, Font, InstalledFamily};

use crate::agent_log::{AgentLog, AgentOutcome};
use crate::data::ResolvedData;
use crate::docsettings::calc_values;
use crate::host::{FileKind, Host};
use crate::ipc::{
    ColumnSummary, DataView, DocState, FileFormat, FileLook, ImageView, LinkedFileView, LookScope,
    MAX_PREVIEW_ROWS, MAX_REQUEST_BYTES, MergeRow, PageLook, PdfLayer, PipelineView,
    RelationshipView, Request, Response, RowsView, SEND_TO_CALC_MAX_ROWS, SecurityView,
    SeriesColumn, SheetView, SourceView, TableView, TypeLook, UndoneView,
};
use crate::layout::{LayoutInApp, Runners, without_worker};
use crate::recent::RecentFiles;
use crate::samples::{self, Samples};
use crate::sql_history::SqlHistory;
use crate::util::{base64, file_name, is_openable_link, pdf_date_now, scrub_paths};
use crate::writing::{Writing, WritingChange};
use calc_ops::no_column;
use export_ops::{ExportOf, PdfLook};
use safety_ops::{Changes, Draft, Stamp};
use text_ops::{ParagraphLook, WordLook, Words};
use timeline::Copies;

/// Longest a file's spreadsheet may take to load and calculate when it is
/// opened (it is tried in a render worker first).
const WORKBOOK_CHECK_TIMEOUT: Duration = Duration::from_secs(60);

/// The step of a figure or formula typed into cells.
const TYPING: &str = "Typing in Calc";

/// Most cells one `calc_cells` call may ask for.
const MAX_GRID_CELLS: i64 = 20_000;

/// Settings for a session.
#[derive(Debug, Clone)]
pub struct SessionConfig {
    /// `docugrid-dataworker(.exe)`; `None` disables the Data workspace.
    pub worker_exe: Option<PathBuf>,
    /// `docugrid-renderworker(.exe)` (part 6-1): layout and PDF export run
    /// in that sandboxed process, which is force-stopped when it runs past
    /// its time limit. `None`: see `layout_in_app`.
    pub render_worker_exe: Option<PathBuf>,
    /// Layout on a thread in this process when there is no render worker
    /// ([`crate::layout_in_app`]). `None`: nothing is laid out then.
    pub layout_in_app: Option<LayoutInApp>,
    /// Time limit for one live preview.
    pub preview_timeout: Duration,
    /// Time limit for one PDF export.
    pub export_timeout: Duration,
    /// Argon2 parameters for newly protected documents.
    pub kdf: KdfParams,
    /// App version written into files.
    pub app_version: String,
    /// Suppress crash dumps and end the process on a panic (always on in
    /// the app; tests turn it off to see their own failures).
    pub crash_guard: bool,
    /// The key for the "saved here" mark over a file's saved SQL views
    /// (part 4b-6b-2): held for this Windows account by DPAPI, never in a
    /// document. `None`: files carry no mark, and every saved view from a
    /// file waits in the Trust Banner.
    pub view_key: Option<[u8; 32]>,
    /// Folders of fonts installed on this PC (page view part 3). On Windows
    /// the system and per-user font folders. Empty: only bundled fonts.
    pub font_dirs: Vec<PathBuf>,
    /// The file that keeps the list of recent reports (Phase 11), in the
    /// app's own data folder. `None`: the list lasts for the session.
    pub recent_list: Option<PathBuf>,
    /// The folder for recovery copies of unsaved changes (Phase WP), in the
    /// app's own data folder. `None`: none are made.
    pub recovery_dir: Option<PathBuf>,
    /// The folder for reviews in the Smart Sign-Back Studio (Phase 13), in
    /// the app's own data folder. `None`: they last for the session.
    pub reviews_dir: Option<PathBuf>,
    /// The folder with the spellcheck dictionaries (Phase 11 part 5).
    /// `None`: spelling is not checked.
    pub dictionaries: Option<PathBuf>,
    /// The file that keeps the user's own dictionary and writing settings,
    /// in the app's data folder. `None`: they last for the session.
    pub writing_file: Option<PathBuf>,
    /// The folder with the templates to pick from (Phase 12). `None`: none
    /// are listed.
    pub templates: Option<PathBuf>,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            worker_exe: None,
            render_worker_exe: None,
            layout_in_app: None,
            preview_timeout: Duration::from_secs(60),
            export_timeout: docugrid_typeset::DEFAULT_TIMEOUT,
            kdf: KdfParams::BLUEPRINT,
            app_version: env!("CARGO_PKG_VERSION").to_owned(),
            crash_guard: true,
            view_key: None,
            font_dirs: Vec::new(),
            recent_list: None,
            recovery_dir: None,
            reviews_dir: None,
            dictionaries: None,
            writing_file: None,
            templates: None,
        }
    }
}

/// Most font bytes kept inside one `.dgd` file.
const MAX_KEPT_FONTS: usize = 60 * 1024 * 1024;

/// Work to finish after the session lock is released.
pub type Job = Box<dyn FnOnce() -> Response + Send>;

/// What handling a request produced.
#[allow(clippy::large_enum_variant)]
pub enum Step {
    /// The answer.
    Reply(Response),
    /// A long job; run it without holding the session, then send its answer.
    Later(Job),
}

impl std::fmt::Debug for Step {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Reply(r) => f.debug_tuple("Reply").field(r).finish(),
            Self::Later(_) => f.write_str("Later(..)"),
        }
    }
}

/// The open file.
struct OpenDoc {
    /// Tells it from the files opened before, for the layouts kept.
    number: u64,
    package: Package,
    history: History,
    theme: Theme,
    calc: CalcWorkbook,
    charts: ChartSet,
    queries: DataQueries,
    trust: TrustGate,
    assets: AssetStore,
    path: Option<PathBuf>,
    master: Option<MasterKey>,
    changes: Changes,
    /// The report's file as it was when opened or last saved.
    stamp: Option<Stamp>,
    /// The recovery copy of the unsaved changes, once there is one.
    draft: Option<Draft>,
    /// Brought back from a recovery copy, and not saved since.
    recovered: bool,
    /// The key of a report whose protection was turned off, until it is
    /// saved that way.
    old_master: Option<MasterKey>,
    /// Pasted text by source ID (session only).
    pasted: timeline::Pasted,
    /// SQL tables' Parquet bytes by source ID (saved as
    /// `snapshots/<name>.parquet`).
    snapshots: timeline::Snapshots,
    /// The undo steps of all but text (session only).
    timeline: timeline::Timeline,
    /// Cells copied or cut in Calc, waiting for a paste (session only).
    calc_clip: Option<docugrid_calc::CellClip>,
    /// Faces found for each non-bundled family the document names, kept
    /// file first, then this PC (session only; cleared when fonts are
    /// listed again).
    font_faces: BTreeMap<String, Vec<Font>>,
    /// What agents did to the file through `dgd` (part 6-3); saved as
    /// `agent_log.json`.
    agent_log: AgentLog,
    /// The statements run in the SQL editor; saved as `sql_history.json`.
    sql_history: SqlHistory,
    /// The earlier versions kept in the file (Phase WP).
    versions: versions_ops::Versions,
    /// Which tables still have sample figures; `None`: to be looked up
    /// again, after a Calc change. Edits of the text leave it be.
    samples: Option<Samples>,
    /// The file's documents beside the open one (Phase MD).
    documents: documents_ops::Documents,
    /// Each document's rows of the views that read its settings.
    setting_rows: settings_ops::SettingRows,
}

/// A number for a file being opened that none had before.
fn next_file_number() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// A document with one empty paragraph, so the editor has somewhere to type.
fn blank_document(title: &str) -> Result<Document> {
    let mut document = Document::new(title).map_err(|e| e.to_string())?;
    if let Some(section) = document.sections.first_mut() {
        section.blocks.push(plain_block(
            docugrid_ast::BlockId::generate().map_err(|e| e.to_string())?,
            BlockContent::Paragraph {
                style: docugrid_ast::ParagraphStyle::Normal,
                align: docugrid_ast::Align::Start,
                inlines: Vec::new(),
            },
        ));
    }
    Ok(document)
}

/// A block with nothing set but what is in it.
fn plain_block(id: docugrid_ast::BlockId, content: BlockContent) -> Block {
    Block {
        id,
        dir: docugrid_ast::Direction::Auto,
        lang: None,
        span: None,
        sidebar: None,
        format: Default::default(),
        track: Default::default(),
        content,
    }
}

impl OpenDoc {
    fn new() -> std::result::Result<Self, String> {
        let document = blank_document("Untitled report")?;
        let queries = empty_queries();
        Ok(Self {
            number: next_file_number(),
            package: Package::new(document),
            history: History::new(DEFAULT_HISTORY_LIMIT),
            theme: Theme::default(),
            calc: CalcWorkbook::new(),
            charts: ChartSet::default(),
            trust: TrustGate::for_document(&queries),
            queries,
            assets: AssetStore::new(),
            path: None,
            master: None,
            changes: Changes::default(),
            stamp: None,
            draft: None,
            recovered: false,
            old_master: None,
            pasted: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            timeline: timeline::Timeline::default(),
            calc_clip: None,
            font_faces: BTreeMap::new(),
            agent_log: AgentLog::default(),
            sql_history: SqlHistory::default(),
            versions: versions_ops::Versions::default(),
            samples: None,
            documents: documents_ops::Documents::default(),
            setting_rows: settings_ops::SettingRows::default(),
        })
    }

    fn from_package(
        package: Package,
        master: Option<MasterKey>,
    ) -> std::result::Result<Self, String> {
        let theme = match package.part("theme.json") {
            Some(b) => Theme::from_json(b).map_err(|e| format!("theme.json: {e}"))?,
            None => Theme::default(),
        };
        let calc = match package.part("model.xlsx") {
            Some(b) => CalcWorkbook::from_xlsx(b).map_err(|e| format!("model.xlsx: {e}"))?,
            None => CalcWorkbook::new(),
        };
        let charts = match package.part("charts.json") {
            Some(b) => ChartSet::from_json(b).map_err(|e| format!("charts.json: {e}"))?,
            None => ChartSet::default(),
        };
        let queries = match package.part("data_queries.json") {
            Some(b) => DataQueries::from_json(b, &PipelineLimits::default())
                .map_err(|e| format!("data_queries.json: {e}"))?,
            None => empty_queries(),
        };
        let agent_log = match package.part("agent_log.json") {
            Some(b) => AgentLog::from_json(b).map_err(|e| format!("agent_log.json: {e}"))?,
            None => AgentLog::default(),
        };
        let sql_history = match package.part("sql_history.json") {
            Some(b) => SqlHistory::from_json(b).map_err(|e| format!("sql_history.json: {e}"))?,
            None => SqlHistory::default(),
        };
        let versions = versions_ops::Versions::read(&package)?;
        let setting_rows = settings_ops::SettingRows::read(&package)?;
        let mut assets = AssetStore::new();
        let names: Vec<String> = package
            .part_names()
            .filter(|n| n.starts_with("assets/"))
            .map(str::to_owned)
            .collect();
        for n in names {
            if let Some(bytes) = package.part(&n) {
                assets.insert_verified(n.trim_start_matches("assets/"), bytes.to_vec());
            }
        }
        let mut snapshots = BTreeMap::new();
        for s in &queries.sources {
            if let SourceKind::Snapshot { name } = &s.kind
                && let Some(b) = package.part(&format!("snapshots/{name}.parquet"))
            {
                snapshots.insert(s.id.clone(), Arc::new(b.to_vec()));
            }
        }
        let mut calc = calc;
        calc.set_settings(calc_values(&package.document().settings));
        calc.evaluate();
        Ok(Self {
            number: next_file_number(),
            history: History::new(DEFAULT_HISTORY_LIMIT),
            trust: TrustGate::for_document(&queries),
            theme,
            calc,
            charts,
            queries,
            assets,
            path: None,
            master,
            changes: Changes::default(),
            stamp: None,
            draft: None,
            recovered: false,
            old_master: None,
            pasted: BTreeMap::new(),
            snapshots,
            timeline: timeline::Timeline::default(),
            calc_clip: None,
            font_faces: BTreeMap::new(),
            agent_log,
            sql_history,
            versions,
            samples: None,
            documents: documents_ops::Documents::default(),
            setting_rows,
            package,
        })
    }

    fn document(&self) -> &Document {
        self.package.document()
    }

    fn resolved(&mut self) -> ResolvedData {
        ResolvedData::from_workbook(self.package.document(), &mut self.calc)
    }

    fn external_paths(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = self
            .queries
            .sources
            .iter()
            .filter_map(Source::external_path)
            .map(|p| PathBuf::from(p.as_str()))
            .collect();
        if let Some(p) = &self.path {
            v.push(p.clone());
        }
        v
    }
}

pub(crate) fn empty_queries() -> DataQueries {
    DataQueries {
        version: DATA_QUERIES_VERSION,
        sources: Vec::new(),
        pipelines: Vec::new(),
        change_log: Vec::new(),
        view_mark: None,
        relationships: Vec::new(),
    }
}

/// A Data panel table's name as shown: a view's own name, or its source's.
pub(crate) fn table_label(q: &DataQueries, id: &Id) -> String {
    let Some(p) = q.pipeline(id) else {
        return id.to_string();
    };
    if let Some(n) = &p.name {
        return n.clone();
    }
    match &p.input {
        PipelineInput::Source(s) => q
            .source(s)
            .map_or_else(|| id.to_string(), |s| s.display_name.clone()),
        PipelineInput::Pipeline(_) => id.to_string(),
    }
}

/// The tables (by name) with a Related columns step on link `id`.
pub(crate) fn views_using_link(q: &DataQueries, id: &Id) -> Vec<String> {
    q.pipelines
        .iter()
        .filter(|p| {
            p.steps.iter().any(|s| {
                matches!(s, docugrid_pipeline::Step::Related { relationship, .. } if relationship == id)
            })
        })
        .map(|p| table_label(q, &p.id))
        .collect()
}

/// Drops the links of tables that are gone. A link that a remaining table
/// still reads through is not dropped silently: the change is refused.
/// The views whose rows may differ with the queries `new`: those with other
/// steps or another input, and those that read a source that changed.
fn changed_views(old: &DataQueries, new: &DataQueries) -> std::collections::BTreeSet<Id> {
    let same = |p: &Pipeline| {
        let reads_same = |i: &PipelineInput| match i {
            PipelineInput::Source(id) => old.source(id) == new.source(id),
            PipelineInput::Pipeline(_) => true,
        };
        old.pipeline(&p.id)
            .is_some_and(|o| (&o.input, &o.steps, &o.off) == (&p.input, &p.steps, &p.off))
            && p.inputs().all(reads_same)
            && old.relationships == new.relationships
    };
    let changed = new.pipelines.iter().filter(|p| !same(p));
    changed.map(|p| p.id.clone()).collect()
}

fn drop_dangling_links(old: &DataQueries, q: &mut DataQueries) -> Result<()> {
    let gone: Vec<docugrid_pipeline::Relationship> = q
        .relationships
        .iter()
        .filter(|r| q.pipeline(&r.many).is_none() || q.pipeline(&r.one).is_none())
        .cloned()
        .collect();
    for r in &gone {
        let users = views_using_link(q, &r.id);
        if let Some(user) = users.first() {
            return Err(format!(
                "{user} reads columns through the link between {} and {}. Remove that view or its Related columns step first.",
                table_label(old, &r.many),
                table_label(old, &r.one)
            ));
        }
    }
    q.relationships.retain(|r| {
        q.pipelines.iter().any(|p| p.id == r.many) && q.pipelines.iter().any(|p| p.id == r.one)
    });
    Ok(())
}

/// Where the bytes of a report being opened come from.
enum OpenedFrom {
    File(PathBuf),
    /// A recovery copy, by its ID.
    Recovery(String),
}

impl OpenedFrom {
    fn expect(&self) -> Expect {
        match self {
            Self::File(_) => Expect::Document,
            Self::Recovery(_) => Expect::Recovery,
        }
    }

    /// The name to ask for a passphrase with.
    fn name(&self) -> String {
        match self {
            Self::File(path) => file_name(path),
            Self::Recovery(_) => "the recovered report".into(),
        }
    }
}

/// A protected file waiting for its passphrase.
struct Locked {
    bytes: Vec<u8>,
    from: OpenedFrom,
}

/// The data worker and what it was started with.
struct DataEngine {
    worker: Worker,
    allowed: Vec<ExternalPath>,
    sources_version: u64,
    /// Calc-table sources as the worker last received them.
    calc_texts: Vec<(Id, String)>,
}

/// The application core for one window.
pub struct Session<H: Host> {
    host: H,
    config: SessionConfig,
    doc: OpenDoc,
    locked: Option<Locked>,
    engine: Option<DataEngine>,
    sources_version: u64,
    /// See [`Self::data_revision`].
    data_revision: u64,
    crash_guard: Option<CrashDumpGuard>,
    /// Families installed on this PC, listed on first use.
    installed: Option<Vec<InstalledFamily>>,
    /// The Smart Sign-Back Review Studio.
    studio: signback_ops::SharedStudio,
    /// Where layout runs: the render worker pool, or this process.
    runner: Arc<dyn Runner>,
    /// The render worker pool, when there is one (for the shield popover).
    render_pool: Option<Arc<RenderPool>>,
    /// Where the page editor's layout is kept: a worker of the pool, or
    /// this process.
    live: Arc<dyn LiveRunner>,
    /// Charts and pictures made for the page editor, kept between layouts.
    figures: Arc<std::sync::Mutex<FigureCache>>,
    /// A template checked by `template_open`, waiting for its fields.
    pending_template: Option<crate::template::Built>,
    /// The reports opened or saved lately.
    recent: RecentFiles,
    /// The user's own dictionary and writing settings.
    writing: Writing,
    /// The spellchecker and the words ignored until the app closes.
    speller: proof_ops::Speller,
    /// A dry run is on: nothing is written ([`Self::dry_run`]).
    trying: Option<dry_run::Trying>,
    /// Stands in for the data engine.
    #[cfg(test)]
    test_engine: Option<TestEngine>,
}

#[cfg(test)]
type TestEngine = Box<dyn Fn(&DataQueries, &Id) -> Result<Rows> + Send>;

impl<H: Host> std::fmt::Debug for Session<H> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("title", &self.doc.document().title)
            .finish_non_exhaustive()
    }
}

type Result<T> = std::result::Result<T, String>;

impl<H: Host> Session<H> {
    /// A session with a new untitled document. Engages crash-dump
    /// suppression for as long as the session lives.
    ///
    /// # Errors
    /// When the system random generator fails (IDs cannot be made).
    pub fn new(host: H, config: SessionConfig) -> Result<Self> {
        let render_pool = config
            .render_worker_exe
            .clone()
            .and_then(|exe| RenderPool::new(PoolOptions::new(exe)).ok())
            .map(Arc::new);
        let (runner, live): Runners = match &render_pool {
            Some(pool) => (Arc::clone(pool) as _, Arc::clone(pool) as _),
            None => without_worker(config.layout_in_app),
        };
        Ok(Self {
            #[cfg(test)]
            test_engine: None,
            runner,
            live,
            figures: Arc::default(),
            render_pool,
            crash_guard: config.crash_guard.then(CrashDumpGuard::engage),
            host,
            recent: RecentFiles::new(config.recent_list.clone()),
            writing: Writing::new(config.writing_file.clone()),
            speller: proof_ops::Speller::new(config.dictionaries.as_deref()),
            studio: signback_ops::new_studio(config.reviews_dir.clone()),
            config,
            doc: OpenDoc::new()?,
            locked: None,
            engine: None,
            sources_version: 0,
            data_revision: 0,
            installed: None,
            pending_template: None,
            trying: None,
        })
    }

    /// A number that goes up when the sources, views or SQL records of the
    /// open file change, so that the app's other windows can be told.
    #[must_use]
    pub fn data_revision(&self) -> u64 {
        self.data_revision
    }

    /// Whether the open document has changes that are not saved (the
    /// desktop shell asks before the window closes).
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.doc.changes.unsaved()
    }

    /// The host (tests use it to script dialogs).
    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }

    /// Where the open document was opened from or last saved to; `None`
    /// for a new document. For the `dgd` tool, which checks the folder
    /// before a save.
    #[must_use]
    pub fn document_path(&self) -> Option<&Path> {
        self.doc.path.as_deref()
    }

    /// Notes one agent command in the open document's agent log, saved
    /// with the file (part 6-3). Does not mark the document changed.
    pub fn record_agent_action(
        &mut self,
        tool: &str,
        command: &str,
        outcome: AgentOutcome,
        detail: &str,
    ) {
        let d = pdf_date_now();
        let at = format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
            d.year, d.month, d.day, d.hour, d.minute, d.second
        );
        let paths = self.doc.external_paths();
        let detail = scrub_paths(detail, paths.iter().map(PathBuf::as_path));
        self.doc.agent_log.push(at, tool, command, outcome, &detail);
    }

    /// Takes back the last agent-log entry. `dgd` notes a save before it
    /// runs, so the note is in the saved file, and takes it back if the
    /// save fails.
    pub fn forget_last_agent_action(&mut self) {
        self.doc.agent_log.entries.pop();
    }

    /// Handles one JSON request and returns the JSON answer, running any
    /// long job inline. For callers that hold the session for the whole
    /// call; the desktop app uses [`Session::handle_json`] and runs
    /// [`Step::Later`] jobs after unlocking.
    pub fn call(&mut self, json: &str) -> String {
        match self.handle_json(json) {
            Step::Reply(r) => to_json(&r),
            Step::Later(job) => to_json(&job()),
        }
    }

    /// Parses and handles one JSON request.
    pub fn handle_json(&mut self, json: &str) -> Step {
        if json.len() > MAX_REQUEST_BYTES {
            return Step::Reply(Response::error("request too large"));
        }
        match parse_request(json) {
            Ok(req) => self.handle(req),
            Err(e) => Step::Reply(Response::error(format!("invalid request: {e}"))),
        }
    }

    /// Handles one request.
    pub fn handle(&mut self, req: Request) -> Step {
        let scrub: Vec<PathBuf> = self.doc.external_paths();
        #[cfg(debug_assertions)]
        let (exempt, name, before) = (
            no_undo_step(&req),
            std::mem::discriminant(&req),
            self.marks(),
        );
        let step = self
            .check_known(&req)
            .and_then(|()| self.views_by_name(req))
            .and_then(|req| self.dispatch(req));
        // Rule 6: every change to the file is a step of undo. The tests run
        // with this check.
        #[cfg(debug_assertions)]
        {
            let now = self.marks();
            let missed = before.0 == now.0 && before.1 < now.1 && before.2 == now.2;
            debug_assert!(
                !missed || exempt,
                "{name:?} changed the file without an undo step"
            );
        }
        let step = match step {
            Ok(step) => step,
            Err(message) => Step::Reply(Response::error(message)),
        };
        match step {
            Step::Reply(Response::Error { message, scan }) => {
                let mut paths = scrub;
                paths.extend(self.doc.external_paths());
                let message = scrub_paths(&message, paths.iter().map(PathBuf::as_path));
                Step::Reply(Response::Error { message, scan })
            }
            other => other,
        }
    }

    /// Which file is open, how often it was changed, and its last step.
    #[cfg(debug_assertions)]
    fn marks(&mut self) -> (u64, u64, u64) {
        let doc = &mut self.doc;
        (doc.number, doc.changes.count(), doc.last_step())
    }

    #[allow(clippy::too_many_lines)]
    fn dispatch(&mut self, req: Request) -> Result<Step> {
        let reply = |r| Ok(Step::Reply(r));
        match req {
            Request::AppInfo => reply(Response::AppInfo {
                name: "DocuGrid".into(),
                version: self.config.app_version.clone(),
                build_phase: 4,
            }),
            Request::State => reply(Response::State(self.state())),
            Request::Document => reply(self.document_response()),
            Request::NewDocument { discard_unsaved } => {
                self.check_saved(discard_unsaved)?;
                self.doc = OpenDoc::new()?;
                self.locked = None;
                self.stop_engine();
                reply(self.document_response())
            }
            Request::Documents => reply(self.documents_answer()),
            Request::Outline {
                document,
                part,
                table,
                after,
            } => reply(self.outline(
                document.as_deref(),
                part.as_deref(),
                table.as_deref(),
                after.as_deref(),
            )?),
            Request::SwitchDocument { id } => reply(self.switch_document(&id)?),
            Request::AddDocument { title, group } => {
                reply(self.add_document(&title, group.as_deref())?)
            }
            Request::DuplicateDocument { id } => reply(self.duplicate_document(&id)?),
            Request::RenameDocument { id, name } => {
                reply(self.rename_document(&id, name.as_deref())?)
            }
            Request::MoveDocument { id, group, at } => reply(self.move_document(&id, &group, at)?),
            Request::DeleteDocument { id } => reply(self.delete_document(&id)?),
            Request::AddGroup { name } => {
                let label = format!("Add group {name}");
                reply(self.arrange_documents(&label, |list| list.add_group(&name))?)
            }
            Request::RenameGroup { name, to } => {
                let label = format!("Rename group {name}");
                reply(self.arrange_documents(&label, |list| list.rename_group(&name, &to))?)
            }
            Request::MoveGroup { name, at } => {
                let label = format!("Move group {name}");
                reply(self.arrange_documents(&label, |list| list.move_group(&name, at))?)
            }
            Request::DeleteGroup { name } => reply(self.delete_group(&name)?),
            Request::RestoreDeleted => reply(self.restore_deleted()?),
            Request::SetDocumentSetting { name, value } => {
                reply(self.set_document_setting(&name, value)?)
            }
            Request::OpenDocument { discard_unsaved } => {
                self.check_saved(discard_unsaved)?;
                reply(self.open_document()?)
            }
            Request::RecentFiles => reply(self.recent_answer()),
            Request::OpenRecent {
                id,
                discard_unsaved,
            } => {
                self.check_saved(discard_unsaved)?;
                reply(self.open_recent(&id)?)
            }
            Request::ForgetRecent { id } => {
                self.recent.forget(id.as_deref());
                reply(self.recent_answer())
            }
            Request::KeepSafe => reply(self.keep_safe()?),
            Request::RecoveryCopies => reply(self.recovery_copies()),
            Request::Recover {
                id,
                discard_unsaved,
            } => {
                self.check_saved(discard_unsaved)?;
                reply(self.recover(&id)?)
            }
            Request::DropRecovery { id } => reply(self.drop_recovery(&id)?),
            Request::Versions => reply(self.versions_answer()),
            Request::KeepVersion { name } => reply(self.keep_version(&name)?),
            Request::RestoreVersion { id } => reply(self.restore_version(&id)?),
            Request::DropVersions { id } => reply(self.drop_versions(id.as_deref())?),
            Request::CompareVersions { from, to } => {
                reply(self.compare_versions(&from, to.as_deref())?)
            }
            Request::Templates => reply(self.templates()),
            Request::TemplatePreview { id } => self.template_preview(&id),
            Request::TemplateOpen { id } => reply(self.template_open(id.as_deref())?),
            Request::TemplateCreate {
                values,
                add_to,
                discard_unsaved,
            } => {
                self.check_saved(discard_unsaved || add_to.is_some())?;
                reply(self.template_create(&values, add_to.as_deref())?)
            }
            Request::KeepSampleFigures { tables } => reply(self.keep_sample_figures(&tables)?),
            Request::Unlock {
                passphrase,
                keyfile,
            } => reply(self.unlock(&passphrase, keyfile)?),
            Request::CancelUnlock => {
                self.locked = None;
                reply(Response::State(self.state()))
            }
            Request::Save => reply(self.save(false)?),
            Request::SaveAs => reply(self.save(true)?),
            Request::Edit {
                label,
                commands,
                coalesce,
                tables,
            } => {
                let label: String = label.chars().filter(|c| !c.is_control()).take(80).collect();
                if !tables.is_empty() {
                    self.edit_with_tables(&label, commands, &tables)?;
                    return reply(Response::Edited(self.state()));
                }
                reply(self.apply_edit(Transaction {
                    label,
                    commands,
                    coalesce,
                })?)
            }
            Request::AddText {
                text,
                kind,
                after,
                under,
            } => reply(self.add_text(&text, kind, after.as_deref(), under.as_deref())?),
            Request::Paste {
                html,
                text,
                look,
                after,
                under,
                rtf,
                picture_base64,
                at,
                coalesce,
            } => {
                let clip = Clip {
                    html,
                    text,
                    rtf,
                    picture_base64,
                };
                let to = PasteTo { at, after, under };
                reply(self.paste(&clip, look, &to, coalesce)?)
            }
            Request::Insert {
                kind,
                after,
                under,
                picture,
                table,
                chart,
                latex,
                list,
                title,
                levels,
                caption,
                alt,
                text,
                color,
                ids,
                line_after,
            } => {
                let given = insert_ops::Insertion {
                    after,
                    under,
                    picture,
                    table,
                    chart,
                    latex,
                    list,
                    title,
                    levels,
                    caption,
                    alt,
                    text,
                    color,
                    ids,
                    line_after,
                };
                reply(self.insert(kind, given)?)
            }
            Request::SetTextKind { blocks, kind, ids } => {
                reply(self.set_text_kind(&blocks, kind, ids)?)
            }
            Request::FormatText {
                blocks,
                words,
                every,
                places,
                clear,
                bold,
                italic,
                underline,
                strike,
                small_caps,
                color,
                highlight,
                font,
                size_half_pt,
                script,
                letter_spacing_tenths_pt,
                style,
                link,
            } => {
                let at = Words {
                    blocks,
                    words,
                    every,
                    places,
                };
                let plain = MarksChange {
                    clear,
                    bold,
                    italic,
                    underline,
                    strike,
                    small_caps,
                    size_half_pt: size_half_pt.map(|n| (n > 0).then_some(n)),
                    letter_spacing_tenths_pt: letter_spacing_tenths_pt
                        .map(|n| (n != 0).then_some(n)),
                    ..MarksChange::default()
                };
                let look = WordLook {
                    plain,
                    color,
                    highlight,
                    font,
                    script,
                    style,
                    link,
                };
                reply(self.format_text(&at, look)?)
            }
            Request::FormatParagraphs {
                blocks,
                style,
                align,
                direction,
                language,
                automatic,
                space_before_pt,
                space_after_pt,
                line_percent,
                indent_start_tenths_mm,
                indent_end_tenths_mm,
                first_line_tenths_mm,
                keep_with_next,
                keep_together,
                page_break_before,
                shading,
            } => {
                let spacing = SpacingChange {
                    automatic,
                    space_before_pt,
                    space_after_pt,
                    line_percent,
                    indent_start_tenths_mm,
                    indent_end_tenths_mm,
                    first_line_tenths_mm,
                    keep_with_next,
                    keep_together,
                    page_break_before,
                    shading,
                };
                let look = ParagraphLook {
                    style,
                    align,
                    direction,
                    language,
                    spacing,
                };
                reply(self.format_paragraphs(&blocks, &look)?)
            }
            Request::FormatList {
                block,
                marker,
                level,
                start,
                continues,
            } => reply(self.format_list(block, marker.as_deref(), level, start, continues)?),
            Request::MoveListItem {
                block,
                words,
                item,
                inwards,
            } => reply(self.move_list_item(block, words.as_deref(), &item, inwards)?),
            Request::SealStep => {
                self.doc.history.seal_step();
                reply(Response::Ok)
            }
            Request::SavedTexts => reply(self.saved_texts()),
            Request::Comments => reply(Response::Comments {
                comments: self.doc.document().comments.clone(),
            }),
            Request::Citations => reply(self.citations()),
            Request::IndexTerms => reply(self.index_terms()),
            Request::InsertSavedText { name, after } => {
                reply(self.insert_saved_text(&name, after.as_deref())?)
            }
            Request::Frames => reply(self.frames()),
            Request::AddFreeLayout {
                id,
                title,
                section,
                before,
            } => reply(self.add_free_layout(id, title, section.as_ref(), before)?),
            Request::AddFrame { frame } => reply(self.add_frame(*frame)?),
            Request::ChangeFrame { frame, change } => reply(self.change_frame(&frame, *change)?),
            Request::LinkFrames { from, to } => reply(self.link_frames(&from, &to)?),
            Request::DeleteFrame { frame } => reply(self.delete_frame(&frame)?),
            Request::DeleteFramePage { section, page } => {
                reply(self.delete_frame_page(&section, page)?)
            }
            Request::SetFigure { block, change } => reply(self.set_figure(&block, change)?),
            Request::AddSidebar {
                after,
                blocks,
                text,
                look,
            } => reply(self.add_sidebar(&after, blocks, text, look)?),
            Request::SetSidebar { blocks, look } => {
                reply(self.set_sidebar(&blocks, look.as_ref())?)
            }
            Request::Changes => reply(self.review_changes()),
            Request::SettleChanges { accept, ids } => {
                reply(self.settle_changes(accept, ids.as_deref())?)
            }
            Request::Find {
                text,
                match_case,
                whole_words,
            } => {
                let options = FindOptions {
                    match_case,
                    whole_words,
                };
                reply(self.find(&text, options)?)
            }
            Request::FindInText {
                text,
                find,
                match_case,
                whole_words,
            } => {
                let options = FindOptions {
                    match_case,
                    whole_words,
                };
                reply(Self::find_in_text(&text, &find, options)?)
            }
            Request::Replace {
                text,
                with,
                match_case,
                whole_words,
                at,
            } => {
                let options = FindOptions {
                    match_case,
                    whole_words,
                };
                reply(self.replace(&text, &with, options, at.as_ref())?)
            }
            Request::CountWords { text } => reply(self.count_words(text.as_deref())),
            Request::Proofread {
                blocks,
                spelling_only,
            } => Ok(self.proofread(blocks.as_deref(), spelling_only)),
            Request::SpellingSuggestions { word } => Ok(self.spelling_suggestions(word)),
            Request::LearnWord { word, keep } => reply(self.learn_word(&word, keep)?),
            Request::IgnoreGrammar { rule, text } => reply(self.ignore_grammar(rule, text)),
            Request::WritingSettings => reply(self.writing_settings()),
            Request::SetWritingSettings {
                spelling,
                grammar,
                english,
                rules_off,
                words,
                quotes,
                dashes,
                replacements,
                ruler,
                classic_editor,
                units,
                symbols,
                autosave,
                keep_versions,
                name,
            } => reply(self.set_writing_settings(WritingChange {
                spelling,
                grammar,
                english,
                rules_off,
                words,
                quotes,
                dashes,
                replacements,
                ruler,
                classic_editor,
                units,
                symbols,
                autosave,
                keep_versions,
                name,
            })?),
            Request::Undo => reply(self.undo_or_redo(true)?),
            Request::Redo => reply(self.undo_or_redo(false)?),
            Request::Preview {
                max_pages,
                hidden_layers,
                changes,
                merge_row,
            } => self.preview(max_pages, &hidden_layers, changes, merge_row.as_ref()),
            Request::PageMap => Ok(self.page_map()),
            Request::LiveLayout { accepted } => Ok(self.live_layout(accepted)),
            Request::LiveRecheck => self.live_ask(LiveCall::Recheck),
            Request::LiveSvgs { pages } => self.live_ask(LiveCall::Svgs(pages)),
            Request::LiveCaret {
                page,
                x,
                y,
                blocks,
                area,
            } => self.live_ask(LiveCall::Caret {
                page,
                x,
                y,
                blocks,
                area,
            }),
            Request::LiveSelect { from, to } => self.live_ask(LiveCall::Select {
                from: live_ops::text_pos(from),
                to: live_ops::text_pos(to),
            }),
            Request::LiveMove {
                pos,
                at,
                step,
                goal,
            } => self.live_ask(LiveCall::Move {
                pos: live_ops::text_pos(pos),
                at,
                step,
                goal,
            }),
            Request::LiveText { from, to } => self.live_ask(LiveCall::Text {
                from: live_ops::text_pos(from),
                to: live_ops::text_pos(to),
            }),
            Request::LiveFigures { pages } => self.live_ask(LiveCall::Figures(pages)),
            Request::LiveBlocks { blocks, area } => {
                self.live_ask(LiveCall::BlockBoxes(blocks, area))
            }
            Request::LiveMarks { places } => self.live_marks(&places),
            Request::LiveHidden { pages } => Ok(self.live_hidden(pages)),
            Request::LiveChanges { pages } => Ok(self.live_changes(pages)),
            Request::LiveProof {
                pages,
                spelling_only,
            } => Ok(self.live_proof(pages, spelling_only)),
            Request::LiveEditPlace {
                block,
                slot,
                inlines,
                offset,
            } => reply(self.live_edit_place(&block, &slot, &inlines, offset)?),
            Request::LivePlace {
                block,
                slot,
                offset,
            } => self.live_place(&block, &slot, offset),
            Request::LiveCell { block, row, col } => reply(self.live_cell(&block, row, col)?),
            Request::LiveEnd => reply(self.live_end()),
            Request::ExportPdf {
                preset,
                layers,
                hidden_layers,
                signback_marks,
                changes,
                group,
                merge,
            } => {
                let source = ExportOf::asked(group.as_ref(), merge.as_ref())?;
                let look = PdfLook {
                    preset,
                    layers,
                    hidden: hidden_layers,
                    signback_marks,
                };
                self.export_pdf(&look, changes, source)
            }
            Request::ExportDocx {
                changes,
                group,
                merge,
            } => self.export_docx(changes, ExportOf::asked(group.as_ref(), merge.as_ref())?),
            Request::MailMergeTable { table, name_by } => {
                reply(self.mail_merge_table(&table, name_by.as_deref())?)
            }
            Request::Print {
                signback_marks,
                changes,
                group,
                merge,
            } => {
                let source = ExportOf::asked(group.as_ref(), merge.as_ref())?;
                self.print(signback_marks, changes, source)
            }
            Request::SignbackOpenPdf => Ok(self.signback_open_pdf()),
            Request::SignbackReviews => reply(self.signback_reviews()),
            Request::SignbackOpenReview { id } => self.signback_open_review(id),
            Request::SignbackDropReview { id } => reply(self.signback_drop_review(&id)?),
            Request::SignbackState => reply(self.signback_state()?),
            Request::SignbackShowScan { scan } => reply(self.signback_show_scan(scan)?),
            Request::SignbackAddScan {
                page,
                line_up,
                again,
                spots,
            } => self.signback_add_scan(page, line_up, again, spots),
            Request::SignbackRefusedScan { page } => reply(self.signback_refused_scan(page)?),
            Request::SignbackErase { scan, strokes } => reply(self.signback_erase(scan, strokes)?),
            Request::SignbackUndoErase { scan } => reply(self.signback_undo_erase(scan)?),
            Request::SignbackRemoveScan { scan } => reply(self.signback_remove_scan(scan)?),
            Request::SignbackSave {
                accept_findings,
                accept_weaker_check,
                accept_signature_break,
            } => self.signback_save(signback_ops::Accepted {
                findings: accept_findings,
                weaker_check: accept_weaker_check,
                signature_break: accept_signature_break,
            }),
            Request::SignbackNextRound => self.signback_next_round(),
            Request::SignbackVerify => reply(self.signback_verify()?),
            Request::ResolvePills { references } => {
                if references.len() > 10_000 {
                    return Err("too many references".into());
                }
                let list: Vec<&str> = references.iter().map(String::as_str).collect();
                reply(Response::Pills {
                    values: self.doc.calc.resolve_references(&list),
                })
            }
            Request::DrawSparklines { sparklines } => {
                if sparklines.len() > 10_000 {
                    return Err("too many sparklines".into());
                }
                let draw = |s: &Sparkline| {
                    let values = self.doc.calc.series(&s.reference)?;
                    Some(docugrid_typeset::draw_sparkline(s, &values).ok()?.svg)
                };
                reply(Response::Sparklines {
                    svgs: sparklines.iter().map(draw).collect(),
                })
            }
            Request::CheckEquation { latex, draw } => Ok(self.check_equation(&latex, draw)),
            Request::Fonts => reply(self.fonts()),
            Request::SetDocumentFont { font, scope } => reply(self.set_document_font(font, scope)?),
            Request::SetHyphenation { on, scope } => reply(self.set_hyphenation(on, scope)?),
            Request::SetReportLook { look, scope } => reply(self.set_report_look(look, scope)?),
            Request::SaveStyle { id, style, scope } => reply(match scope {
                LookScope::File => self.save_style(id, *style)?,
                LookScope::Document => self.change_style_here(id, &style)?,
            }),
            Request::RemoveStyle { id } => reply(self.remove_style(&id)?),
            Request::FollowFileLook { style } => reply(self.follow_file_look(style.as_ref())?),
            Request::SetRunning {
                master_page,
                part,
                pages,
                running,
            } => reply(self.set_running(&master_page, part, pages, running)?),
            Request::SetPageSetup {
                master_page,
                setup,
                new_name,
                section,
                all_pages,
            } => reply(self.set_page_setup(
                &master_page,
                *setup,
                new_name,
                section.as_deref(),
                all_pages.map(|all| *all),
            )?),
            Request::InsertImage => reply(self.insert_image()?),
            Request::AddImage { data_base64 } => reply(self.add_image(&data_base64)?),
            Request::Asset { name } => {
                let bytes = self
                    .doc
                    .assets
                    .get(&name)
                    .ok_or("there is no such picture in the document")?;
                reply(Response::Image(image_view(&name, bytes, 0, 0)))
            }
            Request::OpenLink { url } => {
                if !is_openable_link(&url) {
                    return Err("only https:// and mailto: links can be opened".into());
                }
                self.host.open_link(&url)?;
                reply(Response::Ok)
            }
            Request::CalcOverview => reply(self.calc_overview()),
            Request::CalcCells {
                sheet,
                top,
                left,
                rows,
                cols,
            } => reply(self.calc_cells(&sheet, top, left, rows, cols)?),
            Request::CalcSetCell {
                sheet,
                row,
                col,
                input,
            } => {
                let input = parse_cell_input(&input);
                // Rule 3: refuse a formula naming what isn't here.
                if let docugrid_calc::CellInput::Formula(f) = &input
                    && let Some(problem) = self.doc.calc.name_problem(f)
                {
                    return Err(problem);
                }
                self.calc_change(TYPING, |c| c.set_cell(&sheet, row, col, input))?;
                reply(Response::State(self.state()))
            }
            Request::CalcAddSheet { name } => {
                self.calc_change(&format!("New sheet {name}"), |c| c.add_sheet(&name))?;
                reply(self.calc_overview())
            }
            Request::CalcSetSheetHidden { sheet, hidden } => {
                let label = if hidden { "Hide sheet" } else { "Show sheet" };
                self.calc_change(label, |c| c.set_sheet_hidden(&sheet, hidden))?;
                reply(self.calc_overview())
            }
            req @ (Request::CalcSetCells { .. }
            | Request::CalcClear { .. }
            | Request::CalcCopy { .. }
            | Request::CalcPaste { .. }
            | Request::CalcUndo
            | Request::CalcRedo
            | Request::CalcCreateTable { .. }
            | Request::CalcRenameTable { .. }
            | Request::CalcDeleteTable { .. }
            | Request::CalcConvertTable { .. }
            | Request::CalcResizeTable { .. }
            | Request::CalcTableEdit { .. }
            | Request::CalcImpact { .. }
            | Request::CalcRenameSheet { .. }
            | Request::CalcDeleteSheet { .. }
            | Request::CalcDuplicateSheet { .. }
            | Request::CalcMoveSheet { .. }
            | Request::CalcSetSheetColor { .. }
            | Request::CalcDefineName { .. }
            | Request::CalcUpdateName { .. }
            | Request::CalcDeleteName { .. }
            | Request::CalcLocate { .. }
            | Request::CalcInsertRows { .. }
            | Request::CalcDeleteRows { .. }
            | Request::CalcInsertColumns { .. }
            | Request::CalcDeleteColumns { .. }
            | Request::CalcSetSize { .. }
            | Request::CalcSetHidden { .. }
            | Request::CalcFreeze { .. }
            | Request::CalcFormat { .. }
            | Request::CalcMerge { .. }
            | Request::CalcUnsupported) => reply(self.calc_request(req)?),
            Request::CalcReferencedBy { table } => reply(Response::ReferencedBy {
                uses: self.referenced_by(&table),
            }),
            Request::ChartRender { spec } => {
                let r = docugrid_charts::render(&spec).map_err(|e| e.to_string())?;
                reply(Response::Chart {
                    svg: r.svg,
                    points: r.points,
                })
            }
            Request::ChartSvg { id } => {
                let spec = self
                    .doc
                    .charts
                    .charts
                    .get(&id)
                    .ok_or("there is no such chart")?;
                let r = docugrid_charts::render(spec).map_err(|e| e.to_string())?;
                reply(Response::Chart {
                    svg: r.svg,
                    points: r.points,
                })
            }
            Request::ChartFromTable {
                table,
                kind,
                category_column,
                series_columns,
                skip_totals,
            } => {
                let spec = self.chart_from_table(
                    &table,
                    kind,
                    category_column.as_deref(),
                    &series_columns,
                    skip_totals,
                )?;
                let points = spec.validate().map_err(|e| e.to_string())?;
                let total_rows = total_rows(&self.doc.calc, &table)
                    .map(|rows| rows.iter().filter(|t| **t).count())
                    .unwrap_or(0);
                reply(Response::ChartSpec {
                    spec,
                    points,
                    total_rows,
                })
            }
            Request::ChartGet { id } => {
                let spec = self
                    .doc
                    .charts
                    .charts
                    .get(&id)
                    .cloned()
                    .ok_or("there is no such chart")?;
                let binding = self.doc.charts.bindings.get(&id).cloned();
                reply(Response::ChartInfo { id, spec, binding })
            }
            Request::ChartFromView {
                view,
                kind,
                category_column,
                series_columns,
                skip_totals,
            } => {
                let binding = ChartBinding {
                    table: String::new(),
                    view: Some(view),
                    category_column,
                    series_columns: series_columns.iter().map(|s| s.column.clone()).collect(),
                    skip_totals,
                };
                let mut spec = new_spec(kind, &series_columns)?;
                let total_rows = self.fill_chart(&binding, &mut spec)?;
                let points = spec.validate().map_err(|e| e.to_string())?;
                reply(Response::ChartSpec {
                    spec,
                    points,
                    total_rows,
                })
            }
            Request::ChartSave { id, spec, binding } => {
                let what = if id.is_some() { "Change" } else { "New" };
                let name = spec.name.as_deref().or(id.as_deref()).unwrap_or_default();
                let label = format!("{what} chart {}", name.trim());
                let label = label.trim_end().to_owned();
                reply(self.file_step(&label, Copies::NoCalc, |s| s.chart_save(id, spec, binding))?)
            }
            Request::ChartList => reply(self.chart_list()),
            Request::ChartRename { id, name } => reply(self.chart_rename(&id, &name)?),
            Request::ChartDuplicate { id } => reply(self.chart_duplicate(&id)?),
            Request::ChartDelete {
                id,
                remove_from_document,
            } => reply(self.chart_delete(&id, remove_from_document)?),
            Request::DocNewTable {
                name,
                columns,
                rows,
                cells,
                header,
            } => reply(self.doc_new_table(&name, columns, rows, cells, header)?),
            Request::DataState => reply(Response::Data(self.data_view())),
            Request::DataAddFile { format } => {
                reply(self.data_step("Link file", |s| s.data_add_file(format))?)
            }
            Request::DataPaste { name, text } => {
                let label = format!("Paste data {}", name.trim());
                reply(self.data_step(label.trim_end(), |s| s.data_paste(&name, text))?)
            }
            Request::DataRemoveSource { source } => {
                let label = format!("Remove {}", self.data_label(&source));
                reply(self.data_step(&label, |s| s.data_remove_source(&source))?)
            }
            Request::DataAddView {
                input,
                name,
                steps,
                pivot,
            } => {
                let label = format!("New view {}", name.trim());
                reply(self.data_step(&label, |s| s.data_add_view(&input, &name, steps, pivot))?)
            }
            Request::PivotFields { from, values_of } => {
                reply(self.pivot_fields(&from, values_of.as_deref())?)
            }
            Request::AddPivot {
                from,
                name,
                rows,
                columns,
                values,
                filters,
                totals,
            } => reply(self.add_pivot(PivotAsk {
                from: Some(from),
                name,
                rows: Some(rows),
                columns: Some(columns),
                values: Some(values),
                filters: Some(filters),
                totals: Some(totals),
            })?),
            Request::ChangePivot {
                pivot,
                from,
                name,
                rows,
                columns,
                values,
                filters,
                totals,
            } => {
                let ask = PivotAsk {
                    from,
                    name,
                    rows,
                    columns,
                    values,
                    filters,
                    totals,
                };
                reply(self.change_pivot(&pivot, ask)?)
            }
            Request::DataUpdateView {
                view,
                name,
                steps,
                pivot,
            } => reply(self.data_update_view(&view, &name, steps, pivot)?),
            Request::DataSetSteps {
                pipeline,
                steps,
                off,
            } => {
                let label = format!("Change the steps of {}", self.data_label(&pipeline));
                reply(self.data_step(&label, |s| s.data_set_steps(&pipeline, steps, off))?)
            }
            Request::DataStepsText { pipeline } => {
                let id = Id::new(&pipeline).map_err(|e| e.to_string())?;
                let q = &self.doc.queries;
                let p = q.pipeline(&id).ok_or("there is no such pipeline")?;
                let names = docugrid_pipeline::sql::sql_names(q);
                let text = docugrid_pipeline::steptext::steps_to_text(&p.steps, &p.off, &names)
                    .map_err(|e| e.to_string())?;
                reply(Response::StepsText {
                    text,
                    views: names
                        .into_iter()
                        .filter(|(_, v)| *v != id)
                        .map(|(n, _)| n)
                        .collect(),
                })
            }
            Request::DataSetStepsText { pipeline, text } => {
                let names = docugrid_pipeline::sql::sql_names(&self.doc.queries);
                let read = docugrid_pipeline::steptext::steps_from_text(
                    &text,
                    &names,
                    &PipelineLimits::default(),
                )
                .map_err(|e| e.to_string())?;
                let label = format!("Change the steps of {}", self.data_label(&pipeline));
                reply(self.data_step(&label, |s| {
                    s.data_set_steps(&pipeline, read.steps, read.off)
                })?)
            }
            Request::DataTidyStepsText { pipeline, text } => {
                let id = Id::new(&pipeline).map_err(|e| e.to_string())?;
                let names = docugrid_pipeline::sql::sql_names(&self.doc.queries);
                let text = docugrid_pipeline::steptext::tidy_steps_text(
                    &text,
                    &names,
                    &PipelineLimits::default(),
                )
                .map_err(|e| e.to_string())?;
                reply(Response::StepsText {
                    text,
                    views: names
                        .into_iter()
                        .filter(|(_, v)| *v != id)
                        .map(|(n, _)| n)
                        .collect(),
                })
            }
            Request::DataPreview {
                pipeline,
                offset,
                limit,
                upto,
            } => reply(self.data_preview(&pipeline, offset, limit, upto)?),
            Request::DataAddCalcSource { table } => {
                let label = format!("Use {table} as data");
                reply(self.data_step(&label, |s| s.data_add_calc_source(&table))?)
            }
            Request::DataDistinct {
                pipeline,
                column,
                upto,
                steps,
            } => reply(self.data_distinct(&pipeline, &column, upto, steps)?),
            Request::DataAddRelationship {
                many,
                many_column,
                one,
                one_column,
                kind,
            } => reply(self.data_step("Link tables", |s| {
                s.data_add_relationship(&many, &many_column, &one, &one_column, kind)
            })?),
            Request::DataRemoveRelationship { relationship } => {
                reply(self.data_step("Remove link between tables", |s| {
                    s.data_remove_relationship(&relationship)
                })?)
            }
            Request::DataCheckRelationship {
                many,
                many_column,
                one,
                one_column,
            } => reply(self.data_check_relationship(&many, &many_column, &one, &one_column)?),
            Request::DataJoinSummary { pipeline, step } => {
                reply(self.data_join_summary(&pipeline, step)?)
            }
            Request::DataSummary { pipeline, upto } => reply(self.data_summary(&pipeline, upto)?),
            Request::DataSqlTables => reply(self.data_sql_tables()),
            Request::DataSqlFunctions => reply(Response::SqlFunctions {
                names: docugrid_pipeline::sql::completion_functions(),
            }),
            Request::DataSqlUndo => reply(self.data_sql_undo()?),
            Request::CloseWindow => Err("Only the DocuGrid desktop app has a window to close.")?,
            Request::OpenEditorWindow { .. } => {
                Err("An editor opens in a window of its own only in the DocuGrid desktop app.")?
            }
            Request::DataSqlLog => reply(self.data_sql_log()),
            Request::DataSqlClearLog => reply(self.data_sql_clear_log()?),
            Request::DataSqlHistory => reply(self.data_sql_history()),
            Request::DataSqlClearHistory => reply(self.data_sql_clear_history()),
            Request::DataSqlRun {
                sql,
                limit,
                timeout_secs,
                keep,
            } => {
                if keep {
                    self.keep_sql(&sql);
                }
                reply(self.data_sql_run(&sql, limit, timeout_secs)?)
            }
            Request::DataRenameSource { source, name } => {
                let label = format!("Rename {}", self.data_label(&source));
                reply(self.data_step(&label, |s| s.data_rename_source(&source, &name))?)
            }
            Request::DataSendToCalc { pipeline, table } => {
                let label = format!("Send {} to Calc", self.data_label(&pipeline));
                reply(self.file_step(&label, Copies::MaybeCalc, |s| {
                    s.send_to_calc(&pipeline, &table)
                })?)
            }
            Request::TrustApprove { source } => {
                let id = Id::new(&source).map_err(|e| e.to_string())?;
                self.doc.trust.approve(&id).map_err(|e| e.to_string())?;
                self.doc.setting_rows.recheck();
                reply(Response::State(self.state()))
            }
            Request::TrustApproveAll => {
                for f in self.doc.trust.pending() {
                    self.doc
                        .trust
                        .approve(&f.source)
                        .map_err(|e| e.to_string())?;
                }
                self.doc.setting_rows.recheck();
                reply(Response::State(self.state()))
            }
            Request::RefreshAll => reply(self.refresh_all()?),
            Request::PassphraseStrength { passphrase } => {
                let p = Passphrase::new(&passphrase).map_err(|e| e.to_string())?;
                let title = self.doc.document().title.clone();
                let s = p.strength(&[title.as_str()]);
                reply(Response::Strength {
                    bits: s.bits,
                    acceptable: s.acceptable,
                    feedback: s.feedback,
                })
            }
            Request::GeneratePassphrase => {
                let p = generate_passphrase().map_err(|e| e.to_string())?;
                reply(Response::Passphrase {
                    passphrase: p.expose().to_owned(),
                })
            }
            Request::Protect {
                passphrase,
                keyfile,
            } => reply(self.protect(&passphrase, keyfile)?),
            Request::Unprotect => {
                if let Some(master) = self.doc.master.take() {
                    self.doc.old_master.get_or_insert(master);
                }
                self.doc.changes.mark();
                reply(Response::State(self.state()))
            }
            Request::Security => {
                let crash_dumps_blocked = self.crash_guard.as_ref().is_some_and(|g| {
                    let p = g.protection();
                    p.terminate_on_crash && (p.wer_heap_excluded || p.core_dumps_disabled)
                });
                reply(Response::Security(SecurityView {
                    protected: self.doc.master.is_some(),
                    keyfile: self
                        .doc
                        .master
                        .as_ref()
                        .is_some_and(MasterKey::uses_keyfile),
                    crash_dumps_blocked,
                    memory_locked: self
                        .doc
                        .master
                        .as_ref()
                        .map_or(memory_lock_supported(), MasterKey::is_memory_locked),
                    data_worker_sandboxed: self.engine.as_ref().map(|e| e.worker.sandboxed()),
                    data_worker_isolation: self
                        .engine
                        .as_ref()
                        .map(|e| isolation_name(e.worker.isolation()).to_owned()),
                    data_worker_relaxed: self
                        .engine
                        .as_ref()
                        .map(|e| e.worker.relaxed().iter().map(|s| (*s).to_owned()).collect())
                        .unwrap_or_default(),
                    render_worker_isolation: self.render_worker_isolation(),
                    render_worker_relaxed: self
                        .render_pool
                        .as_ref()
                        .and_then(|p| p.status())
                        .map(|s| s.relaxed.iter().map(|r| (*r).to_owned()).collect())
                        .unwrap_or_default(),
                    trust_pending: self.doc.trust.pending().len(),
                    agent_actions: self.doc.agent_log.total(),
                    agent_last: self.doc.agent_log.entries.last().map(|e| e.at.clone()),
                }))
            }
            Request::AgentLog => reply(Response::AgentLog(self.doc.agent_log.clone())),
        }
    }

    /// How the render worker is sandboxed: as for the data worker, or
    /// `in_app` when layout runs in this process. Starts a worker if none
    /// has started yet, so the shield shows the real state.
    fn render_worker_isolation(&self) -> String {
        let Some(pool) = &self.render_pool else {
            let in_app = self.config.layout_in_app.is_some();
            return if in_app { "in_app" } else { "not_started" }.into();
        };
        match pool.status().map_or_else(|| pool.warm_up(), Ok) {
            Ok(s) => isolation_name(s.isolation).into(),
            Err(_) => "not_started".into(),
        }
    }

    /// Runs `tx` on the open document, all of it or nothing.
    fn apply_edit(&mut self, tx: Transaction) -> Result<Response> {
        self.check_new_names(&tx.commands)?;
        let doc = self.doc.package.document_mut();
        self.doc
            .history
            .apply(doc, tx)
            .map_err(|e| format!("edit refused: {e}"))?;
        self.doc.changes.mark();
        Ok(Response::Edited(self.state()))
    }

    /// Runs `commands` as one undo step called `label`.
    fn edit_step(&mut self, label: &str, commands: Vec<Command>) -> Result<Response> {
        self.apply_edit(Transaction {
            label: label.into(),
            commands,
            coalesce: None,
        })
    }

    // ----- document state -------------------------------------------------

    fn state(&mut self) -> DocState {
        self.settle_settings();
        let broken = self.broken();
        let samples = match self.doc.samples.take() {
            Some(known) => known,
            None => self.sample_tables(),
        };
        self.doc.samples = Some(samples.clone());
        let undo_label = self.doc.next_label(true);
        let redo_label = self.doc.next_label(false);
        let calc_undo_label = self.doc.calc_label(true);
        let calc_redo_label = self.doc.calc_label(false);
        let doc = &self.doc;
        let look = doc.theme_of(doc.document());
        let own_look = doc.document().look.clone();
        DocState {
            document: doc.package.open_id().to_string(),
            document_name: doc.document_label(doc.package.open_id()),
            documents: doc.package.list().entries().count(),
            title: doc.document().title.clone(),
            file_name: doc.path.as_deref().map(file_name),
            dirty: doc.changes.unsaved(),
            recovered: doc.recovered,
            protected: doc.master.is_some(),
            keyfile: doc.master.as_ref().is_some_and(MasterKey::uses_keyfile),
            can_undo: undo_label.is_some(),
            can_redo: redo_label.is_some(),
            undo_label,
            redo_label,
            calc_undo_label,
            calc_redo_label,
            trust_pending: linked_views(&doc.trust.pending()),
            broken,
            master_pages: doc
                .theme
                .master_pages
                .iter()
                .map(|(k, m)| (k.clone(), m.label.clone()))
                .collect(),
            page_looks: doc
                .theme
                .master_pages
                .iter()
                .map(|(k, m)| (k.clone(), PageLook::from(m)))
                .collect(),
            type_look: TypeLook::from(&look.typography),
            styles: look.styles.clone(),
            file_look: (!own_look.is_empty()).then(|| FileLook {
                type_look: TypeLook::from(&doc.theme.typography),
                styles: doc.theme.styles.clone(),
            }),
            own_look,
            endnotes_at: doc.document().endnotes_at,
            details: doc.document().details.clone(),
            settings: doc.document().settings.clone(),
            missing_settings: doc.missing_settings(),
            comments: doc.document().comments.len(),
            track_changes: doc.document().track_changes,
            change_authors: change_ops::authors(doc.document()),
            locked_file: self.locked.as_ref().map(|l| l.from.name()),
            sample_tables: samples.typed,
            sample_pivots: samples.pivots,
        }
    }

    fn document_response(&mut self) -> Response {
        self.document_after(None)
    }

    /// The whole document, after the step `undone` was undone or redone.
    fn document_after(&mut self, undone: Option<UndoneView>) -> Response {
        Response::Document {
            document: self.doc.document().clone(),
            state: self.state(),
            undone,
        }
    }

    /// Refuses to put another report in the open one's place while that has
    /// changes that aren't saved, unless the caller said to lose them.
    fn check_saved(&self, discard: bool) -> Result<()> {
        if discard || !self.doc.changes.unsaved() {
            return Ok(());
        }
        Err("The open report has changes that aren't saved. Save it first, or send discard_unsaved: true to lose them.".into())
    }

    /// Everything that does not resolve, in words.
    fn broken(&mut self) -> Vec<String> {
        let data = self.doc.resolved();
        let mut out: Vec<String> = data
            .broken_pills()
            .into_iter()
            .map(|r| format!("Data Pill {r}"))
            .collect();
        out.extend(
            data.broken_series()
                .into_iter()
                .map(|r| format!("sparkline {r}")),
        );
        out.extend(self.doc.setting_rows.problems().iter().cloned());
        // As it is exported: with its tracked changes made.
        let doc = self.doc.document().accepted();
        for id in doc.broken_references() {
            out.push(format!("cross-reference to {}", id.as_str()));
        }
        for id in doc.broken_citations() {
            out.push(format!("citation of source {id}"));
        }
        out.extend(doc.heading_order_problems());
        for name in theme_ops::theme_pictures(&self.doc.theme) {
            if self.doc.assets.get(name).is_none() {
                out.push(format!("picture {name}"));
            }
        }
        for s in &doc.sections {
            if !self.doc.theme.master_pages.contains_key(&s.master_page) {
                out.push(format!("Master Page {}", s.master_page));
            }
            for b in &s.blocks {
                match &b.content {
                    BlockContent::Table { table, .. } if !data.has_table(table) => {
                        out.push(format!("table {table}"));
                    }
                    BlockContent::Chart { chart, .. }
                        if !self.doc.charts.charts.contains_key(chart) =>
                    {
                        out.push(format!("chart {chart}"));
                    }
                    BlockContent::Image { asset, .. }
                        if self.doc.assets.get(asset.as_str()).is_none() =>
                    {
                        out.push(format!("picture {}", asset.as_str()));
                    }
                    _ => {}
                }
            }
        }
        out
    }

    // ----- files ------------------------------------------------------------

    /// Tries a file's spreadsheet in a render worker first, where a time
    /// and memory limit can stop it: a spreadsheet built to take all the
    /// memory or hang (red-team finding) is refused before DocuGrid loads it
    /// itself.
    fn check_workbook(&self, package: &Package) -> Result<()> {
        if let (Some(pool), Some(xlsx)) = (&self.render_pool, package.part("model.xlsx")) {
            pool.check_workbook(xlsx, WORKBOOK_CHECK_TIMEOUT)
                .map_err(|e| format!("model.xlsx: {e}"))?;
        }
        Ok(())
    }

    fn open_document(&mut self) -> Result<Response> {
        let Some(path) = self.host.pick_open(FileKind::Document) else {
            return Ok(Response::Cancelled);
        };
        self.open_file(path)
    }

    fn recent_answer(&mut self) -> Response {
        Response::Recent {
            files: self.recent.views(),
        }
    }

    fn open_recent(&mut self, id: &str) -> Result<Response> {
        let path = self
            .recent
            .path(id)
            .ok_or("That report is not on the list any more.")?;
        // The list doesn't say where a file is, so neither does the message
        // for one that is gone.
        if let Err(e) = std::fs::metadata(&path)
            && e.kind() == std::io::ErrorKind::NotFound
        {
            return Err(format!(
                "DocuGrid can't find {}. It may have been moved, renamed or deleted, or its drive is not connected.",
                file_name(&path)
            ));
        }
        self.open_file(path)
    }

    fn open_file(&mut self, path: PathBuf) -> Result<Response> {
        let limits = VaultLimits::default();
        let bytes = read_limited(&path, limits.max_container).map_err(|e| e.to_string())?;
        self.open_bytes(bytes, OpenedFrom::File(path))
    }

    /// Opens the bytes of a report, or keeps them until its passphrase is
    /// given.
    fn open_bytes(&mut self, bytes: Vec<u8>, from: OpenedFrom) -> Result<Response> {
        let kind = ContainerKind::detect(&bytes).map_err(|e| e.to_string())?;
        let sealed = match from {
            OpenedFrom::File(_) => ContainerKind::Encrypted,
            OpenedFrom::Recovery(_) => ContainerKind::EncryptedRecovery,
        };
        if kind == sealed {
            let name = from.name();
            self.locked = Some(Locked { bytes, from });
            return Ok(Response::NeedsUnlock { file_name: name });
        }
        let limits = VaultLimits::default();
        let opened =
            open(&bytes, from.expect(), Credentials::None, &limits).map_err(|e| e.to_string())?;
        self.show_opened(opened, &from)?;
        self.locked = None;
        Ok(self.document_response())
    }

    /// Makes a package just read the open report. After an error, the
    /// report open before still is.
    fn show_opened(&mut self, opened: Opened, from: &OpenedFrom) -> Result<()> {
        self.check_workbook(&opened.package)?;
        let mut doc = OpenDoc::from_package(opened.package, opened.master)?;
        match from {
            OpenedFrom::File(path) => {
                doc.now_saved(path.clone());
                self.recent.add(path);
            }
            OpenedFrom::Recovery(id) => self.take_over(&mut doc, id)?,
        }
        self.doc = doc;
        self.trust_marked_views();
        self.stop_engine();
        Ok(())
    }

    fn unlock(&mut self, passphrase: &str, use_keyfile: bool) -> Result<Response> {
        let Some(locked) = self.locked.as_ref() else {
            return Err("no protected file is waiting to be opened".into());
        };
        let pass = Passphrase::new(passphrase).map_err(|e| e.to_string())?;
        let keyfile = if use_keyfile {
            let Some(kp) = self.host.pick_open(FileKind::Keyfile) else {
                return Ok(Response::Cancelled);
            };
            let bytes = read_limited(&kp, 4096).map_err(|e| e.to_string())?;
            Some(Keyfile::from_bytes(&bytes).map_err(|e| e.to_string())?)
        } else {
            None
        };
        let opened = open(
            &locked.bytes,
            locked.from.expect(),
            Credentials::Passphrase {
                passphrase: &pass,
                keyfile: keyfile.as_ref(),
            },
            &VaultLimits::default(),
        )
        .map_err(|e| match e {
            VaultError::Crypto(c) => c.to_string(),
            other => other.to_string(),
        })?;
        let Some(locked) = self.locked.take() else {
            return Err("no protected file is waiting to be opened".into());
        };
        if let Err(e) = self.show_opened(opened, &locked.from) {
            self.locked = Some(locked);
            return Err(e);
        }
        Ok(self.document_response())
    }

    fn save(&mut self, choose: bool) -> Result<Response> {
        let path = match (&self.doc.path, choose) {
            (Some(p), false) => p.clone(),
            _ => {
                let suggested = format!("{}.dgd", safe_file_stem(&self.doc.document().title));
                match self.pick_save(FileKind::Document, &suggested) {
                    Some(p) => p,
                    None => return Ok(Response::Cancelled),
                }
            }
        };
        self.write_file(path.clone())?;
        Ok(Response::Saved {
            file_name: file_name(&path),
            state: self.state(),
        })
    }

    /// Writes the report to `path`, which is its file from then on.
    fn write_file(&mut self, path: PathBuf) -> Result<()> {
        let shared = self.write_parts()?;
        self.keep_timed(&shared)?;
        let protection = match &self.doc.master {
            Some(m) => Protection::Encrypted(m),
            None => Protection::None,
        };
        match &mut self.trying {
            Some(trying) => trying.file(&path),
            None => {
                dgd_vault::save(&path, &self.doc.package, protection).map_err(|e| e.to_string())?;
            }
        }
        self.recent.add(&path);
        self.doc.now_saved(path);
        self.doc.history.seal_step();
        Ok(())
    }

    /// The "saved here" mark over the document's saved SQL views, made with
    /// this account's key: a BLAKE3 keyed hash (a MAC) of
    /// [`DataQueries::view_mark_message`]. `None` without a key or views.
    fn view_mark(&self) -> Option<blake3::Hash> {
        let key = self.config.view_key.as_ref()?;
        let message = self.doc.queries.view_mark_message()?;
        Some(blake3::keyed_hash(key, &message))
    }

    /// On open: a file whose mark checks out with this account's key was
    /// saved here with every view approved, so its views run without the
    /// Trust Banner. Any other file's views wait for the user.
    fn trust_marked_views(&mut self) {
        let Some(mark) = self.doc.queries.view_mark.as_deref() else {
            return;
        };
        let Ok(found) = blake3::Hash::from_hex(mark) else {
            return;
        };
        // blake3::Hash compares in constant time.
        if self.view_mark() == Some(found) {
            self.doc.trust.approve_views();
        }
    }

    /// Puts theme, charts, queries, workbook and assets into the package.
    /// Answers with the names of the pictures and fonts that the documents
    /// themselves use; those that only its versions use stay too.
    fn write_parts(&mut self) -> Result<std::collections::BTreeSet<String>> {
        // The file is marked as saved here only when every view in it is
        // approved; otherwise it carries no mark.
        let mark = if self.doc.trust.views_all_approved() {
            self.view_mark().map(|h| h.to_hex().to_string())
        } else {
            None
        };
        self.doc.queries.view_mark = mark;
        let kept_fonts = self.kept_fonts();
        self.settle_settings();
        // Tables that read each other in a loop are said at the next refresh.
        let setting_views = self.setting_views().unwrap_or_default();
        let d = &mut self.doc;
        // Fonts kept in the file: only those it still names.
        let stale: Vec<String> = d
            .package
            .part_names()
            .filter(|n| n.starts_with("fonts/") && !kept_fonts.contains_key(*n))
            .filter(|n| !d.versions.needs(n))
            .map(str::to_owned)
            .collect();
        for n in stale {
            d.package.remove_part(&n);
        }
        let mut shared = std::collections::BTreeSet::new();
        for (name, bytes) in kept_fonts {
            shared.insert(name.clone());
            if d.package.part(&name).is_none() {
                d.package
                    .set_part(&name, bytes)
                    .map_err(|e| e.to_string())?;
            }
        }
        let theme = d.theme.to_json().map_err(|e| e.to_string())?;
        d.package
            .set_part("theme.json", theme)
            .map_err(|e| e.to_string())?;
        if d.agent_log.is_empty() {
            d.package.remove_part("agent_log.json");
        } else {
            let json = d.agent_log.to_json()?;
            d.package
                .set_part("agent_log.json", json)
                .map_err(|e| e.to_string())?;
        }
        if d.sql_history.entries.is_empty() {
            d.package.remove_part("sql_history.json");
        } else {
            let json = d.sql_history.to_json()?;
            d.package
                .set_part("sql_history.json", json)
                .map_err(|e| e.to_string())?;
        }
        if d.charts.charts.is_empty() {
            d.package.remove_part("charts.json");
        } else {
            let json = serde_json::to_vec(&d.charts).map_err(|e| e.to_string())?;
            d.package
                .set_part("charts.json", json)
                .map_err(|e| e.to_string())?;
        }
        match d.setting_rows_part(&setting_views)? {
            None => {
                d.package.remove_part(settings_ops::SETTING_ROWS_PART);
            }
            Some(json) => d
                .package
                .set_part(settings_ops::SETTING_ROWS_PART, json)
                .map_err(|e| e.to_string())?,
        }
        if d.queries.sources.is_empty() && d.queries.pipelines.is_empty() {
            d.package.remove_part("data_queries.json");
        } else {
            let json = d.queries.to_json().map_err(|e| e.to_string())?;
            d.package
                .set_part("data_queries.json", json)
                .map_err(|e| e.to_string())?;
        }
        // SQL tables: one Parquet part each, and none left over.
        let mut keep = std::collections::BTreeSet::new();
        for s in &d.queries.sources {
            if let SourceKind::Snapshot { name } = &s.kind
                && let Some(b) = d.snapshots.get(&s.id)
            {
                let part = format!("snapshots/{name}.parquet");
                if d.package.part(&part) != Some(b.as_slice()) {
                    d.package
                        .set_part(&part, b.to_vec())
                        .map_err(|e| e.to_string())?;
                }
                keep.insert(part);
            }
        }
        let stale: Vec<String> = d
            .package
            .part_names()
            .filter(|n| n.starts_with("snapshots/") && !keep.contains(*n))
            .map(str::to_owned)
            .collect();
        for n in stale {
            d.package.remove_part(&n);
        }
        for (_, document) in d.package.documents_mut() {
            samples::tidy(document, &d.calc);
        }
        let xlsx = d.calc.to_xlsx().map_err(|e| e.to_string())?;
        d.package
            .set_part("model.xlsx", xlsx)
            .map_err(|e| e.to_string())?;
        // Keep only pictures a document, or a version of one, still shows.
        let documents = d.package.documents();
        let mut used: std::collections::BTreeSet<String> =
            documents.flat_map(|(_, doc)| used_assets(doc)).collect();
        used.extend(theme_ops::theme_pictures(&d.theme).map(str::to_owned));
        let stale: Vec<String> = d
            .package
            .part_names()
            .filter(|n| n.starts_with("assets/"))
            .filter(|n| !used.contains(n.trim_start_matches("assets/")) && !d.versions.needs(n))
            .map(str::to_owned)
            .collect();
        for n in stale {
            d.package.remove_part(&n);
        }
        for name in &used {
            if d.package.part(&format!("assets/{name}")).is_none()
                && let Some(bytes) = d.assets.get(name)
            {
                d.package
                    .set_part(&format!("assets/{name}"), bytes.to_vec())
                    .map_err(|e| e.to_string())?;
            }
        }
        shared.extend(used.iter().map(|name| format!("assets/{name}")));
        Ok(shared)
    }

    fn protect(&mut self, passphrase: &str, keyfile: bool) -> Result<Response> {
        let title = self.doc.document().title.clone();
        let pass =
            Passphrase::new_strong(passphrase, &[title.as_str()]).map_err(|e| e.to_string())?;
        let key = if keyfile {
            let suggested = format!("{}.dgkey", safe_file_stem(&title));
            let Some(path) = self.host.pick_save(FileKind::Keyfile, &suggested) else {
                return Ok(Response::Cancelled);
            };
            let k = Keyfile::generate().map_err(|e| e.to_string())?;
            write_atomic(&path, &k.to_bytes()).map_err(|e| e.to_string())?;
            Some(k)
        } else {
            None
        };
        let master =
            MasterKey::create(&pass, key.as_ref(), self.config.kdf).map_err(|e| e.to_string())?;
        self.doc.master = Some(master);
        // A recovery copy made without protection must not stay.
        self.doc.draft = None;
        self.doc.changes.mark();
        Ok(Response::State(self.state()))
    }

    // ----- rendering --------------------------------------------------------

    /// Families installed on this PC (listed once, then kept).
    fn installed(&mut self) -> &[InstalledFamily] {
        let dirs = &self.config.font_dirs;
        self.installed.get_or_insert_with(|| pcfonts::scan(dirs))
    }

    /// The font list for the editor: bundled families, then the PC's.
    /// Listing again picks up fonts installed since.
    fn fonts(&mut self) -> Response {
        self.installed = Some(pcfonts::scan(&self.config.font_dirs));
        self.doc.font_faces.clear();
        let installed = self.installed().to_vec();
        Response::Fonts {
            families: docugrid_typeset::fonts::FAMILIES
                .iter()
                .map(|s| (*s).to_owned())
                .collect(),
            installed,
        }
    }

    /// The faces of `family`: those kept in the file, plus this PC's faces
    /// that the file does not have yet (so a style used for the first time,
    /// such as Bold, is still found when only Regular was kept).
    fn find_family(&mut self, family: &str) -> Vec<Font> {
        let mut kept = std::collections::BTreeSet::new();
        let mut faces: Vec<Font> = Vec::new();
        for name in self
            .doc
            .package
            .part_names()
            .filter(|n| n.starts_with("fonts/"))
        {
            if let Some(bytes) = self.doc.package.part(name) {
                kept.insert(*blake3::hash(bytes).as_bytes());
                faces.extend(pcfonts::faces_of(family, bytes));
            }
        }
        if let Some(f) = self.installed().iter().find(|f| f.family == family) {
            let files = f.files.clone();
            for (bytes, found) in pcfonts::load_family(family, &files) {
                if !kept.contains(blake3::hash(&bytes).as_bytes()) {
                    faces.extend(found);
                }
            }
        }
        faces
    }

    /// The non-bundled fonts the document names, for the sandbox.
    fn doc_fonts(&mut self) -> DocFonts {
        self.fonts_of(self.doc.wanted_families(self.doc.document()))
    }

    fn fonts_of(&mut self, wanted: BTreeSet<String>) -> DocFonts {
        let mut out = DocFonts::default();
        for family in wanted {
            let faces = match self.doc.font_faces.get(&family) {
                Some(faces) => faces.clone(),
                None => {
                    let faces = self.find_family(&family);
                    self.doc.font_faces.insert(family.clone(), faces.clone());
                    faces
                }
            };
            out.add_faces(&family, faces);
        }
        out
    }

    /// Font files to keep in the package: only the faces (weight and
    /// style) that the open document, and any other changed since the last
    /// save, draws text with when laid out, taken from the fonts already kept
    /// or from this PC's files when the licence allows keeping them in a
    /// document. A family's other styles stay out. At most
    /// [`MAX_KEPT_FONTS`] bytes in all.
    ///
    /// For a document that cannot be laid out (an error or the time limit),
    /// or that is as the last save left it, the faces are not known: those
    /// already kept of its families stay, and a family of which nothing is
    /// kept is kept whole, rather than lose a face.
    fn kept_fonts(&mut self) -> BTreeMap<String, Vec<u8>> {
        let families = self.doc.package.documents();
        let families: Vec<(docugrid_ast::DocumentId, _)> = families
            .map(|(id, d)| (id.clone(), self.doc.wanted_families(d)))
            .collect();
        let mut wanted = std::collections::BTreeSet::new();
        let mut unknown = std::collections::BTreeSet::new();
        let mut used = std::collections::BTreeSet::new();
        for (id, its) in families {
            if its.is_empty() {
                continue;
            }
            let look =
                id == *self.doc.package.open_id() || self.doc.edited_elsewhere().contains(&id);
            match look.then(|| self.used_faces(&id)).flatten() {
                Some(faces) => used.extend(faces),
                None => unknown.extend(its.iter().cloned()),
            }
            wanted.extend(its);
        }
        let mut out = BTreeMap::new();
        if wanted.is_empty() {
            return out;
        }
        let used = |bytes: &[u8]| used.contains(blake3::hash(bytes).as_bytes());
        let mut total = 0usize;
        let mut covered = std::collections::BTreeSet::new();
        let names: Vec<String> = self
            .doc
            .package
            .part_names()
            .filter(|n| n.starts_with("fonts/"))
            .map(str::to_owned)
            .collect();
        for name in names {
            let Some(bytes) = self.doc.package.part(&name) else {
                continue;
            };
            let families = pcfonts::families_in(bytes);
            if families.iter().any(|f| wanted.contains(f))
                && (used(bytes) || families.iter().any(|f| unknown.contains(f)))
                && total + bytes.len() <= MAX_KEPT_FONTS
            {
                total += bytes.len();
                covered.extend(families);
                out.insert(name, bytes.to_vec());
            }
        }
        for family in &wanted {
            let whole = unknown.contains(family) && !covered.contains(family);
            let Some(f) = self.installed().iter().find(|f| &f.family == family) else {
                continue;
            };
            if f.embedding != Embedding::Free {
                continue;
            }
            let files = f.files.clone();
            for (bytes, _) in pcfonts::load_family(family, &files) {
                if !whole && !used(&bytes) {
                    continue;
                }
                let name = format!(
                    "fonts/{}.{}",
                    blake3::hash(&bytes).to_hex(),
                    pcfonts::extension(&bytes)
                );
                if out.contains_key(&name) {
                    continue;
                }
                if total + bytes.len() > MAX_KEPT_FONTS {
                    break;
                }
                total += bytes.len();
                out.insert(name, bytes);
            }
        }
        out
    }

    /// The font files that the document `id` draws text with, by their
    /// BLAKE3 hash; `None` when it can't be laid out.
    fn used_faces(&mut self, id: &docugrid_ast::DocumentId) -> Option<Vec<[u8; 32]>> {
        let open = self.doc.package.open_id().clone();
        self.doc.package.switch_to(id);
        let wanted = self.doc.wanted_families(self.doc.document());
        let input = self.snapshot(true, true);
        self.doc.package.switch_to(&open);
        let fonts = docugrid_typeset::used_fonts_with(
            &*self.runner,
            input.input(ExportPreset::Digital),
            self.config.preview_timeout,
        )
        .ok()?;
        let faces = fonts.iter().filter(|f| wanted.contains(&f.info().family));
        Some(
            faces
                .map(|f| *blake3::hash(f.data().as_slice()).as_bytes())
                .collect(),
        )
    }

    /// `lenient`: a value that can't be shown says so in its place, instead
    /// of stopping the render. The tracked changes are there with
    /// `shows_changes` only; else the text is as it is with them accepted.
    fn snapshot(&mut self, lenient: bool, shows_changes: bool) -> RenderInput {
        let fonts = self.doc_fonts();
        let data = self.doc.resolved();
        let document = self.doc.document();
        RenderInput {
            fonts,
            document: if shows_changes {
                document.clone()
            } else {
                document.accepted()
            },
            theme: self.doc.theme_of(document).into_owned(),
            charts: self.doc.charts.clone(),
            assets: Arc::new(self.doc.assets.clone()),
            data: if lenient { data.lenient() } else { data },
        }
    }

    fn preview(
        &mut self,
        max_pages: u32,
        hidden: &[PdfLayer],
        changes: bool,
        merge_row: Option<&MergeRow>,
    ) -> Result<Step> {
        let input = match merge_row {
            Some(row) => self.merge_copy(row, changes)?,
            None => self.snapshot(true, changes),
        };
        Ok(self.preview_of(input, max_pages, hidden))
    }

    /// The first pages of `input`, as pictures.
    fn preview_of(&self, input: RenderInput, max_pages: u32, hidden: &[PdfLayer]) -> Step {
        let timeout = self.config.preview_timeout;
        let max = usize::try_from(max_pages.clamp(1, 20)).unwrap_or(3);
        let hidden = typeset_layers(hidden);
        let runner = Arc::clone(&self.runner);
        Step::Later(Box::new(
            move || match docugrid_typeset::render_preview_layers_with(
                &*runner,
                input.input(ExportPreset::Digital),
                timeout,
                max,
                &hidden,
            ) {
                Ok(p) => Response::Preview {
                    pages: p.pages,
                    page_count: p.page_count,
                    warnings: p.warnings,
                },
                Err(e) => Response::error(typeset_message(&e)),
            },
        ))
    }

    fn page_map(&mut self) -> Step {
        let input = self.snapshot(true, false);
        let timeout = self.config.preview_timeout;
        let runner = Arc::clone(&self.runner);
        Step::Later(Box::new(move || {
            match docugrid_typeset::page_map_with(
                &*runner,
                input.input(ExportPreset::Digital),
                timeout,
            ) {
                Ok(map) => Response::PageMap(map),
                Err(e) => Response::error(typeset_message(&e)),
            }
        }))
    }

    /// What an export says about sample figures that are still there.
    fn samples_note(&self) -> Option<String> {
        samples::note(self.sample_tables())
    }

    /// The tables with sample figures. The documents share the tables, so it
    /// doesn't matter which of them came with the template.
    fn sample_tables(&self) -> Samples {
        let documents = self.doc.package.documents().map(|(_, d)| d);
        samples::tables(documents, &self.doc.calc)
    }

    /// The figures in these tables are the writer's own: no reminder of
    /// them any more.
    fn keep_sample_figures(&mut self, tables: &[String]) -> Result<Response> {
        self.file_step("Keep sample figures", Copies::NoCalc, |s| {
            for table in tables {
                let mark = samples::mark(&s.doc.calc, table)
                    .ok_or_else(|| format!("there is no table named {table}"))?;
                for (_, document) in s.doc.package.documents_mut() {
                    document.sample_data.retain(|m| *m != mark);
                }
            }
            Ok(())
        })?;
        self.doc.samples = None;
        self.doc.changes.mark();
        Ok(Response::State(self.state()))
    }

    fn insert_image(&mut self) -> Result<Response> {
        let Some(path) = self.host.pick_open(FileKind::Image) else {
            return Ok(Response::Cancelled);
        };
        let bytes = read_limited(&path, 64 * 1024 * 1024).map_err(|e| e.to_string())?;
        self.import_image(&bytes)
    }

    /// Brings a picture's bytes into the document through the image
    /// pipeline (type from the bytes, size limits, re-encoded).
    fn import_image(&mut self, bytes: &[u8]) -> Result<Response> {
        let asset =
            docugrid_media::import(bytes, &ImportOptions::default()).map_err(|e| e.to_string())?;
        let view = image_view(&asset.name, &asset.bytes, asset.width, asset.height);
        let ext = asset.format.ext();
        self.doc
            .package
            .add_asset(ext, asset.bytes.clone())
            .map_err(|e| e.to_string())?;
        self.doc.assets.insert(asset);
        self.doc.changes.mark();
        Ok(Response::Image(view))
    }

    // ----- calc ---------------------------------------------------------------

    fn calc_overview(&self) -> Response {
        let calc = &self.doc.calc;
        Response::CalcOverview {
            sheets: calc
                .sheet_names()
                .into_iter()
                .map(|name| SheetView {
                    hidden: calc.is_sheet_hidden(&name),
                    color: calc.sheet_layout(&name).ok().and_then(|l| l.color),
                    name,
                })
                .collect(),
            names: calc.named_ranges(),
            next_table_name: calc.next_table_name(),
            tables: calc
                .tables()
                .map(|t| TableView {
                    name: t.name.clone(),
                    sheet: t.sheet.clone(),
                    header_row: t.header_row,
                    left_col: t.left_col,
                    columns: t.columns.clone(),
                    rows: t.rows,
                    source: t.source.clone(),
                })
                .collect(),
        }
    }

    fn calc_cells(
        &self,
        sheet: &str,
        top: i32,
        left: i32,
        rows: i32,
        cols: i32,
    ) -> Result<Response> {
        if i64::from(rows) * i64::from(cols) > MAX_GRID_CELLS {
            return Err("too many cells at once".into());
        }
        self.calc_window(sheet, top, left, rows, cols)
    }

    fn after_calc_change(&mut self) {
        self.recalculate();
        self.doc.changes.mark();
    }

    /// Works out Calc again, and the charts that read its tables.
    fn recalculate(&mut self) {
        self.doc.calc.evaluate();
        self.doc.samples = None;
        self.refresh_bound_charts();
    }

    fn referenced_by(&self, table: &str) -> Vec<String> {
        let lower = table.to_lowercase();
        let mut uses = Vec::new();
        let mentions = |r: &str| {
            let r = r.trim().to_lowercase();
            r.starts_with(&format!("{lower}[")) || r == lower
        };
        for (id, doc) in self.doc.package.documents() {
            let place = if id == self.doc.package.open_id() {
                String::new()
            } else {
                format!(" of {}", self.doc.document_label(id))
            };
            for b in doc.sections.iter().flat_map(|s| &s.blocks) {
                match &b.content {
                    BlockContent::Table { table: t, .. } if t.to_lowercase() == lower => {
                        uses.push(format!("Table block {}{place}", b.id.as_str()));
                    }
                    _ => {}
                }
                let mut kinds: Vec<_> = block_references(b)
                    .into_iter()
                    .filter_map(|(kind, r)| mentions(&r).then_some(kind))
                    .collect();
                kinds.sort_unstable();
                kinds.dedup();
                for kind in kinds {
                    uses.push(format!("{kind} in block {}{place}", b.id.as_str()));
                }
            }
        }
        for (id, binding) in &self.doc.charts.bindings {
            if binding.table.to_lowercase() == lower {
                uses.push(format!("Chart {id}"));
            }
        }
        uses
    }

    // ----- charts ---------------------------------------------------------------

    fn chart_from_table(
        &self,
        table: &str,
        kind: docugrid_charts::ChartKind,
        category: Option<&str>,
        series: &[SeriesColumn],
        skip_totals: bool,
    ) -> Result<ChartSpec> {
        let binding = ChartBinding {
            table: table.to_owned(),
            view: None,
            category_column: category.map(str::to_owned),
            series_columns: series.iter().map(|s| s.column.clone()).collect(),
            skip_totals,
        };
        let mut spec = new_spec(kind, series)?;
        fill_from_table(&self.doc.calc, &binding, &mut spec)?;
        Ok(spec)
    }

    /// Fills a chart from its binding: a Calc table, or a Data view run
    /// through the data engine. Returns how many total rows the source has.
    fn fill_chart(&mut self, b: &ChartBinding, spec: &mut ChartSpec) -> Result<usize> {
        match &b.view {
            None => {
                fill_from_table(&self.doc.calc, b, spec)?;
                Ok(total_rows(&self.doc.calc, &b.table)
                    .map(|rows| rows.iter().filter(|t| **t).count())
                    .unwrap_or(0))
            }
            Some(view) => {
                let rows = self.chart_rows(view)?;
                fill_from_rows(&rows, b, spec)
            }
        }
    }

    /// A Data view's rows for a chart, up to the chart point limit.
    fn chart_rows(&mut self, view: &str) -> Result<Rows> {
        let id = Id::new(view).map_err(|e| e.to_string())?;
        if self.doc.queries.pipeline(&id).is_none() {
            return Err("there is no such Data view".into());
        }
        let rows = self
            .view_rows(&id, docugrid_charts::MAX_DATA_POINTS as u64)?
            .map_err(|(rows, limit)| {
                format!(
                    "this view has {rows} rows and a chart takes at most {limit}; add a Group step to summarise it first"
                )
            })?;
        self.keep_rows(&id, &rows);
        Ok(rows)
    }

    /// A Data view's rows, worked out by the data engine with the settings
    /// that count now; how many there are and the limit when that is over
    /// `max_rows`.
    fn view_rows(
        &mut self,
        view: &Id,
        max_rows: u64,
    ) -> Result<std::result::Result<Rows, (u64, u64)>> {
        self.check_trust(view)?;
        let queries = self.doc.queries_with_settings();
        #[cfg(test)]
        if let Some(answer) = &self.test_engine {
            return answer(&queries, view).map(Ok);
        }
        match self.engine()?.request(&WorkerRequest::Materialize {
            queries,
            pipeline: view.clone(),
            max_rows,
        }) {
            Ok(WorkerResponse::Rows(rows)) => Ok(Ok(rows)),
            Ok(WorkerResponse::TooManyRows { rows, limit }) => Ok(Err((rows, limit))),
            other => Err(worker_error(other)),
        }
    }

    /// Refreshes charts whose Data view is one that `which` picks. Returns
    /// problems by chart.
    fn refresh_view_charts(&mut self, which: impl Fn(&str) -> bool) -> Vec<String> {
        let bindings: Vec<(String, ChartBinding)> = self
            .doc
            .charts
            .bindings
            .iter()
            .filter(|(_, b)| b.view.as_deref().is_some_and(&which))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let mut problems = Vec::new();
        for (id, b) in bindings {
            let Some(mut next) = self.doc.charts.charts.get(&id).cloned() else {
                continue;
            };
            match self
                .fill_chart(&b, &mut next)
                .and_then(|_| next.validate().map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    self.doc.charts.charts.insert(id, next);
                    self.doc.changes.mark();
                }
                Err(e) => problems.push(format!(
                    "chart {}: {e}",
                    next.name.as_deref().unwrap_or(&id)
                )),
            }
        }
        problems
    }

    fn chart_save(
        &mut self,
        id: Option<String>,
        mut spec: ChartSpec,
        binding: Option<ChartBinding>,
    ) -> Result<Response> {
        let id = match id {
            Some(id) => {
                if !self.doc.charts.charts.contains_key(&id) {
                    return Err("there is no such chart".into());
                }
                id
            }
            None => new_id("chart", &self.doc.charts.charts)?,
        };
        if let Some(b) = &binding {
            self.fill_chart(b, &mut spec)?;
        }
        if let Some(n) = &mut spec.name {
            *n = n.trim().chars().filter(|c| !c.is_control()).collect();
            if n.is_empty() {
                spec.name = None;
            }
        }
        let mut next = self.doc.charts.clone();
        next.charts.insert(id.clone(), spec);
        match binding {
            Some(b) => {
                next.bindings.insert(id.clone(), b);
            }
            None => {
                next.bindings.remove(&id);
            }
        }
        // Same checks as opening a file.
        let json = serde_json::to_vec(&next).map_err(|e| e.to_string())?;
        ChartSet::from_json(&json).map_err(|e| e.to_string())?;
        self.doc.charts = next;
        self.doc.changes.mark();
        Ok(Response::ChartSaved { id })
    }

    fn refresh_bound_charts(&mut self) {
        let bindings: Vec<(String, ChartBinding)> = self
            .doc
            .charts
            .bindings
            .iter()
            .filter(|(_, b)| b.view.is_none())
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        for (id, b) in bindings {
            if let Some(spec) = self.doc.charts.charts.get(&id).cloned() {
                let mut next = spec;
                if fill_from_table(&self.doc.calc, &b, &mut next).is_ok() && next.validate().is_ok()
                {
                    self.doc.charts.charts.insert(id, next);
                }
            }
        }
    }

    // ----- data -------------------------------------------------------------------

    fn data_view(&self) -> DataView {
        let q = &self.doc.queries;
        let tables_for = |p: &Id| -> Vec<String> {
            self.doc
                .calc
                .tables()
                .filter(|t| t.source.as_deref() == Some(p.as_str()))
                .map(|t| t.name.clone())
                .collect()
        };
        DataView {
            sources: q
                .sources
                .iter()
                .map(|s| SourceView {
                    id: s.id.to_string(),
                    display_name: s.display_name.clone(),
                    kind: match s.kind {
                        SourceKind::Csv { .. } => "csv",
                        SourceKind::Parquet { .. } => "parquet",
                        SourceKind::Excel { .. } => "excel",
                        SourceKind::Clipboard => "clipboard",
                        SourceKind::CalcTable { .. } => "calc",
                        SourceKind::Snapshot { .. } => "snapshot",
                        SourceKind::SqlView { .. } => "sql_view",
                    },
                    file_name: s.external_path().map(|p| p.file_name().to_owned()),
                    readable: match s.kind {
                        SourceKind::Clipboard => self.doc.pasted.contains_key(s.id.as_str()),
                        SourceKind::Snapshot { .. } => self.doc.snapshots.contains_key(&s.id),
                        _ => self.doc.trust.is_allowed(&s.id),
                    },
                })
                .collect(),
            pipelines: q
                .pipelines
                .iter()
                .map(|p| PipelineView {
                    id: p.id.to_string(),
                    name: p.name.clone(),
                    input: match &p.input {
                        PipelineInput::Source(s) | PipelineInput::Pipeline(s) => s.to_string(),
                    },
                    steps: p.steps.clone(),
                    off: p.off.clone(),
                    tables: tables_for(&p.id),
                    pivot: p.pivot.clone(),
                })
                .collect(),
            trust_pending: linked_views(&self.doc.trust.pending()),
            relationships: q
                .relationships
                .iter()
                .map(|r| RelationshipView {
                    id: r.id.to_string(),
                    many: r.many.to_string(),
                    many_column: r.many_column.as_str().to_owned(),
                    one: r.one.to_string(),
                    one_column: r.one_column.as_str().to_owned(),
                    kind: r.kind,
                    used_by: views_using_link(q, &r.id),
                })
                .collect(),
        }
    }

    /// Runs a change to the Data panel's part of the file as one undo step.
    fn data_step(
        &mut self,
        label: &str,
        change: impl FnOnce(&mut Self) -> Result<Response>,
    ) -> Result<Response> {
        self.file_step(label, Copies::NoCalc, change)
    }

    /// A source or view as the Data panel calls it, for the name of a step.
    fn data_label(&self, id: &str) -> String {
        let q = &self.doc.queries;
        let Ok(id) = Id::new(id) else {
            return id.to_owned();
        };
        q.source(&id)
            .map_or_else(|| table_label(q, &id), |s| s.display_name.clone())
    }

    /// Removes a source or a view, and every view built on it.
    fn data_remove_source(&mut self, source: &str) -> Result<Response> {
        let id = Id::new(source).map_err(|e| e.to_string())?;
        let mut q = self.doc.queries.clone();
        if let Some(PipelineInput::Source(from)) = q.pipeline(&id).map(|p| &p.input) {
            return Err(format!(
                "{source} comes straight from the source {from}. Remove {from}, and it goes too."
            ));
        }
        q.sources.retain(|s| s.id != id);
        // The source's pipelines (or the view itself), then every
        // view built on something removed.
        let mut removed: std::collections::BTreeSet<Id> = q
            .pipelines
            .iter()
            .filter(|p| {
                p.input == PipelineInput::Source(id.clone())
                    || (p.id == id && matches!(p.input, PipelineInput::Pipeline(_)))
            })
            .map(|p| p.id.clone())
            .collect();
        loop {
            let more: Vec<Id> = q
                .pipelines
                .iter()
                .filter(|p| {
                    !removed.contains(&p.id)
                        && matches!(&p.input, PipelineInput::Pipeline(x) if removed.contains(x))
                })
                .map(|p| p.id.clone())
                .collect();
            if more.is_empty() {
                break;
            }
            removed.extend(more);
        }
        q.pipelines.retain(|p| !removed.contains(&p.id));
        self.set_queries(q)?;
        // Charts that read a removed view keep their last values.
        self.doc.charts.bindings.retain(|_, b| {
            b.view
                .as_deref()
                .is_none_or(|v| !removed.iter().any(|r| r.as_str() == v))
        });
        self.doc.pasted.remove(id.as_str());
        self.doc.snapshots.remove(&id);
        Ok(Response::Data(self.data_view()))
    }

    /// Replaces a pipeline's Applied Steps (the step list or the Advanced
    /// Editor).
    fn data_set_steps(
        &mut self,
        pipeline: &str,
        steps: Vec<docugrid_pipeline::Step>,
        mut off: Vec<usize>,
    ) -> Result<Response> {
        let id = Id::new(pipeline).map_err(|e| e.to_string())?;
        let mut q = self.doc.queries.clone();
        let p = q
            .pipelines
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or("there is no such pipeline")?;
        // Steps changed by hand no longer match a pivot layout, so Edit
        // pivot would undo them: the layout is dropped.
        if p.steps != steps {
            p.pivot = None;
        }
        p.steps = steps;
        off.sort_unstable();
        off.dedup();
        p.off = off;
        self.set_queries(q)?;
        Ok(Response::Data(self.data_view()))
    }

    fn set_queries(&mut self, mut q: DataQueries) -> Result<()> {
        drop_dangling_links(&self.doc.queries, &mut q)?;
        q.validate(&PipelineLimits::default())
            .map_err(|e| e.to_string())?;
        let sources_changed = q.sources != self.doc.queries.sources;
        let changed = changed_views(&self.doc.queries, &q);
        self.doc.queries = q;
        self.forget_rows(&changed);
        self.doc.trust.sync(&self.doc.queries);
        self.data_revision += 1;
        if sources_changed {
            self.sources_version += 1;
        }
        self.doc.changes.mark();
        Ok(())
    }

    pub(super) fn next_data_id(&self, prefix: &str) -> Result<Id> {
        self.doc.queries.next_id(prefix)
    }

    fn add_source(&mut self, display_name: String, kind: SourceKind) -> Result<(Id, Id)> {
        let sid = self.next_data_id("src")?;
        let mut q = self.doc.queries.clone();
        q.sources.push(Source {
            id: sid.clone(),
            display_name,
            kind,
        });
        let pid = {
            // IDs are unique across sources and pipelines.
            let tmp = std::mem::replace(&mut self.doc.queries, q.clone());
            let pid = self.next_data_id("view");
            self.doc.queries = tmp;
            pid?
        };
        q.pipelines.push(Pipeline {
            id: pid.clone(),
            input: PipelineInput::Source(sid.clone()),
            steps: Vec::new(),
            off: Vec::new(),
            name: None,
            pivot: None,
        });
        self.set_queries(q)?;
        Ok((sid, pid))
    }

    fn data_add_file(&mut self, format: FileFormat) -> Result<Response> {
        let kind = match format {
            FileFormat::Csv => FileKind::Csv,
            FileFormat::Parquet => FileKind::Parquet,
            FileFormat::Excel => FileKind::Excel,
        };
        let Some(path) = self.host.pick_open(kind) else {
            return Ok(Response::Cancelled);
        };
        let ext = ExternalPath::new(&path.to_string_lossy()).map_err(|e| e.to_string())?;
        let name: String = ext.file_name().chars().take(200).collect();
        let kind = match format {
            FileFormat::Csv => SourceKind::Csv {
                path: ext,
                delimiter: Delimiter::Auto,
                header: None,
            },
            FileFormat::Parquet => SourceKind::Parquet { path: ext },
            FileFormat::Excel => SourceKind::Excel {
                path: ext,
                sheet: None,
                header: true,
            },
        };
        let (sid, _) = self.add_source(name, kind)?;
        // The user picked this file just now: that is the approval.
        self.doc.trust.approve(&sid).map_err(|e| e.to_string())?;
        Ok(Response::Data(self.data_view()))
    }

    fn data_paste(&mut self, name: &str, text: String) -> Result<Response> {
        let name: String = name
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(200)
            .collect();
        let name = if name.is_empty() {
            "Pasted data".to_owned()
        } else {
            name
        };
        if text.trim().is_empty() {
            return Err("there is nothing to paste".into());
        }
        let (sid, _) = self.add_source(name, SourceKind::Clipboard)?;
        self.doc.pasted.insert(sid.to_string(), text.into());
        Ok(Response::Data(self.data_view()))
    }

    /// Starts (or restarts) the worker so it sees the current approved
    /// files and sources.
    fn engine(&mut self) -> Result<&mut Worker> {
        let allowed = self.doc.trust.allowed_paths();
        let calc_texts = self.calc_source_texts();
        let fresh = self
            .engine
            .as_ref()
            .is_some_and(|e| e.allowed == allowed && e.sources_version == self.sources_version);
        if fresh {
            // Only Calc tables changed: send the changed ones again.
            let e = self
                .engine
                .as_mut()
                .ok_or("the data engine did not start")?;
            for (id, text) in &calc_texts {
                let same = e.calc_texts.iter().any(|(i, t)| i == id && t == text);
                if !same {
                    expect_done(e.worker.request(&WorkerRequest::ImportText {
                        source: id.clone(),
                        text: text.clone(),
                        delimiter: Delimiter::Tab,
                        header: Some(true),
                    }))?;
                }
            }
            e.calc_texts = calc_texts;
        } else {
            self.stop_engine();
            let exe = self
                .config
                .worker_exe
                .clone()
                .ok_or("the data engine is not available in this build")?;
            let mut opts = WorkerOptions::new(exe);
            opts.settings.allowed_paths = allowed.clone();
            let mut worker = Worker::start(opts).map_err(|e| format!("data engine: {e}"))?;
            let files: Vec<Source> = self
                .doc
                .queries
                .sources
                .iter()
                .filter(|s| matches!(s.kind, SourceKind::Csv { .. } | SourceKind::Parquet { .. }))
                .filter(|s| self.doc.trust.is_allowed(&s.id))
                .cloned()
                .collect();
            expect_done(worker.request(&WorkerRequest::RegisterSources { sources: files }))?;
            for s in &self.doc.queries.sources {
                match &s.kind {
                    SourceKind::Excel { .. } if self.doc.trust.is_allowed(&s.id) => {
                        expect_done(
                            worker.request(&WorkerRequest::ImportExcel { source: s.clone() }),
                        )?;
                    }
                    SourceKind::CalcTable { .. } => {
                        if let Some((_, text)) = calc_texts.iter().find(|(i, _)| i == &s.id) {
                            expect_done(worker.request(&WorkerRequest::ImportText {
                                source: s.id.clone(),
                                text: text.clone(),
                                delimiter: Delimiter::Tab,
                                header: Some(true),
                            }))?;
                        }
                    }
                    SourceKind::Clipboard => {
                        if let Some(text) = self.doc.pasted.get(s.id.as_str()) {
                            expect_done(worker.request(&WorkerRequest::ImportText {
                                source: s.id.clone(),
                                text: text.to_string(),
                                delimiter: Delimiter::Auto,
                                header: None,
                            }))?;
                        }
                    }
                    SourceKind::Snapshot { .. } => {
                        if let Some(bytes) = self.doc.snapshots.get(&s.id) {
                            expect_done(worker.request(&WorkerRequest::ImportSnapshot {
                                source: s.id.clone(),
                                parquet: dgd_dataworker::protocol::to_hex(bytes),
                            }))?;
                        }
                    }
                    _ => {}
                }
            }
            self.engine = Some(DataEngine {
                worker,
                allowed,
                sources_version: self.sources_version,
                calc_texts,
            });
        }
        self.engine
            .as_mut()
            .map(|e| &mut e.worker)
            .ok_or_else(|| "the data engine did not start".into())
    }

    fn stop_engine(&mut self) {
        if let Some(e) = self.engine.take() {
            let _ = e.worker.shutdown();
        }
    }

    /// Refuses a pipeline that reads an unapproved file.
    fn check_trust(&self, pipeline: &Id) -> Result<()> {
        let mut seen = Vec::new();
        let mut todo = vec![pipeline.clone()];
        while let Some(p) = todo.pop() {
            if seen.contains(&p) {
                continue;
            }
            seen.push(p.clone());
            let Some(pl) = self.doc.queries.pipelines.iter().find(|x| x.id == p) else {
                continue;
            };
            let inputs: Vec<PipelineInput> = pl.inputs().cloned().collect();
            for i in inputs {
                match i {
                    PipelineInput::Source(s) => {
                        let src = self.doc.queries.sources.iter().find(|x| x.id == s);
                        if !self.doc.trust.is_allowed(&s) {
                            let name =
                                src.map_or_else(|| s.to_string(), |x| x.display_name.clone());
                            return Err(format!(
                                "{name} is not trusted yet; approve it in the Trust Banner"
                            ));
                        }
                        // A saved SQL view needs every Data view it reads.
                        if let Some(sql) = src.and_then(|x| x.view_sql()) {
                            let names: std::collections::BTreeMap<String, Id> =
                                docugrid_pipeline::sql::sql_names(&self.doc.queries)
                                    .into_iter()
                                    .collect();
                            let read =
                                docugrid_pipeline::sql::check_read(sql, &names).map_err(|e| e.0)?;
                            todo.extend(read.tables.iter().filter_map(|t| names.get(t).cloned()));
                        }
                    }
                    PipelineInput::Pipeline(p) => todo.push(p),
                }
            }
        }
        Ok(())
    }

    fn data_preview(
        &mut self,
        pipeline: &str,
        offset: u64,
        limit: u32,
        upto: Option<usize>,
    ) -> Result<Response> {
        let id = Id::new(pipeline).map_err(|e| e.to_string())?;
        self.check_trust(&id)?;
        let limit = limit.clamp(1, MAX_PREVIEW_ROWS);
        let queries = self.queries_upto(&id, upto)?;
        let w = self.engine()?;
        let rows = match w.request(&WorkerRequest::Preview {
            queries: queries.clone(),
            pipeline: id.clone(),
            offset,
            limit,
        }) {
            Ok(WorkerResponse::Rows(r)) => r,
            other => return Err(worker_error(other)),
        };
        let total = match w.request(&WorkerRequest::Count {
            queries,
            pipeline: id,
        }) {
            Ok(WorkerResponse::Count { rows }) => rows,
            other => return Err(worker_error(other)),
        };
        Ok(Response::Rows(RowsView {
            columns: rows.columns,
            types: rows.types,
            rows: rows
                .rows
                .into_iter()
                .map(|r| r.into_iter().map(cell_text).collect())
                .collect(),
            offset,
            total,
        }))
    }

    fn send_to_calc(&mut self, pipeline: &str, table: &str) -> Result<Response> {
        let id = Id::new(pipeline).map_err(|e| e.to_string())?;
        self.check_no_loop(&id, table)?;
        let rows = match self.view_rows(&id, SEND_TO_CALC_MAX_ROWS)? {
            Ok(rows) => rows,
            Err((rows, limit)) => return Ok(Response::TooManyRows { rows, limit }),
        };
        self.keep_rows(&id, &rows);
        let n = rows.rows.len() as u64;
        self.load_table(table, &id, rows)?;
        self.after_calc_change();
        Ok(Response::SentToCalc {
            table: table.to_owned(),
            rows: n,
        })
    }

    /// Creates or replaces a calc table from rows.
    fn load_table(&mut self, table: &str, pipeline: &Id, rows: Rows) -> Result<()> {
        let data: Vec<Vec<CellInput>> = rows
            .rows
            .into_iter()
            .map(|r| r.into_iter().map(cell_input).collect())
            .collect();
        let calc = &mut self.doc.calc;
        let same_columns = calc.table(table).is_some_and(|t| t.columns == rows.columns);
        if same_columns {
            calc.set_table_rows(table, data)
                .map_err(|e| e.to_string())?;
        } else {
            let sheet = match calc.table(table) {
                Some(t) => {
                    let s = t.sheet.clone();
                    calc.drop_table(table).map_err(|e| e.to_string())?;
                    s
                }
                None => crate::calcdoc::add_table_sheet(calc, table).map_err(|e| e.to_string())?,
            };
            calc.create_table(
                TableSpec {
                    name: table.to_owned(),
                    sheet,
                    header_row: 1,
                    left_col: 1,
                    columns: rows.columns,
                },
                data,
            )
            .map_err(|e| e.to_string())?;
        }
        calc.set_table_source(table, Some(pipeline.to_string()))
            .map_err(|e| e.to_string())
    }

    fn refresh_all(&mut self) -> Result<Response> {
        let pending = self.doc.trust.pending();
        if !pending.is_empty() {
            let names: Vec<String> = pending
                .iter()
                .map(|f| {
                    f.file_name
                        .clone()
                        .unwrap_or_else(|| f.display_name.clone())
                })
                .collect();
            return Err(format!(
                "Refresh is blocked until you review the linked files and saved SQL views in the Trust Banner: {}",
                names.join(", ")
            ));
        }
        // The views that read a document's settings come after the others,
        // once for each document.
        let own: Vec<String> = self.setting_views()?.iter().map(Id::to_string).collect();
        // One undo step for all of it. What can't be refreshed stays as it
        // is and doesn't take back the rest.
        let problems = self.file_step("Refresh linked data", Copies::MaybeCalc, |s| {
            s.refresh_tables(&own)
        })?;
        if problems.is_empty() {
            Ok(Response::State(self.state()))
        } else {
            Err(problems.join("; "))
        }
    }

    /// Fills all Calc tables and charts that read views, those in `own` once
    /// for each document. Returns what went wrong.
    fn refresh_tables(&mut self, own: &[String]) -> Result<Vec<String>> {
        let mut problems = Vec::new();
        for (table, pipeline) in self.refresh_order()? {
            if own.contains(&pipeline) {
                continue;
            }
            match self.send_to_calc(&pipeline, &table) {
                Ok(Response::TooManyRows { rows, limit }) => {
                    problems.push(format!(
                        "{table}: {rows} rows is over the {limit}-row limit"
                    ));
                }
                Ok(_) => {}
                Err(e) => problems.push(format!("{table}: {e}")),
            }
        }
        self.after_calc_change();
        problems.extend(self.refresh_view_charts(|view| !own.iter().any(|v| v == view)));
        problems.extend(self.refresh_setting_rows());
        Ok(problems)
    }
}

impl<H: Host> Drop for Session<H> {
    fn drop(&mut self) {
        self.stop_engine();
    }
}

/// The requests that change the file and are no step of undo, each for its
/// own reason. No others may be: see [`Session::handle`].
#[cfg(debug_assertions)]
fn no_undo_step(req: &Request) -> bool {
    matches!(
        req,
        // Undo itself: a step of text turned back is no new one.
        Request::Undo
            | Request::Redo
            // Whether the file has a passphrase: each is undone by the other.
            | Request::Protect { .. }
            | Request::Unprotect
            // The version history is what one goes back to.
            | Request::KeepVersion { .. }
            | Request::DropVersions { .. }
            // Records that a person empties for good.
            | Request::DataSqlClearLog
            | Request::DataSqlClearHistory
            // A picture is in the file once an edit shows it.
            | Request::InsertImage
            | Request::AddImage { .. }
    )
}

/// Owned inputs for a render that runs outside the session lock.
struct RenderInput {
    fonts: DocFonts,
    document: Document,
    theme: Theme,
    charts: ChartSet,
    /// Shared by the documents of a group.
    assets: Arc<AssetStore>,
    data: ResolvedData,
}

impl RenderInput {
    fn input(&self, preset: ExportPreset) -> Input<'_> {
        Input {
            document: &self.document,
            theme: &self.theme,
            data: &self.data,
            charts: &self.charts,
            assets: &self.assets,
            preset,
            fonts: &self.fonts,
        }
    }
}

/// Parses a request, refusing unknown fields everywhere. (Serde ignores
/// extra fields on commands that take none, so the top-level keys are
/// compared with the request written back out, which names every field.)
/// Parses one JSON request, refusing fields the request does not have.
///
/// # Errors
/// When the JSON is not a request DocuGrid knows.
pub fn parse_request(json: &str) -> Result<Request> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let serde_json::Value::Object(given) = &value else {
        return Err("a request is a JSON object".into());
    };
    let req: Request = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
    let known = serde_json::to_value(&req).map_err(|e| e.to_string())?;
    if let Some(key) = given.keys().find(|k| known.get(k.as_str()).is_none()) {
        return Err(format!("unknown field `{key}`"));
    }
    Ok(req)
}

fn to_json(r: &Response) -> String {
    serde_json::to_string(r).unwrap_or_else(|e| {
        format!(r#"{{"kind":"error","message":"could not encode the answer: {e}"}}"#)
    })
}

fn typeset_message(e: &TypesetError) -> String {
    match e {
        TypesetError::Compile(list) | TypesetError::Export(list) => {
            list.iter().take(5).cloned().collect::<Vec<_>>().join("; ")
        }
        other => other.to_string(),
    }
}

fn linked_views(list: &[docugrid_pipeline::LinkedFile]) -> Vec<LinkedFileView> {
    list.iter()
        .map(|f| LinkedFileView {
            source: f.source.to_string(),
            display_name: f.display_name.clone(),
            file_name: f.file_name.clone(),
            sql: f.sql.clone(),
            approved: f.approved,
        })
        .collect()
}

fn image_view(name: &str, bytes: &[u8], width: u32, height: u32) -> ImageView {
    let mime = match Format::sniff(bytes) {
        Some(Format::Png) => "image/png",
        Some(Format::Jpeg) => "image/jpeg",
        Some(Format::Svg) | None => "image/svg+xml",
    };
    ImageView {
        asset: name.to_owned(),
        mime: mime.into(),
        data_base64: base64(bytes),
        width,
        height,
    }
}

/// IPC layer names to the typesetter's.
fn typeset_layers(layers: &[PdfLayer]) -> std::collections::BTreeSet<Layer> {
    layers
        .iter()
        .map(|l| match l {
            PdfLayer::Text => Layer::Text,
            PdfLayer::Tables => Layer::Tables,
            PdfLayer::Charts => Layer::Charts,
            PdfLayer::Images => Layer::Images,
            PdfLayer::MasterChrome => Layer::MasterChrome,
        })
        .collect()
}

/// A file name stem from a title: letters, digits, spaces, `-` and `_`.
fn safe_file_stem(title: &str) -> String {
    let s: String = title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .take(80)
        .collect();
    let s = s.trim().to_owned();
    if s.is_empty() { "Report".into() } else { s }
}

fn parse_cell_input(input: &str) -> CellInput {
    let t = input.trim();
    if t.is_empty() {
        CellInput::Empty
    } else if t.starts_with('=') {
        CellInput::Formula(t.to_owned())
    } else if let Some(text) = input.strip_prefix('\'') {
        CellInput::Text(text.to_owned())
    } else if t.eq_ignore_ascii_case("true") {
        CellInput::Bool(true)
    } else if t.eq_ignore_ascii_case("false") {
        CellInput::Bool(false)
    } else if let Ok(n) = t.replace(',', "").parse::<f64>()
        && n.is_finite()
    {
        CellInput::Number(n)
    } else {
        CellInput::Text(input.to_owned())
    }
}

fn cell_text(c: Cell) -> Option<String> {
    match c {
        Cell::Null(()) => None,
        Cell::Bool(b) => Some(if b { "TRUE".into() } else { "FALSE".into() }),
        Cell::Int(i) => Some(i.to_string()),
        Cell::Number(n) => Some(n.to_string()),
        Cell::Text(t) => Some(t),
    }
}

fn cell_input(c: Cell) -> CellInput {
    match c {
        Cell::Null(()) => CellInput::Empty,
        Cell::Bool(b) => CellInput::Bool(b),
        #[allow(clippy::cast_precision_loss)]
        Cell::Int(i) => CellInput::Number(i as f64),
        Cell::Number(n) if n.is_finite() => CellInput::Number(n),
        Cell::Number(n) => CellInput::Text(n.to_string()),
        // Always text, even when it starts with `=`: data never becomes a
        // formula.
        Cell::Text(t) => CellInput::Text(t),
    }
}

fn expect_done(
    r: std::result::Result<WorkerResponse, dgd_dataworker::client::ClientError>,
) -> Result<()> {
    match r {
        Ok(WorkerResponse::Done | WorkerResponse::Imported(_)) => Ok(()),
        other => Err(worker_error(other)),
    }
}

fn worker_error(
    r: std::result::Result<WorkerResponse, dgd_dataworker::client::ClientError>,
) -> String {
    match r {
        Ok(WorkerResponse::Error { message }) => message,
        Ok(other) => format!("unexpected answer from the data engine: {other:?}")
            .chars()
            .take(300)
            .collect(),
        Err(e) => format!("data engine: {e}"),
    }
}

/// Which data rows of a table are total rows: a cell in the row reads
/// "Total", as a Group step's grand total and subtotals do.
fn total_rows(calc: &CalcWorkbook, table: &str) -> Result<Vec<bool>> {
    let t = calc
        .table(table)
        .ok_or_else(|| format!("there is no table named {table}"))?;
    let width = i32::try_from(t.columns.len()).unwrap_or(0);
    Ok((0..t.rows)
        .map(|r| {
            (0..width).any(|c| {
                calc.formatted(&t.sheet, t.header_row + 1 + r, t.left_col + c)
                    .is_ok_and(|v| v.trim().eq_ignore_ascii_case("total"))
            })
        })
        .collect())
}

/// Fills a chart's categories and series from its bound table.
pub(crate) fn fill_from_table(
    calc: &CalcWorkbook,
    b: &ChartBinding,
    spec: &mut ChartSpec,
) -> Result<()> {
    let t = calc
        .table(&b.table)
        .ok_or_else(|| format!("there is no table named {}", b.table))?;
    let skip = if b.skip_totals {
        total_rows(calc, &b.table)?
    } else {
        Vec::new()
    };
    let keep = |r: usize| !skip.get(r).copied().unwrap_or(false);
    if b.series_columns.len() != spec.series.len() {
        return Err("the chart's series do not match its columns".into());
    }
    if let Some(cat) = &b.category_column {
        let lower = cat.to_lowercase();
        let c = t
            .columns
            .iter()
            .position(|x| x.to_lowercase() == lower)
            .ok_or_else(|| no_column(&t.name, cat, &t.columns))?;
        let col = t.left_col + i32::try_from(c).unwrap_or(0);
        spec.categories = (0..t.rows)
            .filter(|r| keep(usize::try_from(*r).unwrap_or(0)))
            .map(|r| {
                calc.formatted(&t.sheet, t.header_row + 1 + r, col)
                    .unwrap_or_default()
            })
            .collect();
    } else {
        spec.categories = (1..=t.rows)
            .filter(|n| keep(usize::try_from(n - 1).unwrap_or(0)))
            .map(|n| n.to_string())
            .collect();
    }
    for (series, column) in spec.series.iter_mut().zip(&b.series_columns) {
        series.values = calc
            .column_numbers(&b.table, column)
            .map_err(|e| e.to_string())?
            .into_iter()
            .enumerate()
            .filter(|(r, _)| keep(*r))
            .map(|(_, v)| v)
            .collect();
    }
    Ok(())
}

/// An empty chart spec with one series per value column.
pub(crate) fn new_spec(
    kind: docugrid_charts::ChartKind,
    series: &[SeriesColumn],
) -> Result<ChartSpec> {
    if series.is_empty() {
        return Err("pick at least one value column".into());
    }
    Ok(ChartSpec {
        kind,
        name: None,
        title: None,
        categories: Vec::new(),
        x_values: None,
        series: series
            .iter()
            .map(|s| Series {
                name: s.column.clone(),
                values: Vec::new(),
                axis: if s.right_axis {
                    Axis::Right
                } else {
                    Axis::Left
                },
            })
            .collect(),
        totals: Vec::new(),
        data_labels: false,
        palette: Vec::new(),
        width_px: 800,
        height_px: 450,
    })
}

/// Fills a chart's categories and series from a Data view's rows; returns
/// how many of the rows are total rows (a cell reading "Total").
fn fill_from_rows(rows: &Rows, b: &ChartBinding, spec: &mut ChartSpec) -> Result<usize> {
    if b.series_columns.len() != spec.series.len() {
        return Err("the chart's series do not match its columns".into());
    }
    let find = |name: &str| {
        let lower = name.to_lowercase();
        rows.columns
            .iter()
            .position(|c| c.to_lowercase() == lower)
            .ok_or_else(|| no_column("The view", name, &rows.columns))
    };
    let is_total = |r: &Vec<Cell>| {
        r.iter()
            .any(|c| matches!(c, Cell::Text(t) if t.trim().eq_ignore_ascii_case("total")))
    };
    let totals = rows.rows.iter().filter(|r| is_total(r)).count();
    let kept: Vec<&Vec<Cell>> = rows
        .rows
        .iter()
        .filter(|r| !(b.skip_totals && is_total(r)))
        .collect();
    spec.categories = match &b.category_column {
        Some(cat) => {
            let c = find(cat)?;
            kept.iter()
                .map(|r| r.get(c).cloned().and_then(cell_text).unwrap_or_default())
                .collect()
        }
        None => (1..=kept.len()).map(|n| n.to_string()).collect(),
    };
    for (series, column) in spec.series.iter_mut().zip(&b.series_columns) {
        let c = find(column)?;
        series.values = kept
            .iter()
            .map(|r| match r.get(c) {
                Some(Cell::Int(i)) => Some(*i as f64),
                Some(Cell::Number(n)) if n.is_finite() => Some(*n),
                Some(Cell::Text(t)) => t.trim().parse::<f64>().ok().filter(|n| n.is_finite()),
                _ => None,
            })
            .collect();
    }
    Ok(totals)
}

fn new_id<V>(prefix: &str, taken: &BTreeMap<String, V>) -> Result<String> {
    for n in 1..100_000 {
        let id = format!("{prefix}{n}");
        if !taken.contains_key(&id) {
            return Ok(id);
        }
    }
    Err("too many charts".into())
}

fn used_assets(doc: &Document) -> std::collections::BTreeSet<String> {
    doc.sections
        .iter()
        .flat_map(|s| &s.blocks)
        .filter_map(|b| match &b.content {
            BlockContent::Image { asset, .. } => Some(asset.as_str().to_owned()),
            _ => None,
        })
        .collect()
}

/// What a block's text takes from Calc: its kind, for people, and the
/// reference.
pub(crate) fn block_references(b: &Block) -> Vec<(&'static str, String)> {
    type Found = Vec<(&'static str, String)>;
    fn walk(list: &[Inline], out: &mut Found) {
        for i in list {
            match i {
                Inline::DataPill { reference, .. } => out.push(("Data Pill", reference.clone())),
                Inline::Sparkline(s) => out.push(("Sparkline", s.reference.clone())),
                Inline::Footnote { inlines, .. } => walk(inlines, out),
                _ => {}
            }
        }
    }
    fn items(list: &[ListItem], out: &mut Found) {
        for it in list {
            walk(&it.inlines, out);
            items(&it.children, out);
        }
    }
    let mut out = Vec::new();
    match &b.content {
        BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } => {
            walk(inlines, &mut out);
        }
        BlockContent::List { items: i, .. } => items(i, &mut out),
        BlockContent::Table { caption, .. }
        | BlockContent::Chart { caption, .. }
        | BlockContent::Image { caption, .. } => walk(caption, &mut out),
        BlockContent::Equation { .. }
        | BlockContent::PageBreak
        | BlockContent::ColumnBreak
        | BlockContent::Bibliography { .. }
        | BlockContent::Index
        | BlockContent::Contents { .. } => {}
    }
    out
}

#[allow(dead_code)]
fn _assert_command_is_send(c: Command) -> impl Send {
    c
}

#[allow(dead_code)]
fn _paths_never_serialised(_: &Path) {}

/// The name the UI uses for a worker's sandbox.
fn isolation_name(isolation: Isolation) -> &'static str {
    match isolation {
        Isolation::AppContainer => "app_container",
        Isolation::LowIntegrity => "low_integrity",
        Isolation::None => "none",
    }
}
