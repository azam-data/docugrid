//! Document settings (Phase MD): the values, such as the period, that give
//! each document of the file its own numbers from the shared data.
//!
//! A live value and a Calc formula read a setting themselves
//! ([`docugrid_calc::SettingValues`]). A Data view that reads one, in its own
//! steps or through what it is built on, is worked out once for each
//! document. Its rows are kept by document ([`SettingRows`]) and saved in
//! `setting_rows.json`, so that opening another document needs no data
//! engine and no linked files. Calc's tables and the charts hold the rows of
//! the open document: [`Session::settle_settings`] sees to that before
//! anything is shown.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use dgd_dataworker::duck::Rows;
use dgd_vault::Package;
use docugrid_ast::{Command, Document, DocumentId, Setting, SettingValue, Transaction, setting};
use docugrid_calc::{MAX_CALC_ROWS, MAX_TABLE_COLUMNS};
use docugrid_pipeline::{DataQueries, Id, Pipeline};
use serde::{Deserialize, Serialize};

use crate::docsettings::{calc_values, step_value};

use super::{Host, OpenDoc, Response, Result, SEND_TO_CALC_MAX_ROWS, Session};

/// The part of the package with the kept rows.
pub(super) const SETTING_ROWS_PART: &str = "setting_rows.json";
/// Largest such part. What doesn't fit isn't saved, and is worked out again
/// when its document is opened.
const MAX_PART_BYTES: usize = 32 * 1024 * 1024;

/// One document's rows of the views that read its settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Kept {
    /// The settings they were worked out with: those that count, sorted.
    settings: Vec<Setting>,
    views: BTreeMap<String, Rows>,
}

/// The rows of every document that has some.
pub(super) type KeptRows = BTreeMap<DocumentId, Kept>;

/// Rough memory use of kept rows in bytes.
pub(super) fn rows_size(kept: &KeptRows) -> usize {
    let tables = kept.values().flat_map(|k| k.views.values());
    tables.map(|t| t.rows.len() * t.columns.len() * 32).sum()
}

/// The rows of every document, and whose Calc and the charts hold now.
#[derive(Debug, Clone)]
pub(super) struct SettingRows {
    /// Shared with the undo steps until it changes.
    kept: Arc<KeptRows>,
    /// The document whose rows are in Calc's tables and the charts; `None`
    /// when an undo there may have put back another's.
    placed: Option<DocumentId>,
    /// The settings that Calc and the views read now.
    settings: Vec<Setting>,
    /// Which views there are, or what they read, may have changed.
    check: bool,
    /// Why the open document lacks numbers of its own; no export until then.
    problems: Vec<String>,
    /// Counts the times rows were put in place, so that a Calc undo step
    /// knows whether its copy of the workbook has those of now.
    placings: u64,
}

impl Default for SettingRows {
    fn default() -> Self {
        Self {
            kept: Arc::default(),
            placed: None,
            settings: Vec::new(),
            check: true,
            problems: Vec::new(),
            placings: 0,
        }
    }
}

impl SettingRows {
    /// Those saved in `package`, whose workbook has the open document's.
    pub(super) fn read(package: &Package) -> Result<Self> {
        let damaged = |why: &str| format!("{SETTING_ROWS_PART}: {why}");
        let kept: KeptRows = match package.part(SETTING_ROWS_PART) {
            None => BTreeMap::new(),
            Some(json) if json.len() > MAX_PART_BYTES => return Err(damaged("too large")),
            Some(json) => serde_json::from_slice(json).map_err(|e| damaged(&e.to_string()))?,
        };
        let fits = |rows: &Rows| {
            let width = rows.columns.len();
            (1..=MAX_TABLE_COLUMNS).contains(&width)
                && rows.rows.len() <= MAX_CALC_ROWS
                && rows.rows.iter().all(|r| r.len() == width)
        };
        if !kept.values().flat_map(|k| k.views.values()).all(fits) {
            return Err(damaged("a view's rows are not a table"));
        }
        Ok(Self {
            kept: Arc::new(kept),
            placed: Some(package.open_id().clone()),
            ..Self::default()
        })
    }

    pub(super) fn placings(&self) -> u64 {
        self.placings
    }

    pub(super) fn kept_rows(&self) -> Arc<KeptRows> {
        Arc::clone(&self.kept)
    }

    /// Puts back the rows of an undo step, which gets those of now.
    pub(super) fn swap_rows(&mut self, rows: &mut Arc<KeptRows>) {
        std::mem::swap(&mut self.kept, rows);
        self.placed = None;
        self.check = true;
    }

    /// Puts back what was kept for `id`, after its document was shown with
    /// other settings.
    fn put_back(&mut self, id: &DocumentId, kept: Option<Kept>) {
        let all = Arc::make_mut(&mut self.kept);
        match kept {
            Some(kept) => all.insert(id.clone(), kept),
            None => all.remove(id),
        };
        self.placed = None;
        self.check = true;
    }

    /// Calc was put back to a step with other rows in place.
    pub(super) fn misplaced(&mut self) {
        self.placed = None;
    }

    /// Has the open document's rows looked at again.
    pub(super) fn recheck(&mut self) {
        self.check = true;
    }

    pub(super) fn problems(&self) -> &[String] {
        &self.problems
    }

    /// The rows kept for `id`, emptied if they are of other settings. Those
    /// of a document with the same settings will do.
    fn of(&mut self, id: &DocumentId, settings: &[Setting]) -> &mut Kept {
        if self.kept.get(id).is_none_or(|k| k.settings != settings) {
            let same = self.kept.values().find(|k| k.settings == settings);
            let kept = same.cloned().unwrap_or_else(|| Kept {
                settings: settings.to_vec(),
                views: BTreeMap::new(),
            });
            Arc::make_mut(&mut self.kept).insert(id.clone(), kept);
        }
        Arc::make_mut(&mut self.kept).entry(id.clone()).or_default()
    }
}

impl OpenDoc {
    /// The queries with the settings that count now, for the data engine.
    pub(super) fn queries_with_settings(&self) -> DataQueries {
        self.put_settings_in(&self.queries)
    }

    /// `queries` with those settings.
    pub(super) fn put_settings_in(&self, queries: &DataQueries) -> DataQueries {
        let settings = &self.setting_rows.settings;
        queries.with_settings(|name| setting(settings, name).map(|s| step_value(&s.value)))
    }

    /// The settings of `document` that its numbers depend on, in one order.
    fn settings_that_count(&self, document: &Document) -> Vec<Setting> {
        // Which ones a formula reads makes little difference: any may feed a
        // table that a view reads.
        let all = self.calc.reads_settings();
        let read: BTreeSet<String> = self.queries.pipelines.iter().flat_map(names_read).collect();
        let mut settings: Vec<Setting> = document.settings.clone();
        for s in &mut settings {
            s.name = s.name.to_lowercase();
        }
        settings.retain(|s| all || read.contains(&s.name));
        settings.sort_by(|a, b| a.name.cmp(&b.name));
        settings
    }

    /// Settings that a view, a formula or another document has and the open
    /// document hasn't.
    pub(super) fn missing_settings(&self) -> Vec<String> {
        let views = self.queries.pipelines.iter();
        let names = views
            .flat_map(Pipeline::settings_read)
            .chain(self.calc.missing_settings())
            .chain(
                self.other_documents()
                    .flat_map(|(_, d)| d.settings.iter().map(|s| s.name.clone())),
            );
        let own = &self.document().settings;
        let missing: BTreeMap<String, String> = names
            .filter(|n| setting(own, n).is_none())
            .map(|n| (n.to_lowercase(), n))
            .collect();
        missing.into_values().collect()
    }

    /// The saved form of the kept rows of `views`; `None` when there are
    /// none.
    pub(super) fn setting_rows_part(&self, views: &[Id]) -> Result<Option<Vec<u8>>> {
        let mut parts = Vec::new();
        let mut size = 0;
        // The open document first: the others give way.
        for (id, _) in self.package.documents() {
            let Some(kept) = self.setting_rows.kept.get(id) else {
                continue;
            };
            let mut kept = kept.clone();
            kept.views
                .retain(|v, _| views.iter().any(|id| id.as_str() == v));
            if kept.views.is_empty() {
                continue;
            }
            let id = serde_json::to_string(id).map_err(|e| e.to_string())?;
            let json = serde_json::to_string(&kept).map_err(|e| e.to_string())?;
            size += id.len() + json.len() + 2;
            if size >= MAX_PART_BYTES {
                break;
            }
            parts.push(format!("{id}:{json}"));
        }
        Ok((!parts.is_empty()).then(|| format!("{{{}}}", parts.join(",")).into_bytes()))
    }
}

/// The settings a view's own steps read, in lower case.
fn names_read(view: &Pipeline) -> impl Iterator<Item = String> + use<> {
    view.settings_read().into_iter().map(|n| n.to_lowercase())
}

impl<H: Host> Session<H> {
    /// Sets a setting of the open document, or takes it away, as one step of
    /// its undo.
    pub(super) fn set_document_setting(
        &mut self,
        name: &str,
        value: Option<SettingValue>,
    ) -> Result<Response> {
        let name = name.trim();
        if value.is_some() && self.doc.calc.table(docugrid_ast::SETTINGS_TABLE).is_some() {
            return Err(
                "Calc has a table named Settings, the name that document settings go by. Rename the table first."
                    .into(),
            );
        }
        let mut settings = self.doc.document().settings.clone();
        let at = settings.iter().position(|s| s.is_called(name));
        let label = match (at, value) {
            (None, None) => return Err(format!("this document has no setting named {name}")),
            (Some(at), None) => format!("Remove setting {}", settings.remove(at).name),
            (at, Some(value)) => {
                let new = Setting {
                    name: name.to_owned(),
                    value,
                };
                match at {
                    Some(at) => settings[at] = new,
                    None => settings.push(new),
                }
                format!("Set {name}")
            }
        };
        let edit = Transaction {
            label,
            commands: vec![Command::SetSettings { settings }],
            coalesce: None,
        };
        let document = self.doc.package.document_mut();
        self.doc
            .history
            .apply(document, edit)
            .map_err(|e| e.to_string())?;
        self.doc.changes.mark();
        Ok(self.document_response())
    }

    /// Whether the view `id` gives each document rows of its own: it reads a
    /// setting, or something it is built on does.
    pub(super) fn reads_settings(&self, id: &Id) -> bool {
        let behind = self.behind(id);
        let views = behind
            .views
            .iter()
            .filter_map(|v| self.doc.queries.pipeline(v));
        (!behind.tables.is_empty() && self.doc.calc.reads_settings())
            || views.into_iter().any(|v| !v.settings_read().is_empty())
    }

    /// The views that do and that fill a Calc table or a chart, each after
    /// those it reads.
    pub(super) fn setting_views(&self) -> Result<Vec<Id>> {
        let tables = self.refresh_order()?.into_iter().map(|(_, view)| view);
        let charts = self.doc.charts.bindings.values();
        let charts = charts.filter_map(|b| b.view.clone());
        let mut views: Vec<Id> = Vec::new();
        for view in tables.chain(charts).filter_map(|v| Id::new(&v).ok()) {
            if !views.contains(&view)
                && self.doc.queries.pipeline(&view).is_some()
                && self.reads_settings(&view)
            {
                views.push(view);
            }
        }
        Ok(views)
    }

    /// Has Calc and the views read the settings of document `id`.
    fn read_settings_of(&mut self, id: &DocumentId) {
        let Some(document) = self.doc.package.document_of(id) else {
            return;
        };
        let values = calc_values(&document.settings);
        self.doc.setting_rows.settings = document.settings.clone();
        if self.doc.calc.set_settings(values) {
            self.recalculate();
        }
    }

    /// Sees to it that Calc's tables and the charts show the open document's
    /// own numbers. Quick when nothing they depend on has changed.
    pub(super) fn settle_settings(&mut self) {
        let known = &self.doc.setting_rows;
        let open = self.doc.package.open_id();
        if !known.check
            && known.placed.as_ref() == Some(open)
            && known.settings == self.doc.document().settings
        {
            return;
        }
        let open = open.clone();
        self.doc.setting_rows.check = false;
        self.doc.setting_rows.problems = self.work_out(&open, false);
    }

    /// Puts the rows of document `id` in Calc and the charts: those kept,
    /// and worked out where there are none or, `afresh`, all of them.
    /// Returns what went wrong.
    pub(super) fn work_out(&mut self, id: &DocumentId, afresh: bool) -> Vec<String> {
        self.read_settings_of(id);
        let views = match self.setting_views() {
            Ok(views) => views,
            Err(e) => return vec![e],
        };
        let Some(document) = self.doc.package.document_of(id) else {
            return Vec::new();
        };
        let settings = self.doc.settings_that_count(document);
        let in_place = self.doc.setting_rows.placed.as_ref() == Some(id)
            && self
                .doc
                .setting_rows
                .kept
                .get(id)
                .is_some_and(|k| k.settings == settings);
        let mut problems = Vec::new();
        for view in views {
            let kept = self
                .doc
                .setting_rows
                .of(id, &settings)
                .views
                .get(view.as_str());
            if in_place && !afresh && kept.is_some() {
                continue;
            }
            let kept = kept.cloned();
            let rows = match kept {
                Some(rows) if !afresh => Ok(rows),
                // A refresh that fails leaves the numbers as they were.
                kept => self.view_table(&view).or_else(|e| match kept {
                    Some(rows) => {
                        problems.push(self.named_problem(&view, &e));
                        Ok(rows)
                    }
                    None => Err(e),
                }),
            };
            let placed = rows.and_then(|rows| {
                self.put_rows(&view, &rows)?;
                Ok(rows)
            });
            let kept = &mut self.doc.setting_rows.of(id, &settings).views;
            match placed {
                Ok(rows) => {
                    kept.insert(view.to_string(), rows);
                }
                Err(e) => {
                    kept.remove(view.as_str());
                    problems.push(self.named_problem(&view, &e));
                }
            }
        }
        self.doc.setting_rows.placed = Some(id.clone());
        problems
    }

    /// Has `look` see the open document once with each of `settings` in place
    /// of its own, and with the numbers they give; it gets which one it is
    /// and what is wrong with those numbers. Then, also after an error of
    /// `look`, all is as it was: nothing of it is kept, saved or undone.
    pub(super) fn with_settings<E>(
        &mut self,
        settings: impl IntoIterator<Item = Vec<Setting>>,
        mut look: impl FnMut(&mut Self, usize, Vec<String>) -> std::result::Result<(), E>,
    ) -> std::result::Result<(), E> {
        let open = self.doc.package.open_id().clone();
        let own = self.doc.document().settings.clone();
        let kept = self.doc.setting_rows.kept.get(&open).cloned();
        let seen = settings.into_iter().enumerate().try_for_each(|(n, given)| {
            self.doc.package.document_mut().settings = given;
            let missing = self.work_out(&open, false);
            look(self, n, missing)
        });
        self.doc.package.document_mut().settings = own;
        self.doc.setting_rows.put_back(&open, kept);
        self.settle_settings();
        seen
    }

    fn named_problem(&self, view: &Id, problem: &str) -> String {
        format!("{}: {problem}", super::table_label(&self.doc.queries, view))
    }

    /// Works out every document's rows again; the open one's last, so that
    /// they stay in place. Returns what went wrong.
    pub(super) fn refresh_setting_rows(&mut self) -> Vec<String> {
        let open = self.doc.package.open_id().clone();
        let others: Vec<DocumentId> = self
            .doc
            .other_documents()
            .map(|(id, _)| id.clone())
            .collect();
        let mut problems = Vec::new();
        if self.setting_views().is_ok_and(|views| !views.is_empty()) {
            for id in others {
                let label = self.doc.document_label(&id);
                let wrong = self.work_out(&id, true);
                problems.extend(wrong.into_iter().map(|p| format!("{label}: {p}")));
            }
        }
        problems.extend(self.work_out(&open, true));
        // Whether the open document lacks any is looked at next.
        self.doc.setting_rows.check = true;
        problems
    }

    /// Keeps the rows just worked out for the open document, if they depend
    /// on its settings.
    pub(super) fn keep_rows(&mut self, view: &Id, rows: &Rows) {
        if !self.reads_settings(view) {
            return;
        }
        let open = self.doc.package.open_id().clone();
        let settings = self.doc.settings_that_count(self.doc.document());
        let kept = &mut self.doc.setting_rows.of(&open, &settings).views;
        kept.insert(view.to_string(), rows.clone());
        self.doc.setting_rows.check = true;
    }

    /// The other documents' rows of the views in `changed`, and of those
    /// that read them, are of the old steps: forgets them.
    pub(super) fn forget_rows(&mut self, changed: &BTreeSet<Id>) {
        self.doc.setting_rows.check = true;
        let stale: BTreeSet<String> = self
            .doc
            .setting_rows
            .kept
            .values()
            .flat_map(|k| k.views.keys())
            .filter(|v| Id::new(v).is_ok_and(|v| !self.behind(&v).views.is_disjoint(changed)))
            .cloned()
            .collect();
        if stale.is_empty() {
            return;
        }
        let open = self.doc.package.open_id().clone();
        for (id, kept) in Arc::make_mut(&mut self.doc.setting_rows.kept) {
            if *id != open {
                kept.views.retain(|v, _| !stale.contains(v));
            }
        }
    }

    /// A view's rows as a Calc table takes them.
    fn view_table(&mut self, view: &Id) -> Result<Rows> {
        self.view_rows(view, SEND_TO_CALC_MAX_ROWS)?
            .map_err(|(rows, limit)| format!("{rows} rows is over the {limit}-row limit"))
    }

    /// Fills the Calc tables and the charts that read `view`.
    fn put_rows(&mut self, view: &Id, rows: &Rows) -> Result<()> {
        self.doc.setting_rows.placings += 1;
        let fed = |t: &&docugrid_calc::TableGeometry| t.source.as_deref() == Some(view.as_str());
        let tables: Vec<String> = self
            .doc
            .calc
            .tables()
            .filter(fed)
            .map(|t| t.name.clone())
            .collect();
        for table in &tables {
            self.load_table(table, view, rows.clone())?;
        }
        if !tables.is_empty() {
            self.recalculate();
        }
        let set = &mut self.doc.charts;
        for (id, binding) in &set.bindings {
            if binding.view.as_deref() == Some(view.as_str())
                && let Some(chart) = set.charts.get_mut(id)
            {
                let mut next = chart.clone();
                super::fill_from_rows(rows, binding, &mut next)
                    .and_then(|_| next.validate().map_err(|e| e.to_string()))
                    .map_err(|e| format!("chart {}: {e}", next.name.as_deref().unwrap_or(id)))?;
                *chart = next;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "settings_ops_tests.rs"]
pub(super) mod tests;
