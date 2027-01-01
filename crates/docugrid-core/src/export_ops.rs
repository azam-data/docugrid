//! PDF and Word export, of the open document, of a group of documents in one
//! file (Phase MD), or of a mail merge ([`super::merge_ops`]).
//!
//! All that can stop an export is checked before the user is asked where to
//! save. The file is made outside the session, from a copy of what it needs
//! ([`RenderInput`]). For a group each document is copied with its own
//! numbers, settings and look; they are laid out one after another, so that
//! only one layout is ever in memory (`docugrid_typeset::group`).

use std::collections::BTreeSet;
use std::sync::Arc;

use dgd_vault::write_atomic;
use docugrid_ast::{
    BlockContent, BlockId, ContentsList, Document, DocumentDetails, DocumentId, Section,
};
use docugrid_charts::ChartSet;
use docugrid_docx::{DocxError, DocxOutput};
use docugrid_media::{AssetStore, ExportPreset};
use docugrid_typeset::theme::{Theme, names};
use docugrid_typeset::{
    CompileError, Conformance, DocumentOptions, Group, LayerOptions, Member, RenderOptions,
    RenderedDocument, Runner, TypesetError,
};

use super::merge_ops::save_each;
use super::{RenderInput, Result, Session, Step, safe_file_stem, typeset_layers, typeset_message};
use crate::data::ResolvedData;
use crate::host::{FileKind, Host};
use crate::ipc::{GroupExport, GroupNumbers, MailMerge, PdfLayer, Preset, Response};
use crate::util::{file_name, pdf_date_now, scrub_paths};

/// How the user wants a PDF.
pub(super) struct PdfLook {
    pub(super) preset: Preset,
    pub(super) layers: bool,
    pub(super) hidden: Vec<PdfLayer>,
    pub(super) signback_marks: bool,
}

impl PdfLook {
    pub(super) fn preset(&self) -> ExportPreset {
        match self.preset {
            Preset::Print => ExportPreset::Print,
            Preset::Digital => ExportPreset::Digital,
            Preset::PrintShop => ExportPreset::PrintShop,
        }
    }

    pub(super) fn options(&self, timeout: std::time::Duration) -> DocumentOptions {
        DocumentOptions {
            pdf: RenderOptions {
                conformance: Conformance::PdfA2aAndUa1,
                created: pdf_date_now(),
            },
            timeout,
            layers: LayerOptions {
                enabled: self.layers,
                hidden: typeset_layers(&self.hidden),
                // Marks at the corners of the paper have no place in a
                // printed book.
                signback_marks: self.signback_marks && self.preset() != ExportPreset::PrintShop,
            },
        }
    }
}

/// What the file is made for: Word has no rule for the order of headings.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    Pdf,
    Word,
}

/// What an export is of.
#[derive(Clone, Copy)]
pub(super) enum ExportOf<'a> {
    Open,
    Group(&'a GroupExport),
    Merge(&'a MailMerge),
}

impl<'a> ExportOf<'a> {
    /// What a request with these asks for.
    pub(super) fn asked(
        group: Option<&'a GroupExport>,
        merge: Option<&'a MailMerge>,
    ) -> Result<Self> {
        match (group, merge) {
            (None, None) => Ok(Self::Open),
            (Some(group), None) => Ok(Self::Group(group)),
            (None, Some(merge)) => Ok(Self::Merge(merge)),
            (Some(_), Some(_)) => {
                Err("A mail merge is of the open document, not of a group.".into())
            }
        }
    }

    /// Each row of a mail merge gets a file of its own.
    fn a_file_each(self) -> bool {
        matches!(self, Self::Merge(merge) if !merge.one_file)
    }
}

/// All that a file is made from.
pub(super) struct Bundle {
    pub(super) title: String,
    /// The group's own pages.
    pub(super) front: Option<RenderInput>,
    /// The documents, with what the group's contents list calls them. One
    /// document by itself is a bundle without a group. For a mail merge, the
    /// copies.
    pub(super) members: Vec<(String, RenderInput)>,
    /// Whether the numbers run on; `None` for a document by itself.
    pub(super) group: Option<GroupNumbers>,
    /// What to tell the user beside the file's own warnings.
    pub(super) notes: Vec<String>,
}

impl Bundle {
    /// A document by itself.
    pub(super) fn alone(input: RenderInput) -> Self {
        Self {
            title: input.document.title.clone(),
            front: None,
            members: vec![(String::new(), input)],
            group: None,
            notes: Vec::new(),
        }
    }

    /// Has `one` make the file of a document by itself, `many` of a group.
    fn make<T>(
        &self,
        preset: ExportPreset,
        one: impl FnOnce(docugrid_typeset::Input<'_>) -> T,
        many: impl FnOnce(&Group<'_>) -> T,
    ) -> T {
        if let (None, [(_, input)]) = (self.group, &self.members[..]) {
            return one(input.input(preset));
        }
        let members: Vec<Member<'_>> = self
            .members
            .iter()
            .map(|(title, input)| Member {
                title,
                input: input.input(preset),
            })
            .collect();
        many(&Group {
            title: &self.title,
            front: self.front.as_ref().map(|f| f.input(preset)),
            members: &members,
            run_on: self.group == Some(GroupNumbers::RunOn),
        })
    }

    /// The PDF of the document or the group.
    pub(super) fn pdf(
        &self,
        runner: &dyn Runner,
        preset: ExportPreset,
        options: &DocumentOptions,
    ) -> std::result::Result<RenderedDocument, TypesetError> {
        self.make(
            preset,
            |input| docugrid_typeset::render_document_with(runner, input, options),
            |group| docugrid_typeset::render_group_with(runner, group, options),
        )
    }

    /// The Word file of the document or the group.
    fn word(&self) -> std::result::Result<DocxOutput, DocxError> {
        self.make(
            ExportPreset::Print,
            docugrid_docx::export,
            docugrid_docx::export_group,
        )
    }
}

/// What stops an export, or an answer to give instead of one.
pub(super) enum Stopped {
    Problems(Vec<String>),
    Failed(String),
}

impl From<String> for Stopped {
    fn from(message: String) -> Self {
        Self::Failed(message)
    }
}

/// `warnings` and then `notes`, each once.
pub(super) fn all_notes(warnings: Vec<String>, notes: Vec<String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let all = warnings.into_iter().chain(notes);
    all.filter(|w| seen.insert(w.clone())).collect()
}

impl<H: Host> Session<H> {
    pub(super) fn export_pdf(
        &mut self,
        look: &PdfLook,
        changes: bool,
        source: ExportOf<'_>,
    ) -> Result<Step> {
        let bundle = match self.bundle(Target::Pdf, changes, source) {
            Ok(bundle) => bundle,
            Err(stopped) => return stopped.answer(),
        };
        let suggested = format!("{}.pdf", safe_file_stem(&bundle.title));
        let Some(path) = self.pick_save(FileKind::Pdf, &suggested) else {
            return Ok(Step::Reply(Response::Cancelled));
        };
        let preset = look.preset();
        let options = look.options(self.config.export_timeout);
        let runner = Arc::clone(&self.runner);
        let a_file_each = source.a_file_each();
        Ok(Step::Later(Box::new(move || {
            if a_file_each {
                return save_each(bundle, &path, |copy| {
                    let made = copy.pdf(&*runner, preset, &options);
                    let made = made.map_err(|e| typeset_message(&e))?;
                    Ok((made.pdf, made.warnings))
                });
            }
            match bundle.pdf(&*runner, preset, &options) {
                Ok(out) => match write_atomic(&path, &out.pdf) {
                    Ok(()) => Response::Exported {
                        file_name: file_name(&path),
                        pages: out.pages,
                        warnings: all_notes(out.warnings, bundle.notes),
                    },
                    Err(e) => Response::error(scrub_paths(
                        &format!("could not write the PDF: {e}"),
                        [path.as_path()],
                    )),
                },
                Err(e) => Response::error(typeset_message(&e)),
            }
        })))
    }

    pub(super) fn export_docx(&mut self, changes: bool, source: ExportOf<'_>) -> Result<Step> {
        let bundle = match self.bundle(Target::Word, changes, source) {
            Ok(bundle) => bundle,
            Err(stopped) => return stopped.answer(),
        };
        let suggested = format!("{}.docx", safe_file_stem(&bundle.title));
        let Some(path) = self.pick_save(FileKind::Docx, &suggested) else {
            return Ok(Step::Reply(Response::Cancelled));
        };
        let a_file_each = source.a_file_each();
        Ok(Step::Later(Box::new(move || {
            if a_file_each {
                return save_each(bundle, &path, |copy| match copy.word() {
                    Ok(made) => Ok((made.bytes, made.warnings)),
                    Err(DocxError::Broken(list)) => Err(list.join("; ")),
                    Err(e) => Err(e.to_string()),
                });
            }
            match bundle.word() {
                Ok(out) => match write_atomic(&path, &out.bytes) {
                    Ok(()) => Response::ExportedDocx {
                        file_name: file_name(&path),
                        warnings: all_notes(out.warnings, bundle.notes),
                    },
                    Err(e) => Response::error(scrub_paths(
                        &format!("could not write the Word file: {e}"),
                        [path.as_path()],
                    )),
                },
                Err(DocxError::Broken(list)) => Response::ExportBlocked { problems: list },
                Err(e) => Response::error(e.to_string()),
            }
        })))
    }

    /// Copies and checks all that the export needs.
    pub(super) fn bundle(
        &mut self,
        target: Target,
        changes: bool,
        source: ExportOf<'_>,
    ) -> std::result::Result<Bundle, Stopped> {
        let mut bundle = match source {
            ExportOf::Group(group) => self.group_bundle(target, changes, group)?,
            ExportOf::Merge(merge) => self.merge_bundle(target, changes, merge)?,
            ExportOf::Open => {
                self.settle_settings();
                let problems = self.doc.setting_rows.problems().to_vec();
                let (input, note) = self
                    .checked(target, changes, problems)
                    .map_err(Stopped::Problems)?;
                Bundle {
                    notes: note.into_iter().collect(),
                    ..Bundle::alone(input)
                }
            }
        };
        bundle.notes.extend(self.samples_note());
        Ok(bundle)
    }

    /// The documents of a group, each with its own numbers.
    fn group_bundle(
        &mut self,
        target: Target,
        changes: bool,
        group: &GroupExport,
    ) -> std::result::Result<Bundle, Stopped> {
        let open = self.doc.package.open_id().clone();
        let mut groups = self.doc.package.list().groups.iter();
        let found = match &group.name {
            Some(name) => groups.find(|g| g.is_called(name)),
            None => groups.find(|g| g.documents.iter().any(|d| d.id == open)),
        };
        let found = found.ok_or_else(|| "That group is not in this file.".to_owned())?;
        let title = group.title.as_deref().map(str::trim);
        let title = title.filter(|t| !t.is_empty()).unwrap_or(&found.name);
        let title = title.to_owned();
        let ids: Vec<DocumentId> = found.documents.iter().map(|d| d.id.clone()).collect();
        if ids.is_empty() {
            return Err(format!("There are no documents in {}.", found.name).into());
        }

        let mut members: Vec<(String, RenderInput)> = Vec::with_capacity(ids.len());
        let mut notes = Vec::new();
        let mut problems = Vec::new();
        for id in &ids {
            let label = self.doc.document_label(id);
            let missing = self.work_out(id, false);
            self.doc.package.switch_to(id);
            let checked = self.checked(target, changes, missing);
            self.doc.package.switch_to(&open);
            match checked {
                Ok((mut input, note)) => {
                    notes.extend(note.map(|n| format!("{label}: {n}")));
                    if let Some((_, first)) = members.first() {
                        input.assets = Arc::clone(&first.assets);
                    }
                    members.push((label, input));
                }
                Err(list) => problems.extend(list.into_iter().map(|p| format!("{label}: {p}"))),
            }
        }
        // The open document's numbers go back in place.
        self.doc.setting_rows.recheck();
        self.settle_settings();
        if !problems.is_empty() {
            return Err(Stopped::Problems(problems));
        }

        let details = common_details(members.iter().map(|(_, i)| &i.document.details));
        for (_, input) in &mut members {
            input.document.details = details.clone();
            if group.numbers == GroupNumbers::RunOn {
                for page in input.theme.master_pages.values_mut() {
                    page.restart_numbering = false;
                }
            }
        }
        let assets = Arc::clone(&members[0].1.assets);
        Ok(Bundle {
            front: self.front(&title, group, details, assets)?,
            title,
            members,
            group: Some(group.numbers),
            notes,
        })
    }

    /// The group's own pages: its cover, its contents list or both, in the
    /// look of the file.
    fn front(
        &mut self,
        title: &str,
        group: &GroupExport,
        details: DocumentDetails,
        assets: Arc<AssetStore>,
    ) -> Result<Option<RenderInput>> {
        if !group.cover && !group.contents {
            return Ok(None);
        }
        let mut document =
            front_document(title, group.cover, group.contents).map_err(|e| e.to_string())?;
        document.details = details;
        let mut theme = self.doc.theme.clone();
        set_front_pages(&mut theme);
        let input = RenderInput {
            fonts: self.fonts_of(self.doc.wanted_families(&document)),
            data: ResolvedData::from_workbook(&document, &mut self.doc.calc, &self.doc.queries),
            charts: ChartSet::default(),
            assets,
            document,
            theme,
        };
        Ok(Some(input))
    }

    /// A copy of the open document to export, and what to say about its
    /// tracked changes; or what stops the export, with the `problems` known
    /// already.
    pub(super) fn checked(
        &mut self,
        target: Target,
        changes: bool,
        problems: Vec<String>,
    ) -> std::result::Result<(RenderInput, Option<String>), Vec<String>> {
        // A table or chart may show the numbers of other settings.
        if !problems.is_empty() {
            return Err(problems);
        }
        // Headings out of order would stop the PDF/UA check with Typst's
        // own words; say it in plain words first.
        let headings = |input: &RenderInput| match target {
            Target::Pdf => input.document.heading_order_problems(),
            Target::Word => Vec::new(),
        };
        let input = self.snapshot(false, false);
        let wrong = headings(&input);
        if !wrong.is_empty() {
            return Err(wrong);
        }
        docugrid_typeset::compile(input.input(ExportPreset::Digital)).map_err(|e| match e {
            CompileError::BrokenReferences(list) => list,
            other => vec![other.to_string()],
        })?;
        if !self.doc.document().has_changes() {
            return Ok((input, None));
        }
        if !changes {
            let note = "it shows the text with all tracked changes made; they are still marked in the report";
            return Ok((input, Some(note.to_owned())));
        }
        // All is there that the final text needs; what was taken out may
        // show something that is gone.
        let input = self.snapshot(true, true);
        let wrong = headings(&input);
        if !wrong.is_empty() {
            let shown = wrong.into_iter();
            return Err(shown
                .map(|p| format!("with the tracked changes shown: {p}"))
                .collect());
        }
        let note = "it shows the report's tracked changes and who made them";
        Ok((input, (target == Target::Pdf).then(|| note.to_owned())))
    }
}

impl Stopped {
    pub(super) fn answer(self) -> Result<Step> {
        match self {
            Self::Problems(problems) => Ok(Step::Reply(Response::ExportBlocked { problems })),
            Self::Failed(message) => Err(message),
        }
    }
}

/// The author that all the documents have; the rest of a document's details
/// says nothing about the group.
fn common_details<'a>(mut details: impl Iterator<Item = &'a DocumentDetails>) -> DocumentDetails {
    let author = details.next().map(|d| d.author.clone()).unwrap_or_default();
    let same = details.all(|d| d.author == author);
    DocumentDetails {
        author: if same { author } else { String::new() },
        ..DocumentDetails::default()
    }
}

const COVER_PAGE: &str = "group-cover";
const CONTENTS_PAGE: &str = "group-contents";

/// The group's own pages as a document.
fn front_document(
    title: &str,
    cover: bool,
    contents: bool,
) -> std::result::Result<Document, docugrid_ast::AstError> {
    let mut document = Document::new(title)?;
    let mut page: Section = document.sections.remove(0);
    if cover {
        page.master_page = COVER_PAGE.to_owned();
        document.sections.push(page.clone());
        page = Document::new(title)?.sections.remove(0);
    }
    if contents {
        page.master_page = CONTENTS_PAGE.to_owned();
        page.blocks.push(super::plain_block(
            BlockId::generate()?,
            BlockContent::Contents {
                list: ContentsList::Headings,
                title: None,
                levels: None,
            },
        ));
        document.sections.push(page);
    }
    Ok(document)
}

/// Gives `theme` the Master Pages of the group's own pages: its cover and the
/// pages of its contents lists, or DocuGrid's where it has none.
fn set_front_pages(theme: &mut Theme) {
    let usual = Theme::default();
    let page = |name: &str| {
        let pages = [&theme.master_pages, &usual.master_pages];
        let mut page = pages.into_iter().find_map(|p| p.get(name)).cloned()?;
        // The group's list is in the text.
        page.generated.clear();
        page.restart_numbering = false;
        page.show_document_title = name == names::COVER;
        Some(page)
    };
    let own = [
        (COVER_PAGE, page(names::COVER)),
        (CONTENTS_PAGE, page(names::FRONT_MATTER)),
    ];
    for (name, page) in own {
        if let Some(page) = page {
            theme.master_pages.insert(name.to_owned(), page);
        }
    }
}
