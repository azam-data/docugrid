//! Undo for the whole file (gap fix 2, 2026-12-30): one list of steps, the
//! newest first, whatever part of the file a step changed.
//!
//! What changes only the text of a document is a step of that document's
//! [`History`]. All else (Calc, charts, look, data, the list of documents)
//! is a [`FileStep`] here, made by [`Session::file_step`], which keeps the
//! parts of the file that the change touched, as they were. A step that
//! changed text too has its text half in the document's history, with the
//! same stamp; the two halves are only undone and redone together.
//!
//! Stamps ([`next_stamp`]) put all steps in one order. `undo` takes back the
//! newest step that can be, `redo` makes the oldest undone one again. A step
//! out of that order (`calc_undo`, `data_sql_undo`) is taken back only when
//! no later one changed the same parts ([`Parts::meets`]), so that undoing
//! one step never takes away another's work.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;

use docugrid_ast::{Block, Document, DocumentId, DocumentList, History, next_stamp};
use docugrid_calc::CalcSnapshot;
use docugrid_charts::ChartSet;
use docugrid_pipeline::{DataQueries, Id, TrustGate};
use docugrid_typeset::Theme;

use super::calc_ops::Followed;
use super::documents_ops::Follow;
use super::safety_ops::Changes;
use super::settings_ops::KeptRows;
use super::{OpenDoc, Result, Session};
use crate::host::Host;
use crate::ipc::{Response, UndoneView};

/// Most steps kept here (a document's text has a limit of its own).
const MAX_STEPS: usize = 100;
/// Most memory the steps to undo may hold.
const MAX_BYTES: usize = 256 * 1024 * 1024;

/// SQL tables' bytes and pasted texts are shared with the open file, not
/// copied, until one of them changes.
pub(super) type Snapshots = BTreeMap<Id, Arc<Vec<u8>>>;
pub(super) type Pasted = BTreeMap<String, Arc<str>>;

/// The Data panel's part of the file. The change log is not among it: it
/// says what was done, undone or not.
#[derive(Clone)]
struct Data {
    queries: DataQueries,
    snapshots: Snapshots,
    pasted: Pasted,
    /// Which linked files and SQL views were approved: a source that comes
    /// back is as trusted as it was.
    trust: TrustGate,
}

impl Data {
    fn of(doc: &OpenDoc) -> Self {
        let mut queries = doc.queries.clone();
        queries.change_log.clear();
        Self {
            queries,
            snapshots: doc.snapshots.clone(),
            pasted: doc.pasted.clone(),
            trust: doc.trust.clone(),
        }
    }

    fn differs(&self, now: &Self) -> bool {
        self.queries != now.queries
            || self.pasted != now.pasted
            || self.snapshots.len() != now.snapshots.len()
            || self.snapshots.iter().any(|(id, bytes)| {
                now.snapshots
                    .get(id)
                    .is_none_or(|b| !Arc::ptr_eq(b, bytes) && b != bytes)
            })
    }
}

/// The marks of sample figures of each document.
type SampleMarks = BTreeMap<DocumentId, Vec<String>>;

fn sample_marks(doc: &OpenDoc) -> SampleMarks {
    let documents = doc.package.documents();
    documents
        .map(|(id, d)| (id.clone(), d.sample_data.clone()))
        .collect()
}

/// The parts of the file that a step changed, as they are on its other
/// side: before it (to undo it), or after it (to redo it).
#[derive(Default, Clone)]
struct Parts {
    calc: Option<CalcSnapshot>,
    charts: Option<ChartSet>,
    theme: Option<Theme>,
    data: Option<Data>,
    /// The rows of views that read document settings.
    rows: Option<Arc<KeptRows>>,
    list: Option<DocumentList>,
    samples: Option<SampleMarks>,
    /// A document's whole text with its steps, after going back to a
    /// version.
    text: Option<Box<(DocumentId, Document, History)>>,
}

impl Parts {
    fn is_empty(&self) -> bool {
        self.names().is_empty()
    }

    /// What changed, in the words of the `undo` answer. Charts follow Calc's
    /// tables, so the two go together.
    fn names(&self) -> Vec<&'static str> {
        let parts = [
            (self.calc.is_some() || self.charts.is_some(), "calc"),
            (self.data.is_some(), "data"),
            (self.theme.is_some(), "look"),
            (self.list.is_some(), "documents"),
            (self.samples.is_some(), "sample_figures"),
            (self.rows.is_some(), "rows"),
            (self.text.is_some(), "text"),
        ];
        let changed = parts.into_iter().filter(|(some, _)| *some);
        changed.map(|(_, name)| name).collect()
    }

    /// Whether both have a part of the file.
    fn meets(&self, other: &Self) -> bool {
        let others = other.names();
        self.names().iter().any(|n| others.contains(n))
    }

    /// Rough memory use in bytes. What is shared with a step that is `seen`
    /// already costs nothing.
    fn size(&self, seen: &mut HashSet<*const u8>) -> usize {
        let mut size = self.calc.as_ref().map_or(0, CalcSnapshot::size);
        size += self.charts.as_ref().map_or(0, |c| c.charts.len() * 4096);
        if let Some(d) = &self.data {
            let tables = d.snapshots.values().map(|b| (b.as_ptr(), b.len()));
            let texts = d.pasted.values().map(|t| (t.as_ptr(), t.len()));
            let new = tables.chain(texts).filter(|(at, _)| seen.insert(*at));
            size += new.map(|(_, len)| len).sum::<usize>();
        }
        if let Some(rows) = &self.rows
            && seen.insert(Arc::as_ptr(rows).cast())
        {
            size += super::settings_ops::rows_size(rows);
        }
        if let Some(text) = &self.text {
            let blocks = text.1.sections.iter().map(|s| s.blocks.len());
            size += blocks.sum::<usize>() * 1024;
        }
        size
    }
}

/// One change to more than a document's text.
#[derive(Clone)]
struct FileStep {
    label: String,
    /// When it was made; its text half has the same stamp.
    at: u64,
    parts: Parts,
    /// The document whose text it changed too.
    text: Option<DocumentId>,
    /// The rename, or the rows or columns inserted or deleted, that the
    /// other documents follow both ways.
    followed: Option<Followed>,
    /// Of a change to a SQL table: what it did, for the change log.
    sql: Option<SqlNote>,
    /// Which rows of views that read document settings its copies have
    /// (`SettingRows::placings`).
    placings: u64,
}

/// What a change to a SQL table did.
#[derive(Clone)]
pub(super) struct SqlNote {
    pub source: Id,
    pub what: String,
}

/// The steps, and those undone (session only). They are shared with the copy
/// of the file that a dry run works on; a step is copied when it is turned.
#[derive(Default, Clone)]
pub(super) struct Timeline {
    /// The newest last.
    undo: Vec<Arc<FileStep>>,
    /// The next to be made again last: the oldest.
    redo: Vec<Arc<FileStep>>,
    /// When the last undo or redo of a step here was: text changed after it
    /// means that nothing can be redone.
    undone: u64,
    /// When the last step here was made, also one that came to nothing.
    made: u64,
    /// A step is being made: what it is made of is not a step of its own.
    inside: bool,
}

/// What a command may change, beside parts that are cheap to keep.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Copies {
    /// Not Calc.
    NoCalc,
    /// Calc, for which a copy of the workbook is kept.
    Calc,
    /// Calc, or perhaps nothing at all: that is looked at after it.
    MaybeCalc,
}

/// The file as it was before a step.
pub(super) struct Before {
    stamp: u64,
    copies: Copies,
    placings: u64,
    changes: Changes,
    parts: Parts,
}

/// The next step to undo or redo.
enum Next {
    /// A step of the open document's own history.
    Text,
    /// The one at this place in [`Timeline`].
    File(usize),
}

impl Timeline {
    fn steps(&self, back: bool) -> &[Arc<FileStep>] {
        if back { &self.undo } else { &self.redo }
    }

    pub(super) fn has_sql(&self) -> bool {
        self.undo.iter().any(|s| s.sql.is_some())
    }

    /// Whether a step needs the documents `ids`, kept aside, to be undone or
    /// redone.
    pub(super) fn needs(&self, ids: &BTreeSet<DocumentId>) -> bool {
        let lists = self.undo.iter().chain(&self.redo);
        lists
            .filter_map(|s| s.parts.list.as_ref())
            .any(|list| list.entries().any(|e| ids.contains(&e.id)))
    }

    /// Steps that also changed one of `documents`, which are gone for good,
    /// are from now on without it.
    pub(super) fn unlink(&mut self, documents: &BTreeSet<DocumentId>) {
        for step in self.undo.iter_mut().chain(&mut self.redo) {
            if step.text.as_ref().is_some_and(|id| documents.contains(id)) {
                Arc::make_mut(step).text = None;
            }
        }
    }

    /// Notes on the step just made what else has to be known of it.
    fn last(&mut self) -> Option<&mut FileStep> {
        self.undo.last_mut().map(Arc::make_mut)
    }

    pub(super) fn note_followed(&mut self, followed: Followed) {
        if let Some(step) = self.last() {
            step.followed = Some(followed);
        }
    }

    pub(super) fn note_sql(&mut self, note: SqlNote) {
        if let Some(step) = self.last() {
            step.sql = Some(note);
        }
    }
}

impl OpenDoc {
    /// A document of the file with its own steps.
    fn text_of(&mut self, id: &DocumentId) -> Option<(&mut History, &mut Document)> {
        if self.package.open_id() == id {
            return Some((&mut self.history, self.package.document_mut()));
        }
        let history = self.documents.history_of(id)?;
        let mut documents = self.package.documents_mut();
        let document = documents.find(|(i, _)| *i == id)?.1;
        Some((history, document))
    }

    /// Every document's history, also of those kept aside.
    fn histories(&mut self) -> impl Iterator<Item = &mut History> {
        std::iter::once(&mut self.history).chain(self.documents.histories())
    }

    /// Nothing can be redone after a new change.
    fn clear_redo(&mut self) {
        self.timeline.redo.clear();
        self.histories().for_each(History::clear_redo);
        self.tidy_deleted();
    }

    /// Text typed since the last undo: what was undone can't be redone.
    fn settle_redo(&mut self) {
        if self.timeline.redo.is_empty() {
            return;
        }
        let undone = self.timeline.undone;
        if self.histories().any(|h| h.changed() > undone) {
            self.clear_redo();
        }
    }

    /// Why step `n` can't be undone (`back`) or redone now.
    fn blocked(&self, n: usize, back: bool) -> Option<String> {
        let verb = if back { "undo" } else { "redo" };
        let steps = self.timeline.steps(back);
        let step = &steps[n];
        let mut others = steps[n + 1..].iter().rev();
        if let Some(other) = others.find(|o| o.parts.meets(&step.parts)) {
            return Some(format!(
                "\"{}\" changed the same things as \"{}\"; {verb} that first",
                other.label, step.label
            ));
        }
        // Undoing it takes documents away: not with what was typed in them.
        if back && let Some(list) = &step.parts.list {
            let stays: BTreeSet<&DocumentId> = list.entries().map(|e| &e.id).collect();
            let typed = |id: &&DocumentId| {
                let history = if self.package.open_id() == *id {
                    Some(&self.history)
                } else {
                    self.documents.known_history(id)
                };
                let at = history.and_then(History::undo_at);
                at.is_some_and(|at| at > step.at)
            };
            let mut going = self.package.documents().map(|(id, _)| id);
            if let Some(id) = going.find(|id| !stays.contains(id) && typed(id)) {
                return Some(format!(
                    "The document {} has been edited since \"{}\"; open it and undo those edits first",
                    self.document_label(id),
                    step.label
                ));
            }
        }
        // Going back to a version took the text as a whole: what was typed
        // after it would go too.
        if let Some(text) = &step.parts.text {
            let id = &text.0;
            let history = if self.package.open_id() == id {
                Some(&self.history)
            } else {
                self.documents.known_history(id)
            };
            if back && history.is_none_or(|h| h.can_undo()) {
                return Some(format!(
                    "The document {} has been edited since \"{}\"; open it and undo those edits first",
                    self.document_label(id),
                    step.label
                ));
            }
        }
        let id = step.text.as_ref()?;
        if self.package.document_of(id).is_none() {
            return Some(format!(
                "\"{}\" also changed a document that was deleted; bring it back to {verb} it",
                step.label
            ));
        }
        let open = self.package.open_id() == id;
        let history = if open {
            Some(&self.history)
        } else {
            self.documents.known_history(id)
        };
        let at = history.and_then(|h| if back { h.undo_at() } else { h.redo_at() });
        if at == Some(step.at) {
            return None;
        }
        Some(match (open, back) {
            (true, true) => format!(
                "\"{}\" also changed the report, which has been edited since; undo those edits in the document first",
                step.label
            ),
            (true, false) => format!(
                "\"{}\" also changed the report, which has been edited since, so it cannot be redone",
                step.label
            ),
            (false, _) => format!(
                "\"{}\" also changed the document {}, which has been edited since; open it and {verb} those edits first",
                step.label,
                self.document_label(id)
            ),
        })
    }

    /// The next step to undo (`back`) or redo with the open document in
    /// view: the newest, or oldest undone. One that has to wait for another
    /// document leaves the text of this one, but no older step here: the
    /// error says what it waits for when that is all there is.
    fn next(&self, back: bool) -> Result<Option<Next>> {
        let steps = self.timeline.steps(back);
        let history = &self.history;
        let text = if back {
            history.undo_at()
        } else {
            history.redo_at()
        };
        // Half of a step here is no step by itself.
        let open = self.package.open_id();
        let whole = |at: &u64| {
            let half = |s: &Arc<FileStep>| s.at == *at && s.text.as_ref() == Some(open);
            !steps.iter().any(half)
        };
        let text = text.filter(whole);
        // The last one there is the next in order.
        let file = steps.len().checked_sub(1);
        let file = file.filter(|n| text.is_none_or(|at| (at > steps[*n].at) != back));
        let why = match file.map(|n| (n, self.blocked(n, back))) {
            Some((n, None)) => return Ok(Some(Next::File(n))),
            Some((_, why)) => why,
            None => None,
        };
        match (text, why) {
            (Some(_), _) => Ok(Some(Next::Text)),
            (None, Some(why)) => Err(why),
            (None, None) => Ok(None),
        }
    }

    /// The label of the step that `undo` or `redo` would act on.
    pub(super) fn next_label(&mut self, back: bool) -> Option<String> {
        self.settle_redo();
        match self.next(back) {
            Ok(Some(Next::File(n))) => Some(self.timeline.steps(back)[n].label.clone()),
            Ok(Some(Next::Text)) if back => self.history.undo_label().map(str::to_owned),
            Ok(Some(Next::Text)) => self.history.redo_label().map(str::to_owned),
            Ok(None) | Err(_) => None,
        }
    }

    /// The place of the last step that changed Calc or the charts.
    fn calc_step(&self, back: bool) -> Option<usize> {
        let steps = self.timeline.steps(back);
        steps
            .iter()
            .rposition(|s| s.parts.calc.is_some() || s.parts.charts.is_some())
    }

    pub(super) fn calc_label(&mut self, back: bool) -> Option<String> {
        self.settle_redo();
        let n = self.calc_step(back)?;
        Some(self.timeline.steps(back)[n].label.clone())
    }

    /// Keeps the steps within their limits, the newest longest.
    fn trim_steps(&mut self) {
        loop {
            let steps = &self.timeline.undo;
            let mut seen = HashSet::new();
            let size: usize = steps.iter().map(|s| s.parts.size(&mut seen)).sum();
            if steps.len() <= MAX_STEPS && (steps.len() <= 1 || size <= MAX_BYTES) {
                return;
            }
            let gone = self.timeline.undo.remove(0);
            // The other half can't be undone alone.
            if let Some(id) = &gone.text
                && let Some((history, _)) = self.text_of(id)
            {
                history.forget_until(gone.at);
            }
        }
    }

    /// The label of the newest step here, when it was made after `stamp`.
    pub(super) fn label_since(&self, stamp: u64) -> Option<&str> {
        let step = self.timeline.undo.last().filter(|s| s.at > stamp)?;
        Some(&step.label)
    }

    /// The change in Calc that the documents followed, when it was made after
    /// `stamp`, or taken back (`back`) or made again by an undo after it.
    pub(super) fn followed_since(&self, stamp: u64, back: Option<bool>) -> Option<Follow<'_>> {
        let steps = &self.timeline;
        let step = match back {
            None => steps.undo.last().filter(|s| s.at > stamp),
            Some(_) if steps.undone < stamp => None,
            Some(true) => steps.redo.last(),
            Some(false) => steps.undo.last(),
        };
        Some(step?.followed.as_ref()?.follow(back == Some(true)))
    }

    /// The newest change that is a step, of any kind. For the check that
    /// every change is one.
    pub(super) fn last_step(&mut self) -> u64 {
        let texts = self.histories().map(|h| h.changed()).max().unwrap_or(0);
        texts.max(self.timeline.made).max(self.timeline.undone)
    }
}

impl<H: Host> Session<H> {
    /// Runs a change to the file as one undo step called `label`. After an
    /// error all is as it was. A step inside another is part of that.
    pub(super) fn file_step<T>(
        &mut self,
        label: &str,
        copies: Copies,
        change: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        if self.doc.timeline.inside {
            return change(self);
        }
        let before = self.start_step(copies);
        self.doc.timeline.inside = true;
        let done = change(self);
        self.doc.timeline.inside = false;
        match done {
            Ok(answer) => {
                self.finish_step(label, before);
                Ok(answer)
            }
            Err(e) => {
                self.take_back(before);
                Err(e)
            }
        }
    }

    /// Ends a step that put another text in place of a whole document's:
    /// `text` is that document as it was, with its own steps.
    pub(super) fn finish_whole(
        &mut self,
        mut before: Before,
        text: (DocumentId, Document, History),
    ) {
        before.parts.text = Some(Box::new(text));
        self.finish_step("Go back to a version", before);
    }

    pub(super) fn start_step(&mut self, copies: Copies) -> Before {
        let doc = &mut self.doc;
        // Typing goes on in a step of its own, after this one.
        doc.history.seal_step();
        Before {
            stamp: next_stamp(),
            copies,
            placings: doc.setting_rows.placings(),
            changes: doc.changes,
            parts: Parts {
                calc: (copies != Copies::NoCalc).then(|| doc.calc.snapshot()),
                charts: Some(doc.charts.clone()),
                theme: Some(doc.theme.clone()),
                data: Some(Data::of(doc)),
                rows: Some(doc.setting_rows.kept_rows()),
                list: Some(doc.package.list().clone()),
                samples: Some(sample_marks(doc)),
                text: None,
            },
        }
    }

    /// Keeps of `before` what is different now, as the newest step.
    pub(super) fn finish_step(&mut self, label: &str, before: Before) {
        let doc = &mut self.doc;
        let mut parts = before.parts;
        let open = doc.package.open_id().clone();
        let was_open = parts.list.as_ref().is_some_and(|l| l.open == open);
        let text = doc.history.undo_at();
        let text = text.filter(|at| was_open && *at > before.stamp);

        if before.copies == Copies::MaybeCalc {
            let now = doc.calc.snapshot();
            parts.calc.take_if(|calc| *calc == now);
        }
        parts.charts.take_if(|charts| *charts == doc.charts);
        parts.theme.take_if(|theme| *theme == doc.theme);
        parts.data.take_if(|data| !data.differs(&Data::of(doc)));
        let rows = doc.setting_rows.kept_rows();
        parts
            .rows
            .take_if(|kept| Arc::ptr_eq(kept, &rows) || **kept == *rows);
        // Going to another document alone is no change.
        let list = doc.package.list();
        parts.list.take_if(|l| l.groups == list.groups);
        let marks = sample_marks(doc);
        parts.samples.take_if(|samples| {
            let mut same = samples.iter();
            same.all(|(id, was)| marks.get(id).is_none_or(|now| now == was))
        });
        let at = text.unwrap_or_else(next_stamp);
        doc.timeline.made = at;
        if parts.is_empty() && text.is_none() {
            return;
        }
        doc.clear_redo();
        doc.timeline.undo.push(Arc::new(FileStep {
            label: label.to_owned(),
            at,
            parts,
            text: text.map(|_| open),
            followed: None,
            sql: None,
            placings: before.placings,
        }));
        doc.trim_steps();
        doc.tidy_deleted();
    }

    /// Puts the file back as it was before a step that failed.
    fn take_back(&mut self, before: Before) {
        let doc = &mut self.doc;
        let mut parts = before.parts;
        if let Some(list) = parts.list.take()
            && list != *doc.package.list()
        {
            let open = list.open.clone();
            let _ = doc.swap_list(list);
            let _ = doc.switch_to(&open);
        }
        if doc.history.undo_at().is_some_and(|at| at > before.stamp) {
            let _ = doc.history.undo(doc.package.document_mut());
            doc.history.clear_redo();
        }
        parts.data.take_if(|data| !data.differs(&Data::of(doc)));
        let rows = doc.setting_rows.kept_rows();
        parts.rows.take_if(|kept| Arc::ptr_eq(kept, &rows));
        let _ = self.swap_parts(&mut parts, before.placings);
        self.doc.tidy_deleted();
        self.doc.changes = before.changes;
    }

    /// Puts `parts` in the file and keeps in their place what was there.
    /// After an error nothing is changed.
    fn swap_parts(&mut self, parts: &mut Parts, placings: u64) -> Result<()> {
        let mut was = None;
        if let Some(calc) = &parts.calc {
            let now = self.doc.calc.snapshot();
            self.doc.calc.restore(calc).map_err(|e| e.to_string())?;
            was = Some(now);
        }
        if let Some(list) = &mut parts.list {
            match self.doc.swap_list(list.clone()) {
                Ok(now) => *list = now,
                Err(e) => {
                    if let Some(calc) = was {
                        let _ = self.doc.calc.restore(&calc);
                    }
                    return Err(e);
                }
            }
        }
        let calc = was.is_some();
        parts.calc = was;
        if let Some(text) = &mut parts.text
            && let Some((history, document)) = self.doc.text_of(&text.0)
        {
            std::mem::swap(document, &mut text.1);
            std::mem::swap(history, &mut text.2);
            if text.0 == *self.doc.package.open_id() {
                self.doc.document_replaced();
            }
        }
        if let Some(theme) = &mut parts.theme {
            std::mem::swap(&mut self.doc.theme, theme);
        }
        if let Some(data) = &mut parts.data {
            let now = Data::of(&self.doc);
            self.put_data(std::mem::replace(data, now));
        }
        // The copies may have another document's rows: the next look at the
        // state sees to them.
        if (calc || parts.charts.is_some()) && placings != self.doc.setting_rows.placings() {
            self.doc.setting_rows.misplaced();
        }
        if let Some(rows) = &mut parts.rows {
            self.doc.setting_rows.swap_rows(rows);
        }
        if let Some(charts) = &mut parts.charts {
            std::mem::swap(&mut self.doc.charts, charts);
        }
        if let Some(samples) = &mut parts.samples {
            let now = sample_marks(&self.doc);
            let samples = std::mem::replace(samples, now);
            for (id, document) in self.doc.package.documents_mut() {
                if let Some(marks) = samples.get(id) {
                    document.sample_data.clone_from(marks);
                }
            }
        }
        self.doc.samples = None;
        Ok(())
    }

    /// Puts the Data panel's part back; the change log stays.
    fn put_data(&mut self, data: Data) {
        let doc = &mut self.doc;
        let log = std::mem::take(&mut doc.queries.change_log);
        doc.queries = data.queries;
        doc.queries.change_log = log;
        doc.snapshots = data.snapshots;
        doc.pasted = data.pasted;
        doc.trust.sync(&doc.queries);
        for file in data.trust.linked_files().iter().filter(|f| f.approved) {
            let _ = doc.trust.approve(&file.source);
        }
        doc.setting_rows.recheck();
        // The worker loads every table again on the next run.
        self.stop_engine();
        self.sources_version += 1;
        self.data_revision += 1;
    }

    /// Undoes (`back`) or redoes the step at `n`. True when the open
    /// document's text changed.
    fn turn(&mut self, n: usize, back: bool) -> Result<(UndoneView, bool)> {
        if let Some(why) = self.doc.blocked(n, back) {
            return Err(why);
        }
        let timeline = &mut self.doc.timeline;
        let step = if back {
            timeline.undo.remove(n)
        } else {
            timeline.redo.remove(n)
        };
        let mut step = Arc::unwrap_or_clone(step);
        let turned = self.turn_step(&mut step, back);
        let step = Arc::new(step);
        let timeline = &mut self.doc.timeline;
        let undone = turned.is_ok() == back;
        if undone {
            // The oldest is last there.
            let n = timeline.redo.partition_point(|s| s.at > step.at);
            timeline.redo.insert(n, step);
        } else {
            let n = timeline.undo.partition_point(|s| s.at < step.at);
            timeline.undo.insert(n, step);
        }
        timeline.undone = next_stamp();
        if turned.is_ok() {
            self.doc.changes.mark();
        }
        turned
    }

    fn turn_step(&mut self, step: &mut FileStep, back: bool) -> Result<(UndoneView, bool)> {
        let open = self.doc.package.open_id().clone();
        if let Some(id) = &step.text {
            let (history, document) = self.doc.text_of(id).ok_or("that document is gone")?;
            if back {
                history.undo(document).map_err(|e| e.to_string())?;
            } else {
                history.redo(document).map_err(|e| e.to_string())?;
            }
            if *id != open {
                self.doc.edited_aside(id);
            }
        }
        let placings = self.doc.setting_rows.placings();
        if let Err(e) = self.swap_parts(&mut step.parts, step.placings) {
            if let Some((history, document)) =
                step.text.as_ref().and_then(|id| self.doc.text_of(id))
            {
                let _ = if back {
                    history.redo(document)
                } else {
                    history.undo(document)
                };
            }
            return Err(e);
        }
        step.placings = placings;
        let mut text = step.text.as_ref() == Some(&open) || step.parts.text.is_some();
        if let Some(followed) = &mut step.followed {
            text |= self.follow_again(followed, step.text.as_ref(), back);
        }
        text |= *self.doc.package.open_id() != open;
        if let (Some(sql), Some(data)) = (&step.sql, &step.parts.data) {
            let before = data.snapshots.get(&sql.source).cloned();
            let queries = data.queries.clone();
            self.log_sql_turn(sql, before.as_deref().map(Vec::as_slice), &queries, back);
        }
        let mut changed = step.parts.names();
        if text && !changed.contains(&"text") {
            changed.push("text");
        }
        changed.retain(|part| *part != "rows");
        let view = UndoneView {
            label: step.label.clone(),
            changed: changed.into_iter().map(str::to_owned).collect(),
        };
        Ok((view, text))
    }

    /// `undo` (`back`) and `redo`.
    pub(super) fn undo_or_redo(&mut self, back: bool) -> Result<Response> {
        self.doc.settle_redo();
        let view = match self.doc.next(back)? {
            None => None,
            Some(Next::File(n)) => Some(self.turn(n, back)?.0),
            Some(Next::Text) => {
                let doc = &mut self.doc;
                let history = &mut doc.history;
                let label = if back {
                    history.undo_label()
                } else {
                    history.redo_label()
                };
                let label = label.unwrap_or_default().to_owned();
                let document = doc.package.document_mut();
                let done = if back {
                    history.undo(document)
                } else {
                    history.redo(document)
                };
                if done.map_err(|e| e.to_string())? {
                    doc.changes.mark();
                }
                Some(UndoneView {
                    label,
                    changed: vec!["text".into()],
                })
            }
        };
        Ok(self.document_after(view))
    }

    /// `calc_undo` (`back`) and `calc_redo`: the last step that changed Calc
    /// or the charts, with all else that it changed.
    pub(super) fn calc_undo_or_redo(&mut self, back: bool) -> Result<Response> {
        self.doc.settle_redo();
        let Some(n) = self.doc.calc_step(back) else {
            return Ok(self.calc_changed(false, None));
        };
        let (_, text) = self.turn(n, back)?;
        Ok(self.calc_changed(text, None))
    }

    /// `data_sql_undo`: the last change to a SQL table. Answers what it was.
    pub(super) fn undo_sql(&mut self) -> Result<String> {
        self.doc.settle_redo();
        let steps = &self.doc.timeline.undo;
        let n = steps
            .iter()
            .rposition(|s| s.sql.is_some())
            .ok_or("There's no SQL change to undo.")?;
        let what = steps[n].sql.as_ref().map(|s| s.what.clone());
        self.turn(n, true)?;
        Ok(what.unwrap_or_default())
    }

    /// The documents follow a change in Calc that is undone or redone.
    fn follow_again(
        &mut self,
        followed: &mut Followed,
        except: Option<&DocumentId>,
        back: bool,
    ) -> bool {
        let lost = if back {
            std::mem::take(&mut followed.lost)
        } else {
            Vec::new()
        };
        let change = followed.follow(back);
        let (changed, now_lost) = self.doc.rename_in_documents(change, except, &lost);
        followed.lost = if back { lost } else { now_lost };
        changed
    }
}

/// Whether taking back `follow` can bring back less than there was: a
/// reference to deleted cells is `#REF!` from then on.
pub(super) fn loses(follow: Follow<'_>) -> bool {
    matches!(follow, Follow::Shift(shift) if shift.delta < 0)
}

/// A block that followed deleted rows or columns: as it is after that, and
/// as it was.
pub(super) type LostBlock = (Block, Block);

#[cfg(test)]
#[path = "timeline_tests.rs"]
mod tests;
