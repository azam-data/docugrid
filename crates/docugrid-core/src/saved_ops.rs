//! Saved texts (Phase 11): standard paragraphs kept with the report under a
//! name, to put in again. They are kept and dropped by edits
//! (`save_text`, `remove_saved_text`), so undo works; this lists them and
//! puts one in for an agent (the UI puts them in through its editor).

use docugrid_ast::{BlockId, Command, FrameContent};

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
        let section = &doc.sections[section];
        let blocks = text.copy().map_err(|e| e.to_string())?;
        // On a free-layout page the text joins the frame it is put in.
        let canvas = match (&section.canvas, after) {
            (Some(_), None) => {
                return Err(
                    "The report ends with a free-layout page. Name a block of the frame to put \
                     the text in."
                        .into(),
                );
            }
            (Some(canvas), Some(after)) => {
                let mut canvas = canvas.clone();
                let frames = canvas.pages.iter_mut().flat_map(|p| &mut p.frames);
                for frame in frames {
                    if let FrameContent::Blocks { blocks: shown } = &mut frame.content
                        && let Some(i) = shown.iter().position(|b| b.as_str() == after)
                    {
                        let new = blocks.iter().map(|b| b.id.clone());
                        shown.splice(i + 1..i + 1, new);
                    }
                }
                Some(canvas)
            }
            (None, _) => None,
        };
        let mut commands: Vec<Command> = blocks
            .into_iter()
            .zip(at..)
            .map(|(block, index)| Command::InsertBlock {
                section: section.id.clone(),
                index,
                block,
            })
            .collect();
        if canvas.is_some() {
            commands.push(Command::SetCanvas {
                section: section.id.clone(),
                canvas,
            });
        }
        self.edit_step("Insert saved text", commands)
    }
}
