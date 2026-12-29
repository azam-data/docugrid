//! Calc editing requests (Phase 4b-2): one undo step per change, renames
//! carried into the document as one joint step, and the impact check.

use std::collections::BTreeMap;

use docugrid_ast::{DocumentId, Transaction};
use docugrid_calc::{
    CalcSnapshot, CalcWorkbook, CellLook, CellRange, MergeChange, Rename, structref,
};
use docugrid_charts::ChartSet;

use docugrid_calc::moveref::Axis;

use super::documents_ops::{Follow, Shift, followed_block};
use super::{Result, Session, parse_cell_input};
use crate::calcdoc;
use crate::host::Host;
use crate::ipc::{CalcTarget, CellView, ImpactView, Request, Response, TableEdit};

/// Most Calc undo steps kept.
const CALC_UNDO_DEPTH: usize = 50;
/// Most memory the Calc undo steps may hold.
const CALC_UNDO_BYTES: usize = 256 * 1024 * 1024;
/// Most cells one grid window may hold.
const MAX_WINDOW: i32 = 400;

/// One Calc undo step: the state before the change.
#[derive(Debug, Clone)]
pub(super) struct CalcStep {
    label: String,
    calc: CalcSnapshot,
    charts: ChartSet,
    /// The document step made with it, if any.
    doc_link: Option<DocLink>,
    /// The rename that it was: the other documents follow it both ways.
    renamed: Option<Renamed>,
    /// The rows or columns it inserted or deleted, which the other
    /// documents follow both ways too.
    shifted: Option<Shifted>,
    /// Which rows of views that read document settings the copy has
    /// (`SettingRows::placings`).
    placings: u64,
}

/// A step in the undo steps of one of the file's documents.
#[derive(Debug, Clone)]
struct DocLink {
    document: DocumentId,
    label: String,
    /// The undo depth just after it.
    depth: usize,
}

/// A [`Rename`] to keep.
#[derive(Debug, Clone)]
struct Renamed {
    old: CalcTarget,
    new: String,
}

impl Renamed {
    fn of(rename: Rename<'_>) -> Self {
        let (old, new) = match rename {
            Rename::Sheet { old, new } => (CalcTarget::Sheet(old.to_owned()), new),
            Rename::Table { old, new } => (CalcTarget::Table(old.to_owned()), new),
            Rename::Name { old, new } => (CalcTarget::Name(old.to_owned()), new),
        };
        Self {
            old,
            new: new.to_owned(),
        }
    }

    /// The rename as it was made, or the one that takes it back.
    fn rename(&self, back: bool) -> Rename<'_> {
        let (CalcTarget::Sheet(old) | CalcTarget::Table(old) | CalcTarget::Name(old)) = &self.old;
        let (old, new) = if back {
            (self.new.as_str(), old.as_str())
        } else {
            (old.as_str(), self.new.as_str())
        };
        match self.old {
            CalcTarget::Sheet(_) => Rename::Sheet { old, new },
            CalcTarget::Table(_) => Rename::Table { old, new },
            CalcTarget::Name(_) => Rename::Name { old, new },
        }
    }
}

/// A [`Shift`] to keep.
#[derive(Debug, Clone)]
struct Shifted {
    sheet: String,
    axis: Axis,
    at: i32,
    delta: i32,
}

impl Shifted {
    fn of(s: Shift<'_>) -> Self {
        Self {
            sheet: s.sheet.to_owned(),
            axis: s.axis,
            at: s.at,
            delta: s.delta,
        }
    }

    /// The shift as it was made, or the one that takes it back (rows
    /// deleted come back empty: a reference that was broken stays so in
    /// the documents that are not open).
    fn shift(&self, back: bool) -> Shift<'_> {
        Shift {
            sheet: &self.sheet,
            axis: self.axis,
            at: self.at,
            delta: if back { -self.delta } else { self.delta },
        }
    }
}

/// Calc's undo and redo stacks.
#[derive(Debug, Default)]
pub(super) struct CalcHistory {
    undo: Vec<CalcStep>,
    redo: Vec<CalcStep>,
}

impl CalcHistory {
    pub(super) fn undo_label(&self) -> Option<String> {
        self.undo.last().map(|s| s.label.clone())
    }
    pub(super) fn redo_label(&self) -> Option<String> {
        self.redo.last().map(|s| s.label.clone())
    }
    fn push(&mut self, step: CalcStep) {
        self.undo.push(step);
        self.redo.clear();
        while self.undo.len() > CALC_UNDO_DEPTH
            || (self.undo.len() > 1
                && self.undo.iter().map(|s| s.calc.size()).sum::<usize>() > CALC_UNDO_BYTES)
        {
            self.undo.remove(0);
        }
    }
    /// Steps made together with an edit of one of `documents`, which are
    /// gone, are Calc's alone from now on.
    pub(super) fn unlink(&mut self, documents: &BTreeMap<DocumentId, docugrid_ast::Document>) {
        for step in self.undo.iter_mut().chain(&mut self.redo) {
            step.doc_link
                .take_if(|link| documents.contains_key(&link.document));
        }
    }
    /// Whether the next document redo belongs to the next Calc redo.
    pub(super) fn redo_links(&self, open: &DocumentId, label: Option<&str>) -> bool {
        label.is_some_and(|label| {
            self.redo
                .last()
                .and_then(|s| s.doc_link.as_ref())
                .is_some_and(|l| l.document == *open && l.label == label)
        })
    }

    /// Whether the top document step belongs to a Calc step.
    pub(super) fn links(
        &self,
        open: &DocumentId,
        label: Option<&str>,
        depth: usize,
    ) -> Option<bool> {
        let label = label?;
        let hit = |s: &CalcStep| {
            s.doc_link
                .as_ref()
                .is_some_and(|l| l.document == *open && l.label == label && l.depth == depth)
        };
        if self.undo.last().is_some_and(hit) {
            Some(true)
        } else if self.undo.iter().any(hit) {
            Some(false)
        } else {
            None
        }
    }
}

/// The [`Shift`] of inserting (`delta` > 0) or deleting rows or columns.
fn shift_of(sheet: &str, axis: Axis, at: i32, delta: i32) -> Shift<'_> {
    Shift {
        sheet,
        axis,
        at,
        delta,
    }
}

/// "No table called X. Tables here: A, B." (rule 3), listing at most 20.
pub(super) fn no_such(kind: &str, name: &str, lead: &str, names: &[String]) -> String {
    if names.is_empty() {
        return format!("No {kind} called {name}. There are none here yet.");
    }
    let shown: Vec<&str> = names.iter().take(20).map(String::as_str).collect();
    let more = names.len().saturating_sub(20);
    let tail = if more > 0 {
        format!(", and {more} more")
    } else {
        String::new()
    };
    format!(
        "No {kind} called {name}. {lead}: {}{tail}.",
        shown.join(", ")
    )
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

impl<H: Host> Session<H> {
    pub(super) fn calc_step(&self, label: &str) -> CalcStep {
        CalcStep {
            label: label.to_owned(),
            calc: self.doc.calc.snapshot(),
            charts: self.doc.charts.clone(),
            doc_link: None,
            renamed: None,
            shifted: None,
            placings: self.doc.setting_rows.placings(),
        }
    }

    /// Puts the workbook and the charts back as `step` has them. Its rows
    /// may be of another document: the next look at the state sees to them.
    fn restore_step(&mut self, step: &CalcStep) -> Result<()> {
        self.doc
            .calc
            .restore(&step.calc)
            .map_err(|e| e.to_string())?;
        self.doc.charts = step.charts.clone();
        if step.placings != self.doc.setting_rows.placings() {
            self.doc.setting_rows.misplaced();
        }
        Ok(())
    }

    /// Puts Calc back as it was before `step`, which came to nothing.
    pub(super) fn take_back(&mut self, step: &CalcStep) {
        let _ = self.doc.calc.restore(&step.calc);
    }

    /// Keeps `step`, taken before a change that has been made.
    pub(super) fn add_calc_step(&mut self, step: CalcStep) {
        self.doc.calc_history.push(step);
        self.after_calc_change();
    }

    /// The open document's last step, as the one made with a Calc step.
    fn doc_link(&self, label: &str) -> DocLink {
        DocLink {
            document: self.doc.package.open_id().clone(),
            label: label.to_owned(),
            depth: self.doc.history.undo_depth(),
        }
    }

    /// A Calc step that also changed a document can only be taken back, or
    /// made again, with that document open.
    fn check_open(&self, link: &DocLink, verb: &str) -> Result<()> {
        if link.document == *self.doc.package.open_id() {
            return Ok(());
        }
        if self.doc.documents.was_deleted(&link.document) {
            return Err(format!(
                "\"{}\" also changed a document that was deleted; bring it back to {verb} it",
                link.label
            ));
        }
        Err(format!(
            "\"{}\" also changed the document {}; open that document to {verb} it",
            link.label,
            self.doc.document_label(&link.document)
        ))
    }

    /// Runs one Calc change as one undo step; on failure nothing changes.
    pub(super) fn calc_change<T>(
        &mut self,
        label: &str,
        f: impl FnOnce(&mut CalcWorkbook) -> std::result::Result<T, docugrid_calc::CalcError>,
    ) -> Result<T> {
        let step = self.calc_step(label);
        match f(&mut self.doc.calc) {
            Ok(v) => {
                self.doc.calc_history.push(step);
                self.after_calc_change();
                Ok(v)
            }
            Err(e) => {
                let _ = self.doc.calc.restore(&step.calc);
                Err(e.to_string())
            }
        }
    }

    /// A change to the charts (and, with `commands`, the document blocks
    /// that show them) as one Calc undo step; Calc's undo restores the
    /// charts, and the document's undo follows the joint step.
    pub(super) fn chart_change<T>(
        &mut self,
        label: &str,
        commands: Vec<docugrid_ast::Command>,
        f: impl FnOnce(&mut ChartSet) -> Result<T>,
    ) -> Result<T> {
        let mut step = self.calc_step(label);
        let mut next = self.doc.charts.clone();
        let out = f(&mut next)?;
        // Same checks as opening a file.
        let json = serde_json::to_vec(&next).map_err(|e| e.to_string())?;
        ChartSet::from_json(&json).map_err(|e| e.to_string())?;
        if !commands.is_empty() {
            let doc = self.doc.package.document_mut();
            self.doc
                .history
                .apply(
                    doc,
                    Transaction {
                        label: label.to_owned(),
                        commands,
                        coalesce: None,
                    },
                )
                .map_err(|e| format!("the document could not follow: {e}"))?;
            step.doc_link = Some(self.doc_link(label));
        }
        self.doc.charts = next;
        self.doc.calc_history.push(step);
        self.doc.changes.mark();
        Ok(out)
    }

    /// A Calc change and the document edit that goes with it, as one joint
    /// undo step; when either fails, neither happens.
    pub(super) fn calc_and_document_change<T>(
        &mut self,
        label: &str,
        commands: Vec<docugrid_ast::Command>,
        f: impl FnOnce(&mut CalcWorkbook) -> std::result::Result<T, docugrid_calc::CalcError>,
    ) -> Result<T> {
        let mut step = self.calc_step(label);
        let out = f(&mut self.doc.calc).map_err(|e| e.to_string());
        let done = out.and_then(|v| {
            let tx = Transaction {
                label: label.to_owned(),
                commands,
                coalesce: None,
            };
            let doc = self.doc.package.document_mut();
            self.doc
                .history
                .apply(doc, tx)
                .map_err(|e| format!("edit refused: {e}"))?;
            Ok(v)
        });
        match done {
            Ok(v) => {
                step.doc_link = Some(self.doc_link(label));
                self.doc.calc_history.push(step);
                self.after_calc_change();
                Ok(v)
            }
            Err(e) => {
                let _ = self.doc.calc.restore(&step.calc);
                Err(e)
            }
        }
    }

    /// A rename in Calc plus every use in the documents and charts, as one
    /// joint undo step.
    fn calc_rename(
        &mut self,
        label: &str,
        rename: Rename<'_>,
        f: impl FnOnce(&mut CalcWorkbook) -> std::result::Result<(), docugrid_calc::CalcError>,
    ) -> Result<Response> {
        self.calc_follow(label, Follow::Rename(rename), f)
    }

    /// Rows or columns inserted or deleted in Calc, which the A1
    /// references in every document follow, as one joint undo step (gap
    /// fix 1). `shift` is worked out by the caller from where Calc puts
    /// them.
    fn calc_shift(
        &mut self,
        label: &str,
        shift: Shift<'_>,
        f: impl FnOnce(&mut CalcWorkbook) -> std::result::Result<(), docugrid_calc::CalcError>,
    ) -> Result<Response> {
        self.calc_follow(label, Follow::Shift(shift), f)
    }

    /// A change in Calc that the documents follow (`follow`), with them, as
    /// one joint undo step.
    fn calc_follow(
        &mut self,
        label: &str,
        follow: Follow<'_>,
        f: impl FnOnce(&mut CalcWorkbook) -> std::result::Result<(), docugrid_calc::CalcError>,
    ) -> Result<Response> {
        let mut step = self.calc_step(label);
        if let Err(e) = f(&mut self.doc.calc) {
            let _ = self.doc.calc.restore(&step.calc);
            return Err(e.to_string());
        }
        // Charts bound to a renamed table.
        if let Follow::Rename(Rename::Table { old, new }) = follow {
            for b in self.doc.charts.bindings.values_mut() {
                if b.table.eq_ignore_ascii_case(old) {
                    new.clone_into(&mut b.table);
                }
            }
        }
        let doc = self.doc.document();
        let mut commands: Vec<docugrid_ast::Command> = doc
            .sections
            .iter()
            .flat_map(|s| &s.blocks)
            .filter_map(|b| followed_block(b, follow))
            .map(|block| docugrid_ast::Command::ReplaceBlock { block })
            .collect();
        let texts = doc.saved_texts.iter();
        commands.extend(
            texts
                .filter_map(|t| calcdoc::rename_saved_text(t, |b| followed_block(b, follow)))
                .map(|text| docugrid_ast::Command::SaveText { text, index: None }),
        );
        if !commands.is_empty() {
            let doc = self.doc.package.document_mut();
            if let Err(e) = self.doc.history.apply(
                doc,
                Transaction {
                    label: label.to_owned(),
                    commands,
                    coalesce: None,
                },
            ) {
                let _ = self.doc.calc.restore(&step.calc);
                self.doc.charts = step.charts;
                return Err(format!("the document could not follow the change: {e}"));
            }
            step.doc_link = Some(self.doc_link(label));
        }
        let doc_changed = step.doc_link.is_some();
        let open = self.doc.package.open_id().clone();
        self.doc.rename_in_documents(follow, Some(&open));
        match follow {
            Follow::Rename(rename) => step.renamed = Some(Renamed::of(rename)),
            Follow::Shift(shift) => step.shifted = Some(Shifted::of(shift)),
        }
        self.doc.calc_history.push(step);
        self.after_calc_change();
        Ok(self.calc_changed(doc_changed, None))
    }

    pub(super) fn calc_changed(&mut self, doc_changed: bool, message: Option<String>) -> Response {
        Response::CalcChanged {
            document: doc_changed.then(|| self.doc.document().clone()),
            state: self.state(),
            message,
        }
    }

    /// Undoes the last Calc step, with its document part.
    pub(super) fn calc_undo(&mut self) -> Result<Response> {
        let Some(step) = self.doc.calc_history.undo.last() else {
            return Ok(self.calc_changed(false, None));
        };
        if let Some(link) = &step.doc_link {
            self.check_open(link, "undo")?;
            if self.doc.history.undo_label() != Some(link.label.as_str())
                || self.doc.history.undo_depth() != link.depth
            {
                return Err(format!(
                    "\"{}\" also changed the report, which has been edited since; undo those edits in the document first",
                    link.label
                ));
            }
        }
        let Some(step) = self.doc.calc_history.undo.pop() else {
            return Ok(self.calc_changed(false, None));
        };
        let mut redo = self.calc_step(&step.label);
        redo.doc_link.clone_from(&step.doc_link);
        redo.renamed.clone_from(&step.renamed);
        redo.shifted.clone_from(&step.shifted);
        self.restore_step(&step)?;
        let mut doc_changed = step.doc_link.is_some();
        if doc_changed {
            let doc = self.doc.package.document_mut();
            self.doc.history.undo(doc).map_err(|e| e.to_string())?;
            self.doc.theme_history.forget_later(&self.doc.history);
        }
        doc_changed |= self.follow_rename(step.renamed.as_ref(), step.doc_link.as_ref(), true);
        doc_changed |= self.follow_shift(step.shifted.as_ref(), step.doc_link.as_ref(), true);
        self.doc.calc_history.redo.push(redo);
        self.after_calc_change();
        Ok(self.calc_changed(doc_changed, None))
    }

    /// Redoes the last undone Calc step.
    pub(super) fn calc_redo(&mut self) -> Result<Response> {
        let Some(step) = self.doc.calc_history.redo.last() else {
            return Ok(self.calc_changed(false, None));
        };
        if let Some(link) = &step.doc_link {
            self.check_open(link, "redo")?;
            if self.doc.history.redo_label() != Some(link.label.as_str()) {
                return Err(format!(
                    "\"{}\" also changed the report, which has been edited since, so it cannot be redone",
                    link.label
                ));
            }
        }
        let Some(step) = self.doc.calc_history.redo.pop() else {
            return Ok(self.calc_changed(false, None));
        };
        let mut undo = self.calc_step(&step.label);
        self.restore_step(&step)?;
        let mut doc_changed = step.doc_link.is_some();
        if let Some(link) = &step.doc_link {
            let doc = self.doc.package.document_mut();
            self.doc.history.redo(doc).map_err(|e| e.to_string())?;
            undo.doc_link = Some(self.doc_link(&link.label));
        }
        doc_changed |= self.follow_rename(step.renamed.as_ref(), step.doc_link.as_ref(), false);
        doc_changed |= self.follow_shift(step.shifted.as_ref(), step.doc_link.as_ref(), false);
        undo.renamed = step.renamed;
        undo.shifted = step.shifted;
        // Keep the redo stack: push straight onto undo.
        self.doc.calc_history.undo.push(undo);
        self.after_calc_change();
        Ok(self.calc_changed(doc_changed, None))
    }

    /// The documents follow a rename that is undone (`back`) or redone; the
    /// one of `link` has just done so by its own undo step. True when the
    /// open document changed.
    fn follow_rename(
        &mut self,
        renamed: Option<&Renamed>,
        link: Option<&DocLink>,
        back: bool,
    ) -> bool {
        renamed.is_some_and(|r| {
            let except = link.map(|l| &l.document);
            self.doc
                .rename_in_documents(Follow::Rename(r.rename(back)), except)
        })
    }

    /// The documents follow rows or columns inserted or deleted, as
    /// [`Self::follow_rename`] does a rename.
    fn follow_shift(
        &mut self,
        shifted: Option<&Shifted>,
        link: Option<&DocLink>,
        back: bool,
    ) -> bool {
        shifted.is_some_and(|s| {
            let except = link.map(|l| &l.document);
            self.doc
                .rename_in_documents(Follow::Shift(s.shift(back)), except)
        })
    }

    /// Where a sheet, table or named cell is used.
    pub(super) fn calc_impact(&self, target: &CalcTarget) -> Result<ImpactView> {
        let calc = &self.doc.calc;
        let (name, tables): (String, Vec<String>) = match target {
            CalcTarget::Sheet(s) => {
                if !calc.sheet_names().contains(s) {
                    return Err(format!("there is no sheet named {s}"));
                }
                (
                    s.clone(),
                    calc.tables()
                        .filter(|t| &t.sheet == s)
                        .map(|t| t.name.clone())
                        .collect(),
                )
            }
            CalcTarget::Table(t) => {
                let g = calc
                    .table(t)
                    .ok_or_else(|| format!("there is no table named {t}"))?;
                (g.name.clone(), vec![g.name.clone()])
            }
            CalcTarget::Name(n) => {
                let found = calc
                    .named_ranges()
                    .into_iter()
                    .find(|x| x.name.eq_ignore_ascii_case(n))
                    .ok_or_else(|| format!("there is no named cell called {n}"))?;
                (found.name, Vec::new())
            }
        };
        let uses_ref = |r: &str| -> bool {
            let r = r.trim();
            match target {
                CalcTarget::Name(n) => structref::uses_name(r, n),
                CalcTarget::Sheet(s) => {
                    structref::uses_sheet(r, s)
                        || structref::table_names(r)
                            .iter()
                            .any(|t| tables.iter().any(|x| x.eq_ignore_ascii_case(t)))
                }
                CalcTarget::Table(t) => structref::table_names(r).contains(&t.to_lowercase()),
            }
        };
        let in_tables = |t: &str| tables.iter().any(|x| x.eq_ignore_ascii_case(t));
        let mut sentences = 0;
        let mut table_blocks = 0;
        let documents = self.doc.package.documents();
        for b in documents.flat_map(|(_, d)| d.sections.iter().flat_map(|s| &s.blocks)) {
            if calcdoc::block_refs(b).iter().any(|r| uses_ref(r)) {
                sentences += 1;
            }
            if calcdoc::block_table(b).is_some_and(in_tables) {
                table_blocks += 1;
            }
        }
        let charts = self
            .doc
            .charts
            .bindings
            .values()
            .filter(|b| in_tables(&b.table))
            .count();
        let mut cells = match target {
            CalcTarget::Sheet(s) => {
                let mut v = calc.formulas_using(Rename::Sheet { old: s, new: "" });
                for t in &tables {
                    for a in calc.formulas_using(Rename::Table { old: t, new: "" }) {
                        if !v.contains(&a) {
                            v.push(a);
                        }
                    }
                }
                // Formulas on the sheet itself go with it.
                v.retain(|a| &a.sheet != s);
                v
            }
            CalcTarget::Table(t) => calc.formulas_using(Rename::Table { old: t, new: "" }),
            CalcTarget::Name(n) => calc.formulas_using(Rename::Name { old: n, new: "" }),
        };
        cells.sort();
        let formulas = cells.len();
        let pipelines = calc
            .tables()
            .filter(|t| in_tables(&t.name) && t.source.is_some())
            .count();
        let mut parts = Vec::new();
        if sentences > 0 {
            parts.push(plural(sentences, "sentence", "sentences"));
        }
        if table_blocks > 0 {
            parts.push(plural(
                table_blocks,
                "table in the report",
                "tables in the report",
            ));
        }
        if charts > 0 {
            parts.push(plural(charts, "chart", "charts"));
        }
        if formulas > 0 {
            parts.push(plural(formulas, "formula", "formulas"));
        }
        if pipelines > 0 {
            parts.push(plural(pipelines, "data pipeline", "data pipelines"));
        }
        let summary = match parts.len() {
            0 => format!("{name} is not used anywhere yet."),
            1 => format!("{name} is used in {}.", parts[0]),
            _ => {
                let last = parts.pop().unwrap_or_default();
                format!("{name} is used in {} and {last}.", parts.join(", "))
            }
        };
        Ok(ImpactView {
            summary,
            sentences,
            table_blocks,
            charts,
            formulas,
            pipelines,
            tables,
            formula_cells: cells
                .iter()
                .take(50)
                .map(|a| {
                    format!(
                        "{}!{}{}",
                        structref::sheet_prefix(&a.sheet),
                        structref::column_letters(a.col),
                        a.row
                    )
                })
                .collect(),
        })
    }

    /// A window of cells, with frozen rows and columns first and hidden
    /// ones left out.
    pub(super) fn calc_window(
        &self,
        sheet: &str,
        top: i32,
        left: i32,
        rows: i32,
        cols: i32,
    ) -> Result<Response> {
        if top < 1 || left < 1 || rows < 1 || cols < 1 || rows > MAX_WINDOW || cols > MAX_WINDOW {
            return Err("cell window out of range".into());
        }
        let calc = &self.doc.calc;
        let layout = calc.sheet_layout(sheet).map_err(|e| e.to_string())?;
        let pick = |frozen: i32, start: i32, want: i32, max: i32, hidden: &dyn Fn(i32) -> bool| {
            let mut v: Vec<i32> = (1..=frozen.min(max)).filter(|n| !hidden(*n)).collect();
            let mut n = start.max(frozen + 1);
            let mut scanned = 0;
            while (v.len() as i32) < want && n <= max && scanned < 20_000 {
                if !hidden(n) {
                    v.push(n);
                }
                n += 1;
                scanned += 1;
            }
            v
        };
        let row_numbers = pick(
            layout.frozen_rows,
            top,
            rows,
            docugrid_calc::MAX_ROW,
            &|r| calc.is_row_hidden(sheet, r),
        );
        let col_numbers = pick(
            layout.frozen_columns,
            left,
            cols,
            docugrid_calc::MAX_COLUMN,
            &|c| calc.is_column_hidden(sheet, c),
        );
        let widths = calc
            .column_widths(sheet, &col_numbers)
            .map_err(|e| e.to_string())?;
        let shown = |r: i32, c: i32| row_numbers.contains(&r) && col_numbers.contains(&c);
        let merges: Vec<CellRange> = calc
            .merges(sheet)
            .into_iter()
            .filter(|m| {
                row_numbers.iter().any(|r| (m.top..=m.bottom).contains(r))
                    && col_numbers.iter().any(|c| (m.left..=m.right).contains(c))
            })
            .collect();
        // A merged cell whose first cell is out of the window (scrolled away
        // or hidden) shows its content in the first cell that is in it.
        let stands_for = |r: i32, c: i32| {
            let m = merges
                .iter()
                .find(|m| (m.top..=m.bottom).contains(&r) && (m.left..=m.right).contains(&c));
            let first = |list: &[i32], from: i32| list.iter().copied().find(|n| *n >= from);
            match m {
                Some(m)
                    if !shown(m.top, m.left)
                        && first(&row_numbers, m.top) == Some(r)
                        && first(&col_numbers, m.left) == Some(c) =>
                {
                    (m.top, m.left)
                }
                _ => (r, c),
            }
        };
        let mut cells = Vec::with_capacity(row_numbers.len());
        for &r in &row_numbers {
            let mut line = Vec::with_capacity(col_numbers.len());
            for &c in &col_numbers {
                let (r, c) = stands_for(r, c);
                let value = calc.value(sheet, r, c).map_err(|e| e.to_string())?;
                let kind = match value {
                    docugrid_calc::CalcValue::Empty => "empty",
                    docugrid_calc::CalcValue::Number(_) => "number",
                    docugrid_calc::CalcValue::Text(_) => "text",
                    docugrid_calc::CalcValue::Bool(_) => "bool",
                    docugrid_calc::CalcValue::Error(_) => "error",
                };
                line.push(CellView {
                    text: calc.formatted(sheet, r, c).unwrap_or_default(),
                    formula: calc
                        .formula(sheet, r, c)
                        .map(str::to_owned)
                        .or_else(|| calc.engine_formula(sheet, r, c).ok().flatten()),
                    kind,
                    look: {
                        let look = calc.look(sheet, r, c);
                        if kind == "empty" && !look.shows_when_empty() {
                            CellLook::default()
                        } else {
                            look
                        }
                    },
                });
            }
            cells.push(line);
        }
        Ok(Response::CalcCells {
            sheet: sheet.to_owned(),
            top,
            left,
            row_numbers,
            col_numbers,
            widths,
            frozen_rows: layout.frozen_rows,
            frozen_columns: layout.frozen_columns,
            cells,
            merges,
        })
    }

    /// The Calc editing requests.
    #[allow(clippy::too_many_lines)]
    pub(super) fn calc_request(&mut self, req: Request) -> Result<Response> {
        Ok(match req {
            Request::CalcSetCells {
                sheet,
                top,
                left,
                rows,
            } => {
                let count: usize = rows.iter().map(Vec::len).sum();
                if count > docugrid_calc::edit::MAX_PASTE_CELLS {
                    return Err(format!(
                        "{count} cells is more than one paste takes (10,000)"
                    ));
                }
                let inputs = rows
                    .iter()
                    .map(|r| r.iter().map(|s| parse_cell_input(s)).collect())
                    .collect();
                let label = if count == 1 {
                    "Typing in Calc"
                } else {
                    "Paste in Calc"
                };
                self.calc_change(label, |c| c.set_cells(&sheet, top, left, inputs))?;
                self.calc_changed(false, None)
            }
            Request::CalcClear { sheet, range } => {
                self.calc_change("Clear cells", |c| c.clear_range(&sheet, range))?;
                self.calc_changed(false, None)
            }
            Request::CalcCopy { sheet, range, cut } => {
                let clip = self
                    .doc
                    .calc
                    .copy_cells(&sheet, range, cut)
                    .map_err(|e| e.to_string())?;
                let (sheet, range) = clip.source();
                let answer = Response::CalcClip {
                    text: clip.text().to_owned(),
                    sheet: sheet.to_owned(),
                    range,
                    cut: clip.is_cut(),
                };
                self.doc.calc_clip = Some(clip);
                answer
            }
            Request::CalcPaste {
                sheet,
                top,
                left,
                mode,
                transpose,
            } => {
                let clip = self
                    .doc
                    .calc_clip
                    .clone()
                    .ok_or("Copy the cells again: nothing copied in Calc is waiting")?;
                let label = if clip.is_cut() {
                    "Move cells in Calc"
                } else {
                    "Paste in Calc"
                };
                self.calc_change(label, |c| {
                    c.paste_cells(&clip, &sheet, top, left, mode, transpose)
                })?;
                // A cut pastes once, as in Excel.
                if clip.is_cut() {
                    self.doc.calc_clip = None;
                }
                self.calc_changed(false, None)
            }
            Request::CalcUndo => self.calc_undo()?,
            Request::CalcRedo => self.calc_redo()?,
            Request::CalcCreateTable {
                sheet,
                range,
                name,
                header,
                blank,
            } => {
                let label = format!("New table {name}");
                self.calc_change(&label, |c| match blank {
                    Some(b) => c.create_blank_table(
                        &sheet, range.top, range.left, &name, b.columns, b.rows,
                    ),
                    None => c.create_table_from_range(&sheet, range, &name, header),
                })?;
                self.calc_changed(false, None)
            }
            Request::CalcImpact { target } => Response::Impact(self.calc_impact(&target)?),
            Request::CalcRenameSheet { sheet, name } => {
                let label = format!("Rename sheet {sheet} to {name}");
                let new = name.trim().to_owned();
                self.calc_rename(
                    &label,
                    Rename::Sheet {
                        old: &sheet,
                        new: &new,
                    },
                    |c| c.rename_sheet(&sheet, &new),
                )?
            }
            Request::CalcDeleteSheet { sheet } => {
                let gone =
                    self.calc_change(&format!("Delete sheet {sheet}"), |c| c.delete_sheet(&sheet))?;
                let message = (!gone.is_empty())
                    .then(|| format!("Deleted with the sheet: {}.", gone.join(", ")));
                self.calc_changed(false, message)
            }
            Request::CalcDuplicateSheet { sheet } => {
                let name = self.calc_change(&format!("Duplicate sheet {sheet}"), |c| {
                    c.duplicate_sheet(&sheet)
                })?;
                self.calc_changed(false, Some(format!("Made {name}.")))
            }
            Request::CalcMoveSheet { sheet, by } => {
                self.calc_change(&format!("Move sheet {sheet}"), |c| c.move_sheet(&sheet, by))?;
                self.calc_changed(false, None)
            }
            Request::CalcSetSheetColor { sheet, color } => {
                self.calc_change("Tab colour", |c| {
                    c.set_sheet_color(&sheet, color.as_deref())
                })?;
                self.calc_changed(false, None)
            }
            Request::CalcRenameTable { table, name } => {
                let label = format!("Rename table {table} to {name}");
                let old = self
                    .doc
                    .calc
                    .table(&table)
                    .map_or_else(|| table.clone(), |t| t.name.clone());
                self.calc_rename(
                    &label,
                    Rename::Table {
                        old: &old,
                        new: &name,
                    },
                    |c| c.rename_table(&old, &name),
                )?
            }
            Request::CalcDeleteTable { table, keep_cells } => {
                self.calc_change(&format!("Delete table {table}"), |c| {
                    c.delete_table(&table, keep_cells)
                })?;
                self.calc_changed(false, None)
            }
            Request::CalcConvertTable { table } => {
                self.calc_change(&format!("Convert {table} to a range"), |c| {
                    c.convert_table_to_range(&table)
                })?;
                self.calc_changed(false, None)
            }
            Request::CalcResizeTable {
                table,
                rows,
                columns,
            } => {
                self.calc_change(&format!("Resize table {table}"), |c| {
                    c.resize_table(&table, rows, columns)
                })?;
                self.calc_changed(false, None)
            }
            Request::CalcTableEdit {
                table,
                edit,
                row,
                col,
            } => {
                let label = match edit {
                    TableEdit::RowAbove | TableEdit::RowBelow => "Insert row",
                    TableEdit::DeleteRow => "Delete row",
                    TableEdit::ColumnLeft | TableEdit::ColumnRight => "Insert column",
                    TableEdit::DeleteColumn => "Delete column",
                };
                let t = self.doc.calc.table(&table).cloned().ok_or_else(|| {
                    let names: Vec<String> =
                        self.doc.calc.tables().map(|t| t.name.clone()).collect();
                    no_such("table", &table, "Tables here", &names)
                })?;
                let col_at = t.left_col + i32::try_from(col).unwrap_or(0);
                let shift = match edit {
                    TableEdit::RowAbove => {
                        shift_of(&t.sheet, Axis::Rows, t.header_row + row.max(1), 1)
                    }
                    TableEdit::RowBelow => {
                        shift_of(&t.sheet, Axis::Rows, t.header_row + row + 1, 1)
                    }
                    TableEdit::DeleteRow => shift_of(&t.sheet, Axis::Rows, t.header_row + row, -1),
                    TableEdit::ColumnLeft => shift_of(&t.sheet, Axis::Columns, col_at, 1),
                    TableEdit::ColumnRight => shift_of(&t.sheet, Axis::Columns, col_at + 1, 1),
                    TableEdit::DeleteColumn => shift_of(&t.sheet, Axis::Columns, col_at, -1),
                };
                self.calc_shift(&format!("{label} in {table}"), shift, |c| match edit {
                    TableEdit::RowAbove => c.insert_table_rows(&table, row.max(1), 1),
                    TableEdit::RowBelow => c.insert_table_rows(&table, row + 1, 1),
                    TableEdit::DeleteRow => c.delete_table_rows(&table, row, 1),
                    TableEdit::ColumnLeft => c.insert_table_columns(&table, col, 1),
                    TableEdit::ColumnRight => c.insert_table_columns(&table, col + 1, 1),
                    TableEdit::DeleteColumn => c.delete_table_columns(&table, col, 1),
                })?
            }
            Request::CalcDefineName {
                name,
                scope,
                refers_to,
            } => {
                self.calc_change(&format!("Name {name}"), |c| {
                    c.define_name(&name, scope.as_deref(), &refers_to)
                })?;
                self.calc_changed(false, None)
            }
            Request::CalcUpdateName {
                name,
                new_name,
                refers_to,
            } => {
                let label = if name == new_name {
                    format!("Change {name}")
                } else {
                    format!("Rename {name} to {new_name}")
                };
                self.calc_rename(
                    &label,
                    Rename::Name {
                        old: &name,
                        new: &new_name,
                    },
                    |c| c.update_name(&name, &new_name, &refers_to),
                )?
            }
            Request::CalcDeleteName { name } => {
                self.calc_change(&format!("Delete name {name}"), |c| c.delete_name(&name))?;
                self.calc_changed(false, None)
            }
            Request::CalcLocate { sheet, text } => {
                let found =
                    self.doc.calc.locate(&sheet, &text).ok_or_else(|| {
                        format!("{} is not a cell, table or name here", text.trim())
                    })?;
                Response::Location {
                    sheet: found.sheet,
                    range: found.range,
                }
            }
            Request::CalcInsertRows { sheet, at, count } => {
                let shift = shift_of(&sheet, Axis::Rows, at, count);
                self.calc_shift("Insert rows", shift, |c| c.insert_rows(&sheet, at, count))?
            }
            Request::CalcDeleteRows { sheet, at, count } => {
                let shift = shift_of(&sheet, Axis::Rows, at, -count);
                self.calc_shift("Delete rows", shift, |c| c.delete_rows(&sheet, at, count))?
            }
            Request::CalcInsertColumns { sheet, at, count } => {
                let shift = shift_of(&sheet, Axis::Columns, at, count);
                self.calc_shift("Insert columns", shift, |c| {
                    c.insert_columns(&sheet, at, count)
                })?
            }
            Request::CalcDeleteColumns { sheet, at, count } => {
                let shift = shift_of(&sheet, Axis::Columns, at, -count);
                self.calc_shift("Delete columns", shift, |c| {
                    c.delete_columns(&sheet, at, count)
                })?
            }
            Request::CalcSetSize {
                sheet,
                columns,
                from,
                to,
                size,
            } => {
                let label = if columns {
                    "Column width"
                } else {
                    "Row height"
                };
                self.calc_change(label, |c| {
                    if columns {
                        c.set_column_width(&sheet, from, to, size)
                    } else {
                        c.set_row_height(&sheet, from, to, size)
                    }
                })?;
                self.calc_changed(false, None)
            }
            Request::CalcSetHidden {
                sheet,
                columns,
                from,
                to,
                hidden,
            } => {
                let label = if hidden { "Hide" } else { "Show" };
                self.calc_change(label, |c| c.set_hidden(&sheet, columns, from, to, hidden))?;
                self.calc_changed(false, None)
            }
            Request::CalcFreeze {
                sheet,
                rows,
                columns,
            } => {
                self.calc_change("Freeze panes", |c| c.set_freeze(&sheet, rows, columns))?;
                self.calc_changed(false, None)
            }
            Request::CalcMerge {
                sheet,
                range,
                change,
            } => {
                let label = if change == MergeChange::Unmerge {
                    "Unmerge cells"
                } else {
                    "Merge cells"
                };
                let gone = self.calc_change(label, |c| c.merge_range(&sheet, range, change))?;
                let message = (gone > 0).then(|| {
                    format!(
                        "A merged cell keeps its first content; {} cleared. Undo brings {} back.",
                        plural(gone, "other cell was", "other cells were"),
                        if gone == 1 { "it" } else { "them" }
                    )
                });
                self.calc_changed(false, message)
            }
            Request::CalcFormat {
                sheet,
                range,
                change,
            } => {
                self.calc_change("Format cells", |c| c.format_range(&sheet, range, &change))?;
                self.calc_changed(false, None)
            }
            Request::CalcUnsupported => Response::Functions {
                names: self.doc.calc.unsupported_functions().into_iter().collect(),
            },
            _ => return Err("not a Calc request".into()),
        })
    }
}
