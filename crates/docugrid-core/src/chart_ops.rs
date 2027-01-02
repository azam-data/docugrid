//! Phase 4b part 4b-4c: the Charts panel (list, rename, duplicate, delete)
//! and new Calc tables made from the document.

use docugrid_ast::{BlockContent, Command};
use docugrid_calc::{CalcError, CalcWorkbook, CellInput, CellRange, edit::MAX_PASTE_CELLS};

use super::{Result, Session, parse_cell_input};
use crate::host::Host;
use crate::ipc::{ChartEntry, Response};

/// The Calc sheet that holds tables made from the document.
pub(super) const DOC_TABLES_SHEET: &str = "Document tables";

/// Longest chart name kept.
const MAX_CHART_NAME: usize = 200;

impl<H: Host> Session<H> {
    /// Chart IDs used by document blocks, with the block IDs, in order.
    fn chart_blocks(&self, chart: &str) -> Vec<String> {
        self.doc
            .document()
            .sections
            .iter()
            .flat_map(|s| &s.blocks)
            .filter(|b| matches!(&b.content, BlockContent::Chart { chart: c, .. } if c == chart))
            .map(|b| b.id.as_str().to_owned())
            .collect()
    }

    pub(super) fn chart_list(&self) -> Response {
        let q = &self.doc.queries;
        let charts = self
            .doc
            .charts
            .charts
            .iter()
            .map(|(id, spec)| {
                let binding = self.doc.charts.bindings.get(id);
                let source = match binding {
                    None => "Fixed values".to_owned(),
                    Some(b) => match &b.view {
                        None => format!("Calc table {}", b.table),
                        Some(v) => {
                            let label = q
                                .pipelines
                                .iter()
                                .find(|p| p.id.as_str() == v)
                                .map(|p| {
                                    p.name.clone().unwrap_or_else(|| match &p.input {
                                        docugrid_pipeline::Input::Source(s) => q
                                            .sources
                                            .iter()
                                            .find(|x| &x.id == s)
                                            .map_or_else(|| v.clone(), |x| x.display_name.clone()),
                                        docugrid_pipeline::Input::Pipeline(_) => v.clone(),
                                    })
                                })
                                .unwrap_or_else(|| format!("{v} (removed)"));
                            format!("Data view {label}")
                        }
                    },
                };
                ChartEntry {
                    id: id.clone(),
                    name: spec.name.clone(),
                    title: spec.title.clone(),
                    kind: spec.kind,
                    source,
                    live: binding.is_some(),
                    blocks: self.chart_blocks(id),
                }
            })
            .collect();
        Response::ChartList { charts }
    }

    fn chart_label(&self, id: &str) -> Result<String> {
        let spec = self
            .doc
            .charts
            .charts
            .get(id)
            .ok_or("there is no such chart")?;
        Ok(spec.name.clone().unwrap_or_else(|| id.to_owned()))
    }

    pub(super) fn chart_rename(&mut self, id: &str, name: &str) -> Result<Response> {
        let old = self.chart_label(id)?;
        let name: String = name
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(MAX_CHART_NAME)
            .collect();
        let label = format!("Rename chart {old}");
        let id = id.to_owned();
        self.chart_change(&label, Vec::new(), |set| {
            let spec = set.charts.get_mut(&id).ok_or("there is no such chart")?;
            spec.name = (!name.is_empty()).then_some(name);
            Ok(())
        })?;
        Ok(self.calc_changed(false, None))
    }

    pub(super) fn chart_duplicate(&mut self, id: &str) -> Result<Response> {
        let old = self.chart_label(id)?;
        let label = format!("Duplicate chart {old}");
        let src = id.to_owned();
        let new = self.chart_change(&label, Vec::new(), |set| {
            let mut spec = set
                .charts
                .get(&src)
                .cloned()
                .ok_or("there is no such chart")?;
            let id = super::new_id("chart", &set.charts)?;
            let base = spec.name.clone().unwrap_or_else(|| src.clone());
            let copy: String = format!("{base} (copy)")
                .chars()
                .take(MAX_CHART_NAME)
                .collect();
            spec.name = Some(copy);
            set.charts.insert(id.clone(), spec);
            if let Some(b) = set.bindings.get(&src).cloned() {
                set.bindings.insert(id.clone(), b);
            }
            Ok(id)
        })?;
        Ok(Response::ChartSaved {
            id: new,
            view: None,
        })
    }

    pub(super) fn chart_delete(
        &mut self,
        id: &str,
        remove_from_document: bool,
    ) -> Result<Response> {
        let old = self.chart_label(id)?;
        let blocks = self.chart_blocks(id);
        if !blocks.is_empty() && !remove_from_document {
            return Err(format!(
                "chart {old} is shown in the document {} time{}; delete it there too, or remove it from the document first",
                blocks.len(),
                if blocks.len() == 1 { "" } else { "s" }
            ));
        }
        let shows = |d: &docugrid_ast::Document| {
            let mut blocks = d.sections.iter().flat_map(|s| &s.blocks);
            blocks.any(|b| matches!(&b.content, BlockContent::Chart { chart, .. } if chart == id))
        };
        if let Some((other, _)) = self.doc.other_documents().find(|(_, d)| shows(d)) {
            return Err(format!(
                "chart {old} is also shown in the document {}; remove it there first",
                self.doc.document_label(other)
            ));
        }
        let gone = blocks
            .iter()
            .map(docugrid_ast::BlockId::new)
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        let mut commands: Vec<_> = gone
            .iter()
            .map(|b| Command::RemoveBlock { block: b.clone() })
            .collect();
        commands.extend(self.doc.document().frames_without(&gone));
        let label = format!("Delete chart {old}");
        let key = id.to_owned();
        self.chart_change(&label, commands, |set| {
            set.charts.remove(&key);
            set.bindings.remove(&key);
            Ok(())
        })?;
        Ok(self.calc_changed(!blocks.is_empty(), None))
    }

    /// A Calc table for the document, placed below the last thing on the
    /// "Document tables" sheet (made the first time).
    pub(super) fn doc_new_table(
        &mut self,
        name: &str,
        columns: i32,
        rows: i32,
        cells: Option<Vec<Vec<String>>>,
        header: bool,
    ) -> Result<Response> {
        let name = name.trim().to_owned();
        if let Some(c) = &cells {
            let count: usize = c.iter().map(Vec::len).sum();
            if c.is_empty() || count == 0 {
                return Err("there is nothing to put in the table".into());
            }
            if count > MAX_PASTE_CELLS {
                return Err(format!(
                    "{count} cells is more than one new table takes ({MAX_PASTE_CELLS})"
                ));
            }
        }
        let label = format!("New table {name}");
        self.calc_change(&label, |c| match cells {
            None => {
                let top = next_doc_table_row(c)?;
                c.create_blank_table(DOC_TABLES_SHEET, top, 1, &name, columns, rows)
            }
            Some(cells) => {
                let inputs = cells
                    .iter()
                    .map(|r| r.iter().map(|s| parse_cell_input(s)).collect())
                    .collect();
                place_doc_table(c, &name, inputs, header).map(|_| ())
            }
        })?;
        Ok(Response::DocTable {
            table: name,
            state: self.state(),
        })
    }
}

/// The row a new table starts at on the "Document tables" sheet (made the
/// first time): below the last thing on it, with one empty row between.
fn next_doc_table_row(c: &mut CalcWorkbook) -> std::result::Result<i32, CalcError> {
    if !c.sheet_names().iter().any(|s| s == DOC_TABLES_SHEET) {
        c.add_sheet(DOC_TABLES_SHEET)?;
    }
    let last = c.last_used_row(DOC_TABLES_SHEET)?;
    Ok(if last == 0 { 1 } else { last + 2 })
}

/// Makes the table `name` from `cells` on the "Document tables" sheet;
/// short rows are filled up. Answers the table's first row, its column
/// names (without `header`, a row of `Column1…` is added above the cells).
pub(super) fn place_doc_table(
    c: &mut CalcWorkbook,
    name: &str,
    mut cells: Vec<Vec<CellInput>>,
    header: bool,
) -> std::result::Result<i32, CalcError> {
    let top = next_doc_table_row(c)?;
    let width = cells.iter().map(Vec::len).max().unwrap_or(1);
    let height = cells.len();
    for row in &mut cells {
        row.resize(width, CellInput::Empty);
    }
    // A name check first, so a bad name leaves no cells behind.
    c.check_free_name(name, None)?;
    c.set_cells(DOC_TABLES_SHEET, top, 1, cells)?;
    let range = CellRange {
        top,
        left: 1,
        bottom: top + i32::try_from(height).unwrap_or(i32::MAX) - 1,
        right: i32::try_from(width).unwrap_or(i32::MAX),
    };
    c.create_table_from_range(DOC_TABLES_SHEET, range, name, header)?;
    Ok(top)
}
