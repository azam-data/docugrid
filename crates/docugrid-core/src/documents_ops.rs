//! The documents of the open file (Phase MD): which there are, going from
//! one to another, and adding one.
//!
//! The file's data, charts and theme are shared; each document has its text,
//! with its comments, tracked changes and versions, and its own undo steps.
//! One document is open at a time ([`dgd_vault::Package::document`]) and
//! only that one is laid out. What changes the shared names (a table renamed
//! in Calc) changes them in every document.

use std::collections::BTreeMap;

use docugrid_ast::{Block, DEFAULT_HISTORY_LIMIT, Document, DocumentId, History};
use docugrid_calc::structref::{self, Rename};
use docugrid_typeset::Theme;

use super::{OpenDoc, Result, Session, blank_document, theme_ops::ThemeHistory};
use crate::calcdoc;
use crate::host::Host;
use crate::ipc::{DocumentView, GroupView, Response};

const NO_SUCH_DOCUMENT: &str = "That document is not in this file.";

/// The undo steps of a document that is not the open one (session only).
struct Elsewhere {
    history: History,
    theme_history: ThemeHistory,
    /// The theme when the document was left: its theme steps, which put back
    /// whole themes, hold only while nothing else changed it.
    theme: Theme,
}

/// What the session knows of the documents beside their text.
#[derive(Default)]
pub(super) struct Documents {
    elsewhere: BTreeMap<DocumentId, Elsewhere>,
    /// Documents, not the open one, whose text changed since the last save.
    edited: Vec<DocumentId>,
    /// Where the open document's steps stood when it was opened or saved.
    seen: (u64, usize),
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
    fn switch_to(&mut self, id: &DocumentId) -> Result<()> {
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
        rename: Rename<'_>,
        except: Option<&DocumentId>,
    ) -> bool {
        let mut changed = false;
        let mut follow = |block: &mut Block| {
            if let Some(renamed) = renamed_block(block, rename) {
                *block = renamed;
                changed = true;
            }
        };
        let open = self.package.open_id().clone();
        for (id, document) in self.package.documents_mut() {
            if Some(id) == except {
                continue;
            }
            let texts = document.saved_texts.iter_mut().flat_map(|t| &mut t.blocks);
            document
                .sections
                .iter_mut()
                .flat_map(|s| &mut s.blocks)
                .chain(texts)
                .for_each(&mut follow);
            if *id == open {
                self.history.edit_blocks(&mut follow);
            } else if let Some(steps) = self.documents.elsewhere.get_mut(id) {
                steps.history.edit_blocks(&mut follow);
            }
        }
        changed && except != Some(&open)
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
    pub(super) fn documents_answer(&self) -> Response {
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
        }
    }

    /// Opens another document of the file. That alone is no change to save.
    pub(super) fn switch_document(&mut self, id: &str) -> Result<Response> {
        let id = DocumentId::new(id).map_err(|_| NO_SUCH_DOCUMENT)?;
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
            .map_err(|e| e.to_string())?;
        doc.switch_to(&id)?;
        doc.document_replaced();
        doc.changes.mark();
        Ok(self.document_response())
    }
}
