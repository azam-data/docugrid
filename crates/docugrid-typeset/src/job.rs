//! A layout job split from where it runs (Phase 6).
//!
//! [`crate::compile`] turns the document into Typst markup and files in
//! DocuGrid's own process; that step is plain Rust and fast. Laying the
//! markup out and writing the PDF or preview pages is the heavy step, and
//! the one a hostile or huge document could make run for ever. That step
//! is a [`Job`] on a [`Prepared`] document, run by a [`Runner`]:
//!
//! * [`LocalRunner`] runs it on a thread of this process, as every build
//!   did before Phase 6. On a time limit the compile is cancelled through
//!   the world, but a thread cannot be killed, so it may go on using CPU
//!   until its next request to the world.
//! * The render worker (`docugrid-renderworker`) runs it in a separate
//!   sandboxed process that DocuGrid kills when the time limit passes, so
//!   a stuck layout stops at once and gives back all its memory.
//!
//! Both end in [`run_job`], so the output is the same byte for byte.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc;
use std::time::Duration;

use typst::text::Font;
use typst_layout::PagedDocument;

use crate::layers::{Layer, LayerOptions};
use crate::world::{Cancel, SandboxWorld};
use crate::{PageMap, RenderOptions, TypesetError};

/// A compiled document, ready to be laid out.
#[derive(Debug, Clone)]
pub struct Prepared {
    /// Generated `main.typ`.
    pub markup: String,
    /// Virtual files (`assets/…`, `charts/…`).
    pub files: BTreeMap<String, Vec<u8>>,
    /// Fonts beyond the bundled ones (PC fonts the document uses).
    pub fonts: Vec<Font>,
    /// The layer of each chart and picture figure, in document order.
    pub figures: Vec<Layer>,
    /// How a long report is laid out in pieces (see [`crate::chunks`]);
    /// `None` lays it out whole.
    pub chunks: Option<crate::chunks::ChunkPlan>,
}

/// What to make from a [`Prepared`] document.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Job {
    /// The PDF.
    Pdf {
        /// Standards and timestamp.
        pdf: RenderOptions,
        /// PDF layers.
        layers: LayerOptions,
    },
    /// Preview pages as SVG.
    Preview {
        /// Most pages to draw (the page count covers every page).
        max_pages: usize,
    },
    /// Where each section and block lands.
    PageMap,
    /// The font faces the laid-out document draws text with.
    UsedFonts,
    /// One document of a group ([`crate::group`]), before the group is
    /// joined.
    Part {
        /// Standards and timestamp.
        pdf: RenderOptions,
        /// What it needs to know of the documents around it.
        around: crate::chunks::Around,
    },
    /// The group's PDF from those of its documents, which are the files of
    /// the [`Prepared`] document ([`crate::group::part_file`]).
    Join {
        /// The group's title.
        title: String,
        /// The documents, in order.
        parts: Vec<crate::group::JoinPart>,
        /// PDF layers.
        layers: LayerOptions,
    },
}

impl Job {
    /// Whether it writes a PDF: a job of its own that keeps nothing.
    #[must_use]
    pub fn is_export(&self) -> bool {
        matches!(
            self,
            Self::Pdf { .. } | Self::Part { .. } | Self::Join { .. }
        )
    }
}

/// The result of a [`Job`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobOutput {
    /// From [`Job::Pdf`].
    Pdf {
        /// The PDF file.
        pdf: Vec<u8>,
        /// Number of pages.
        pages: usize,
        /// Non-fatal notes from the layer pass.
        warnings: Vec<String>,
        /// Layers that received content.
        layers: BTreeSet<Layer>,
    },
    /// From [`Job::Preview`].
    Preview {
        /// One SVG document per page.
        pages: Vec<String>,
        /// Number of pages in the whole document.
        page_count: usize,
    },
    /// From [`Job::PageMap`].
    PageMap(PageMap),
    /// From [`Job::UsedFonts`]: positions in the world's font list, which
    /// is the bundled fonts ([`crate::fonts::bundled_fonts`]) followed by
    /// [`Prepared::fonts`].
    UsedFonts(Vec<usize>),
    /// From [`Job::Part`].
    Part {
        /// The PDF file, without layers and marks.
        pdf: Vec<u8>,
        /// What the others need to know of it.
        part: crate::group::PartInfo,
    },
}

/// Runs layout jobs somewhere.
pub trait Runner: Send + Sync {
    /// Runs `job` on `prepared` and returns within about `timeout`, with
    /// [`TypesetError::Timeout`] if it did not finish.
    ///
    /// # Errors
    /// [`TypesetError`] from the job, or a timeout.
    fn run(
        &self,
        prepared: Prepared,
        job: &Job,
        timeout: Duration,
    ) -> Result<JobOutput, TypesetError>;
}

/// Runs jobs on a thread of this process (see the module documentation).
#[derive(Debug, Clone, Copy, Default)]
pub struct LocalRunner;

impl Runner for LocalRunner {
    fn run(
        &self,
        prepared: Prepared,
        job: &Job,
        timeout: Duration,
    ) -> Result<JobOutput, TypesetError> {
        let cancel = Cancel::default();
        let worker_cancel = cancel.clone();
        let job = job.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("docugrid-typeset".into())
            .stack_size(STACK_SIZE)
            .spawn(move || {
                let _ = tx.send(run_job(prepared, &job, worker_cancel));
            })
            .map_err(|e| TypesetError::Compile(vec![e.to_string()]))?;
        match rx.recv_timeout(timeout) {
            Ok(result) => result,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                cancel.cancel();
                Err(TypesetError::Timeout(timeout))
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(TypesetError::Compile(vec![
                "typesetting stopped unexpectedly".into(),
            ])),
        }
    }
}

/// Stack for the thread that lays a document out (deeply nested content
/// recurses deeply).
pub const STACK_SIZE: usize = 64 * 1024 * 1024;

/// Runs `job` on `prepared` here, on the calling thread. Call it on a
/// thread with a [`STACK_SIZE`] stack.
///
/// # Errors
/// [`TypesetError`] from compiling, laying out or exporting.
pub fn run_job(
    mut prepared: Prepared,
    job: &Job,
    cancel: Cancel,
) -> Result<JobOutput, TypesetError> {
    if let Job::Join {
        title,
        parts,
        layers,
    } = job
    {
        return crate::group::join(prepared, title, parts, layers);
    }
    if let Some(plan) = prepared.chunks.take() {
        return crate::chunks::run(prepared, &plan, job, cancel);
    }
    let Prepared {
        markup,
        files,
        fonts,
        figures,
        chunks: _,
    } = prepared;
    let world = SandboxWorld::for_document(markup, files, fonts, cancel);
    match job {
        Job::Part { .. } | Job::Join { .. } => Err(TypesetError::Compile(vec![
            "a document of a group needs a layout plan".into(),
        ])),
        Job::Pdf { pdf, layers } => {
            let (pdf, pages, report) = crate::compile_and_export(&world, pdf, &figures, layers)?;
            Ok(JobOutput::Pdf {
                pdf,
                pages,
                warnings: report.warnings,
                layers: report.layers,
            })
        }
        Job::Preview { max_pages } => {
            let document = compile_document(&world)?;
            let options = typst_svg::SvgOptions::default();
            let pages = document
                .pages()
                .iter()
                .take(*max_pages)
                .map(|p| typst_svg::svg(p, &options))
                .collect::<Vec<_>>();
            Ok(JobOutput::Preview {
                pages,
                page_count: document.pages().len(),
            })
        }
        Job::PageMap => {
            let compiled = typst::compile::<PagedDocument>(&world);
            let layout_warnings = compiled
                .warnings
                .iter()
                .map(|w| w.message.to_string())
                .collect();
            let document = compiled.output.map_err(|e| compile_errors(&e))?;
            Ok(JobOutput::PageMap(PageMap {
                layout_warnings,
                ..crate::read_page_map(&document)
            }))
        }
        Job::UsedFonts => {
            let document = compile_document(&world)?;
            let mut seen = std::collections::HashSet::new();
            let mut used = Vec::new();
            for page in document.pages() {
                crate::fonts_in(&page.frame, &mut seen, &mut used);
            }
            let all = world.font_list();
            Ok(JobOutput::UsedFonts(
                used.iter()
                    .filter_map(|f| {
                        all.iter().position(|g| {
                            g.data().as_ptr() == f.data().as_ptr() && g.index() == f.index()
                        })
                    })
                    .collect(),
            ))
        }
    }
}

fn compile_document(world: &SandboxWorld) -> Result<PagedDocument, TypesetError> {
    typst::compile(world).output.map_err(|e| compile_errors(&e))
}

fn compile_errors(errs: &[typst::diag::SourceDiagnostic]) -> TypesetError {
    TypesetError::Compile(errs.iter().map(|e| e.message.to_string()).collect())
}
