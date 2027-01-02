//! What a command did to a copy of the file, told in plain words: the
//! sentences of a dry run (`dry_run.rs`). They come from comparing the two,
//! never from the command, so a command to come needs nothing here.
//!
//! Names are those that commands take. What a command makes gets a new ID
//! each time it runs, so a new block is told by its words alone.

use std::collections::{BTreeMap, BTreeSet};

use docugrid_ast::{
    Block, BlockContent, BlockId, Document, DocumentId, Fate, Inline, ListItem, Section,
    SidebarText, compare_lists, compare_texts,
};
use docugrid_calc::moveref::Axis;
use docugrid_calc::structref::{TableGeometry, column_letters};
use docugrid_calc::{CalcWorkbook, CellRange};
use docugrid_charts::ChartSet;
use docugrid_pipeline::{PivotForm, PivotLayout};
use serde_json::{Value, json};

use super::documents_ops::Shift;
use super::outline_ops::item;
use super::versions_ops::{Held, cells_apart};
use super::{OpenDoc, TYPING};
use crate::difference::{apart, differences, listed, short};
use crate::pivot_look::group_name;

/// Most things of one kind that are named; the rest are counted.
const MOST: usize = 5;
/// Letters of a stretch of text that are shown.
const WORDS: usize = 60;

type Cell = (String, i32, i32);

/// `1 cell`, `3 cells`.
fn count(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// Lists the details of a change after its name, a few of them.
fn detailed(lead: &str, details: &[String]) -> String {
    let more = details.len().saturating_sub(MOST);
    let shown = details[..details.len() - more].join("; ");
    match more {
        0 => format!("{lead}: {shown}."),
        n => format!("{lead}: {shown}; and {n} more."),
    }
}

/// The first [`MOST`] of `lines`, then one that counts the others.
fn first_ones(mut lines: Vec<String>, more: impl Fn(usize) -> String) -> Vec<String> {
    let rest = lines.len().saturating_sub(MOST);
    if rest > 0 {
        lines.truncate(MOST);
        lines.push(more(rest));
    }
    lines
}

/// What is known of a change to the workbook beside the cells in it.
#[derive(Default)]
pub(super) struct CalcStep<'a> {
    /// What the step is called.
    pub label: Option<&'a str>,
    /// The rows or columns that it inserted or deleted.
    pub shift: Option<Shift<'a>>,
}

/// What differs between two states of the open file. `calc`: when the
/// workbook changed at all.
pub(super) fn told(old: &OpenDoc, new: &OpenDoc, calc: Option<CalcStep<'_>>) -> Vec<String> {
    let mut out = documents(old, new);
    let mut was = old.theme.clone();
    if was.keep_whole_fonts != new.theme.keep_whole_fonts {
        was.keep_whole_fonts = new.theme.keep_whole_fonts;
        out.push(
            if was.keep_whole_fonts {
                "Keep this PC's fonts whole in the file, which makes it larger."
            } else {
                "Keep only the letters used of this PC's fonts in the file, which makes it smaller."
            }
            .to_owned(),
        );
    }
    if was.keep_full_pictures != new.theme.keep_full_pictures {
        was.keep_full_pictures = new.theme.keep_full_pictures;
        out.push(
            if was.keep_full_pictures {
                "Keep all the pixels of pictures added from then on, which makes the file larger."
            } else {
                "Make pictures added from then on smaller, to what the page can show."
            }
            .to_owned(),
        );
    }
    let look = apart(&was, &new.theme);
    if !look.is_empty() {
        out.push(detailed("Change the look of the report", &look));
    }
    if let Some(calc) = calc {
        // How cells look is only in the step's name.
        match (&calc.shift, calc.label.filter(|label| *label != TYPING)) {
            (Some(shift), _) => out.push(shifted(shift)),
            (None, Some(label)) => out.push(format!("In Calc: {label}.")),
            (None, None) => {}
        }
        out.extend(workbook(old, new, calc.shift.as_ref()));
    }
    out.extend(charts(&old.charts, &new.charts));
    out.extend(data(old, new));
    let had: BTreeSet<&str> = old.assets.iter().map(|a| a.0).collect();
    for (name, _) in new.assets.iter().filter(|a| !had.contains(a.0)) {
        out.push(format!("Keep a picture in the file, as the asset {name}."));
    }
    out
}

/// What is told when another file, or a new one, takes the open one's place.
pub(super) fn whole_file(old: &OpenDoc, new: &OpenDoc) -> Vec<String> {
    let (was, is) = (&old.document().title, &new.document().title);
    let mut out = vec![match &new.path {
        Some(path) => format!(
            "Open \"{is}\" ({}) in place of \"{was}\".",
            crate::util::file_name(path)
        ),
        None => format!("Start the new report \"{is}\" in place of \"{was}\"."),
    }];
    if old.changes.unsaved() {
        out.push(format!(
            "\"{was}\" has changes that aren't saved: they would be lost."
        ));
    }
    out
}

// ----- the documents ----------------------------------------------------

fn documents(old: &OpenDoc, new: &OpenDoc) -> Vec<String> {
    let mut out = Vec::new();
    let before: BTreeMap<&DocumentId, &Document> = old.package.documents().collect();
    let open = new.package.open_id();
    let (was, is) = (&old.package.list().groups, &new.package.list().groups);
    let group = |doc: &OpenDoc, id: &DocumentId| {
        let mut groups = doc.package.list().groups.iter();
        let of = groups.find(|g| g.documents.iter().any(|d| d.id == *id));
        of.map(|g| g.name.clone()).unwrap_or_default()
    };
    let mut listed_so_far = false;
    for (id, document) in new.package.documents() {
        let name = new.document_label(id);
        match before.get(id) {
            None => {
                listed_so_far = true;
                out.push(format!(
                    "Add the document \"{name}\" to the group \"{}\".",
                    group(new, id)
                ));
            }
            Some(before) => {
                let names = (&old.charts, &new.charts);
                let lines = document_lines(before, document, names);
                // The open one was open before: no need to say which it is.
                if id == open && old.package.open_id() == id {
                    out.extend(lines);
                } else {
                    out.extend(
                        lines
                            .iter()
                            .map(|l| format!("In the document \"{name}\": {l}")),
                    );
                }
            }
        }
    }
    for (id, _) in old.package.documents() {
        if new.package.document_of(id).is_none() {
            listed_so_far = true;
            out.push(format!(
                "Take the document \"{}\" out of the file.",
                old.document_label(id)
            ));
        }
    }
    if was != is && !listed_so_far {
        let groups = is.iter().map(|g| {
            let names = g.documents.iter().map(|d| new.document_label(&d.id));
            let names: Vec<String> = names.collect();
            match names.is_empty() {
                true => format!("{} (empty)", g.name),
                false => format!("{} ({})", g.name, names.join(", ")),
            }
        });
        let groups: Vec<String> = groups.collect();
        out.push(format!(
            "Arrange the documents so: {}.",
            groups.join(", then ")
        ));
    }
    if old.package.open_id() != open {
        out.push(format!(
            "Open the document \"{}\" for editing.",
            new.document_label(open)
        ));
    }
    out
}

fn document_lines(old: &Document, new: &Document, charts: (&ChartSet, &ChartSet)) -> Vec<String> {
    if old == new {
        return Vec::new();
    }
    let mut out = sections(old, new);
    out.extend(blocks(old, new, charts));
    let fields = |d: &Document| {
        let rest = Document {
            sections: Vec::new(),
            ..d.clone()
        };
        serde_json::to_value(rest).unwrap_or(Value::Null)
    };
    let settings = differences(&fields(old), &fields(new));
    if !settings.is_empty() {
        out.push(detailed("Change the report's own settings", &settings));
    }
    if out.is_empty() {
        out.push("Put parts of the report in another order.".to_owned());
    }
    out
}

fn section_name(section: &Section) -> String {
    match &section.title {
        Some(title) => format!("the section \"{}\" ({})", short(title, WORDS), section.id),
        None => format!("the section {}", section.id),
    }
}

fn sections(old: &Document, new: &Document) -> Vec<String> {
    let mut out = Vec::new();
    for section in &new.sections {
        let name = section_name(section);
        match old.sections.iter().find(|s| s.id == section.id) {
            None => out.push(match &section.canvas {
                Some(_) => "Add a section with a free-layout page.".to_owned(),
                None => match &section.title {
                    Some(title) => format!("Add a section, \"{}\".", short(title, WORDS)),
                    None => "Add a section.".to_owned(),
                },
            }),
            Some(before) => {
                let fields = |s: &Section| {
                    let rest = Section {
                        blocks: Vec::new(),
                        ..s.clone()
                    };
                    serde_json::to_value(rest).unwrap_or(Value::Null)
                };
                let set = differences(&fields(before), &fields(section));
                if !set.is_empty() {
                    out.push(detailed(&format!("Change {name}"), &set));
                }
            }
        }
    }
    let gone = old
        .sections
        .iter()
        .filter(|s| !new.sections.iter().any(|n| n.id == s.id));
    out.extend(gone.map(|s| format!("Take out {}.", section_name(s))));
    out
}

// ----- blocks -----------------------------------------------------------

/// The kind of a block, as a command names it or a person would.
fn kind(block: &Block, charts: &ChartSet) -> String {
    let divider = |inlines: &[Inline]| {
        let border = block.format.border.as_ref();
        inlines.is_empty() && border.is_some_and(|b| b.bottom)
    };
    let kind = match &block.content {
        BlockContent::Paragraph { inlines, .. } if divider(inlines) => "divider line".into(),
        BlockContent::Paragraph { inlines, .. } if inlines.is_empty() => "empty paragraph".into(),
        BlockContent::Paragraph { .. } => "paragraph".into(),
        BlockContent::Heading { level, .. } => format!("heading {level}"),
        BlockContent::List { ordered, items, .. } => {
            let numbered = if *ordered { "numbered" } else { "bulleted" };
            format!("{numbered} list of {}", count(items.len(), "item"))
        }
        BlockContent::Table { table, .. } => format!("table of {table}"),
        BlockContent::Chart { chart, .. } => {
            let spec = charts.charts.get(chart);
            match spec.and_then(|s| s.name.as_ref().or(s.title.as_ref())) {
                Some(name) => format!("chart {name}"),
                None => "chart".into(),
            }
        }
        BlockContent::Equation { .. } => "equation".into(),
        BlockContent::Image { .. } => "picture".into(),
        BlockContent::Bibliography { .. } => "list of cited works".into(),
        BlockContent::Index => "index".into(),
        BlockContent::Contents { .. } => "contents list".into(),
        BlockContent::PageBreak => "page break".into(),
        BlockContent::ColumnBreak => "column break".into(),
    };
    match block.sidebar.as_ref().map(|s| s.text) {
        None => kind,
        Some(SidebarText::Normal) => format!("{kind} in a sidebar"),
        Some(SidebarText::Quote) => format!("{kind} in a pull quote"),
        Some(SidebarText::KeyFigure) => format!("{kind} in a key figure"),
    }
}

/// `heading 2 "Loans by branch"`.
fn named(block: &Block, charts: &ChartSet) -> String {
    let words = item(block).text;
    match words.is_empty() {
        true => kind(block, charts),
        false => format!("{} \"{words}\"", kind(block, charts)),
    }
}

/// A block that is there, with its ID.
fn the(block: &Block, charts: &ChartSet) -> String {
    format!("the {} ({})", named(block, charts), block.id)
}

/// A new block.
fn one(block: &Block, charts: &ChartSet) -> String {
    let name = named(block, charts);
    let an = name.starts_with(['a', 'e', 'i', 'o', 'u']);
    format!("{} {name}", if an { "an" } else { "a" })
}

fn blocks(old: &Document, new: &Document, charts: (&ChartSet, &ChartSet)) -> Vec<String> {
    let all = |d: &'_ Document| -> Vec<BlockId> {
        let blocks = d.sections.iter().flat_map(|s| &s.blocks);
        blocks.map(|b| b.id.clone()).collect()
    };
    let before: BTreeMap<&BlockId, &Block> = old
        .sections
        .iter()
        .flat_map(|s| &s.blocks)
        .map(|b| (&b.id, b))
        .collect();
    let (old_ids, new_ids) = (all(old), all(new));
    let after: BTreeSet<&BlockId> = new_ids.iter().collect();

    let mut out = added(new, &before, charts.1);
    let gone: Vec<String> = old_ids
        .iter()
        .filter(|id| !after.contains(id))
        .map(|id| the(before[id], charts.0))
        .collect();
    if !gone.is_empty() {
        out.push(format!("Take out {}.", listed(&gone, MOST)));
    }

    // Those that stay, but not where they were.
    let stay = |ids: &[BlockId], others: &dyn Fn(&BlockId) -> bool| -> Vec<BlockId> {
        ids.iter().filter(|id| others(id)).cloned().collect()
    };
    let was = stay(&old_ids, &|id| after.contains(id));
    let is = stay(&new_ids, &|id| before.contains_key(id));
    if was != is {
        match compare_lists(&was, &is) {
            Some(steps) => {
                for (_, range) in steps.into_iter().filter(|(fate, _)| *fate == Fate::Added) {
                    let place = match range.start.checked_sub(1) {
                        Some(at) => format!("after {}", the(before[&is[at]], charts.0)),
                        None => "to the start of the report".to_owned(),
                    };
                    let moved: Vec<String> = is[range]
                        .iter()
                        .map(|id| the(before[id], charts.0))
                        .collect();
                    out.push(format!("Move {} {place}.", listed(&moved, MOST)));
                }
            }
            None => out.push("Put the blocks of the report in another order.".to_owned()),
        }
    }

    let changed: Vec<String> = new
        .sections
        .iter()
        .flat_map(|s| &s.blocks)
        .filter_map(|b| Some((*before.get(&b.id)?, b)))
        .filter(|(was, is)| was != is)
        .map(|(was, is)| change(was, is, charts))
        .collect();
    out.extend(first_ones(changed, |n| {
        format!(
            "Change {} more in the same way or another.",
            count(n, "block")
        )
    }));
    out
}

/// The new blocks, those that stand together in one sentence.
fn added(new: &Document, before: &BTreeMap<&BlockId, &Block>, charts: &ChartSet) -> Vec<String> {
    let mut out = Vec::new();
    for section in &new.sections {
        let mut from = 0;
        while from < section.blocks.len() {
            let rest = &section.blocks[from..];
            let is_new = |b: &&Block| !before.contains_key(&b.id);
            let run = rest.iter().take_while(is_new).count();
            if run == 0 {
                from += 1;
                continue;
            }
            let place = match (from.checked_sub(1), rest.get(run)) {
                (Some(at), _) => format!("after {}", the(&section.blocks[at], charts)),
                (None, Some(next)) => format!("before {}", the(next, charts)),
                (None, None) => format!("in {}", section_name(section)),
            };
            let names: Vec<String> = rest[..run].iter().map(|b| one(b, charts)).collect();
            let tracked = match rest[0].track.inserted {
                Some(_) => ", as a tracked change",
                None => "",
            };
            out.push(format!("Add {} {place}{tracked}.", listed(&names, MOST)));
            from += run;
        }
    }
    first_ones(out, |n| {
        format!("Add blocks in {} more.", count(n, "other place"))
    })
}

/// One letter of a block's text, or something else in it, with its look.
struct Letter {
    shown: char,
    look: Value,
}

/// A look without what is told in another way.
fn letters(block: &Block) -> Vec<Letter> {
    let mut out = Vec::new();
    block.texts(|_, inlines| {
        for i in inlines.iter().filter(|i| !i.is_deleted()) {
            match i {
                Inline::Text { text, marks } => {
                    let look = serde_json::to_value(marks).unwrap_or(Value::Null);
                    out.extend(text.chars().map(|shown| Letter {
                        shown,
                        look: look.clone(),
                    }));
                }
                other => out.push(Letter {
                    shown: '\u{fffc}',
                    look: json!({ "value": other }),
                }),
            }
        }
        out.push(Letter {
            shown: '\n',
            look: Value::Null,
        });
    });
    out
}

/// The words of a block; a live value as what it reads.
fn plain(block: &Block) -> String {
    let mut out = String::new();
    if let BlockContent::Equation { latex } = &block.content {
        out.clone_from(latex);
    }
    block.texts(|_, inlines| {
        super::outline_ops::words(inlines, &mut out);
        out.push('\n');
    });
    out
}

/// How deep each item of a list is.
fn depths(items: &[ListItem], depth: usize, out: &mut Vec<usize>) {
    for item in items {
        out.push(depth);
        depths(&item.children, depth + 1, out);
    }
}

/// What changed on one block that stays.
fn change(old: &Block, new: &Block, charts: (&ChartSet, &ChartSet)) -> String {
    let mut parts = Vec::new();
    let (was, is) = (kind(old, charts.0), kind(new, charts.1));
    let list = |b: &Block| matches!(b.content, BlockContent::List { .. });
    if was != is && !(list(old) && list(new)) {
        parts.push(format!("make it {}", one_kind(&is)));
    }
    let (a, b) = (letters(old), letters(new));
    let same_words = a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| a.shown == b.shown);
    let texts = (plain(old), plain(new));
    if texts.0 != texts.1 {
        parts.extend(words_changed(&texts.0, &texts.1));
    } else if same_words {
        parts.extend(looks_changed(&a, &b));
    }
    if let (BlockContent::List { items: a, .. }, BlockContent::List { items: b, .. }) =
        (&old.content, &new.content)
    {
        let (mut from, mut to) = (Vec::new(), Vec::new());
        depths(a, 0, &mut from);
        depths(b, 0, &mut to);
        if from.len() == to.len() && from != to {
            let moved = from.iter().zip(&to).filter(|(a, b)| a != b).count();
            parts.push(format!("move {} to another level", count(moved, "item")));
        }
    }
    parts.extend(differences(&rest(old), &rest(new)));
    if parts.is_empty() {
        parts.push("only how its text is put together".to_owned());
    }
    detailed(&format!("Change {}", the(old, charts.0)), &parts)
}

fn one_kind(kind: &str) -> String {
    let an = kind.starts_with(['a', 'e', 'i', 'o', 'u']);
    format!("{} {kind}", if an { "an" } else { "a" })
}

/// All that is set on a block beside its text and its kind.
fn rest(block: &Block) -> Value {
    let mut all = serde_json::to_value(block).unwrap_or(Value::Null);
    if let Some(all) = all.as_object_mut() {
        all.remove("id");
        let content = all.remove("content");
        if let Some(Value::Object(mut content)) = content {
            for told in [
                "type", "inlines", "items", "level", "ordered", "latex", "caption",
            ] {
                content.remove(told);
            }
            // What stands at its usual value, in the one or the other.
            content.retain(|_, v| *v != json!("normal") && *v != json!("start"));
            all.extend(content);
        }
        if let Some(track) = all.remove("track")
            && track.get("inserted").is_some()
        {
            all.insert("tracked change".into(), Value::Bool(true));
        }
    }
    all
}

/// `"980" becomes "1,250"`.
fn words_changed(old: &str, new: &str) -> Vec<String> {
    let quoted = |t: &str| format!("\"{}\"", short(t, WORDS));
    let mut out = Vec::new();
    let mut gone: Option<String> = None;
    for (fate, text) in compare_texts(old, new) {
        match fate {
            Fate::Same => out.extend(gone.take().map(|g| format!("take out {}", quoted(&g)))),
            Fate::Removed => gone = Some(text),
            Fate::Added => out.push(match gone.take() {
                Some(gone) => format!("{} becomes {}", quoted(&gone), quoted(&text)),
                None => format!("put in {}", quoted(&text)),
            }),
        }
    }
    out.extend(gone.map(|g| format!("take out {}", quoted(&g))));
    out
}

/// The words that look otherwise than before, and how.
fn looks_changed(old: &[Letter], new: &[Letter]) -> Vec<String> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    let mut last: Option<(&Value, &Value)> = None;
    for (a, b) in old.iter().zip(new) {
        if a.look == b.look {
            last = None;
            continue;
        }
        if last != Some((&a.look, &b.look)) {
            let how = differences(&told_marks(&a.look), &told_marks(&b.look));
            // Next to the last with the same change: one stretch.
            match out.last_mut() {
                Some((_, was)) if last.is_some() && *was == how => {}
                _ => out.push((String::new(), how)),
            }
            last = Some((&a.look, &b.look));
        }
        if let Some((words, _)) = out.last_mut() {
            words.push(b.shown);
        }
    }
    let told = out.into_iter().filter(|(_, how)| !how.is_empty());
    told.map(|(words, how)| {
        format!(
            "\"{}\" {}",
            short(&words.replace('\u{fffc}', "…"), WORDS),
            how.join(", ")
        )
    })
    .collect()
}

/// The marks of a letter, with a tracked change as one that is or isn't.
fn told_marks(look: &Value) -> Value {
    let mut look = look.clone();
    if let Some(marks) = look.as_object_mut() {
        let tracked = marks.remove("track").is_some() | marks.remove("formatted").is_some();
        if tracked {
            marks.insert("tracked change".into(), Value::Bool(true));
        }
        if let Some(all) = marks.remove("comments") {
            let count = all.as_array().map_or(0, Vec::len);
            marks.insert("comments".into(), Value::from(count));
        }
    }
    look
}

// ----- Calc, charts and data --------------------------------------------

fn at(cell: &Cell) -> String {
    format!("{}!{}", cell.0, CellRange::cell(cell.1, cell.2).a1())
}

/// A cell's formula and value, as it is told.
fn held(held: &Held) -> String {
    match held {
        (Some(formula), value) if value.is_empty() => formula.clone(),
        (Some(formula), value) => format!("{formula} ({})", short(value, WORDS)),
        (None, value) => short(value, WORDS),
    }
}

/// Those of `new` that `old` hasn't.
fn only<'a>(new: &'a [String], old: &[String]) -> Vec<&'a String> {
    new.iter().filter(|n| !old.contains(n)).collect()
}

/// `Insert 2 rows in Data at row 3.`
fn shifted(shift: &Shift<'_>) -> String {
    let n = usize::try_from(shift.delta.abs()).unwrap_or(0);
    let (many, at) = match shift.axis {
        Axis::Rows => (count(n, "row"), format!("row {}", shift.at)),
        Axis::Columns => (
            count(n, "column"),
            format!("column {}", column_letters(shift.at)),
        ),
    };
    let (verb, place) = match shift.delta > 0 {
        true => ("Insert", "at"),
        false => ("Delete", "from"),
    };
    format!("{verb} {many} in {}, {place} {at}.", shift.sheet)
}

fn workbook(old: &OpenDoc, new: &OpenDoc, shift: Option<&Shift<'_>>) -> Vec<String> {
    let mut out = Vec::new();
    let (was, is) = (old.calc.sheet_names(), new.calc.sheet_names());
    let (gone, come) = (only(&was, &is), only(&is, &was));
    let renamed = match (&gone[..], &come[..]) {
        ([from], [to]) if was.len() == is.len() => Some((*from, *to)),
        _ => None,
    };
    match renamed {
        Some((from, to)) => out.push(format!("Rename the sheet {from} to {to}.")),
        None => {
            out.extend(come.iter().map(|s| format!("Add the sheet {s}.")));
            out.extend(gone.iter().map(|s| {
                let tables = old.calc.tables().filter(|t| t.sheet == **s);
                let tables: Vec<String> = tables.map(|t| t.name.clone()).collect();
                match tables.is_empty() {
                    true => format!("Delete the sheet {s}, with all that is on it."),
                    false => format!(
                        "Delete the sheet {s}, with all that is on it: {} {}.",
                        if tables.len() == 1 {
                            "the table"
                        } else {
                            "the tables"
                        },
                        listed(&tables, MOST)
                    ),
                }
            }));
        }
    }
    if come.is_empty() && gone.is_empty() && was != is {
        out.push(format!("Put the sheets in this order: {}.", is.join(", ")));
    }
    out.extend(tables(&old.calc, &new.calc));
    out.extend(names(&old.calc, &new.calc));

    // The cells of a sheet that goes or gets another name are told with it;
    // those of one that comes are counted.
    let told: BTreeSet<&String> = match renamed {
        Some((from, to)) => [from, to].into(),
        None => gone.iter().copied().collect(),
    };
    let (cells, deleted) = cells_apart(old, new, shift);
    if deleted > 0 {
        out.push(format!(
            "Delete what is in {} there.",
            count(deleted, "filled cell")
        ));
    }
    let cells = cells.iter().filter(|(p, _, _)| !told.contains(&p.0));
    let (mut typed, mut worked_out) = (Vec::new(), Vec::new());
    let mut filled: BTreeMap<&String, usize> = BTreeMap::new();
    for (place, was, is) in cells {
        if renamed.is_none() && come.contains(&&place.0) {
            *filled.entry(&place.0).or_default() += 1;
            continue;
        }
        let place = at(place);
        match (was, is) {
            // A formula follows rows and columns that moved.
            (Some((Some(a), before)), Some((Some(b), after))) if a == b || shift.is_some() => {
                if before != after {
                    worked_out.push(format!("{place} {before} → {after}"));
                }
            }
            (None, Some(is)) => typed.push(format!("Put {} in {place}.", held(is))),
            (Some(was), Some(is)) => {
                typed.push(format!(
                    "Put {} in {place}, in place of {}.",
                    held(is),
                    held(was)
                ));
            }
            (Some(was), None) => typed.push(format!("Empty {place}, which has {}.", held(was))),
            (None, None) => {}
        }
    }
    let filled = filled.into_iter();
    out.extend(filled.map(|(sheet, n)| format!("Fill {} on {sheet}.", count(n, "cell"))));
    out.extend(first_ones(typed, |n| {
        format!("Change {} more so.", count(n, "cell"))
    }));
    if !worked_out.is_empty() {
        let n = count(worked_out.len(), "cell");
        out.push(detailed(
            &format!("{n} with a formula would then show another value"),
            &worked_out,
        ));
    }
    out
}

/// Where a table is and what its columns are.
fn placed(t: &TableGeometry) -> String {
    let columns: Vec<String> = t.columns.clone();
    format!(
        "on {}, with {} and the columns {}",
        t.sheet,
        count(usize::try_from(t.rows).unwrap_or(0), "row"),
        listed(&columns, 2 * MOST)
    )
}

fn tables(old: &CalcWorkbook, new: &CalcWorkbook) -> Vec<String> {
    let mut out = Vec::new();
    let spot = |t: &TableGeometry| (t.sheet.clone(), t.header_row, t.left_col);
    let mut gone: Vec<&TableGeometry> = old
        .tables()
        .filter(|t| new.table(&t.name).is_none())
        .collect();
    for t in new.tables() {
        if let Some(before) = old.table(&t.name) {
            let mut how = Vec::new();
            if before.rows != t.rows {
                how.push(format!("{} → {} rows", before.rows, t.rows));
            }
            let come: Vec<String> = only(&t.columns, &before.columns)
                .into_iter()
                .cloned()
                .collect();
            let went: Vec<String> = only(&before.columns, &t.columns)
                .into_iter()
                .cloned()
                .collect();
            if !come.is_empty() {
                how.push(format!("new columns {}", listed(&come, MOST)));
            }
            if !went.is_empty() {
                how.push(format!("without the columns {}", listed(&went, MOST)));
            }
            if before.totals != t.totals {
                how.push(format!(
                    "totals row {}",
                    if t.totals { "on" } else { "off" }
                ));
            }
            if !how.is_empty() {
                out.push(detailed(&format!("Change the table {}", t.name), &how));
            }
        } else if let Some(n) = gone.iter().position(|g| spot(g) == spot(t)) {
            let from = gone.remove(n);
            out.push(format!("Rename the table {} to {}.", from.name, t.name));
        } else {
            out.push(format!("Make the table {} {}.", t.name, placed(t)));
        }
    }
    // Those of a sheet that is deleted are told with it.
    let sheets = new.sheet_names();
    for t in gone.iter().filter(|t| sheets.contains(&t.sheet)) {
        out.push(format!("{} would no longer be a table.", t.name));
    }
    out
}

fn names(old: &CalcWorkbook, new: &CalcWorkbook) -> Vec<String> {
    let mut out = Vec::new();
    let before = old.named_ranges();
    let after = new.named_ranges();
    for n in &after {
        match before
            .iter()
            .find(|b| (&b.name, &b.scope) == (&n.name, &n.scope))
        {
            None => out.push(format!("Give {} the name {}.", n.refers_to, n.name)),
            Some(b) if b.refers_to != n.refers_to => out.push(format!(
                "Let the name {} stand for {}, not {}.",
                n.name, n.refers_to, b.refers_to
            )),
            Some(_) => {}
        }
    }
    let gone = before.iter().filter(|b| {
        !after
            .iter()
            .any(|n| (&b.name, &b.scope) == (&n.name, &n.scope))
    });
    out.extend(gone.map(|b| format!("Take away the name {}.", b.name)));
    out
}

fn charts(old: &ChartSet, new: &ChartSet) -> Vec<String> {
    let name = |set: &ChartSet, id: &str| {
        let spec = set.charts.get(id);
        let name = spec.and_then(|s| s.name.clone().or_else(|| s.title.clone()));
        name.map_or_else(
            || format!("the chart {id}"),
            |n| format!("the chart \"{n}\""),
        )
    };
    let mut out = Vec::new();
    for (id, spec) in &new.charts {
        let bound = new.bindings.get(id);
        let Some(before) = old.charts.get(id) else {
            let follows = bound.map_or(String::new(), |b| {
                let table = serde_json::to_value(b).unwrap_or(Value::Null);
                let table = table["table"].as_str().unwrap_or_default().to_owned();
                match table.is_empty() {
                    true => String::new(),
                    false => format!(", which follows the table {table}"),
                }
            });
            let title = spec.name.as_ref().or(spec.title.as_ref());
            let title = title.map_or(String::new(), |t| format!(", \"{t}\""));
            let kind = serde_json::to_value(spec.kind).unwrap_or(Value::Null);
            let kind = kind.as_str().unwrap_or_default().replace('_', " ");
            out.push(format!("Make a {kind} chart{title}{follows}."));
            continue;
        };
        let mut how = apart(before, spec);
        how.extend(apart(&old.bindings.get(id), &bound));
        if !how.is_empty() {
            out.push(detailed(&format!("Change {}", name(old, id)), &how));
        }
    }
    let gone = old.charts.keys().filter(|id| !new.charts.contains_key(*id));
    out.extend(gone.map(|id| format!("Delete {}.", name(old, id))));
    out
}

/// What changes in how the report shows a pivot table.
fn pivot_look(was: &PivotLayout, now: &PivotLayout) -> Vec<String> {
    let mut how = Vec::new();
    if was.form != now.form {
        how.push(match now.form {
            PivotForm::Tabular => "the tabular form".to_owned(),
            PivotForm::Outline => "the outline form".to_owned(),
            PivotForm::Compact => "the compact form".to_owned(),
        });
    }
    if was.labels_once != now.labels_once {
        how.push(if now.labels_once {
            "each group's label once".to_owned()
        } else {
            "labels in every row".to_owned()
        });
    }
    if was.blank_lines != now.blank_lines {
        how.push(if now.blank_lines {
            "a blank line after each group".to_owned()
        } else {
            "no blank lines".to_owned()
        });
    }
    for (verb, these, others) in [
        ("close", &now.closed, &was.closed),
        ("open", &was.closed, &now.closed),
    ] {
        let names = these.iter().filter(|g| !others.contains(g));
        how.extend(names.map(|g| format!("{verb} group {}", group_name(g))));
    }
    how
}

fn data(old: &OpenDoc, new: &OpenDoc) -> Vec<String> {
    let of = |doc: &OpenDoc| {
        let mut q = serde_json::to_value(&doc.queries).unwrap_or(Value::Null);
        if let Some(q) = q.as_object_mut() {
            q.remove("change_log");
            q.remove("view_mark");
            if let Some(mut views) = q.remove("pipelines") {
                for view in views.as_array_mut().into_iter().flatten() {
                    // Told in words of its own.
                    if let Some(pivot) = view.get_mut("pivot").and_then(Value::as_object_mut) {
                        for look in [
                            "form",
                            "labels_once",
                            "blank_lines",
                            "closed",
                            "sort",
                            "conditions",
                            "calculated",
                        ] {
                            pivot.remove(look);
                        }
                    }
                }
                q.insert("views".into(), views);
            }
        }
        q
    };
    let mut out = Vec::new();
    let how = differences(&of(old), &of(new));
    if !how.is_empty() {
        out.push(detailed("Change the Data panel", &how));
    }
    for p in &new.queries.pipelines {
        let Some(now) = &p.pivot else { continue };
        let was = old.queries.pipeline(&p.id).and_then(|o| o.pivot.clone());
        let was = was.unwrap_or_default();
        let mut how = pivot_look(&was, now);
        let shown = |l: &PivotLayout| -> Vec<String> {
            let shown = l.values.iter().filter(|v| v.show.is_some());
            shown.map(crate::pivot::label).collect()
        };
        let (before, after) = (shown(&was), shown(now));
        let new_ones = after.iter().filter(|v| !before.contains(v));
        how.extend(new_ones.map(|v| format!("show {v}")));
        let gone = before.iter().filter(|v| !after.contains(v));
        how.extend(gone.map(|v| format!("no longer show {v}")));
        for (was, now, on, off) in [
            (
                &was.calculated,
                &now.calculated,
                "calculated field",
                "no more calculated field",
            ),
            (&was.sort, &now.sort, "in order", "no longer in order"),
            (
                &was.conditions,
                &now.conditions,
                "keep only",
                "no longer keep only",
            ),
        ] {
            let new_ones = now.iter().filter(|t| !was.contains(t));
            how.extend(new_ones.map(|t| format!("{on}: {t}")));
            let gone = was.iter().filter(|t| !now.contains(t));
            how.extend(gone.map(|t| format!("{off}: {t}")));
        }
        if !how.is_empty() {
            let name = p.name.clone().unwrap_or_else(|| p.id.to_string());
            out.push(format!("In the report, {name}: {}.", how.join(", ")));
        }
    }
    for (id, bytes) in &new.snapshots {
        if old.snapshots.get(id).is_some_and(|b| b != bytes) {
            let source = new.queries.source(id);
            let name = source.map_or_else(|| id.to_string(), |s| s.display_name.clone());
            out.push(format!("Change rows of the SQL table {name}."));
        }
    }
    if new.sql_history.entries != old.sql_history.entries {
        out.push("Keep the statement in the SQL history, which is saved in the file.".to_owned());
    }
    out
}
