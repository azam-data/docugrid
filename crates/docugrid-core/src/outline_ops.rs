//! The outline for agents (rule 4): what the file holds, in one short
//! answer, so that a small model need not read the whole report. It only
//! reads. Every name and ID in it is one that the other commands take.
//!
//! An answer has at most so many entries of each kind; `left_out` says what
//! more there is and how to ask for it, so all of the file can be reached.

use docugrid_ast::{Block, BlockContent, Document, DocumentId, Inline, ListItem, Section};
use docugrid_calc::structref::TableGeometry;
use docugrid_calc::{CalcValue, CalcWorkbook};
use docugrid_pipeline::sql::sql_names;

use super::calc_ops::no_such;
use super::{Result, Session};
use crate::host::Host;
use crate::ipc::{
    Outline, OutlineChart, OutlineColumn, OutlineDocument, OutlineItem, OutlineName,
    OutlineSection, OutlineTable, Response,
};

/// Most headings, and most table columns, of the outline of a document.
const MAX_MAIN: usize = 40;
/// Most entries of each other list there.
const MAX_OTHER: usize = 20;
/// Most blocks of a part, or columns of a table, in one answer.
const MAX_PAGE: usize = 60;
/// Letters of a text that are shown.
const TEXT_CHARS: usize = 60;
/// Letters of a sample value.
const SAMPLE_CHARS: usize = 24;
/// Sample values for each column, and for those of a table asked for.
const SAMPLES: usize = 3;
const MORE_SAMPLES: usize = 5;
/// Rows looked at to tell a column's type.
const ROWS_READ: i32 = 1_000;

/// The start of `text` in one line.
fn short(text: &str, most: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(most) {
        None => line,
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
    }
}

/// The words of a text. A live value is shown as what it reads, such as
/// `{Loans[Amount]}`: its number is the app's to work out.
fn words(inlines: &[Inline], out: &mut String) {
    for i in inlines.iter().filter(|i| !i.is_deleted()) {
        match i {
            Inline::Text { text, .. } => out.push_str(text),
            Inline::DataPill { reference, .. } => {
                out.push('{');
                out.push_str(reference.trim());
                out.push('}');
            }
            Inline::Math { latex, .. } => out.push_str(latex),
            Inline::LineBreak { .. } => out.push(' '),
            Inline::CrossRef { .. }
            | Inline::Footnote { .. }
            | Inline::Sparkline(_)
            | Inline::Citation(_) => {}
        }
    }
}

fn item_words(items: &[ListItem], out: &mut String) {
    for item in items {
        words(&item.inlines, out);
        out.push_str("; ");
        item_words(&item.children, out);
    }
}

/// A block as the outline lists it; its kind is its `type` in `edit`.
pub(super) fn item(block: &Block) -> OutlineItem {
    let mut text = String::new();
    let (mut level, mut table, mut chart) = (None, None, None);
    let kind = match &block.content {
        BlockContent::Paragraph { inlines, .. } => {
            words(inlines, &mut text);
            "paragraph"
        }
        BlockContent::Heading {
            level: l, inlines, ..
        } => {
            level = Some(*l);
            words(inlines, &mut text);
            "heading"
        }
        BlockContent::List { items, .. } => {
            item_words(items, &mut text);
            "list"
        }
        BlockContent::Table {
            table: t, caption, ..
        } => {
            table = Some(t.clone());
            words(caption, &mut text);
            "table"
        }
        BlockContent::Chart {
            chart: c, caption, ..
        } => {
            chart = Some(c.clone());
            words(caption, &mut text);
            "chart"
        }
        BlockContent::Image { alt, caption, .. } => {
            words(caption, &mut text);
            if text.trim().is_empty() {
                text.clone_from(alt);
            }
            "image"
        }
        BlockContent::Equation { latex } => {
            text.clone_from(latex);
            "equation"
        }
        BlockContent::Bibliography { .. } => "bibliography",
        BlockContent::Index => "index",
        BlockContent::Contents { .. } => "contents",
        BlockContent::PageBreak => "page_break",
        BlockContent::ColumnBreak => "column_break",
    };
    OutlineItem {
        id: block.id.to_string(),
        kind,
        level,
        text: short(text.trim_end_matches("; "), TEXT_CHARS),
        table,
        chart,
        section: None,
    }
}

fn level(block: &Block) -> Option<u8> {
    match block.content {
        BlockContent::Heading { level, .. } if !block.is_gone() => Some(level),
        _ => None,
    }
}

/// The blocks of a section, without those taken out by tracked changes.
fn kept(section: &Section) -> impl Iterator<Item = &Block> {
    section.blocks.iter().filter(|b| !b.is_gone())
}

/// What is in the section or under the heading `id`: the heading itself
/// first, then all up to the next one of its level or above.
pub(super) fn part<'a>(doc: &'a Document, id: &str) -> Result<Vec<&'a Block>> {
    if let Some(section) = doc.sections.iter().find(|s| s.id.as_str() == id) {
        return Ok(kept(section).collect());
    }
    for section in &doc.sections {
        let mut from = kept(section).skip_while(|b| b.id.as_str() != id);
        let Some(heading) = from.next() else {
            continue;
        };
        let Some(top) = level(heading) else { break };
        let under = from.take_while(|b| level(b).is_none_or(|l| l > top));
        return Ok(std::iter::once(heading).chain(under).collect());
    }
    let mut known = Vec::new();
    for section in &doc.sections {
        known.push(section.id.to_string());
        let headings = kept(section).filter(|b| level(b).is_some());
        known.extend(headings.map(|b| format!("{} ({})", b.id, item(b).text)));
    }
    Err(no_such(
        "section or heading",
        id,
        "Sections and headings here",
        &known,
    ))
}

/// Cuts `list` to `most` entries; answers how many went.
fn cut<T>(list: &mut Vec<T>, most: usize) -> usize {
    let gone = list.len().saturating_sub(most);
    list.truncate(most);
    gone
}

/// The type of a column and some different values of it, from its first
/// [`ROWS_READ`] rows.
fn column(calc: &CalcWorkbook, t: &TableGeometry, index: usize, samples: usize) -> OutlineColumn {
    let col = t.left_col + i32::try_from(index).unwrap_or(0);
    let mut kind = "empty";
    let mut shown: Vec<String> = Vec::new();
    for row in t.header_row + 1..=t.header_row + t.rows.min(ROWS_READ) {
        let this = match calc.value(&t.sheet, row, col) {
            Ok(CalcValue::Number(_)) if calc.shows_date(&t.sheet, row, col) => "date",
            Ok(CalcValue::Number(_)) => "number",
            Ok(CalcValue::Bool(_)) => "true_false",
            Ok(CalcValue::Text(s)) if !s.trim().is_empty() => "text",
            Ok(CalcValue::Error(_)) => "error",
            _ => continue,
        };
        // An error says nothing of what the others are.
        kind = match (kind, this) {
            ("empty" | "error", _) => this,
            (_, "error") => kind,
            _ if kind == this => kind,
            _ => "mixed",
        };
        if shown.len() < samples {
            let text = calc.formatted(&t.sheet, row, col).unwrap_or_default();
            let text = short(&text, SAMPLE_CHARS);
            if !text.is_empty() && !shown.contains(&text) {
                shown.push(text);
            }
        }
    }
    OutlineColumn {
        name: t.columns[index].clone(),
        kind,
        samples: shown,
    }
}

/// The columns of a table and their types.
pub(super) fn calc_columns(calc: &CalcWorkbook, t: &TableGeometry) -> Vec<(String, &'static str)> {
    let columns = (0..t.columns.len()).map(|i| column(calc, t, i, 0));
    columns.map(|c| (c.name, c.kind)).collect()
}

fn table(
    calc: &CalcWorkbook,
    t: &TableGeometry,
    columns: std::ops::Range<usize>,
    samples: usize,
) -> OutlineTable {
    OutlineTable {
        name: t.name.clone(),
        sheet: t.sheet.clone(),
        rows: t.rows,
        columns: columns.map(|i| column(calc, t, i, samples)).collect(),
    }
}

impl<H: Host> Session<H> {
    pub(super) fn outline(
        &mut self,
        document: Option<&str>,
        part: Option<&str>,
        table: Option<&str>,
        after: Option<&str>,
    ) -> Result<Response> {
        // The open document's own numbers in tables that read its settings.
        self.settle_settings();
        let outline = match (part, table) {
            (Some(_), Some(_)) => {
                return Err("Ask for a part or for a table, not for both at once.".into());
            }
            (None, Some(_)) if document.is_some() => {
                return Err(
                    "The documents of a file share its tables: leave out document to ask for a table."
                        .into(),
                );
            }
            (None, None) if after.is_some() => {
                return Err("after goes with part or table: it goes on with a long one.".into());
            }
            (Some(id), None) => self.outline_part(self.outlined(document)?, id, after)?,
            (None, Some(name)) => self.outline_table(name, after)?,
            (None, None) => self.outline_of(self.outlined(document)?),
        };
        Ok(Response::Outline(outline))
    }

    /// The document asked for, or the open one.
    fn outlined(&self, id: Option<&str>) -> Result<(&DocumentId, &Document)> {
        let package = &self.doc.package;
        let Some(id) = id else {
            return Ok((package.open_id(), self.doc.document()));
        };
        package
            .documents()
            .find(|(known, _)| known.as_str() == id)
            .ok_or_else(|| {
                let known: Vec<String> = package
                    .list()
                    .entries()
                    .map(|e| format!("{} ({})", e.id, self.doc.document_label(&e.id)))
                    .collect();
                no_such("document", id, "Documents here", &known)
            })
    }

    fn outline_part(
        &self,
        (id, doc): (&DocumentId, &Document),
        name: &str,
        after: Option<&str>,
    ) -> Result<Outline> {
        let blocks = part(doc, name)?;
        let from = match after {
            None => 0,
            Some(a) => {
                let at = blocks.iter().position(|b| b.id.as_str() == a);
                1 + at.ok_or_else(|| {
                    let ids: Vec<String> = blocks.iter().map(|b| b.id.to_string()).collect();
                    no_such("block", a, "Blocks in that part", &ids)
                })?
            }
        };
        let mut out = Outline {
            document: Some(self.outline_document(id)),
            blocks: blocks[from..].iter().map(|b| item(b)).collect(),
            ..Outline::default()
        };
        let more = cut(&mut out.blocks, MAX_PAGE);
        if let (1.., Some(last)) = (more, out.blocks.last()) {
            out.left_out.push(format!(
                "{more} more blocks: ask again with after: \"{}\"",
                last.id
            ));
        }
        Ok(out)
    }

    fn outline_table(&self, name: &str, after: Option<&str>) -> Result<Outline> {
        let calc = &self.doc.calc;
        let Some(t) = calc.table(name.trim()) else {
            let names: Vec<String> = calc.tables().map(|t| t.name.clone()).collect();
            return Err(no_such("table", name, "Tables here", &names));
        };
        let from = match after {
            None => 0,
            Some(a) => {
                let lower = a.trim().to_lowercase();
                let at = t.columns.iter().position(|c| c.to_lowercase() == lower);
                1 + at.ok_or_else(|| {
                    no_such("column", a, &format!("Columns of {}", t.name), &t.columns)
                })?
            }
        };
        let to = t.columns.len().min(from + MAX_PAGE);
        let mut out = Outline {
            tables: vec![table(calc, t, from..to, MORE_SAMPLES)],
            ..Outline::default()
        };
        let more = t.columns.len() - to;
        if more > 0 {
            out.left_out.push(format!(
                "{more} more columns: ask again with after: \"{}\"",
                t.columns[to - 1]
            ));
        }
        Ok(out)
    }

    fn outline_document(&self, id: &DocumentId) -> OutlineDocument {
        let groups = &self.doc.package.list().groups;
        OutlineDocument {
            id: id.to_string(),
            name: self.doc.document_label(id),
            group: groups
                .iter()
                .find(|g| g.documents.iter().any(|e| e.id == *id))
                .map(|g| g.name.clone())
                .unwrap_or_default(),
            open: id == self.doc.package.open_id(),
        }
    }

    fn outline_of(&self, (id, doc): (&DocumentId, &Document)) -> Outline {
        let mut out = Outline {
            document: Some(self.outline_document(id)),
            ..Outline::default()
        };
        self.outline_text(doc, &mut out);
        self.outline_data(&mut out);
        let list = self.doc.package.list();
        if list.entries().count() > 1 {
            let others = list.entries().filter(|e| e.id != *id);
            out.other_documents = others.map(|e| self.outline_document(&e.id)).collect();
            let more = cut(&mut out.other_documents, MAX_OTHER);
            if more > 0 {
                let line = format!("{more} more documents: documents lists them all");
                out.left_out.push(line);
            }
        }
        out
    }

    /// The sections, headings and figures of a document.
    fn outline_text(&self, doc: &Document, out: &mut Outline) {
        let several = doc.sections.len() > 1;
        for section in &doc.sections {
            out.sections.push(OutlineSection {
                id: section.id.to_string(),
                title: section.title.as_deref().map(|t| short(t, TEXT_CHARS)),
                free_layout: section.canvas.is_some(),
                blocks: kept(section).count(),
            });
            for block in kept(section) {
                let list = match block.content {
                    BlockContent::Heading { .. } => &mut out.headings,
                    BlockContent::Table { .. }
                    | BlockContent::Chart { .. }
                    | BlockContent::Image { .. } => &mut out.figures,
                    _ => continue,
                };
                list.push(OutlineItem {
                    section: several.then(|| section.id.to_string()),
                    ..item(block)
                });
            }
        }
        // The deepest levels go first: those left still cover the report.
        let all = out.headings.len();
        for deepest in (1..BlockContent::MAX_HEADING_LEVEL).rev() {
            if out.headings.len() <= MAX_MAIN {
                break;
            }
            out.headings.retain(|h| h.level <= Some(deepest));
        }
        cut(&mut out.headings, MAX_MAIN);
        let more = all - out.headings.len();
        if more > 0 {
            out.left_out.push(format!(
                "{more} more headings: ask with part: the ID of a heading or section above them"
            ));
        }
        let more = cut(&mut out.figures, MAX_OTHER);
        if more > 0 {
            out.left_out.push(format!(
                "{more} more figures: ask with part: the ID of the heading or section they are in"
            ));
        }
        // Without any heading a part is asked for by its section.
        let more = cut(&mut out.sections, MAX_MAIN);
        if more > 0 {
            out.left_out
                .push(format!("{more} more sections: document gives them all"));
        }
    }

    /// What all documents of the file share: tables, named cells, charts and
    /// Data views.
    fn outline_data(&self, out: &mut Outline) {
        let calc = &self.doc.calc;
        let mut room = MAX_MAIN;
        let (mut names, mut columns) = (Vec::new(), 0);
        for t in calc.tables() {
            if room == 0 || out.tables.len() == MAX_OTHER {
                names.push(t.name.clone());
                continue;
            }
            let shown = t.columns.len().min(room);
            room -= shown;
            columns += t.columns.len() - shown;
            out.tables.push(table(calc, t, 0..shown, SAMPLES));
        }
        if columns > 0 {
            let cut = out.tables.last().map_or("", |t| t.name.as_str());
            let line = format!("{columns} more columns of {cut}: ask with table: \"{cut}\"");
            out.left_out.push(line);
        }
        if !names.is_empty() {
            let more = cut(&mut names, MAX_MAIN);
            out.more_tables = names;
            let line = "more_tables has only names: ask with table: one of them";
            out.left_out.push(match more {
                0 => line.to_owned(),
                n => format!("{line}; calc_overview has {n} more"),
            });
        }

        out.named_cells = calc
            .named_ranges()
            .into_iter()
            .map(|n| {
                let at = calc.locate("", &n.refers_to);
                let cell =
                    at.filter(|l| (l.range.top, l.range.left) == (l.range.bottom, l.range.right));
                let value =
                    cell.and_then(|l| calc.formatted(&l.sheet, l.range.top, l.range.left).ok());
                OutlineName {
                    name: n.name,
                    refers_to: n.refers_to,
                    value: value.map(|v| short(&v, SAMPLE_CHARS)),
                }
            })
            .collect();
        let more = cut(&mut out.named_cells, MAX_OTHER);
        if more > 0 {
            let line = format!("{more} more named cells: calc_overview lists them all");
            out.left_out.push(line);
        }

        let charts = self.doc.charts.charts.iter();
        out.charts = charts
            .map(|(id, spec)| OutlineChart {
                id: id.clone(),
                name: spec.name.clone().or_else(|| spec.title.clone()),
            })
            .collect();
        let more = cut(&mut out.charts, MAX_OTHER);
        if more > 0 {
            let line = format!("{more} more charts: chart_list lists them all");
            out.left_out.push(line);
        }

        let views = sql_names(&self.doc.queries).into_iter();
        out.data_views = views.map(|(name, _)| name).collect();
        let more = cut(&mut out.data_views, MAX_OTHER);
        if more > 0 {
            let line = format!("{more} more Data views: data_sql_tables lists them all");
            out.left_out.push(line);
        }
    }
}
