//! The documents of the open file (Phase MD): which there are, going from
//! one to another, adding, arranging and deleting them.
//!
//! The file's data, charts and theme are shared; each document has its text,
//! with its comments, tracked changes and versions, and its own undo steps.
//! One document is open at a time ([`dgd_vault::Package::document`]) and
//! only that one is laid out. What changes the shared names (a table renamed
//! in Calc) changes them in every document.
//!
//! A deleted document is kept aside, with its undo steps and versions, until
//! the file is closed: [`Session::restore_deleted`] brings it back.

use std::collections::BTreeMap;

use dgd_vault::{Package, TakenDocuments, VaultError};
use docugrid_ast::{
    AstError, Block, DEFAULT_HISTORY_LIMIT, Document, DocumentId, DocumentList, History,
};
use docugrid_calc::moveref::{Axis, shift_refs};
use docugrid_calc::structref::{self, Rename};
use docugrid_typeset::Theme;

use super::{
    OpenDoc, Result, Session, blank_document, theme_ops::ThemeHistory, versions_ops::TakenVersions,
};
use crate::calcdoc::{self, document_blocks};
use crate::host::Host;
use crate::ipc::{DocumentView, GroupView, Response};

const NO_SUCH_DOCUMENT: &str = "That document is not in this file.";
/// Most deletes that can be taken back; the oldest are forgotten first.
const MAX_DELETED: usize = 20;

/// The undo steps of a document that is not the open one (session only).
struct Elsewhere {
    history: History,
    theme_history: ThemeHistory,
    /// The theme when the document was left: its theme steps, which put back
    /// whole themes, hold only while nothing else changed it.
    theme: Theme,
}

/// What one delete took away (session only).
struct Deleted {
    /// The document or group, as the panel called it.
    label: String,
    taken: TakenDocuments,
    steps: BTreeMap<DocumentId, Elsewhere>,
    versions: TakenVersions,
}

/// What the session knows of the documents beside their text.
#[derive(Default)]
pub(super) struct Documents {
    elsewhere: BTreeMap<DocumentId, Elsewhere>,
    /// Documents, not the open one, whose text changed since the last save.
    edited: Vec<DocumentId>,
    /// Where the open document's steps stood when it was opened or saved.
    seen: (u64, usize),
    /// The latest delete last.
    deleted: Vec<Deleted>,
}

impl Documents {
    /// Those of the report as it was before the user went back to a version:
    /// what was deleted from it can still be brought back.
    pub(super) fn before_going_back(&mut self) -> Self {
        Self {
            deleted: std::mem::take(&mut self.deleted),
            ..Self::default()
        }
    }

    pub(super) fn was_deleted(&self, id: &DocumentId) -> bool {
        self.deleted
            .iter()
            .any(|d| d.taken.documents.contains_key(id))
    }
}

/// Why the list of documents can't be changed so, in a sentence.
pub(super) fn refused(e: VaultError) -> String {
    let VaultError::Ast(AstError::Invalid { reason, .. } | AstError::Limit(reason)) = e else {
        return e.to_string();
    };
    let mut letters = reason.chars();
    let first = letters.next().map(|c| c.to_uppercase().to_string());
    format!("{}{}.", first.unwrap_or_default(), letters.as_str())
}

/// What a copy of the document called `name` is called: a name that none of
/// `taken` is.
fn copy_name(name: &str, taken: &[String]) -> String {
    let mut n = 1;
    loop {
        let end = match n {
            1 => " (copy)".to_owned(),
            n => format!(" (copy {n})"),
        };
        let room = DocumentList::MAX_NAME_CHARS - end.len();
        let start: String = name
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .take(room)
            .collect();
        let copy = format!("{}{end}", start.trim());
        let copy = copy.trim_start().to_owned();
        if !taken.contains(&copy) {
            return copy;
        }
        n += 1;
    }
}

fn standing(history: &History) -> (u64, usize) {
    (history.applied(), history.position())
}

impl OpenDoc {
    /// The document `id` as people know it: by its name, or its title.
    pub(super) fn document_label(&self, id: &DocumentId) -> String {
        let name = self.package.list().entry(id).and_then(|e| e.name.clone());
        name.or_else(|| self.package.document_of(id).map(|d| d.title.clone()))
            .unwrap_or_default()
    }

    /// The documents that aren't the open one.
    pub(super) fn other_documents(&self) -> impl Iterator<Item = (&DocumentId, &Document)> {
        self.package.documents().skip(1)
    }

    /// Those of them changed since the last save.
    pub(super) fn edited_elsewhere(&self) -> &[DocumentId] {
        &self.documents.edited
    }

    /// All documents are as the file has them.
    pub(super) fn documents_saved(&mut self) {
        self.documents.edited.clear();
        self.documents.seen = standing(&self.history);
    }

    /// The open document's text differs from the file's, whatever its undo
    /// steps say.
    pub(super) fn document_replaced(&mut self) {
        self.documents.seen = (u64::MAX, 0);
    }

    /// Makes `id` the open document. The one left keeps its undo steps.
    pub(super) fn switch_to(&mut self, id: &DocumentId) -> Result<()> {
        let left = self.package.open_id().clone();
        if *id == left {
            return Ok(());
        }
        if !self.package.switch_to(id) {
            return Err(NO_SUCH_DOCUMENT.into());
        }
        self.history.seal_step();
        let known = &mut self.documents;
        if known.seen != standing(&self.history) && !known.edited.contains(&left) {
            known.edited.push(left.clone());
        }
        let (mut history, mut theme_history) =
            (History::new(DEFAULT_HISTORY_LIMIT), ThemeHistory::default());
        if let Some(back) = known.elsewhere.remove(id) {
            if back.theme == self.theme {
                (history, theme_history) = (back.history, back.theme_history);
            } else if !back.theme_history.has_edits() {
                history = back.history;
            }
        }
        known.seen = standing(&history);
        let steps = Elsewhere {
            history: std::mem::replace(&mut self.history, history),
            theme_history: std::mem::replace(&mut self.theme_history, theme_history),
            theme: self.theme.clone(),
        };
        known.elsewhere.insert(left, steps);
        Ok(())
    }

    /// Carries a rename in Calc into every document but `except`, which has
    /// it as an undo step of its own; in their undo steps too, so that an
    /// older text comes back with the new name. True when the open
    /// document's text changed.
    pub(super) fn rename_in_documents(
        &mut self,
        rename: Follow<'_>,
        except: Option<&DocumentId>,
    ) -> bool {
        let mut changed = false;
        let mut follow = |block: &mut Block| {
            if let Some(renamed) = followed_block(block, rename) {
                *block = renamed;
                changed = true;
            }
        };
        let open = self.package.open_id().clone();
        for (id, document) in self.package.documents_mut() {
            if Some(id) == except {
                continue;
            }
            document_blocks(document).for_each(&mut follow);
            if *id == open {
                self.history.edit_blocks(&mut follow);
            } else if let Some(steps) = self.documents.elsewhere.get_mut(id) {
                steps.history.edit_blocks(&mut follow);
            }
        }
        for deleted in &mut self.documents.deleted {
            for document in deleted.taken.documents.values_mut() {
                document_blocks(document).for_each(&mut follow);
            }
            for steps in deleted.steps.values_mut() {
                steps.history.edit_blocks(&mut follow);
            }
        }
        changed && except != Some(&open)
    }
}

impl OpenDoc {
    /// Opens a document that was just added to the package.
    pub(super) fn show_new(&mut self, id: &DocumentId) -> Result<()> {
        self.switch_to(id)?;
        self.document_replaced();
        self.changes.mark();
        Ok(())
    }

    /// Deletes the documents `ids`, which `take` takes out of the package;
    /// the next one that stays is opened when the open one is among them.
    fn delete(
        &mut self,
        label: String,
        ids: &[DocumentId],
        take: impl FnOnce(&mut Package) -> std::result::Result<TakenDocuments, VaultError>,
    ) -> Result<()> {
        let all: Vec<DocumentId> = self
            .package
            .list()
            .entries()
            .map(|e| e.id.clone())
            .collect();
        let open = all.iter().position(|id| id == self.package.open_id());
        let (before, after) = all.split_at(open.unwrap_or_default());
        let stays = |id: &&DocumentId| !ids.contains(id);
        let next = after
            .iter()
            .find(stays)
            .or_else(|| before.iter().rev().find(stays))
            .ok_or("A file has at least one document. Add another before you delete this one.")?;
        self.switch_to(next)?;
        let taken = take(&mut self.package).map_err(refused)?;
        let versions = self.versions.take(&mut self.package, ids)?;
        let known = &mut self.documents;
        known.edited.retain(|id| !ids.contains(id));
        let (steps, kept) = std::mem::take(&mut known.elsewhere)
            .into_iter()
            .partition(|(id, _)| ids.contains(id));
        known.elsewhere = kept;
        known.deleted.push(Deleted {
            label,
            taken,
            steps,
            versions,
        });
        if known.deleted.len() > MAX_DELETED {
            let gone = known.deleted.remove(0);
            self.calc_history.unlink(&gone.taken.documents);
        }
        self.changes.mark();
        Ok(())
    }
}

/// What the documents follow when Calc changes: a rename, or rows or
/// columns inserted or deleted.
#[derive(Debug, Clone, Copy)]
pub(super) enum Follow<'a> {
    /// A table, sheet or named cell renamed.
    Rename(Rename<'a>),
    /// Rows or columns inserted or deleted.
    Shift(Shift<'a>),
}

/// Rows or columns of `sheet` inserted (`delta` > 0) or deleted at `at`
/// (1-based), which the A1 references in Data Pills, sparklines and
/// equations follow as Calc's formulas do (gap fix 1, 2026-12-30).
#[derive(Debug, Clone, Copy)]
pub(super) struct Shift<'a> {
    pub sheet: &'a str,
    pub axis: Axis,
    pub at: i32,
    pub delta: i32,
}

/// `block` as `follow` changes it; `None` when it is untouched.
pub(super) fn followed_block(block: &Block, follow: Follow<'_>) -> Option<Block> {
    match follow {
        Follow::Rename(rename) => renamed_block(block, rename),
        Follow::Shift(s) => {
            let mut reference = |r: &str| shift_refs(r, s.sheet, s.axis, s.at, s.delta);
            calcdoc::rename_block(block, &mut reference, &|_| None)
        }
    }
}

/// `block` with a renamed table, sheet or named cell as it is called now;
/// `None` when it doesn't use it.
pub(super) fn renamed_block(block: &Block, rename: Rename<'_>) -> Option<Block> {
    let mut reference = |r: &str| structref::rename_refs(r, rename);
    let table = |t: &str| match rename {
        Rename::Table { old, new } if t.eq_ignore_ascii_case(old) => Some(new.to_owned()),
        _ => None,
    };
    calcdoc::rename_block(block, &mut reference, &table)
}

impl<H: Host> Session<H> {
    pub(super) fn documents_answer(&mut self) -> Response {
        let state = self.state();
        let package = &self.doc.package;
        let groups = package.list().groups.iter().map(|group| GroupView {
            name: group.name.clone(),
            documents: group
                .documents
                .iter()
                .map(|entry| DocumentView {
                    id: entry.id.to_string(),
                    name: self.doc.document_label(&entry.id),
                    open: entry.id == *package.open_id(),
                })
                .collect(),
        });
        Response::Documents {
            groups: groups.collect(),
            deleted: self.doc.documents.deleted.last().map(|d| d.label.clone()),
            state,
        }
    }

    /// The document of the file with this id.
    fn known_document(&self, id: &str) -> Result<DocumentId> {
        let id = DocumentId::new(id).ok();
        let id = id.filter(|id| self.doc.package.document_of(id).is_some());
        Ok(id.ok_or(NO_SUCH_DOCUMENT)?)
    }

    /// Opens another document of the file. That alone is no change to save.
    pub(super) fn switch_document(&mut self, id: &str) -> Result<Response> {
        let id = self.known_document(id)?;
        self.doc.switch_to(&id)?;
        Ok(self.document_response())
    }

    /// Adds an empty document to `group` and opens it.
    pub(super) fn add_document(&mut self, title: &str, group: Option<&str>) -> Result<Response> {
        let mut document = blank_document(title.trim())?;
        // The shared views and formulas may read them.
        document.settings.clone_from(&self.doc.document().settings);
        let pages = &self.doc.theme.master_pages;
        for section in &mut document.sections {
            if !pages.contains_key(&section.master_page)
                && let Some(first) = pages.keys().next()
            {
                section.master_page.clone_from(first);
            }
        }
        let doc = &mut self.doc;
        let id = doc
            .package
            .add_document(document, None, group)
            .map_err(refused)?;
        doc.show_new(&id)?;
        Ok(self.document_response())
    }

    /// Adds a copy of a document, after it, and opens the copy. The versions
    /// stay the first one's.
    pub(super) fn duplicate_document(&mut self, id: &str) -> Result<Response> {
        let id = self.known_document(id)?;
        let doc = &mut self.doc;
        let labels: Vec<String> = doc
            .package
            .list()
            .entries()
            .map(|e| doc.document_label(&e.id))
            .collect();
        let name = copy_name(&doc.document_label(&id), &labels);
        let list = doc.package.list();
        let (group, at) = list.place(&id).ok_or(NO_SUCH_DOCUMENT)?;
        let group = list.groups[group].name.clone();
        let document = doc.package.document_of(&id).ok_or(NO_SUCH_DOCUMENT)?;
        let copy = doc
            .package
            .add_document(document.clone(), Some(name), Some(&group))
            .map_err(refused)?;
        doc.package
            .arrange(|list| list.move_to(&copy, &group, Some(at + 1)))
            .map_err(refused)?;
        doc.show_new(&copy)?;
        Ok(self.document_response())
    }

    /// Changes names, groups and places in the list.
    pub(super) fn arrange_documents(
        &mut self,
        change: impl FnOnce(&mut DocumentList) -> std::result::Result<(), AstError>,
    ) -> Result<Response> {
        self.doc.package.arrange(change).map_err(refused)?;
        self.doc.changes.mark();
        Ok(self.documents_answer())
    }

    /// Calls a document `name`, or by its title again.
    pub(super) fn rename_document(&mut self, id: &str, name: Option<&str>) -> Result<Response> {
        let id = self.known_document(id)?;
        let name = name.map(str::trim).filter(|n| !n.is_empty());
        // Its title typed as the name: it goes on following the title.
        let title = self.doc.package.document_of(&id).map(|d| d.title.as_str());
        let name = name.filter(|n| Some(*n) != title).map(str::to_owned);
        self.arrange_documents(|list| list.rename(&id, name))
    }

    pub(super) fn move_document(
        &mut self,
        id: &str,
        group: &str,
        at: Option<usize>,
    ) -> Result<Response> {
        let id = self.known_document(id)?;
        self.arrange_documents(|list| list.move_to(&id, group, at))
    }

    pub(super) fn delete_document(&mut self, id: &str) -> Result<Response> {
        let id = self.known_document(id)?;
        let label = self.doc.document_label(&id);
        let ids = [id];
        self.delete(label, &ids, |package| package.take_document(&ids[0]))
    }

    /// Deletes a group and the documents in it.
    pub(super) fn delete_group(&mut self, name: &str) -> Result<Response> {
        let mut groups = self.doc.package.list().groups.iter();
        let group = groups
            .find(|g| g.is_called(name))
            .ok_or_else(|| format!("There is no group named {}.", name.trim()))?;
        let label = group.name.clone();
        let ids: Vec<DocumentId> = group.documents.iter().map(|d| d.id.clone()).collect();
        self.delete(label, &ids, |package| package.take_group(name))
    }

    /// Answers with the open document when that is another one after it.
    fn delete(
        &mut self,
        label: String,
        ids: &[DocumentId],
        take: impl FnOnce(&mut Package) -> std::result::Result<TakenDocuments, VaultError>,
    ) -> Result<Response> {
        let open = self.doc.package.open_id().clone();
        self.doc.delete(label, ids, take)?;
        Ok(if *self.doc.package.open_id() == open {
            self.documents_answer()
        } else {
            self.document_response()
        })
    }

    /// Takes the last delete back.
    pub(super) fn restore_deleted(&mut self) -> Result<Response> {
        let doc = &mut self.doc;
        let last = doc.documents.deleted.last();
        let last = last.ok_or("Nothing was deleted since this report was opened.")?;
        doc.package.put_back(&last.taken).map_err(refused)?;
        if let Some(back) = doc.documents.deleted.pop() {
            // The file may have been saved without them since.
            doc.documents
                .edited
                .extend(back.taken.documents.into_keys());
            doc.documents.elsewhere.extend(back.steps);
            doc.versions
                .put_back(&mut doc.package, &doc.assets, back.versions)?;
        }
        doc.changes.mark();
        Ok(self.documents_answer())
    }
}

#[cfg(test)]
mod tests {
    use super::copy_name;

    #[test]
    fn a_copy_gets_a_name_of_its_own() {
        let taken = ["Memo (copy)".to_owned()];
        assert_eq!(copy_name("Report", &taken), "Report (copy)");
        assert_eq!(copy_name("Memo", &taken), "Memo (copy 2)");
        assert_eq!(copy_name("", &taken), "(copy)");
        assert_eq!(copy_name(&"x".repeat(200), &taken).chars().count(), 100);
    }
}
