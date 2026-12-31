//! The documents of the open file (Phase MD): which there are, going from
//! one to another, adding, arranging and deleting them.
//!
//! The file's data, charts and theme are shared; each document has its text,
//! with its comments, tracked changes and versions, and its own undo steps for
//! what is typed; those of what the file shares are in `timeline.rs`.
//! One document is open at a time ([`dgd_vault::Package::document`]) and
//! only that one is laid out. What changes the shared names (a table renamed
//! in Calc) changes them in every document.
//!
//! A deleted document is kept aside, with its undo steps and versions, until
//! the file is closed: [`Session::restore_deleted`] brings it back, as undoing
//! the delete does.

use std::collections::{BTreeMap, BTreeSet};

use dgd_vault::{Package, TakenDocuments, VaultError};
use docugrid_ast::{AstError, Block, Document, DocumentId, DocumentList, History};
use docugrid_calc::moveref::{Axis, shift_refs};
use docugrid_calc::structref::{self, Rename};

use super::timeline::{Copies, LostBlock, loses};
use super::{OpenDoc, Result, Session, blank_document, versions_ops::TakenVersions};
use crate::calcdoc::{self, document_blocks};
use crate::host::Host;
use crate::ipc::{DocumentView, GroupView, Response};

const NO_SUCH_DOCUMENT: &str = "That document is not in this file.";
/// Most deletes that can be taken back; the oldest are forgotten first.
const MAX_DELETED: usize = 20;

/// What one delete, or one document added and undone, took away (session
/// only).
#[derive(Clone)]
struct Deleted {
    /// The document or group, as the panel called it; `None` when undoing or
    /// redoing a step took it away, so that brings it back.
    label: Option<String>,
    taken: TakenDocuments,
    steps: BTreeMap<DocumentId, History>,
    versions: TakenVersions,
}

impl Deleted {
    fn ids(&self) -> BTreeSet<DocumentId> {
        self.taken.documents.keys().cloned().collect()
    }
}

/// What the session knows of the documents beside their text.
#[derive(Default, Clone)]
pub(super) struct Documents {
    /// The undo steps of those that are not the open one.
    elsewhere: BTreeMap<DocumentId, History>,
    /// Documents, not the open one, whose text changed since the last save.
    edited: Vec<DocumentId>,
    /// Where the open document's steps stood when it was opened or saved.
    seen: (u64, usize),
    /// Those kept aside, the latest last.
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

    /// The steps of a document that is not the open one.
    pub(super) fn known_history(&self, id: &DocumentId) -> Option<&History> {
        self.elsewhere.get(id)
    }

    pub(super) fn history_of(&mut self, id: &DocumentId) -> Option<&mut History> {
        self.elsewhere.get_mut(id)
    }

    /// The steps of all but the open one, also of those kept aside.
    pub(super) fn histories(&mut self) -> impl Iterator<Item = &mut History> {
        let aside = self.deleted.iter_mut().flat_map(|d| d.steps.values_mut());
        self.elsewhere.values_mut().chain(aside)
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

    /// The text of a document that is not the open one changed.
    pub(super) fn edited_aside(&mut self, id: &DocumentId) {
        if !self.documents.edited.contains(id) {
            self.documents.edited.push(id.clone());
        }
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
        let history = known.elsewhere.remove(id).unwrap_or_default();
        known.seen = standing(&history);
        let steps = std::mem::replace(&mut self.history, history);
        known.elsewhere.insert(left, steps);
        Ok(())
    }

    /// Carries a change in Calc into every document but `except`, which has
    /// it as an undo step of its own; in their undo steps too, so that an
    /// older text comes back with the new name. A block that is as one of
    /// `lost` is after deleted rows gets back what it was before them.
    /// Answers whether the open document's text changed, and the blocks that
    /// lost something.
    pub(super) fn rename_in_documents(
        &mut self,
        rename: Follow<'_>,
        except: Option<&DocumentId>,
        lost: &[LostBlock],
    ) -> (bool, Vec<LostBlock>) {
        let mut changed = false;
        let mut losing: Vec<LostBlock> = Vec::new();
        let mut follow = |block: &mut Block| {
            let back = lost.iter().find(|(now, _)| now == block);
            let next = match back {
                Some((_, was)) => Some(was.clone()),
                None => followed_block(block, rename),
            };
            if let Some(next) = next {
                let was = std::mem::replace(block, next);
                if loses(rename) && !losing.iter().any(|(_, b)| *b == was) {
                    losing.push((block.clone(), was));
                }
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
            } else if let Some(history) = self.documents.elsewhere.get_mut(id) {
                history.edit_blocks(&mut follow);
            }
        }
        for deleted in &mut self.documents.deleted {
            for document in deleted.taken.documents.values_mut() {
                document_blocks(document).for_each(&mut follow);
            }
            for history in deleted.steps.values_mut() {
                history.edit_blocks(&mut follow);
            }
        }
        (changed && except != Some(&open), losing)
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

    /// Takes the documents `ids` out of the file, by `take`, and keeps them
    /// aside; the next one that stays is opened when the open one is among
    /// them.
    fn set_aside(
        &mut self,
        label: Option<String>,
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
        Ok(())
    }

    /// Puts back the documents kept aside at `at`.
    fn bring_back(&mut self, at: usize) -> Result<()> {
        let taken = &self.documents.deleted[at].taken;
        self.package.put_back(taken).map_err(refused)?;
        let back = self.documents.deleted.remove(at);
        // The file may have been saved without them since.
        self.documents
            .edited
            .extend(back.taken.documents.into_keys());
        self.documents.elsewhere.extend(back.steps);
        self.versions
            .put_back(&mut self.package, &self.assets, back.versions)
    }

    /// Makes `list` the file's list of documents, as an undo step has it:
    /// what it lacks is kept aside, what it has more is brought back. The
    /// open document stays open, unless it goes. Answers with the list there
    /// was.
    pub(super) fn swap_list(&mut self, mut list: DocumentList) -> Result<DocumentList> {
        let now = self.package.list().clone();
        let wanted: BTreeSet<DocumentId> = list.entries().map(|e| e.id.clone()).collect();
        while let Some(at) = self
            .documents
            .deleted
            .iter()
            .rposition(|d| !d.ids().is_disjoint(&wanted))
        {
            self.bring_back(at)?;
        }
        if !wanted.contains(self.package.open_id()) {
            self.switch_to(&list.open)?;
        }
        list.open.clone_from(self.package.open_id());
        let have = self.package.list().entries().map(|e| e.id.clone());
        let gone: Vec<DocumentId> = have.filter(|id| !wanted.contains(id)).collect();
        for id in gone {
            self.set_aside(None, std::slice::from_ref(&id), |p| p.take_document(&id))?;
        }
        self.package
            .arrange(|l| {
                *l = list;
                Ok(())
            })
            .map_err(refused)?;
        Ok(now)
    }

    /// The last delete that can be taken back by `restore_deleted`: its place
    /// and what it was.
    fn last_deleted(&self) -> Option<(usize, String)> {
        let deleted = self.documents.deleted.iter().enumerate();
        deleted
            .rev()
            .find_map(|(at, d)| Some((at, d.label.clone()?)))
    }

    /// Forgets what was deleted too long ago, and what no undo step needs
    /// any more.
    pub(super) fn tidy_deleted(&mut self) {
        let timeline = &self.timeline;
        let mut labels = 0;
        let mut gone = BTreeSet::new();
        let mut kept = Vec::new();
        for one in std::mem::take(&mut self.documents.deleted)
            .into_iter()
            .rev()
        {
            labels += usize::from(one.label.is_some());
            let ids = one.ids();
            if (one.label.is_some() && labels <= MAX_DELETED) || timeline.needs(&ids) {
                kept.push(one);
            } else {
                gone.extend(ids);
            }
        }
        kept.reverse();
        self.documents.deleted = kept;
        if !gone.is_empty() {
            self.timeline.unlink(&gone);
        }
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
            deleted: self.doc.last_deleted().map(|(_, label)| label),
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
        let label = format!("Add document {}", document.title);
        self.file_step(&label, Copies::NoCalc, |s| {
            let doc = &mut s.doc;
            let id = doc
                .package
                .add_document(document, None, group)
                .map_err(refused)?;
            doc.show_new(&id)
        })?;
        Ok(self.document_response())
    }

    /// Adds a copy of a document, after it, and opens the copy. The versions
    /// stay the first one's.
    pub(super) fn duplicate_document(&mut self, id: &str) -> Result<Response> {
        let id = self.known_document(id)?;
        let doc = &self.doc;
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
        let document = document.clone();
        let label = format!("Copy document {}", doc.document_label(&id));
        self.file_step(&label, Copies::NoCalc, |s| {
            let doc = &mut s.doc;
            let copy = doc
                .package
                .add_document(document, Some(name), Some(&group))
                .map_err(refused)?;
            doc.package
                .arrange(|list| list.move_to(&copy, &group, Some(at + 1)))
                .map_err(refused)?;
            doc.show_new(&copy)
        })?;
        Ok(self.document_response())
    }

    /// Changes names, groups and places in the list, as one undo step.
    pub(super) fn arrange_documents(
        &mut self,
        label: &str,
        change: impl FnOnce(&mut DocumentList) -> std::result::Result<(), AstError>,
    ) -> Result<Response> {
        self.file_step(label, Copies::NoCalc, |s| {
            s.doc.package.arrange(change).map_err(refused)
        })?;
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
        self.arrange_documents("Rename document", |list| list.rename(&id, name))
    }

    pub(super) fn move_document(
        &mut self,
        id: &str,
        group: &str,
        at: Option<usize>,
    ) -> Result<Response> {
        let id = self.known_document(id)?;
        self.arrange_documents("Move document", |list| list.move_to(&id, group, at))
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
        self.file_step(&format!("Delete {label}"), Copies::NoCalc, |s| {
            s.doc.set_aside(Some(label.clone()), ids, take)
        })?;
        self.doc.changes.mark();
        Ok(if *self.doc.package.open_id() == open {
            self.documents_answer()
        } else {
            self.document_response()
        })
    }

    /// Takes the last delete back.
    pub(super) fn restore_deleted(&mut self) -> Result<Response> {
        let last = self.doc.last_deleted();
        let (at, label) = last.ok_or("Nothing was deleted since this report was opened.")?;
        self.file_step(&format!("Bring back {label}"), Copies::NoCalc, |s| {
            s.doc.bring_back(at)
        })?;
        self.doc.changes.mark();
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
