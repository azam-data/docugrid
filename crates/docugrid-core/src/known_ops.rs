//! Rule 3 for the commands that name one thing of the file (gap 9, found by
//! `docugrid-cli/tests/commands.rs`): when there is no such sheet, table,
//! document, chart or the like, the refusal lists those that are here. One
//! place for all of them, before the command runs; a name that differs only
//! in capitals is left to the command.

use docugrid_ast::BlockId;
use docugrid_pipeline::Input;

use super::calc_ops::no_such;
use super::text_ops::unknown_block;
use super::{Result, Session};
use crate::host::Host;
use crate::ipc::{CalcTarget, Request};
use crate::template::library;

/// Refuses `name` when it is none of `here`: `(name, what it is called)`.
fn known(
    kind: &str,
    lead: &str,
    name: &str,
    here: impl IntoIterator<Item = (String, Option<String>)>,
) -> Result<()> {
    let here: Vec<(String, Option<String>)> = here.into_iter().collect();
    let wanted = name.trim().to_lowercase();
    if here.iter().any(|(n, _)| n.to_lowercase() == wanted) {
        return Ok(());
    }
    let names: Vec<String> = here
        .into_iter()
        .map(|(name, label)| match label {
            Some(label) if label != name => format!("{name} ({label})"),
            _ => name,
        })
        .collect();
    Err(no_such(kind, name, lead, &names))
}

impl<H: Host> Session<H> {
    /// Refuses a command that names something which isn't in the file.
    #[allow(clippy::too_many_lines)]
    pub(super) fn check_known(&self, req: &Request) -> Result<()> {
        match req {
            Request::SwitchDocument { id }
            | Request::DuplicateDocument { id }
            | Request::RenameDocument { id, .. }
            | Request::MoveDocument { id, .. }
            | Request::DeleteDocument { id } => {
                let groups = &self.doc.package.list().groups;
                let all = groups.iter().flat_map(|g| &g.documents);
                let all = all.map(|d| (d.id.to_string(), Some(self.doc.document_label(&d.id))));
                known("document", "Documents here", id, all)
            }
            Request::RenameGroup { name, .. }
            | Request::MoveGroup { name, .. }
            | Request::DeleteGroup { name } => {
                let groups = self.doc.package.list().groups.iter();
                known(
                    "group",
                    "Groups here",
                    name,
                    groups.map(|g| (g.name.clone(), None)),
                )
            }
            Request::TemplatePreview { id } | Request::TemplateOpen { id: Some(id) } => {
                let dir = self.config.templates.as_deref();
                let all = dir.map(library::list).unwrap_or_default();
                let all = all.into_iter().map(|t| (t.id, None));
                known("template", "Templates here", id, all)
            }
            Request::KeepSampleFigures { tables } => {
                tables.iter().try_for_each(|t| self.known_table(t))
            }
            Request::CalcReferencedBy { table }
            | Request::CalcRenameTable { table, .. }
            | Request::CalcDeleteTable { table, .. }
            | Request::CalcConvertTable { table }
            | Request::CalcResizeTable { table, .. }
            | Request::ChartFromTable { table, .. }
            | Request::MailMergeTable { table, .. }
            | Request::DataAddCalcSource { table }
            | Request::CalcImpact {
                target: CalcTarget::Table(table),
            } => self.known_table(table),
            Request::CalcCells { sheet, .. }
            | Request::CalcSetCell { sheet, .. }
            | Request::CalcSetSheetHidden { sheet, .. }
            | Request::CalcSetCells { sheet, .. }
            | Request::CalcClear { sheet, .. }
            | Request::CalcCopy { sheet, .. }
            | Request::CalcPaste { sheet, .. }
            | Request::CalcCreateTable { sheet, .. }
            | Request::CalcRenameSheet { sheet, .. }
            | Request::CalcDeleteSheet { sheet }
            | Request::CalcDuplicateSheet { sheet }
            | Request::CalcMoveSheet { sheet, .. }
            | Request::CalcSetSheetColor { sheet, .. }
            | Request::CalcInsertRows { sheet, .. }
            | Request::CalcDeleteRows { sheet, .. }
            | Request::CalcInsertColumns { sheet, .. }
            | Request::CalcDeleteColumns { sheet, .. }
            | Request::CalcSetSize { sheet, .. }
            | Request::CalcSetHidden { sheet, .. }
            | Request::CalcFreeze { sheet, .. }
            | Request::CalcFormat { sheet, .. }
            | Request::CalcMerge { sheet, .. }
            | Request::CalcImpact {
                target: CalcTarget::Sheet(sheet),
            } => {
                let sheets = self.doc.calc.sheet_names().into_iter();
                known("sheet", "Sheets here", sheet, sheets.map(|s| (s, None)))
            }
            Request::CalcUpdateName { name, .. }
            | Request::CalcDeleteName { name }
            | Request::CalcImpact {
                target: CalcTarget::Name(name),
            } => {
                let names = self.doc.calc.named_ranges().into_iter();
                known(
                    "named cell",
                    "Named cells here",
                    name,
                    names.map(|n| (n.name, None)),
                )
            }
            Request::ChartSvg { id }
            | Request::ChartGet { id }
            | Request::ChartRename { id, .. }
            | Request::ChartDuplicate { id }
            | Request::ChartDelete { id, .. }
            | Request::ChartSave { id: Some(id), .. } => {
                let charts = self.doc.charts.charts.iter();
                let charts = charts.map(|(id, c)| (id.clone(), c.name.clone().or(c.title.clone())));
                known("chart", "Charts here", id, charts)
            }
            Request::Asset { name } => {
                let all = self.doc.assets.iter();
                known(
                    "picture",
                    "Pictures here",
                    name,
                    all.map(|(n, _)| (n.to_owned(), None)),
                )
            }
            Request::RemoveStyle { id } => {
                let styles = self.doc.theme.styles.iter();
                let styles = styles.map(|(id, s)| (id.to_string(), Some(s.name.clone())));
                known("style", "Styles here", id.as_str(), styles)
            }
            Request::SetRunning { master_page, .. } | Request::SetPageSetup { master_page, .. } => {
                let pages = self.doc.theme.master_pages.iter();
                let pages = pages.map(|(id, p)| (id.clone(), Some(p.label.clone())));
                known("Master Page", "Master Pages here", master_page, pages)
            }
            Request::InsertSavedText { name, after } => {
                let texts = self.doc.document().saved_texts.iter();
                known(
                    "saved text",
                    "Saved texts here",
                    name,
                    texts.map(|t| (t.name.clone(), None)),
                )?;
                after
                    .as_ref()
                    .map_or(Ok(()), |after| self.known_block(after))
            }
            Request::SetFigure { block, .. } | Request::AddSidebar { after: block, .. } => {
                self.known_block(block.as_str())
            }
            Request::SetSidebar { blocks, .. } => {
                blocks.iter().try_for_each(|b| self.known_block(b.as_str()))
            }
            Request::ChangeFrame { frame, .. } | Request::DeleteFrame { frame } => {
                self.known_frame(frame.as_str())
            }
            Request::LinkFrames { from, to } => {
                self.known_frame(from.as_str())?;
                self.known_frame(to.as_str())
            }
            Request::DeleteFramePage { section, .. } => {
                let all = self.doc.document().sections.iter();
                let all = all.filter(|s| s.canvas.is_some());
                let all = all.map(|s| (s.id.to_string(), s.title.clone()));
                known(
                    "free-layout section",
                    "Free-layout sections here",
                    section.as_str(),
                    all,
                )
            }
            Request::DataRemoveRelationship { relationship } => {
                let links = self.doc.queries.relationships.iter();
                let links = links.map(|r| {
                    let ends = (
                        self.data_label(r.many.as_str()),
                        self.data_label(r.one.as_str()),
                    );
                    (r.id.to_string(), Some(format!("{} to {}", ends.0, ends.1)))
                });
                known("link", "Links here", relationship, links)
            }
            Request::DataRenameSource { source, .. } => {
                let all = self.doc.queries.sources.iter();
                let all = all.map(|s| (s.id.to_string(), Some(s.display_name.clone())));
                known("source", "Sources here", source, all)
            }
            Request::DataRemoveSource { source } => {
                let q = &self.doc.queries;
                if q.pipelines.iter().any(|p| p.id.as_str() == source) {
                    return Ok(());
                }
                // A view straight on a source goes with that source.
                let views = q.pipelines.iter();
                let views = views.filter(|p| matches!(p.input, Input::Pipeline(_)));
                let views = views.map(|p| &p.id);
                let all = q.sources.iter().map(|s| &s.id).chain(views);
                let all = all.map(|id| (id.to_string(), Some(self.data_label(id.as_str()))));
                known("source or view", "Here", source, all)
            }
            _ => Ok(()),
        }
    }

    fn known_table(&self, table: &str) -> Result<()> {
        let tables = self.doc.calc.tables();
        known(
            "table",
            "Tables here",
            table,
            tables.map(|t| (t.name.clone(), None)),
        )
    }

    fn known_block(&self, id: &str) -> Result<()> {
        let doc = self.doc.document();
        let here = BlockId::new(id).is_ok_and(|id| doc.locate(&id).is_some());
        if here {
            Ok(())
        } else {
            Err(unknown_block(doc, id))
        }
    }

    fn known_frame(&self, id: &str) -> Result<()> {
        let sections = self.doc.document().sections.iter();
        let pages = sections
            .filter_map(|s| s.canvas.as_ref())
            .flat_map(|c| &c.pages);
        let frames = pages.flat_map(|p| &p.frames);
        known(
            "frame",
            "Frames here",
            id,
            frames.map(|f| (f.id.to_string(), None)),
        )
    }
}
