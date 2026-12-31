//! Version history (Phase WP): earlier versions of the report, kept in its
//! own file, to look at, compare and go back to.
//!
//! `versions.json` lists them ([`Versions`]); `versions/<time>.zip` is one
//! ([`dgd_vault::Package::to_version`]): text, theme, workbook, charts, data
//! steps and SQL tables. Its pictures and fonts are the package's own, so a
//! logo is in the file once however many versions show it: `write_parts`
//! keeps what a version needs ([`Versions::needs`]).
//!
//! Each of the file's documents (Phase MD) has versions of its own. Going
//! back in a file with other documents brings back the text alone, with the
//! charts it lost: the tables, charts and theme are the others' too.
//!
//! People keep versions by hand (`keep_version`). With the writing setting
//! `keep_versions` on, each save keeps one too, by the hour: the last save
//! of an hour replaces that hour's others. Going back keeps the report as
//! it was first, so nothing is lost by it.

use std::collections::{BTreeMap, BTreeSet};

use dgd_vault::{Package, VaultLimits};
use docugrid_ast::{
    BlockContent, Document, DocumentId, Fate, Inline, compare_lists, compare_texts,
};
use docugrid_calc::CellRange;
use docugrid_calc::moveref::Axis;
use docugrid_media::AssetStore;
use docugrid_typeset::DocumentData;
use serde::{Deserialize, Serialize};

use super::documents_ops::Shift;
use super::timeline::Copies;
use super::{Changes, OpenDoc, Result, Session, theme_ops, used_assets};
use crate::data::ResolvedData;
use crate::host::Host;
use crate::ipc::{
    BlockChange, CellChange, ChangeKind, Response, TextPiece, VersionKind, VersionView,
};
use crate::util::now_ms;

const LIST: &str = "versions.json";
const LIST_VERSION: u32 = 1;
/// Most versions of a document kept that nobody named; the oldest go first.
const MAX_UNNAMED: usize = 30;
/// Most versions in a file.
const MAX_VERSIONS: usize = 200;
const MAX_NAME_CHARS: usize = 100;
const HOUR_MS: u64 = 60 * 60 * 1000;
const GONE: &str = "That version is not there any more.";
/// Most changed cells named, and most letters of unchanged text shown on
/// each side of a change.
const MAX_CELLS: usize = 200;
const AROUND_CHARS: usize = 120;

/// One version, as `versions.json` has it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Version {
    /// When it was kept (milliseconds since 1970, UTC); names its part.
    at: u64,
    kind: VersionKind,
    /// What the user called it; empty for the others.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    name: String,
    /// The document it is of.
    #[serde(
        default = "DocumentId::main",
        skip_serializing_if = "DocumentId::is_main"
    )]
    document: DocumentId,
    /// The pictures and fonts of the package that it uses.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    shared: BTreeSet<String>,
}

impl Version {
    fn part(&self) -> String {
        format!("versions/{}.zip", self.at)
    }
}

/// The versions of deleted documents, with their parts of the package.
#[derive(Debug, Default, Clone)]
pub(super) struct TakenVersions(Vec<(Version, Vec<u8>)>);

/// The versions in the file, oldest first.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Versions {
    version: u32,
    versions: Vec<Version>,
}

impl Versions {
    /// The versions `package` has.
    pub(super) fn read(package: &Package) -> Result<Self> {
        let Some(bytes) = package.part(LIST) else {
            return Ok(Self::default());
        };
        let mut list: Self = serde_json::from_slice(bytes).map_err(|e| format!("{LIST}: {e}"))?;
        if list.version != LIST_VERSION || list.versions.len() > MAX_VERSIONS {
            return Err(format!(
                "{LIST}: not a list of versions this DocuGrid knows"
            ));
        }
        list.versions.retain(|v| {
            package.part(&v.part()).is_some() && package.document_of(&v.document).is_some()
        });
        list.versions.sort_by_key(|v| v.at);
        list.versions.dedup_by_key(|v| v.at);
        Ok(list)
    }

    /// Puts the list into `package` and takes out the versions not in it.
    fn write(&mut self, package: &mut Package) -> Result<()> {
        let listed: BTreeSet<String> = self.versions.iter().map(Version::part).collect();
        let stale: Vec<String> = package
            .part_names()
            .filter(|n| n.starts_with("versions/") && !listed.contains(*n))
            .map(str::to_owned)
            .collect();
        for name in stale {
            package.remove_part(&name);
        }
        if self.versions.is_empty() {
            package.remove_part(LIST);
            return Ok(());
        }
        self.version = LIST_VERSION;
        let json = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        package.set_part(LIST, json).map_err(|e| e.to_string())
    }

    /// Takes the versions of `documents` out of the list and `package`.
    pub(super) fn take(
        &mut self,
        package: &mut Package,
        documents: &[DocumentId],
    ) -> Result<TakenVersions> {
        let (taken, kept) = std::mem::take(&mut self.versions)
            .into_iter()
            .partition(|v| documents.contains(&v.document));
        self.versions = kept;
        let taken: Vec<Version> = taken;
        if taken.is_empty() {
            return Ok(TakenVersions::default());
        }
        let with_bytes = |v: Version| {
            let bytes = package.part(&v.part())?.to_vec();
            Some((v, bytes))
        };
        let taken = TakenVersions(taken.into_iter().filter_map(with_bytes).collect());
        self.write(package)?;
        Ok(taken)
    }

    /// Puts back what [`Versions::take`] took, as far as the list has room:
    /// the newest first. A save since then may have dropped the pictures
    /// and fonts that only they use: the pictures are still in `assets`, and
    /// a font that is gone is looked for on this PC.
    pub(super) fn put_back(
        &mut self,
        package: &mut Package,
        assets: &AssetStore,
        taken: TakenVersions,
    ) -> Result<()> {
        if taken.0.is_empty() {
            return Ok(());
        }
        for (mut version, bytes) in taken.0.into_iter().rev() {
            if self.versions.len() >= MAX_VERSIONS
                || self.versions.iter().any(|v| v.at == version.at)
            {
                continue;
            }
            let mut there = |part: &String| {
                let picture = part.strip_prefix("assets/").and_then(|n| assets.get(n));
                package.part(part).is_some()
                    || picture.is_some_and(|p| package.set_part(part, p.to_vec()).is_ok())
            };
            version.shared.retain(&mut there);
            package
                .set_part(&version.part(), bytes)
                .map_err(|e| e.to_string())?;
            self.versions.push(version);
        }
        self.versions.sort_by_key(|v| v.at);
        self.write(package)
    }

    /// Whether a version uses the picture or font kept as `part`.
    pub(super) fn needs(&self, part: &str) -> bool {
        self.versions.iter().any(|v| v.shared.contains(part))
    }

    /// The version `id` of a document.
    fn find(&self, document: &DocumentId, id: &str) -> Result<&Version> {
        let at: u64 = id.parse().map_err(|_| GONE)?;
        let found = self.of(document).find(|v| v.at == at);
        Ok(found.ok_or(GONE)?)
    }

    /// A document's versions, oldest first.
    fn of(&self, document: &DocumentId) -> impl DoubleEndedIterator<Item = &Version> {
        self.versions
            .iter()
            .filter(move |v| v.document == *document)
    }
}

impl OpenDoc {
    /// Keeps a document of the package, just written, as a version. `shared`
    /// are the pictures and fonts that the documents and the theme use.
    fn keep(
        &mut self,
        document: DocumentId,
        kind: VersionKind,
        name: String,
        shared: &BTreeSet<String>,
    ) -> Result<()> {
        let list = &mut self.versions.versions;
        let mut at = now_ms();
        if kind == VersionKind::Timed
            && let Some(last) = list.iter().rposition(|v| v.document == document)
            && list[last].kind == kind
            && list[last].at / HOUR_MS == at / HOUR_MS
        {
            list.remove(last);
        }
        if let Some(last) = list.last() {
            at = at.max(last.at + 1);
        }
        let unnamed = |v: &Version| v.document == document && v.kind != VersionKind::Named;
        while list.iter().filter(|v| unnamed(v)).count() >= MAX_UNNAMED
            && let Some(oldest) = list.iter().position(unnamed)
        {
            list.remove(oldest);
        }
        if list.len() >= MAX_VERSIONS {
            return Err(format!(
                "A report holds {MAX_VERSIONS} versions at most. Delete some first."
            ));
        }
        // Not the pictures that only the other documents show.
        let others = self.package.documents().filter(|(id, _)| **id != document);
        let mut not_its: BTreeSet<String> = others.flat_map(|(_, d)| used_assets(d)).collect();
        for name in self
            .package
            .document_of(&document)
            .iter()
            .flat_map(|d| used_assets(d))
        {
            not_its.remove(&name);
        }
        for name in theme_ops::theme_pictures(&self.theme) {
            not_its.remove(name);
        }
        let shared = shared
            .iter()
            .filter(|part| {
                !part
                    .strip_prefix("assets/")
                    .is_some_and(|n| not_its.contains(n))
            })
            .cloned()
            .collect();
        let version = Version {
            at,
            kind,
            name,
            document,
            shared,
        };
        let bytes = self.package.to_version(&version.document);
        let bytes = bytes.map_err(|e| e.to_string())?;
        self.package
            .set_part(&version.part(), bytes)
            .map_err(|e| e.to_string())?;
        self.versions.versions.push(version);
        self.versions.write(&mut self.package)
    }

    /// A version of the open document, as a report of its own.
    fn version(&self, id: &str) -> Result<Package> {
        let version = self.versions.find(self.package.open_id(), id)?;
        self.package
            .from_version(&version.part(), &version.shared, &VaultLimits::default())
            .map_err(|e| e.to_string())
    }

    /// Puts the text of `old`, a version of the open document, in its place,
    /// with the pictures it shows and the charts that are gone since.
    fn take_text(&mut self, old: OpenDoc) {
        let document = old.package.document().clone();
        for name in used_assets(&document) {
            if let Some(bytes) = old.package.part(&format!("assets/{name}")) {
                self.assets.insert_verified(&name, bytes.to_vec());
            }
        }
        for block in document.sections.iter().flat_map(|s| &s.blocks) {
            if let BlockContent::Chart { chart, .. } = &block.content
                && !self.charts.charts.contains_key(chart)
                && let Some(spec) = old.charts.charts.get(chart)
            {
                self.charts.charts.insert(chart.clone(), spec.clone());
                if let Some(binding) = old.charts.bindings.get(chart) {
                    self.charts.bindings.insert(chart.clone(), binding.clone());
                }
            }
        }
        *self.package.document_mut() = document;
        self.samples = None;
        self.document_replaced();
        self.changes.mark();
    }
}

impl<H: Host> Session<H> {
    pub(super) fn versions_answer(&mut self) -> Response {
        let versions = self
            .doc
            .versions
            .of(self.doc.package.open_id())
            .rev()
            .map(|v| VersionView {
                id: v.at.to_string(),
                at: v.at,
                kind: v.kind,
                name: v.name.clone(),
            })
            .collect();
        Response::Versions {
            versions,
            state: self.state(),
        }
    }

    /// Keeps the report as it is now. It is in the file from the next save.
    pub(super) fn keep_version(&mut self, name: &str) -> Result<Response> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Give the version a name.".into());
        }
        if name.chars().count() > MAX_NAME_CHARS || name.chars().any(char::is_control) {
            return Err(format!(
                "A version's name is one line of {MAX_NAME_CHARS} letters at most."
            ));
        }
        let shared = self.write_parts()?;
        let open = self.doc.package.open_id().clone();
        self.doc
            .keep(open, VersionKind::Named, name.to_owned(), &shared)?;
        self.doc.changes.mark();
        Ok(self.versions_answer())
    }

    /// On a save, with the parts just written: keeps a version of the open
    /// document, and of each other that was edited, if the user wants them
    /// and something changed.
    pub(super) fn keep_timed(&mut self, shared: &BTreeSet<String>) -> Result<()> {
        if !self.doc.changes.unsaved() || !self.writing.settings().keep_versions {
            return Ok(());
        }
        let mut documents = self.doc.edited_elsewhere().to_vec();
        documents.retain(|id| id != self.doc.package.open_id());
        documents.push(self.doc.package.open_id().clone());
        for document in documents {
            if self.doc.versions.versions.len() >= MAX_VERSIONS {
                return Ok(()); // a save must not fail for it
            }
            self.doc
                .keep(document, VersionKind::Timed, String::new(), shared)?;
        }
        Ok(())
    }

    /// Deletes a version of the open document, or all of them.
    pub(super) fn drop_versions(&mut self, id: Option<&str>) -> Result<Response> {
        let doc = &mut self.doc;
        match id {
            Some(id) => {
                let at = doc.versions.find(doc.package.open_id(), id)?.at;
                doc.versions.versions.retain(|v| v.at != at);
            }
            None => {
                let open = doc.package.open_id();
                doc.versions.versions.retain(|v| v.document != *open);
            }
        }
        doc.versions.write(&mut doc.package)?;
        doc.changes.mark();
        Ok(self.versions_answer())
    }

    /// Makes a version the open document, with unsaved changes. The document
    /// as it was is kept as a version first. One undo step.
    pub(super) fn restore_version(&mut self, id: &str) -> Result<Response> {
        // Read before anything changes: a damaged one stops here.
        let package = self.doc.version(id)?;
        self.check_workbook(&package)?;
        let doc = OpenDoc::from_package(package, None)?;
        let shared = self.write_parts()?;
        let open = self.doc.package.open_id().clone();
        self.doc
            .keep(open, VersionKind::Before, String::new(), &shared)?;
        // The text goes as a whole, and its steps with it.
        let open = self.doc.package.open_id().clone();
        let text = self.doc.document().clone();
        let several = !self.doc.package.list().is_single();
        let copies = if several {
            Copies::NoCalc
        } else {
            Copies::Calc
        };
        let before = self.start_step(copies);
        let history = std::mem::take(&mut self.doc.history);
        if several {
            self.doc.take_text(doc);
        } else {
            if let Err(e) = self.take_all(doc) {
                self.doc.history = history;
                return Err(e);
            }
        }
        self.finish_whole(before, (open, text, history));
        Ok(self.document_response())
    }

    /// Makes `doc`, the version of a file with one document, the open file:
    /// what is not the report's itself stays.
    fn take_all(&mut self, mut doc: OpenDoc) -> Result<()> {
        let old = &mut self.doc;
        let kept: Vec<String> = old
            .package
            .part_names()
            .filter(|n| n.starts_with("versions") || old.versions.needs(n))
            .map(str::to_owned)
            .collect();
        for name in kept {
            if let Some(bytes) = old.package.part(&name) {
                doc.package
                    .set_part(&name, bytes.to_vec())
                    .map_err(|e| e.to_string())?;
            }
        }
        // The undo step may need the pictures of the report as it was.
        for (name, bytes) in old.assets.iter() {
            doc.assets.insert_verified(name, bytes.to_vec());
        }
        doc.timeline = std::mem::take(&mut old.timeline);
        doc.versions = std::mem::take(&mut old.versions);
        doc.documents = old.documents.before_going_back();
        doc.agent_log = std::mem::take(&mut old.agent_log);
        doc.sql_history = std::mem::take(&mut old.sql_history);
        doc.pasted = std::mem::take(&mut old.pasted);
        doc.path = old.path.take();
        doc.master = old.master.take();
        doc.old_master = old.old_master.take();
        doc.stamp = old.stamp;
        doc.recovered = old.recovered;
        doc.draft = old.draft.take();
        doc.changes = Changes::default();
        doc.changes.mark();
        self.doc = doc;
        self.trust_marked_views();
        self.stop_engine();
        Ok(())
    }

    /// What changed from one version to another, or to the report as it is.
    pub(super) fn compare_versions(&mut self, from: &str, to: Option<&str>) -> Result<Response> {
        let open = |id: &str| {
            let package = self.doc.version(id)?;
            self.check_workbook(&package)?;
            OpenDoc::from_package(package, None)
        };
        let mut old = open(from)?;
        let mut other = to.map(open).transpose()?;
        let new = other.as_mut().unwrap_or(&mut self.doc);
        let theme = old.theme_of(old.document()) != new.theme_of(new.document());
        let (cells, more_cells) = changed_cells(&old, new);
        Ok(Response::Compared {
            changes: changed_blocks(&passages(&mut old), &passages(new)),
            theme,
            cells,
            more_cells,
        })
    }
}

/// A block (or the title) made ready to compare.
struct Passage {
    /// The block's ID; the title's is empty.
    id: String,
    what: &'static str,
    text: String,
    /// All that shows and is not in `text`.
    look: String,
    /// The heading it stands under.
    under: String,
}

fn what(content: &BlockContent) -> &'static str {
    match content {
        BlockContent::Paragraph { .. } => "Paragraph",
        BlockContent::Heading { .. } => "Heading",
        BlockContent::List { .. } => "List",
        BlockContent::Table { .. } => "Table",
        BlockContent::Chart { .. } => "Chart",
        BlockContent::Equation { .. } => "Equation",
        BlockContent::Image { .. } => "Picture",
        BlockContent::Bibliography { .. } => "Reference list",
        BlockContent::Index => "Index",
        BlockContent::Contents { .. } => "Contents list",
        BlockContent::PageBreak => "Page break",
        BlockContent::ColumnBreak => "Column break",
    }
}

/// Each block's texts, a line for each: its own, its footnotes', a list's
/// items', a caption's. Live values are written out.
fn block_texts(document: &Document, data: &ResolvedData) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    document.texts(|place, inlines| {
        let text = out.entry(place.block.as_str().to_owned()).or_default();
        if !text.is_empty() {
            text.push('\n');
        }
        for inline in inlines {
            match inline {
                Inline::Text { text: t, .. } => text.push_str(t),
                Inline::DataPill { reference, .. } => {
                    text.push_str(&data.pill(reference).unwrap_or_else(|| "#REF!".into()));
                }
                Inline::Math { latex, .. } => text.push_str(latex),
                Inline::LineBreak { .. } => text.push('\n'),
                Inline::CrossRef { .. } => text.push_str("[reference]"),
                Inline::Citation(_) => text.push_str("[citation]"),
                Inline::Sparkline(_) => text.push_str("[small chart]"),
                Inline::Footnote { .. } => text.push_str("[note]"),
            }
        }
    });
    out
}

fn passages(doc: &mut OpenDoc) -> Vec<Passage> {
    let data = doc.resolved();
    // Tracked changes count as made.
    let document = &doc.document().accepted();
    let mut texts = block_texts(document, &data);
    let mut under = String::new();
    let mut out = vec![Passage {
        id: String::new(),
        what: "Title",
        text: document.title.clone(),
        look: String::new(),
        under: String::new(),
    }];
    for block in document.sections.iter().flat_map(|s| &s.blocks) {
        let id = block.id.as_str().to_owned();
        let mut text = texts.remove(&id).unwrap_or_default();
        // Comments on its words don't change how it looks.
        let mut plain = block.clone();
        plain.forget_comments();
        let mut look = serde_json::to_string(&plain).unwrap_or_default();
        match &block.content {
            BlockContent::Heading { .. } => under.clone_from(&text),
            BlockContent::Equation { latex } => text.clone_from(latex),
            BlockContent::Chart { chart, .. } => {
                let spec = doc.charts.charts.get(chart);
                look.push_str(&serde_json::to_string(&spec).unwrap_or_default());
            }
            BlockContent::Table { table, .. } => {
                if let Some(data) = data.table(table) {
                    let names = data.columns.iter().map(|c| c.header.as_str());
                    text.push('\n');
                    text.push_str(&names.collect::<Vec<_>>().join("\t"));
                    for row in &data.rows {
                        text.push('\n');
                        text.push_str(&row.join("\t"));
                    }
                    look.push_str(&format!(
                        "{:?}{:?}{:?}",
                        data.styles, data.header_styles, data.merges
                    ));
                }
            }
            _ => {}
        }
        out.push(Passage {
            id,
            what: what(&block.content),
            text,
            look,
            under: under.clone(),
        });
    }
    out
}

/// The changed blocks, in the order of the new report; a removed one stands
/// where it was.
fn changed_blocks(old: &[Passage], new: &[Passage]) -> Vec<BlockChange> {
    let ids = |list: &[Passage]| list.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
    let steps = compare_lists(&ids(old), &ids(new))
        .unwrap_or_else(|| vec![(Fate::Removed, 0..old.len()), (Fate::Added, 0..new.len())]);
    let before: BTreeMap<&str, &Passage> = old.iter().map(|p| (p.id.as_str(), p)).collect();
    let after: BTreeSet<&str> = new.iter().map(|p| p.id.as_str()).collect();
    let mut out = Vec::new();
    let mut add = |kind, p: &Passage, pieces| {
        out.push(BlockChange {
            kind,
            what: p.what,
            under: p.under.clone(),
            text: shortened(pieces),
        });
    };
    let mut next = 0;
    for (fate, range) in steps {
        if fate == Fate::Removed {
            // One that is elsewhere now is told there.
            for p in old[range].iter().filter(|p| !after.contains(p.id.as_str())) {
                add(
                    ChangeKind::Removed,
                    p,
                    vec![(Fate::Removed, p.text.clone())],
                );
            }
            continue;
        }
        for p in &new[next..next + range.len()] {
            let Some(was) = before.get(p.id.as_str()) else {
                add(ChangeKind::Added, p, vec![(Fate::Added, p.text.clone())]);
                continue;
            };
            let kind = if fate == Fate::Added {
                ChangeKind::Moved
            } else if was.text != p.text {
                ChangeKind::Changed
            } else if was.look != p.look {
                ChangeKind::Look
            } else {
                continue;
            };
            add(kind, p, compare_texts(&was.text, &p.text));
        }
        next += range.len();
    }
    out
}

/// Long unchanged stretches, cut to what stands beside a change.
fn shortened(pieces: Vec<(Fate, String)>) -> Vec<TextPiece> {
    let last = pieces.len().saturating_sub(1);
    let cut = |(at, (fate, text)): (usize, (Fate, String))| {
        let letters = text.chars().count();
        if fate != Fate::Same || letters <= 2 * AROUND_CHARS + 20 {
            return TextPiece { fate, text };
        }
        let head: String = text.chars().take(AROUND_CHARS).collect();
        let tail: String = text.chars().skip(letters - AROUND_CHARS).collect();
        let text = match at {
            _ if last == 0 => format!("{head} …"),
            0 => format!("… {tail}"),
            _ if at == last => format!("{head} …"),
            _ => format!("{head} … {tail}"),
        };
        TextPiece { fate, text }
    };
    pieces
        .into_iter()
        .filter(|(_, text)| !text.is_empty())
        .enumerate()
        .map(cut)
        .collect()
}

/// The cells of Tables & Calc that changed, and how many more there are.
/// Sheets are matched by their names.
/// What a filled cell holds: its formula, if it has one, and its value as
/// shown.
pub(super) type Held = (Option<String>, String);

/// A cell that differs, by sheet, row and column, as it was and is.
pub(super) type CellApart = ((String, i32, i32), Option<Held>, Option<Held>);

/// Where a cell stands after rows or columns were inserted or deleted;
/// `None` when it is deleted itself.
fn after_shift(cell: (String, i32, i32), shift: &Shift<'_>) -> Option<(String, i32, i32)> {
    let (sheet, mut row, mut col) = cell;
    let place = match shift.axis {
        Axis::Rows => &mut row,
        Axis::Columns => &mut col,
    };
    if sheet == shift.sheet && *place >= shift.at {
        if *place < shift.at - shift.delta {
            return None;
        }
        *place += shift.delta;
    }
    Some((sheet, row, col))
}

/// The cells that differ, those that a `shift` moved compared where they are
/// now, and how many filled ones it deleted.
pub(super) fn cells_apart(
    old: &OpenDoc,
    new: &OpenDoc,
    shift: Option<&Shift<'_>>,
) -> (Vec<CellApart>, usize) {
    let held = |doc: &OpenDoc| {
        let names = doc.calc.sheet_names();
        let cells = doc.calc.contents().into_iter();
        cells
            .filter_map(|((sheet, row, col), held)| {
                Some(((names.get(sheet)?.clone(), row, col), held))
            })
            .collect::<BTreeMap<_, _>>()
    };
    let (mut before, mut after) = (held(old), held(new));
    let count = before.len();
    if let Some(shift) = shift {
        let moved = before.into_iter();
        let moved = moved.filter_map(|(cell, held)| Some((after_shift(cell, shift)?, held)));
        before = moved.collect();
    }
    let deleted = count - before.len();
    let places: BTreeSet<_> = before.keys().chain(after.keys()).cloned().collect();
    let apart = places
        .into_iter()
        .map(|p| {
            let (was, is) = (before.remove(&p), after.remove(&p));
            (p, was, is)
        })
        .filter(|(_, was, is)| was != is)
        .collect();
    (apart, deleted)
}

fn changed_cells(old: &OpenDoc, new: &OpenDoc) -> (Vec<CellChange>, usize) {
    let show = |held: Option<Held>| match held {
        Some((Some(formula), value)) => format!("{value} ({formula})"),
        Some((None, value)) => value,
        None => String::new(),
    };
    let (mut changed, _) = cells_apart(old, new, None);
    let more = changed.len().saturating_sub(MAX_CELLS);
    changed.truncate(MAX_CELLS);
    let changed = changed.into_iter().map(|(p, was, is)| CellChange {
        cell: format!("{}!{}", p.0, CellRange::cell(p.1, p.2).a1()),
        before: show(was),
        after: show(is),
    });
    (changed.collect(), more)
}
