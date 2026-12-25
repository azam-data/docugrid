//! Saved texts (Phase 11): standard paragraphs kept with the report under a
//! name, to put in again. They are kept and dropped by edits
//! (`save_text`, `remove_saved_text`), so undo works; this lists them and
//! puts one in for an agent (the UI puts them in through its editor).

use docugrid_ast::{BlockId, Command, Transaction};

use super::{Result, Session};
use crate::host::Host;
use crate::ipc::Response;

impl<H: Host> Session<H> {
    pub(super) fn saved_texts(&self) -> Response {
        Response::SavedTexts {
            texts: self.doc.document().saved_texts.clone(),
        }
    }

    /// Puts a copy of the text called `name` in after block `after`, or at
    /// the end of the report, as one undo step.
    pub(super) fn insert_saved_text(
        &mut self,
        name: &str,
        after: Option<&str>,
    ) -> Result<Response> {
        let doc = self.doc.document();
        let text = doc
            .saved_text(name)
            .ok_or_else(|| format!("There is no saved text called {name}."))?;
        let (section, at) = match after {
            Some(id) => {
                let id = BlockId::new(id).map_err(|e| e.to_string())?;
                let (section, block) = doc
                    .locate(&id)
                    .ok_or("That block is no longer in the document.")?;
                (section, block + 1)
            }
            None => {
                let last = doc.sections.len() - 1;
                (last, doc.sections[last].blocks.len())
            }
        };
        let section = &doc.sections[section].id;
        let commands = text
            .copy()
            .map_err(|e| e.to_string())?
            .into_iter()
            .zip(at..)
            .map(|(block, index)| Command::InsertBlock {
                section: section.clone(),
                index,
                block,
            })
            .collect();
        let tx = Transaction {
            label: "Insert saved text".into(),
            commands,
            coalesce: None,
        };
        let doc = self.doc.package.document_mut();
        self.doc
            .history
            .apply(doc, tx)
            .map_err(|e| format!("edit refused: {e}"))?;
        self.doc.changes.mark();
        Ok(Response::Edited(self.state()))
    }
}
