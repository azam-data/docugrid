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

mod compact;
pub mod compile;
pub mod data;
pub mod fonts;
pub mod layers;
pub mod marks;
pub mod math;
mod outline;
pub mod pcfonts;
pub mod readback;
pub mod theme;
pub mod world;

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::sync::mpsc;
use std::time::Duration;

use typst::foundations::Datetime;
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards, Timestamp};

pub use compile::{CompileError, Compiled, Input, compile};
pub use data::{CellAlign, CellStyle, ColumnAlign, DocumentData, NoData, TableColumn, TableData};
pub use docugrid_media::ExportPreset;
pub use layers::{Layer, LayerOptions, LayerSummary, read_layers};
pub use outline::{outline_text, rasterize_svg};
pub use readback::{TaggedBlock, extract_tagged_text};
pub use theme::{MasterPage, Theme, ThemeError};
pub use world::{Cancel, SandboxWorld};

/// Default time limit for one document compile and export.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(180);

/// PDF conformance level for an export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
#[derive(Debug, Clone, PartialEq, Eq)]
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
    let pdf_options = options.pdf.clone();
    let layer_options = options.layers.clone();
    let (result, mut warnings) =
        run_sandboxed(input, options.timeout, None, move |world, figures| {
            compile_and_export(world, &pdf_options, &figures, &layer_options)
        })?;
    let (pdf, pages, report) = result;
    warnings.extend(report.warnings);
    Ok(RenderedDocument {
        pdf,
        pages,
        warnings,
        layers: report.layers,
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
    let (result, warnings) = run_sandboxed(input, timeout, Some(hidden), move |world, _| {
        let document: PagedDocument = typst::compile(world).output.map_err(|errs| {
            TypesetError::Compile(errs.iter().map(|e| e.message.to_string()).collect())
        })?;
        let options = typst_svg::SvgOptions::default();
        let pages = document
            .pages()
            .iter()
            .take(max_pages)
            .map(|p| typst_svg::svg(p, &options))
            .collect::<Vec<_>>();
        Ok((pages, document.pages().len()))
    })?;
    let (pages, page_count) = result;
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
    let (map, _) = run_sandboxed_with(input, timeout, None, true, move |world, _| {
        let compiled = typst::compile::<PagedDocument>(world);
        let layout_warnings = compiled
            .warnings
            .iter()
            .map(|w| w.message.to_string())
            .collect();
        let document = compiled.output.map_err(|errs| {
            TypesetError::Compile(errs.iter().map(|e| e.message.to_string()).collect())
        })?;
        Ok(PageMap {
            layout_warnings,
            ..read_page_map(&document)
        })
    })?;
    Ok(map)
}

/// The font faces the laid-out document draws text with, each once. Page
/// view part 3 keeps only these faces of a PC font in the `.dgd` file, not
/// the family's other styles. Same sandbox, same time limit as
/// [`render_document`].
///
/// # Errors
/// As [`render_document`].
pub fn used_fonts(
    input: Input<'_>,
    timeout: Duration,
) -> Result<Vec<typst::text::Font>, TypesetError> {
    let (fonts, _) = run_sandboxed(input, timeout, None, move |world, _| {
        let document: PagedDocument = typst::compile(world).output.map_err(|errs| {
            TypesetError::Compile(errs.iter().map(|e| e.message.to_string()).collect())
        })?;
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for page in document.pages() {
            fonts_in(&page.frame, &mut seen, &mut out);
        }
        Ok(out)
    })?;
    Ok(fonts)
}

/// Collects the fonts of a frame and its groups. Faces are told apart by
/// where their data lives and their index, which is cheap and exact: each
/// face the world hands out is one shared copy.
fn fonts_in(
    frame: &typst::layout::Frame,
    seen: &mut std::collections::HashSet<(usize, u32)>,
    out: &mut Vec<typst::text::Font>,
) {
    for (_, item) in frame.items() {
        match item {
            typst::layout::FrameItem::Group(group) => fonts_in(&group.frame, seen, out),
            typst::layout::FrameItem::Text(text) => {
                let font = text.font.font();
                if seen.insert((font.data().as_ptr() as usize, font.index())) {
                    out.push(font.clone());
                }
            }
            _ => {}
        }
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
    let (result, warnings) = run_sandboxed_with(input, timeout, None, true, move |world, _| {
        let document: PagedDocument = typst::compile(world).output.map_err(|errs| {
            TypesetError::Compile(errs.iter().map(|e| e.message.to_string()).collect())
        })?;
        let options = typst_svg::SvgOptions::default();
        let pages = document
            .pages()
            .iter()
            .take(max_pages)
            .map(|p| typst_svg::svg(p, &options))
            .collect::<Vec<_>>();
        Ok((pages, document.pages().len()))
    })?;
    let (pages, page_count) = result;
    Ok(RenderedPreview {
        pages,
        page_count,
        warnings,
    })
}

fn read_page_map(document: &PagedDocument) -> PageMap {
    use typst::foundations::{Label, Selector, Value};
    use typst::introspection::{Introspector as _, MetadataElem};
    use typst::utils::PicoStr;

    let intro = document.introspector();
    let marks = |name: &str| -> Vec<(String, usize)> {
        let Some(label) = Label::new(PicoStr::intern(name)) else {
            return Vec::new();
        };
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
    };
    let ends: std::collections::BTreeMap<String, usize> = marks("dg-be").into_iter().collect();
    PageMap {
        numbers: document.pages().iter().map(|p| p.number).collect(),
        sections: marks("dg-s")
            .into_iter()
            .map(|(id, page)| PagePlace { id, page })
            .collect(),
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

/// Compiles `input`, then runs `job` on the sandboxed world on a worker
/// thread under `timeout`.
///
/// If the job passes the limit, the world is cancelled (every further file,
/// source and font request fails, which ends the compile early) and
/// [`TypesetError::Timeout`] is returned at once. A thread cannot be killed
/// from outside in Rust, so an abandoned compile may use CPU until its next
/// world request; Phase 6 moves rendering into a killable sandboxed process
/// like the data worker.
fn run_sandboxed<T, F>(
    input: Input<'_>,
    timeout: Duration,
    hidden: Option<&BTreeSet<Layer>>,
    job: F,
) -> Result<(T, Vec<String>), TypesetError>
where
    T: Send + 'static,
    F: FnOnce(&SandboxWorld, Vec<Layer>) -> Result<T, TypesetError> + Send + 'static,
{
    run_sandboxed_with(input, timeout, hidden, false, job)
}

/// As [`run_sandboxed`]; `marks` compiles with the page-map marks.
fn run_sandboxed_with<T, F>(
    input: Input<'_>,
    timeout: Duration,
    hidden: Option<&BTreeSet<Layer>>,
    marks: bool,
    job: F,
) -> Result<(T, Vec<String>), TypesetError>
where
    T: Send + 'static,
    F: FnOnce(&SandboxWorld, Vec<Layer>) -> Result<T, TypesetError> + Send + 'static,
{
    let extra_fonts = input.fonts.fonts.clone();
    let Compiled {
        mut markup,
        files,
        warnings,
        figures,
    } = if marks {
        compile::compile_marked(input)?
    } else {
        compile(input)?
    };
    if let Some(hidden) = hidden {
        let rules = preview_hide_rules(hidden, &figures);
        markup = markup.replacen(compile::PREVIEW_LAYERS_MARKER, &rules, 1);
    }
    let figures: Vec<Layer> = figures.into_iter().map(|(l, _)| l).collect();
    let cancel = Cancel::default();
    let worker_cancel = cancel.clone();
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("docugrid-typeset".into())
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            let world = SandboxWorld::for_document(markup, files, extra_fonts, worker_cancel);
            let _ = tx.send(job(&world, figures));
        })
        .map_err(|e| TypesetError::Compile(vec![e.to_string()]))?;
    match rx.recv_timeout(timeout) {
        Ok(result) => Ok((result?, warnings)),
        Err(mpsc::RecvTimeoutError::Timeout) => {
            cancel.cancel();
            Err(TypesetError::Timeout(timeout))
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => Err(TypesetError::Compile(vec![
            "typesetting stopped unexpectedly".into(),
        ])),
    }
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

fn compile_and_export(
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
        ..PdfOptions::default()
    };
    let pdf = typst_pdf::pdf(document, &pdf_options).map_err(|errs| {
        TypesetError::Export(errs.iter().map(|e| e.message.to_string()).collect())
    })?;
    let mut report = layers::LayerReport::default();
    let out = compact::compact(&pdf, |doc| {
        report = layers::apply(doc, figures, layers)
            .map_err(|e| TypesetError::Export(vec![format!("could not add PDF layers: {e}")]))?;
        if layers.signback_marks {
            marks::add(doc).map_err(|e| {
                TypesetError::Export(vec![format!("could not add sign-back marks: {e}")])
            })?;
        }
        Ok(())
    })?;
    Ok((out, report))
}
