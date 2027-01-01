//! What a command would do, without doing it (rule 6).
//!
//! There is one way for all commands, those to come too: the command itself
//! runs on a copy of the open file, the copy is compared with the file
//! (`told.rs`), and then it is thrown away. So a dry run refuses what the
//! command refuses, with the same words, and can't drift from what the
//! command does.
//!
//! What isn't in the open file is kept from the command too: the list of
//! recent reports and the sign-back studio are stood in for, a save stops
//! short of writing ([`Session::write_file`]), and the job that writes an
//! export is never started. The data engine loads its tables again after a
//! dry run that changed them.

use std::path::{Path, PathBuf};

use docugrid_ast::next_stamp;

use super::documents_ops::Follow;
use super::signback_ops::{studio_to_try, studio_told};
use super::told::{CalcStep, told, whole_file};
use super::typed_ops::TypedFigures;
use super::{OpenDoc, RecentFiles, Result, Session, Step, next_file_number};
use crate::host::{FileKind, Host};
use crate::ipc::{GroupExport, MailMerge, Request, Response};
use crate::util::file_name;

const NOTE: &str = "This was a dry run: nothing was changed or written. Send the same command \
     without dry_run to do it.";
const NOTHING: &str = "Nothing in the report would change.";

/// What a command that is tried out would write.
#[derive(Debug, Default)]
pub(super) struct Trying {
    /// The file it named, and whether there is one there now.
    file: Option<(PathBuf, bool)>,
}

impl Trying {
    pub(super) fn file(&mut self, path: &Path) {
        self.file = Some((path.to_owned(), path.exists()));
    }
}

/// What a command that writes a file writes.
struct Writes {
    what: String,
    /// One file for each row of this table, beside the one named.
    each_row_of: Option<String>,
}

impl Writes {
    /// What `request`, of the report called `title`, writes; `None` when it
    /// writes nothing.
    fn of(request: &Request, title: &str) -> Option<Self> {
        let export = |kind: &str, group: &Option<GroupExport>, merge: &Option<MailMerge>| {
            let of = match (group, merge) {
                (
                    Some(GroupExport {
                        name: Some(name), ..
                    }),
                    _,
                ) => {
                    format!("the documents of the group \"{name}\"")
                }
                (Some(_), _) => format!("the documents of the group of \"{title}\""),
                (None, Some(m)) if m.one_file => {
                    format!("\"{title}\", a copy for each row of {}", m.table)
                }
                (None, _) => format!("\"{title}\""),
            };
            Self {
                what: format!("Write {kind} of {of}"),
                each_row_of: merge
                    .as_ref()
                    .filter(|m| !m.one_file)
                    .map(|m| m.table.clone()),
            }
        };
        Some(match request {
            Request::Save | Request::SaveAs => Self {
                what: format!("Save the report \"{title}\""),
                each_row_of: None,
            },
            Request::ExportPdf { group, merge, .. } => export("a PDF", group, merge),
            Request::ExportDocx { group, merge, .. } => export("a Word copy", group, merge),
            Request::SignbackSave { .. } => Self {
                what: "Write the signed PDF".into(),
                each_row_of: None,
            },
            _ => return None,
        })
    }

    fn told(&self, trying: Trying) -> String {
        let Some((path, there)) = trying.file else {
            return format!("{}.", self.what);
        };
        let file = file_name(&path);
        match (&self.each_row_of, there) {
            (Some(table), _) => format!(
                "{} for each row of {table} that isn't empty: files beside {file}, named after it and the row.",
                self.what
            ),
            (None, true) => format!(
                "{} to {file}, in place of the file that is there.",
                self.what
            ),
            (None, false) => format!("{} to a new file, {file}.", self.what),
        }
    }
}

impl OpenDoc {
    /// A copy to try a command on. What belongs to the file on disk stays
    /// with the open file: its recovery copy and its keys.
    fn copy(&self) -> Result<Self> {
        let calc = self.calc.copy().map_err(|e| e.to_string())?;
        Ok(Self {
            number: next_file_number(),
            package: self.package.clone(),
            history: self.history.clone(),
            theme: self.theme.clone(),
            calc,
            charts: self.charts.clone(),
            queries: self.queries.clone(),
            trust: self.trust.clone(),
            assets: self.assets.clone(),
            path: self.path.clone(),
            master: None,
            changes: self.changes,
            stamp: self.stamp,
            draft: None,
            recovered: self.recovered,
            old_master: None,
            pasted: self.pasted.clone(),
            snapshots: self.snapshots.clone(),
            timeline: self.timeline.clone(),
            calc_clip: self.calc_clip.clone(),
            font_faces: self.font_faces.clone(),
            no_room_for: self.no_room_for.clone(),
            agent_log: self.agent_log.clone(),
            sql_history: self.sql_history.clone(),
            versions: self.versions.clone(),
            samples: self.samples.clone(),
            documents: self.documents.clone(),
            setting_rows: self.setting_rows.clone(),
        })
    }
}

/// Whether the command's work goes on in a job that only touches the studio,
/// which a dry run has a copy of.
fn job_in_studio(request: &Request) -> bool {
    matches!(
        request,
        Request::SignbackOpenPdf | Request::SignbackAddScan { .. } | Request::SignbackNextRound
    )
}

impl<H: Host> Session<H> {
    /// What `request` would do, in plain words, or why it would be refused;
    /// and the figures it would type by hand. Nothing changes, in the file or
    /// outside it.
    ///
    /// For the commands that agents may use. Some that are for people only
    /// write settings or files of the app's own.
    pub fn dry_run(&mut self, request: Request) -> (Response, Option<TypedFigures>) {
        let copy = match self.doc.copy() {
            Ok(copy) => copy,
            Err(message) => return (Response::error(message), None),
        };
        let number = copy.number;
        let calc = copy.calc.snapshot();
        let stamp = next_stamp();
        let taken_back = self.taken_back(&request);
        let back = match request {
            Request::Undo => Some(true),
            Request::Redo => Some(false),
            _ => None,
        };
        let writes = Writes::of(&request, &self.doc.document().title);
        let in_studio = job_in_studio(&request);
        let typed = self.typed_before(&request);

        let doc = std::mem::replace(&mut self.doc, copy);
        let trial = studio_to_try(&self.studio);
        let studio = std::mem::replace(&mut self.studio, trial);
        let recent = std::mem::replace(&mut self.recent, RecentFiles::new(None));
        let template = self.pending_template.clone();
        let locked = self.locked.take();
        let (sources, data) = (self.sources_version, self.data_revision);
        self.trying = Some(Trying::default());

        let response = match self.handle(request) {
            Step::Later(job) if in_studio => job(),
            Step::Later(_) => Response::Ok,
            Step::Reply(response) => response,
        };
        let refused = matches!(
            response,
            Response::Error { .. }
                | Response::Cancelled
                | Response::ExportBlocked { .. }
                | Response::TemplateProblems { .. }
                | Response::NeedsUnlock { .. }
        );
        let mut typed = typed.filter(|_| !refused);

        let trying = self.trying.take().unwrap_or_default();
        self.pending_template = template;
        self.locked = locked;
        self.recent = recent;
        let studio = std::mem::replace(&mut self.studio, studio);
        let answer = if refused {
            response
        } else {
            let mut would: Vec<String> = taken_back.into_iter().collect();
            if let Some(writes) = &writes {
                would.push(writes.told(trying));
            } else if self.doc.number == number {
                let calc = (self.doc.calc.snapshot() != calc).then(|| CalcStep {
                    label: self.doc.label_since(stamp),
                    shift: match self.doc.followed_since(stamp, back) {
                        Some(Follow::Shift(shift)) => Some(shift),
                        _ => None,
                    },
                });
                would.extend(told(&doc, &self.doc, calc));
            } else {
                would.extend(whole_file(&doc, &self.doc));
                // Nothing in the new file is the agent's typing.
                typed = None;
            }
            would.extend(studio_told(&self.studio, &studio));
            if !would.is_empty() {
                match response {
                    Response::Document { notes, .. } | Response::Pasted { notes, .. } => {
                        would.extend(notes);
                    }
                    Response::Image(picture) => would.extend(picture.note),
                    _ => {}
                }
            }
            if would.is_empty() {
                would.push(NOTHING.to_owned());
            }
            Response::DryRun { would, note: NOTE }
        };
        let typed = typed.and_then(|before| self.typed_since(&before));
        self.doc = doc;
        if self.sources_version != sources {
            self.stop_engine();
            self.sources_version += 1;
        }
        self.data_revision = data;
        (answer, typed)
    }

    /// The step that `undo` and its like would take back or make again.
    fn taken_back(&mut self, request: &Request) -> Option<String> {
        let doc = &mut self.doc;
        let (verb, label) = match request {
            Request::Undo => ("Take back", doc.next_label(true)),
            Request::Redo => ("Make again", doc.next_label(false)),
            Request::CalcUndo => ("Take back", doc.calc_label(true)),
            Request::CalcRedo => ("Make again", doc.calc_label(false)),
            _ => return None,
        };
        label.map(|label| format!("{verb} \"{label}\"."))
    }

    /// Asks where to write, and notes it in a dry run.
    pub(super) fn pick_save(&mut self, kind: FileKind, suggested: &str) -> Option<PathBuf> {
        let path = self.host.pick_save(kind, suggested)?;
        if let Some(trying) = &mut self.trying {
            trying.file(&path);
        }
        Some(path)
    }
}
