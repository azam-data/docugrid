//! A group of documents as one PDF (Phase MD).
//!
//! Each document is laid out by itself, one after another, with its own look
//! ([`Job::Part`]), so only one layout is ever held; then their PDFs are
//! joined into one ([`Job::Join`]), which gets the layers and the sign-back
//! marks: one file, with one mark on its pages and one hash.
//!
//! Page, heading, table, figure, equation and footnote numbers start again in
//! each document, or run on through the group: then a document goes on from
//! the numbers the one before ended with ([`Around`]). A document's own
//! contents list shows that document. The group can have pages of its own in
//! front, laid out like a document, whose contents list shows the documents
//! of the group and, when the numbers run on, their headings too.
//!
//! What a document needs to know may change when one after it is laid out (the
//! page count, the pages in the contents list). Those that it concerns are
//! laid out again, at most [`MAX_SWEEPS`] times.

use serde::{Deserialize, Serialize};

use crate::chunks::{Around, ChunkPlan, Counters, ElemKind, Listed, PieceInfo};
use crate::job::{Job, JobOutput, Prepared, Runner};
use crate::layers::LayerOptions;
use crate::{DocumentOptions, Input, RenderedDocument, TypesetError, merge};

/// Most times a document is laid out.
const MAX_SWEEPS: usize = 4;

/// A document of a group.
#[derive(Debug, Clone, Copy)]
pub struct Member<'a> {
    /// What the contents list and the bookmarks call it.
    pub title: &'a str,
    pub input: Input<'a>,
}

/// A group of documents to make one PDF of.
#[derive(Debug, Clone, Copy)]
pub struct Group<'a> {
    /// The PDF's title.
    pub title: &'a str,
    /// The group's own pages, before the documents: a cover, a contents
    /// list.
    pub front: Option<Input<'a>>,
    pub members: &'a [Member<'a>],
    /// The numbers run on from document to document.
    pub run_on: bool,
}

/// A heading of a laid-out document, for the group's contents list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartHeading {
    pub id: String,
    pub level: u8,
    pub text: String,
    /// Its number, and its page, as shown.
    pub num: Option<String>,
    pub shown: String,
    /// What a link to it is called.
    pub alt: String,
    /// Where it is: the page in the document, from 1, and tenths of a point
    /// from its left and top.
    pub page: usize,
    pub x: i32,
    pub y: i32,
}

/// What a laid-out document tells the group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartInfo {
    pub pages: usize,
    /// The number of its first page, as shown.
    pub first: String,
    /// The numbers it ends with.
    pub end: Counters,
    pub headings: Vec<PartHeading>,
}

/// A document as [`Job::Join`] gets it, beside its PDF.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JoinPart {
    /// Its bookmark; none for the group's own pages.
    pub title: Option<String>,
    /// Its headings that the group's contents list links to.
    pub headings: Vec<PartHeading>,
}

/// The name of the file with the PDF of the `n`th document of a [`Job::Join`].
#[must_use]
pub fn part_file(n: usize) -> String {
    format!("parts/{n}.pdf")
}

/// How the group's contents list names its `n`th document, and a heading in
/// it.
pub(crate) fn goal(n: usize, heading: Option<&str>) -> String {
    heading.map_or_else(|| format!("doc:{n}"), |id| format!("doc:{n}:{id}"))
}

pub(crate) fn part_info(plan: &ChunkPlan, infos: &[PieceInfo]) -> PartInfo {
    #[allow(clippy::cast_possible_truncation)]
    let tenths = |points: f64| (points * 10.0).round() as i32;
    let mut starts = Vec::with_capacity(infos.len());
    let mut pages = 0;
    for info in infos {
        starts.push(pages);
        pages += info.pages;
    }
    let heading = |e: &crate::chunks::Elem| {
        let ElemKind::Heading { level, text } = &e.kind else {
            return None;
        };
        let landed = infos.get(e.piece)?.landed.get(&e.id)?;
        Some(PartHeading {
            id: e.id.clone(),
            level: *level,
            text: text.clone(),
            num: landed.num.clone(),
            shown: landed.shown.clone(),
            alt: landed.alt(&e.kind),
            page: starts[e.piece] + landed.page,
            x: tenths(landed.x),
            y: tenths(landed.y),
        })
    };
    PartInfo {
        pages,
        first: infos.first().map(|i| i.first.clone()).unwrap_or_default(),
        end: infos.last().map(|i| i.carry.clone()).unwrap_or_default(),
        headings: plan.elems.iter().filter_map(heading).collect(),
    }
}

/// Joins the PDFs of the documents, which are the files of `prepared`.
pub(crate) fn join(
    mut prepared: Prepared,
    title: &str,
    parts: &[JoinPart],
    layers: &LayerOptions,
) -> Result<JobOutput, TypesetError> {
    let mut pdfs = Vec::with_capacity(parts.len());
    for n in 0..parts.len() {
        let pdf = prepared.files.remove(&part_file(n));
        pdfs.push(pdf.ok_or_else(|| {
            TypesetError::Export(vec!["a document of the group is missing".into()])
        })?);
    }
    let document = merge::join_group(pdfs, title, parts)?;
    let pages = document.get_pages().len();
    let (pdf, report) = crate::finish(document, &prepared.figures, layers)?;
    Ok(JobOutput::Pdf {
        pdf,
        pages,
        warnings: report.warnings,
        layers: report.layers,
    })
}

/// A document laid out, and what was known when it was.
struct Part {
    pdf: Vec<u8>,
    info: PartInfo,
    figures: Vec<crate::Layer>,
    around: Around,
    /// It shows the page count; it goes by left and right pages.
    needs: (bool, bool),
}

/// The group being laid out: its own pages first, if it has any.
struct Layout<'a> {
    group: &'a Group<'a>,
    parts: Vec<Option<Part>>,
    warnings: Vec<String>,
}

impl<'a> Layout<'a> {
    /// How many of the parts are the group's own pages.
    fn own(&self) -> usize {
        usize::from(self.group.front.is_some())
    }

    fn input(&self, n: usize) -> Input<'a> {
        match self.group.front {
            Some(front) if n == 0 => front,
            _ => self.group.members[n - self.own()].input,
        }
    }

    fn info(&self, n: usize) -> Option<&PartInfo> {
        self.parts[n].as_ref().map(|p| &p.info)
    }

    fn pages_before(&self, n: usize) -> usize {
        (0..n).filter_map(|n| self.info(n)).map(|i| i.pages).sum()
    }

    /// What part `n` needs to know, as far as that is known.
    fn around(&self, n: usize, (total, facing): (bool, bool)) -> Around {
        let run_on = self.group.run_on;
        let end_of = |n: Option<usize>| n.and_then(|n| self.info(n)).map(|i| i.end.clone());
        let last = end_of(self.parts.len().checked_sub(1));
        Around {
            start: end_of(n.checked_sub(1))
                .filter(|_| run_on)
                .unwrap_or_default(),
            odd_before: facing && self.pages_before(n) % 2 == 1,
            total: (total && run_on).then(|| last.unwrap_or_default().page),
            listed: if n < self.own() {
                self.contents()
            } else {
                Vec::new()
            },
        }
    }

    /// The group's contents: its documents, and under each its headings when
    /// the numbers run on. Else the numbers on the pages say nothing about
    /// where a document is, and the pages of the PDF are given.
    fn contents(&self) -> Vec<Listed> {
        let mut out = Vec::new();
        for (n, member) in self.group.members.iter().enumerate() {
            let place = n + self.own();
            let info = self.info(place);
            out.push(Listed {
                id: goal(n, None),
                level: 1,
                text: member.title.to_owned(),
                num: None,
                page: match info {
                    Some(info) if self.group.run_on => info.first.clone(),
                    _ => (self.pages_before(place) + 1).to_string(),
                },
            });
            if !self.group.run_on {
                continue;
            }
            for (id, level, text) in crate::compile::headings(member.input) {
                let landed = info.and_then(|i| i.headings.iter().find(|h| h.id == id));
                out.push(Listed {
                    id: goal(n, Some(&id)),
                    level: level + 1,
                    text,
                    num: landed.and_then(|h| h.num.clone()),
                    page: landed.map_or_else(|| "0".to_owned(), |h| h.shown.clone()),
                });
            }
        }
        out
    }

    /// Lays part `n` out, unless it was with the same things known.
    fn lay_out(
        &mut self,
        n: usize,
        runner: &dyn Runner,
        options: &DocumentOptions,
    ) -> Result<bool, TypesetError> {
        if let Some(part) = &self.parts[n]
            && self.around(n, part.needs) == part.around
        {
            return Ok(false);
        }
        let (prepared, notes) = crate::prepare_part(self.input(n))?;
        for note in notes {
            if !self.warnings.contains(&note) {
                self.warnings.push(note);
            }
        }
        let needs = crate::chunks::needs(&prepared);
        let around = self.around(n, needs);
        let figures = prepared.figures.clone();
        let job = Job::Part {
            pdf: options.pdf.clone(),
            around: around.clone(),
        };
        let JobOutput::Part { pdf, part: info } = runner.run(prepared, &job, options.timeout)?
        else {
            return Err(crate::unexpected());
        };
        self.parts[n] = Some(Part {
            pdf,
            info,
            figures,
            around,
            needs,
        });
        Ok(true)
    }
}

/// Makes one PDF of the documents of `group`, laid out by `runner`, each
/// within the time limit of `options`.
///
/// # Errors
/// As [`crate::render_document`].
pub fn render_group_with(
    runner: &dyn Runner,
    group: &Group<'_>,
    options: &DocumentOptions,
) -> Result<RenderedDocument, TypesetError> {
    if group.members.is_empty() {
        return Err(TypesetError::InvalidOption("the group has no documents"));
    }
    let count = group.members.len() + usize::from(group.front.is_some());
    let mut layout = Layout {
        group,
        parts: (0..count).map(|_| None).collect(),
        warnings: Vec::new(),
    };
    for _ in 0..MAX_SWEEPS {
        let mut changed = false;
        for n in 0..count {
            changed |= layout.lay_out(n, runner, options)?;
        }
        if !changed {
            break;
        }
    }

    let own = layout.own();
    let mut warnings = layout.warnings;
    let mut files = std::collections::BTreeMap::new();
    let mut figures = Vec::new();
    let mut parts = Vec::with_capacity(count);
    for (n, part) in layout.parts.into_iter().flatten().enumerate() {
        files.insert(part_file(n), part.pdf);
        figures.extend(part.figures);
        let title = n
            .checked_sub(own)
            .map(|n| group.members[n].title.to_owned());
        let linked = group.run_on && own > 0;
        parts.push(JoinPart {
            title,
            headings: if linked {
                part.info.headings
            } else {
                Vec::new()
            },
        });
    }
    let prepared = Prepared {
        markup: String::new(),
        files,
        fonts: Vec::new(),
        figures,
        chunks: None,
    };
    let job = Job::Join {
        title: group.title.to_owned(),
        parts,
        layers: options.layers.clone(),
    };
    let JobOutput::Pdf {
        pdf,
        pages,
        warnings: more,
        layers,
    } = runner.run(prepared, &job, options.timeout)?
    else {
        return Err(crate::unexpected());
    };
    warnings.extend(more);
    Ok(RenderedDocument {
        pdf,
        pages,
        warnings,
        layers,
    })
}
