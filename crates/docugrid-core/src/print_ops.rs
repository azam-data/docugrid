//! Printing a document, a group or a mail merge from the app (Phase MD).
//!
//! The same checks and the same PDF as the export, made with the preset for
//! paper and without layers, whose switches mean nothing on paper. The user
//! chooses the printer before the pages are laid out; printing then runs
//! while they go on working ([`Step::Later`]).

use std::sync::Arc;

use super::export_ops::{ExportOf, PdfLook, Target, all_notes};
use super::{Result, Session, Step, typeset_message};
use crate::host::Host;
use crate::ipc::{Preset, Response};
use crate::print::{PrintAsk, PrintPages, print_order};

impl<H: Host> Session<H> {
    pub(super) fn print(
        &mut self,
        signback_marks: bool,
        changes: bool,
        source: ExportOf<'_>,
    ) -> Result<Step> {
        let bundle = match self.bundle(Target::Pdf, changes, source) {
            Ok(bundle) => bundle,
            Err(stopped) => return stopped.answer(),
        };
        let ask = PrintAsk {
            title: bundle.title.clone(),
        };
        let Some(printer) = self.host.choose_printer(&ask)? else {
            return Ok(Step::Reply(Response::Cancelled));
        };
        let look = PdfLook {
            preset: Preset::Print,
            layers: false,
            hidden: Vec::new(),
            signback_marks,
        };
        let preset = look.preset();
        let options = look.options(self.config.export_timeout);
        let runner = Arc::clone(&self.runner);
        Ok(Step::Later(Box::new(move || {
            let made = match bundle.pdf(&*runner, preset, &options) {
                Ok(made) => made,
                Err(e) => return Response::error(typeset_message(&e)),
            };
            let pages = match PrintPages::open(&made.pdf) {
                Ok(pages) => pages,
                Err(e) => return Response::error(e),
            };
            let order = print_order(&printer.choice(), pages.count());
            if order.runs.is_empty() {
                return Response::error(
                    order.note.unwrap_or_else(|| "No pages were chosen.".into()),
                );
            }
            let name = printer.name();
            let sheets = order.sheets();
            match printer.print(&pages, &order) {
                Ok(()) => Response::Printed {
                    printer: name,
                    sheets,
                    warnings: all_notes(
                        made.warnings,
                        bundle.notes.into_iter().chain(order.note).collect(),
                    ),
                },
                Err(e) => Response::error(e),
            }
        })))
    }
}
