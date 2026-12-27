//! A template's document in a file that has documents already (Phase MD):
//! its data and pages join those of the file. What the file has too is
//! shared, so that a second report from one template reads the same tables;
//! what the file has another of by that name gets a name of its own.

use docugrid_ast::{Block, BlockContent, Document};
use docugrid_calc::structref::{Rename, rename_refs};
use docugrid_calc::{CalcWorkbook, TableGeometry};
use docugrid_charts::ChartSet;
use docugrid_pipeline::{DataQueries, Id, Input};
use docugrid_typeset::theme::{MasterPage, Theme};

use super::Built;
use super::data::{TemplateCell, TemplateData, TemplateTable, is_formula, reads_table};
use crate::calcdoc::rename_block;

/// The data of the open file.
pub(crate) struct FileData<'a> {
    pub calc: &'a CalcWorkbook,
    pub charts: &'a ChartSet,
    pub queries: &'a DataQueries,
}

/// The first of `name_2`, `name_3`… that is free.
fn free_name(name: &str, free: impl Fn(&str) -> bool) -> String {
    let mut n = 2;
    loop {
        let next = format!("{name}_{n}");
        if free(&next) {
            return next;
        }
        n += 1;
    }
}

fn blocks(document: &mut Document) -> impl Iterator<Item = &mut Block> {
    let texts = document.saved_texts.iter_mut().flat_map(|t| &mut t.blocks);
    let sections = document.sections.iter_mut().flat_map(|s| &mut s.blocks);
    sections.chain(texts)
}

impl Built {
    /// Makes the data go with that of the file: what the file has already is
    /// marked as shared, and what would clash with it is renamed, in the
    /// document too.
    pub(crate) fn fit(&mut self, file: &FileData<'_>) {
        for name in self.data.tables.keys().cloned().collect::<Vec<_>>() {
            let theirs = file.calc.table(&name);
            if theirs.is_some_and(|t| same_columns(&self.data.tables[&name], t)) {
                self.data.shared.insert(name);
            } else if file.calc.check_free_name(&name, None).is_err() {
                self.rename_table(file, &name);
            }
        }
        // After the tables, by whose names they are told apart.
        for name in self.data.pivots.keys().cloned().collect::<Vec<_>>() {
            if self.is_same_pivot(file, &name) {
                self.data.shared.insert(name);
            } else if file.calc.check_free_name(&name, None).is_err() {
                self.rename_table(file, &name);
            }
        }
        for name in self.data.figures.keys().cloned().collect::<Vec<_>>() {
            if self.is_same_figure(file.calc, &name) {
                self.data.shared.insert(name);
            } else if file.calc.check_free_name(&name, None).is_err() {
                self.rename_figure(file, &name);
            }
        }
        for id in self.data.charts.keys().cloned().collect::<Vec<_>>() {
            if file.charts.charts.contains_key(&id) {
                self.rename_chart(file.charts, &id);
            }
        }
    }

    fn is_same_pivot(&self, file: &FileData<'_>, name: &str) -> bool {
        let pivot = &self.data.pivots[name];
        let theirs = (|| {
            let view = file.calc.table(name)?.source.as_deref()?;
            let view = file.queries.pipeline(&Id::new(view).ok()?)?;
            let Input::Pipeline(below) = &view.input else {
                return None;
            };
            Some((view.pivot.as_ref()?, file.queries.pipeline(below)?))
        })();
        theirs.is_some_and(|(layout, below)| {
            *layout == pivot.layout() && reads_table(file.queries, below, &pivot.from)
        })
    }

    fn is_same_figure(&self, calc: &CalcWorkbook, name: &str) -> bool {
        let names = calc.named_ranges();
        let named = names.iter().any(|n| n.name.eq_ignore_ascii_case(name));
        let cell = calc.locate("", name).filter(|_| named);
        let formula = cell.and_then(|c| calc.formula(&c.sheet, c.range.top, c.range.left));
        formula.is_some_and(|f| f.trim() == self.data.figures[name].formula.trim())
    }

    /// A name that neither the file nor the template has.
    fn free_name(&self, file: &FileData<'_>, name: &str) -> String {
        free_name(name, |next| {
            file.calc.check_free_name(next, None).is_ok()
                && !self.data.has_table(next)
                && !self.data.figures.contains_key(next)
        })
    }

    fn rename_table(&mut self, file: &FileData<'_>, old: &str) {
        let new = self.free_name(file, old);
        let data = &mut self.data;
        if let Some(table) = data.tables.remove(old) {
            data.tables.insert(new.clone(), table);
        }
        if let Some(pivot) = data.pivots.remove(old) {
            data.pivots.insert(new.clone(), pivot);
        }
        let from = data.pivots.values_mut().map(|p| &mut p.from);
        let charts = data.charts.values_mut().map(|c| &mut c.table);
        for table in from.chain(charts) {
            if table.eq_ignore_ascii_case(old) {
                table.clone_from(&new);
            }
        }
        self.rename_refs(Rename::Table { old, new: &new });
    }

    fn rename_figure(&mut self, file: &FileData<'_>, old: &str) {
        let new = self.free_name(file, old);
        if let Some(figure) = self.data.figures.remove(old) {
            self.data.figures.insert(new.clone(), figure);
        }
        self.rename_refs(Rename::Name { old, new: &new });
    }

    /// Has the template's formulas and the document use the new name.
    fn rename_refs(&mut self, rename: Rename<'_>) {
        self.data.rename_refs(rename);
        let table = |t: &str| match rename {
            Rename::Table { old, new } if t.eq_ignore_ascii_case(old) => Some(new.to_owned()),
            _ => None,
        };
        for block in blocks(&mut self.document) {
            if let Some(renamed) = rename_block(block, &mut |r| rename_refs(r, rename), &table) {
                *block = renamed;
            }
        }
    }

    fn rename_chart(&mut self, theirs: &ChartSet, old: &str) {
        let new = free_name(old, |next| {
            !theirs.charts.contains_key(next) && !self.data.charts.contains_key(next)
        });
        if let Some(made) = self.data.charts.remove(old) {
            self.data.charts.insert(new.clone(), made);
        }
        for block in blocks(&mut self.document) {
            if let BlockContent::Chart { chart, .. } = &mut block.content
                && chart == old
            {
                chart.clone_from(&new);
            }
        }
    }

    /// Adds the page designs that the document uses to `theme`, the file's,
    /// and its own styles that the file has none of by that id. The fonts,
    /// sizes and colours stay the file's.
    pub(crate) fn join_look(&mut self, theme: &mut Theme) {
        for section in &mut self.document.sections {
            let Some(page) = self.theme.master_pages.get(&section.master_page) else {
                continue;
            };
            let label = page.label.clone();
            let same = theme.master_pages.iter().find(|(_, theirs)| {
                let theirs = MasterPage {
                    label: label.clone(),
                    ..(*theirs).clone()
                };
                theirs == *page
            });
            if let Some((name, _)) = same {
                section.master_page.clone_from(name);
                continue;
            }
            let free = |label: &str| theme.master_pages.values().all(|p| p.label != label);
            let labels = std::iter::once(label.clone())
                .chain(std::iter::once(format!("{label} ({})", self.name)))
                .chain((2..).map(|n| format!("{label} ({} {n})", self.name)));
            let page = MasterPage {
                label: labels.into_iter().find(|l| free(l)).unwrap_or(label),
                ..page.clone()
            };
            let name = &mut section.master_page;
            if theme.master_pages.contains_key(name) {
                *name = free_name(name, |next| !theme.master_pages.contains_key(next));
            }
            theme.master_pages.insert(name.clone(), page);
        }
        for (id, style) in &self.theme.styles {
            let theirs = theme.styles.entry(id.clone());
            theirs.or_insert_with(|| style.clone());
        }
    }
}

fn same_columns(ours: &TemplateTable, theirs: &TableGeometry) -> bool {
    ours.columns.len() == theirs.columns.len()
        && ours
            .columns
            .iter()
            .zip(&theirs.columns)
            .all(|(a, b)| a.name.eq_ignore_ascii_case(b))
}

impl TemplateData {
    fn rename_refs(&mut self, rename: Rename<'_>) {
        for figure in self.figures.values_mut() {
            figure.formula = rename_refs(&figure.formula, rename);
        }
        for cell in self.tables.values_mut().flat_map(|t| &mut t.rows).flatten() {
            if let TemplateCell::Text(text) = cell
                && is_formula(text)
            {
                *text = rename_refs(text, rename);
            }
        }
    }
}
