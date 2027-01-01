//! DocuGrid typesetting core.
//!
//! * [`render_document`] (Phase 3) is the export path: the Canonical AST,
//!   `theme.json`, `charts.json`, the archive's images and the calculation
//!   tables go through the AST-to-Typst compiler ([`compile`]) into a
//!   sandboxed in-memory Typst world ([`world`]) that can see nothing but
//!   those prepared files, under a hard time limit, and come out as tagged
//!   PDF/A-2a + PDF/UA-1.
//! * [`render_pdf`] takes Typst markup and is **internal only** (Phase 0
//!   spike and tests). The blueprint forbids storing or accepting raw Typst
//!   markup from documents or the UI.

#![forbid(unsafe_code)]

pub mod chunks;
mod compact;
pub mod compile;
pub mod cutfont;
pub mod data;
mod equation;
pub mod figcache;
pub mod fonts;
pub mod group;
pub mod job;
pub mod layers;
pub mod live;
pub mod livehost;
pub mod marks;
pub mod math;
mod merge;
mod outline;
pub mod pcfonts;
pub mod picture;
pub mod readback;
mod sfnt;
mod sparkline;
pub mod textmap;
pub mod theme;
pub mod trim;
pub mod woff2;
pub mod world;

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::time::Duration;

use typst::foundations::Datetime;
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards, Timestamp};

pub use compile::{
    CompileError, Compiled, Input, NO_SOURCES, NO_TERMS, change_color, compile, cover_width_mm,
    faded_picture,
};
pub use data::{
    CellAlign, CellEdge, CellEdges, CellLine, CellSpan, CellStyle, CellVAlign, ColumnAlign,
    DocumentData, Merges, NoData, TableColumn, TableData,
};
pub use docugrid_media::ExportPreset;
pub use equation::{EquationDrawing, EquationPlace};
pub use figcache::FigureCache;
pub use group::{Group, Member, render_group_with};
pub use job::{Job, JobOutput, LocalRunner, Prepared, Runner, run_job};
pub use layers::{Layer, LayerOptions, LayerSummary, read_layers};
pub use live::{
    CaretBox, CaretHit, CaretMove, ChangesAt, ChangesCall, FigureBox, HiddenAt, HiddenCall,
    HiddenEnd, HiddenKind, HiddenMark, Hit, LiveArea, LiveLayout, MarkBox, Moved, SelectionBox,
    Update, trim_cache,
};
pub use livehost::{LiveCall, LiveCaret, LiveDocument, LiveHost, LiveReply, LiveRunner, LocalLive};
pub use outline::{outline_text, rasterize_svg};
pub use picture::{PictureBox, Room};
pub use readback::{TaggedBlock, extract_tagged_text};
pub use sparkline::{DrawnSparkline, WIDTH_EM as SPARKLINE_WIDTH_EM, draw_sparkline};
pub use textmap::{Caret, Slot, TextMap, TextPlace, TextPos};
pub use theme::{MasterPage, Theme, ThemeError};
pub use world::{Cancel, SandboxWorld};

/// Default time limit for one document compile and export.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(180);

/// PDF conformance level for an export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Conformance {
    /// Tagged PDF without a formal standard.
    Tagged,
    /// PDF/UA-1 (accessibility).
    PdfUa1,
    /// PDF/A-2a (archival, accessible) and PDF/UA-1 at once: the blueprint's
    /// target for every export.
    #[default]
    PdfA2aAndUa1,
}

/// A fixed creation timestamp (UTC). PDF/A requires one; passing it in keeps
/// exports byte-for-byte reproducible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PdfDate {
    /// Year, e.g. 2026.
    pub year: i32,
    /// Month, 1 to 12.
    pub month: u8,
    /// Day, 1 to 31.
    pub day: u8,
    /// Hour, 0 to 23.
    pub hour: u8,
    /// Minute, 0 to 59.
    pub minute: u8,
    /// Second, 0 to 59.
    pub second: u8,
}

/// Options for [`render_pdf`].
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RenderOptions {
    /// Standards to enforce.
    pub conformance: Conformance,
    /// Creation timestamp written into the PDF metadata.
    pub created: PdfDate,
}

/// Errors from [`render_pdf`].
#[derive(Debug, thiserror::Error)]
pub enum TypesetError {
    /// Typst could not compile or lay out the document.
    #[error("typesetting failed: {}", .0.join("; "))]
    Compile(Vec<String>),
    /// The laid-out document could not be written as PDF.
    #[error("PDF export failed: {}", .0.join("; "))]
    Export(Vec<String>),
    /// An option was out of range.
    #[error("invalid option: {0}")]
    InvalidOption(&'static str),
    /// The document could not be compiled to Typst.
    #[error(transparent)]
    Document(#[from] CompileError),
    /// Typesetting ran past its time limit and was abandoned.
    #[error("typesetting took longer than {} seconds and was stopped", .0.as_secs())]
    Timeout(Duration),
}

/// A finished export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedDocument {
    /// The PDF file.
    pub pdf: Vec<u8>,
    /// Number of pages.
    pub pages: usize,
    /// Non-fatal notes for the user.
    pub warnings: Vec<String>,
    /// PDF layers that received content.
    pub layers: BTreeSet<Layer>,
}

/// Options for [`render_document`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentOptions {
    /// PDF standards and timestamp.
    pub pdf: RenderOptions,
    /// Time limit for compile plus export.
    pub timeout: Duration,
    /// PDF layers (optional content groups).
    pub layers: LayerOptions,
}

/// Compiles a document from its AST and exports it as PDF.
///
/// Compilation and export run on a worker thread. If they pass
/// `options.timeout`, the world is cancelled (every further file, source
/// and font request fails, which ends the compile early) and
/// [`TypesetError::Timeout`] is returned at once. A thread cannot be killed
/// from outside in Rust, so an abandoned compile may use CPU until its next
/// world request; Phase 6 moves rendering into a killable sandboxed process
/// like the data worker.
///
/// # Errors
/// [`TypesetError`] for documents that do not compile, refused content,
/// export failures and timeouts.
pub fn render_document(
    input: Input<'_>,
    options: &DocumentOptions,
) -> Result<RenderedDocument, TypesetError> {
    render_document_with(&LocalRunner, input, options)
}

/// As [`render_document`], with the layout run by `runner` (the render
/// worker in the app).
///
/// # Errors
/// As [`render_document`].
pub fn render_document_with(
    runner: &dyn Runner,
    input: Input<'_>,
    options: &DocumentOptions,
) -> Result<RenderedDocument, TypesetError> {
    let job = Job::Pdf {
        pdf: options.pdf.clone(),
        layers: options.layers.clone(),
    };
    let (out, mut warnings) = run_with(runner, input, None, false, &job, options.timeout)?;
    let JobOutput::Pdf {
        pdf,
        pages,
        warnings: more,
        layers,
    } = out
    else {
        return Err(unexpected());
    };
    warnings.extend(more);
    Ok(RenderedDocument {
        pdf,
        pages,
        warnings,
        layers,
    })
}

/// A live preview: the first pages of a document as standalone SVG images.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedPreview {
    /// One SVG document per page, at most `max_pages` of them. Text is drawn
    /// as glyph outlines and images are inlined, so each page needs nothing
    /// outside itself.
    pub pages: Vec<String>,
    /// Number of pages in the whole document.
    pub page_count: usize,
    /// Non-fatal notes for the user.
    pub warnings: Vec<String>,
}

/// Compiles a document exactly as [`render_document`] does, but returns SVG
/// pages for the split Typst preview instead of a PDF. Same sandbox, same
/// time limit.
///
/// # Errors
/// As [`render_document`].
pub fn render_preview(
    input: Input<'_>,
    timeout: Duration,
    max_pages: usize,
) -> Result<RenderedPreview, TypesetError> {
    render_preview_layers(input, timeout, max_pages, &BTreeSet::new())
}

/// As [`render_preview`], with some PDF layers hidden, so the user sees the
/// pages as a PDF viewer shows them with those layers switched off. Hidden
/// content keeps its space, as it does in the PDF.
///
/// # Errors
/// As [`render_document`].
pub fn render_preview_layers(
    input: Input<'_>,
    timeout: Duration,
    max_pages: usize,
    hidden: &BTreeSet<Layer>,
) -> Result<RenderedPreview, TypesetError> {
    render_preview_layers_with(&LocalRunner, input, timeout, max_pages, hidden)
}

/// As [`render_preview_layers`], with the layout run by `runner`.
///
/// # Errors
/// As [`render_document`].
pub fn render_preview_layers_with(
    runner: &dyn Runner,
    input: Input<'_>,
    timeout: Duration,
    max_pages: usize,
    hidden: &BTreeSet<Layer>,
) -> Result<RenderedPreview, TypesetError> {
    preview_with(runner, input, timeout, max_pages, Some(hidden), false)
}

fn preview_with(
    runner: &dyn Runner,
    input: Input<'_>,
    timeout: Duration,
    max_pages: usize,
    hidden: Option<&BTreeSet<Layer>>,
    marks: bool,
) -> Result<RenderedPreview, TypesetError> {
    let job = Job::Preview { max_pages };
    let (out, warnings) = run_with(runner, input, hidden, marks, &job, timeout)?;
    let JobOutput::Preview { pages, page_count } = out else {
        return Err(unexpected());
    };
    Ok(RenderedPreview {
        pages,
        page_count,
        warnings,
    })
}

/// Where each block of a document lands in the PDF (page view part 2), so
/// the editor can show the PDF's page breaks and page numbers.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct PageMap {
    /// The page number the PDF prints on each page, in page order (page
    /// numbers restart where a Master Page says so).
    pub numbers: Vec<u64>,
    /// The page each section starts on (1-based), in document order.
    pub sections: Vec<PagePlace>,
    /// The pages each block starts and ends on, in document order. Column
    /// breaks are left out.
    pub blocks: Vec<BlockPages>,
    /// Typst's own layout warnings (for example a layout that did not
    /// settle); empty for a normal document.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layout_warnings: Vec<String>,
}

/// A section and the page it starts on.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PagePlace {
    /// Section id.
    pub id: String,
    /// Page (1-based, counted from the start of the PDF).
    pub page: usize,
}

/// A block and the pages it starts and ends on.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BlockPages {
    /// Block id.
    pub id: String,
    /// Page it starts on (1-based).
    pub page: usize,
    /// Page it ends on; later than `page` when it runs onto the next page.
    pub end: usize,
}

/// Lays a document out exactly as [`render_document`] does and reports
/// where each section and block lands (no PDF is written). Same sandbox,
/// same time limit.
///
/// # Errors
/// As [`render_document`].
pub fn page_map(input: Input<'_>, timeout: Duration) -> Result<PageMap, TypesetError> {
    page_map_with(&LocalRunner, input, timeout)
}

/// As [`page_map`], with the layout run by `runner`.
///
/// # Errors
/// As [`render_document`].
pub fn page_map_with(
    runner: &dyn Runner,
    input: Input<'_>,
    timeout: Duration,
) -> Result<PageMap, TypesetError> {
    let (out, _) = run_with(runner, input, None, true, &Job::PageMap, timeout)?;
    match out {
        JobOutput::PageMap(map) => Ok(map),
        _ => Err(unexpected()),
    }
}

/// The font faces the laid-out document draws text with, each once, and
/// the letters it draws with each: what of a PC font is kept in the `.dgd`
/// file. Same sandbox, same time limit as [`render_document`].
///
/// # Errors
/// As [`render_document`].
pub fn used_fonts(
    input: Input<'_>,
    timeout: Duration,
) -> Result<Vec<(typst::text::Font, BTreeSet<char>)>, TypesetError> {
    used_fonts_with(&LocalRunner, input, timeout)
}

/// As [`used_fonts`], with the layout run by `runner`.
///
/// # Errors
/// As [`render_document`].
pub fn used_fonts_with(
    runner: &dyn Runner,
    input: Input<'_>,
    timeout: Duration,
) -> Result<Vec<(typst::text::Font, BTreeSet<char>)>, TypesetError> {
    let extra = input.fonts.fonts.clone();
    let (out, _) = run_with(runner, input, None, false, &Job::UsedFonts, timeout)?;
    let JobOutput::UsedFonts(used) = out else {
        return Err(unexpected());
    };
    let mut all = fonts::bundled_fonts();
    all.extend(extra);
    Ok(used
        .into_iter()
        .filter_map(|(i, letters)| Some((all.get(i)?.clone(), letters.chars().collect())))
        .collect())
}

fn unexpected() -> TypesetError {
    TypesetError::Compile(vec!["the layout returned an unexpected answer".into()])
}

/// The letters drawn with each font, by its place in the world's list.
pub(crate) type UsedLetters = std::collections::BTreeMap<usize, BTreeSet<char>>;

/// Collects the fonts that `document` draws text with, and the letters. A
/// face is known by where its data lives; the first time by what it is, as
/// Typst may hand back text it laid out before with an equal copy.
pub(crate) fn fonts_in(
    document: &PagedDocument,
    world: &world::SandboxWorld,
    used: &mut UsedLetters,
) {
    let mut places = std::collections::HashMap::new();
    let mut place = |font: &typst::text::Font| -> Option<usize> {
        *places
            .entry((font.data().as_ptr() as usize, font.index()))
            .or_insert_with(|| world.font_list().iter().position(|f| f == font))
    };
    let mut frames: Vec<&typst::layout::Frame> =
        document.pages().iter().map(|p| &p.frame).collect();
    while let Some(frame) = frames.pop() {
        for (_, item) in frame.items() {
            match item {
                typst::layout::FrameItem::Group(group) => frames.push(&group.frame),
                typst::layout::FrameItem::Text(text) => {
                    if let Some(i) = place(text.font.font()) {
                        add_letters(&text.text, used.entry(i).or_default());
                    }
                }
                _ => {}
            }
        }
    }
}

/// Adds the letters of `text`, also as they are when accents are put
/// together with their letter: a font may have only that one.
fn add_letters(text: &str, letters: &mut BTreeSet<char>) {
    use unicode_normalization::UnicodeNormalization;
    letters.extend(text.chars());
    if !text.is_ascii() {
        letters.extend(text.nfc());
    }
}

/// The preview of [`render_preview`], laid out with the page-map marks.
/// Tests use it to check that the marks change nothing on the page.
#[doc(hidden)]
pub fn render_preview_marked(
    input: Input<'_>,
    timeout: Duration,
    max_pages: usize,
) -> Result<RenderedPreview, TypesetError> {
    preview_with(&LocalRunner, input, timeout, max_pages, None, true)
}

/// The page-map marks called `name` in `document`: each one's id and the
/// page (1-based) it is on.
fn page_marks(document: &PagedDocument, name: &str) -> Vec<(String, usize)> {
    use typst::foundations::{Label, Selector, Value};
    use typst::introspection::{Introspector as _, MetadataElem};
    use typst::utils::PicoStr;

    let Some(label) = Label::new(PicoStr::intern(name)) else {
        return Vec::new();
    };
    let intro = document.introspector();
    intro
        .query(&Selector::Label(label))
        .iter()
        .filter_map(|c| {
            let id = match &c.to_packed::<MetadataElem>()?.value {
                Value::Str(s) => s.to_string(),
                _ => return None,
            };
            let page = intro.page(c.location()?)?.get();
            Some((id, page))
        })
        .collect()
}

/// The page each section of `document` starts on.
pub(crate) fn section_places(document: &PagedDocument) -> Vec<PagePlace> {
    page_marks(document, "dg-s")
        .into_iter()
        .map(|(id, page)| PagePlace { id, page })
        .collect()
}

pub(crate) fn read_page_map(document: &PagedDocument) -> PageMap {
    let marks = |name: &str| page_marks(document, name);
    let ends: std::collections::BTreeMap<String, usize> = marks("dg-be").into_iter().collect();
    PageMap {
        numbers: document.pages().iter().map(|p| p.number).collect(),
        sections: section_places(document),
        blocks: marks("dg-b")
            .into_iter()
            .map(|(id, page)| {
                let end = ends.get(&id).copied().unwrap_or(page).max(page);
                BlockPages { id, page, end }
            })
            .collect(),
        layout_warnings: Vec::new(),
    }
}

/// Compiles `input` (here, in this process) into a [`Prepared`] document:
/// the markup with the preview's hide rules (`hidden`) or the page-map
/// marks (`marks`), its files and fonts.
///
/// # Errors
/// [`TypesetError::Document`] when the document does not compile.
pub fn prepare(
    input: Input<'_>,
    hidden: Option<&BTreeSet<Layer>>,
    marks: bool,
) -> Result<(Prepared, Vec<String>), TypesetError> {
    let extra_fonts = input.fonts.fonts.clone();
    let compiled = if marks {
        compile::compile_marked(input)?
    } else {
        compile(input)?
    };
    Ok(into_prepared(
        compiled,
        extra_fonts,
        hidden,
        Pieces::WhenLong,
    ))
}

/// Compiles `input` as a document of a group ([`group`]).
fn prepare_part(input: Input<'_>) -> Result<(Prepared, Vec<String>), TypesetError> {
    let extra_fonts = input.fonts.fonts.clone();
    Ok(into_prepared(
        compile(input)?,
        extra_fonts,
        None,
        Pieces::Always,
    ))
}

/// When a document gets a piece-by-piece plan ([`chunks`]).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pieces {
    Never,
    WhenLong,
    /// Also a plan of one piece.
    Always,
}

/// A document compiled for typing on the pages (see [`prepare_live`]).
#[derive(Debug, Clone)]
pub struct LivePrepared {
    pub prepared: Prepared,
    /// Where the document's text lies in `prepared.markup`.
    pub text: TextMap,
    pub warnings: Vec<String>,
}

/// Compiles `input` for typing on the pages ([`LiveLayout`]): with the
/// page-map marks and the map of the document's text, charts and pictures
/// from `cache` where they were made before, and no piece-by-piece plan (a
/// live layout is laid out whole).
///
/// # Errors
/// [`TypesetError::Document`] when the document does not compile.
pub fn prepare_live(
    input: Input<'_>,
    cache: &mut FigureCache,
) -> Result<LivePrepared, TypesetError> {
    let extra_fonts = input.fonts.fonts.clone();
    let mut compiled = compile::compile_live(input, cache)?;
    let text = std::mem::take(&mut compiled.text);
    let (prepared, warnings) = into_prepared(compiled, extra_fonts, None, Pieces::Never);
    Ok(LivePrepared {
        prepared,
        text,
        warnings,
    })
}

/// The markup of `compiled` with the preview's hide rules (`hidden`), its
/// files and fonts, and its piece-by-piece plan as `pieces` says.
fn into_prepared(
    compiled: Compiled,
    extra_fonts: Vec<typst::text::Font>,
    hidden: Option<&BTreeSet<Layer>>,
    pieces: Pieces,
) -> (Prepared, Vec<String>) {
    let mut chunks = match pieces {
        Pieces::Never => None,
        _ => chunks::plan(&compiled),
    };
    if pieces == Pieces::Always {
        chunks = chunks.or_else(|| Some(chunks::plan_whole(&compiled)));
    }
    let body_len = compiled.body_len;
    let Compiled {
        mut markup,
        files,
        warnings,
        figures,
        ..
    } = compiled;
    if let Some(hidden) = hidden {
        let rules = preview_hide_rules(hidden, &figures);
        markup = markup.replacen(compile::PREVIEW_LAYERS_MARKER, &rules, 1);
    }
    if let Some(plan) = &mut chunks {
        plan.body_start = markup.len() - body_len;
    }
    (
        Prepared {
            markup,
            files,
            fonts: extra_fonts,
            figures: figures.into_iter().map(|(l, _)| l).collect(),
            chunks,
        },
        warnings,
    )
}

/// Compiles `input`, then has `runner` run `job` on it under `timeout`.
fn run_with(
    runner: &dyn Runner,
    input: Input<'_>,
    hidden: Option<&BTreeSet<Layer>>,
    marks: bool,
    job: &Job,
    timeout: Duration,
) -> Result<(JobOutput, Vec<String>), TypesetError> {
    let (prepared, warnings) = prepare(input, hidden, marks)?;
    Ok((runner.run(prepared, job, timeout)?, warnings))
}

/// Show rules for the preview that hide the given layers. Only fixed
/// rules and block ids (checked by the AST) go into the markup.
fn preview_hide_rules(hidden: &BTreeSet<Layer>, figures: &[(Layer, String)]) -> String {
    let mut rules = String::new();
    for layer in hidden {
        match layer {
            Layer::Text => rules.push_str(concat!(
                "#show par: hide\n#show heading: hide\n#show outline: hide\n",
                "#show list: hide\n#show enum: hide\n#show title: hide\n",
                "#show math.equation.where(block: true): hide\n",
            )),
            Layer::Tables => rules.push_str("#show figure.where(kind: table): hide\n"),
            Layer::MasterChrome => rules.push_str("#show pdf.artifact: hide\n"),
            Layer::Charts | Layer::Images => {
                for (l, id) in figures {
                    if l == layer {
                        let _ = writeln!(rules, "#show label({}): hide", compile::lit(id));
                    }
                }
            }
        }
    }
    rules
}

pub(crate) fn compile_and_export(
    world: &SandboxWorld,
    options: &RenderOptions,
    figures: &[Layer],
    layers: &LayerOptions,
) -> Result<(Vec<u8>, usize, layers::LayerReport), TypesetError> {
    let document: PagedDocument = typst::compile(world).output.map_err(|errs| {
        TypesetError::Compile(errs.iter().map(|e| e.message.to_string()).collect())
    })?;
    let pages = document.pages().len();
    let (pdf, report) = export(&document, options, figures, layers)?;
    Ok((pdf, pages, report))
}

/// Compiles Typst `markup` in a [`SandboxWorld`] and exports it as PDF.
///
/// Internal API: see the crate documentation.
pub fn render_pdf(markup: &str, options: &RenderOptions) -> Result<Vec<u8>, TypesetError> {
    let world = SandboxWorld::new(markup);
    let document: PagedDocument = typst::compile(&world).output.map_err(|errs| {
        TypesetError::Compile(errs.iter().map(|e| e.message.to_string()).collect())
    })?;
    let off = LayerOptions {
        enabled: false,
        hidden: BTreeSet::new(),
        signback_marks: false,
    };
    Ok(export(&document, options, &[], &off)?.0)
}

fn export(
    document: &PagedDocument,
    options: &RenderOptions,
    figures: &[Layer],
    layers: &LayerOptions,
) -> Result<(Vec<u8>, layers::LayerReport), TypesetError> {
    let pdf = export_raw(document, options, 0)?;
    let loaded = compact::load(&pdf)?;
    drop(pdf);
    finish(loaded, figures, layers)
}

/// Typst's own PDF of `document`.
pub(crate) fn export_raw(
    document: &PagedDocument,
    options: &RenderOptions,
    heading_start: u16,
) -> Result<Vec<u8>, TypesetError> {
    let list: &[PdfStandard] = match options.conformance {
        Conformance::Tagged => &[],
        Conformance::PdfUa1 => &[PdfStandard::Ua_1],
        Conformance::PdfA2aAndUa1 => &[PdfStandard::A_2a, PdfStandard::Ua_1],
    };
    let standards =
        PdfStandards::new(list).map_err(|e| TypesetError::Export(vec![e.message().to_string()]))?;
    let d = options.created;
    let created = Datetime::from_ymd_hms(d.year, d.month, d.day, d.hour, d.minute, d.second)
        .ok_or(TypesetError::InvalidOption(
            "created is not a valid date and time",
        ))?;

    let pdf_options = PdfOptions {
        timestamp: Some(Timestamp::new_utc(created)),
        standards,
        tagged: true,
        heading_start,
        ..PdfOptions::default()
    };
    typst_pdf::pdf(document, &pdf_options)
        .map_err(|errs| TypesetError::Export(errs.iter().map(|e| e.message.to_string()).collect()))
}

/// Adds layers, sign-back marks and, for a print shop, crop marks to a
/// loaded PDF and packs it.
pub(crate) fn finish(
    mut doc: lopdf::Document,
    figures: &[Layer],
    layers: &LayerOptions,
) -> Result<(Vec<u8>, layers::LayerReport), TypesetError> {
    let report = layers::apply(&mut doc, figures, layers)
        .map_err(|e| TypesetError::Export(vec![format!("could not add PDF layers: {e}")]))?;
    if layers.signback_marks {
        marks::add(&mut doc).map_err(|e| {
            TypesetError::Export(vec![format!("could not add sign-back marks: {e}")])
        })?;
    }
    trim::add_crop_marks(&mut doc)
        .map_err(|e| TypesetError::Export(vec![format!("could not add crop marks: {e}")]))?;
    Ok((compact::save(doc)?, report))
}
