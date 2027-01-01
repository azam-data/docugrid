//! New reports from templates (part 6-6; the list and its previews, Phase
//! 12). [`crate::template`] reads, checks and fills them in; here they
//! become the open report.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use dgd_vault::Package;
use docugrid_ast::setting;
use docugrid_calc::CalcWorkbook;
use docugrid_media::Asset;
use docugrid_pipeline::TrustGate;
use docugrid_typeset::Theme;

use super::picture_ops::{before_and_now, told};
use super::timeline::Copies;
use super::{OpenDoc, Result, Session, Step, documents_ops};
use crate::host::{FileKind, Host};
use crate::ipc::{Response, TemplateFieldView, TemplateView};
use crate::template::{self, Built, FileData, Problem, ReportData, library};
use crate::util::file_name;

/// A template's report, as a document that isn't saved yet.
fn new_report(built: Built) -> Result<OpenDoc> {
    let data = built.report_data()?;
    let mut doc = OpenDoc::new()?;
    let mut document = built.document;
    document.sample_data = data.samples;
    doc.package = Package::new(document);
    doc.calc = data.calc;
    doc.charts = data.charts;
    doc.trust = TrustGate::for_document(&data.queries);
    doc.queries = data.queries;
    doc.add_pictures(built.assets)?;
    doc.theme = built.theme;
    doc.changes.mark();
    Ok(doc)
}

impl OpenDoc {
    fn add_pictures(&mut self, pictures: Vec<Asset>) -> Result<()> {
        for asset in pictures {
            self.package
                .add_asset(asset.format.ext(), asset.bytes.clone())
                .map_err(|e| e.to_string())?;
            self.assets.insert(asset);
        }
        Ok(())
    }
}

/// Each problem or warning, with where it is.
fn placed(problems: &[Problem]) -> Vec<String> {
    let line = |p: &Problem| format!("{}: {}", p.at, p.message);
    problems.iter().map(line).collect()
}

/// A template file that has been read: checked and fine, with its warnings,
/// or the answer that says what is wrong with it.
type Checked = std::result::Result<(Built, Vec<String>), Box<Response>>;

fn load(path: &Path) -> Checked {
    let file_name = file_name(path);
    match library::load(path) {
        Ok((report, Some(built))) => Ok((built, placed(&report.warnings))),
        Ok((report, None)) => Err(Box::new(Response::TemplateProblems {
            file_name,
            problems: placed(&report.errors),
        })),
        Err(e) => Err(Box::new(Response::error(format!("{file_name}: {e}")))),
    }
}

impl<H: Host> Session<H> {
    /// Starts a new, unsaved report from a checked and filled-in template
    /// (part 6-6), as File > New does for a blank one.
    ///
    /// # Errors
    /// A picture can't be added to the file, or the values filled in don't
    /// fit the template's tables and charts.
    pub fn start_from_template(&mut self, built: Built) -> Result<()> {
        self.doc = new_report(built)?;
        self.locked = None;
        self.stop_engine();
        Ok(())
    }

    /// Adds the document of a filled-in template to `group` of the open
    /// file, with its data and pages, and opens it: one undo step.
    fn add_from_template(&mut self, mut built: Built, group: &str) -> Result<()> {
        // The shared views and formulas may read those it hasn't.
        let its = &mut built.document.settings;
        for theirs in &self.doc.document().settings {
            if setting(its, &theirs.name).is_none() {
                its.push(theirs.clone());
            }
        }
        built.fit(&FileData {
            calc: &self.doc.calc,
            charts: &self.doc.charts,
            queries: &self.doc.queries,
        });
        let mut theme = self.doc.theme.clone();
        built.join_look(&mut theme);
        theme.validate().map_err(|e| e.to_string())?;

        let label = format!("Add {}", built.name);
        self.file_step(&label, Copies::Calc, |s| s.add_built(built, theme, group))
    }

    fn add_built(&mut self, built: Built, theme: Theme, group: &str) -> Result<()> {
        let doc = &mut self.doc;
        let mut made = ReportData {
            calc: std::mem::replace(&mut doc.calc, CalcWorkbook::new()),
            charts: doc.charts.clone(),
            queries: doc.queries.clone(),
            samples: Vec::new(),
        };
        let done = built.report_data_onto(&mut made).and_then(|()| {
            let mut document = built.document;
            document.sample_data = made.samples;
            let added = doc.package.add_document(document, None, Some(group));
            added.map_err(documents_ops::refused)
        });
        doc.calc = made.calc;
        // Calc read the new document's settings: its own come back with it.
        doc.setting_rows.misplaced();
        let id = done?;
        doc.charts = made.charts;
        doc.add_pictures(built.assets)?;
        doc.show_new(&id)?;
        doc.theme = theme;
        self.after_calc_change();
        self.set_queries(made.queries)
    }

    pub(super) fn templates(&self) -> Response {
        let listed = self.config.templates.as_deref().map(library::list);
        let views = listed.unwrap_or_default().into_iter();
        Response::Templates {
            templates: views
                .map(|t| TemplateView {
                    id: t.id,
                    name: t.name,
                    description: t.description,
                })
                .collect(),
        }
    }

    /// The file of a listed template.
    fn listed_template(&self, id: &str) -> Result<PathBuf> {
        let dir = self.config.templates.as_deref();
        dir.and_then(|dir| library::find(dir, id))
            .ok_or_else(|| "That template isn't in the list any more.".to_owned())
    }

    pub(super) fn template_preview(&mut self, id: &str) -> Result<Step> {
        let built = match load(&self.listed_template(id)?) {
            Ok((built, _)) => built,
            Err(answer) => return Ok(Step::Reply(*answer)),
        };
        let report = new_report(template::with_examples(built))?;
        // A snapshot is made of the open report: the template's takes its
        // place for a moment.
        let open = std::mem::replace(&mut self.doc, report);
        let input = self.snapshot(true, false);
        self.doc = open;
        Ok(self.preview_of(input, 1, &[]))
    }

    pub(super) fn template_open(&mut self, id: Option<&str>) -> Result<Response> {
        self.pending_template = None;
        let path = match id {
            Some(id) => self.listed_template(id)?,
            None => match self.host.pick_open(FileKind::Template) {
                Some(path) => path,
                None => return Ok(Response::Cancelled),
            },
        };
        let (built, warnings) = match load(&path) {
            Ok(checked) => checked,
            Err(answer) => return Ok(*answer),
        };
        let fields = built.fields.iter().map(|f| TemplateFieldView {
            name: f.name.clone(),
            label: f.label.clone(),
            example: f.example.clone(),
            required: f.required,
            multiline: f.multiline,
            max_chars: f.max_chars(),
        });
        let view = Response::TemplateFields {
            name: built.name.clone(),
            description: built.description.clone(),
            fields: fields.collect(),
            warnings,
        };
        self.pending_template = Some(built);
        Ok(view)
    }

    pub(super) fn template_create(
        &mut self,
        values: &BTreeMap<String, String>,
        add_to: Option<&str>,
    ) -> Result<Response> {
        let Some(mut built) = self.pending_template.clone() else {
            return Ok(Response::error("Pick a template first."));
        };
        if let Err(problems) = template::fill(&mut built, values) {
            return Ok(Response::TemplateProblems {
                file_name: built.name,
                problems: problems.into_iter().map(|p| p.message).collect(),
            });
        }
        let pictures: Vec<_> = built.assets.iter().map(before_and_now).collect();
        match add_to {
            Some(group) => self.add_from_template(built, group)?,
            None => self.start_from_template(built)?,
        }
        self.pending_template = None;
        Ok(self.document_with(told(&pictures).into_iter().collect()))
    }
}
