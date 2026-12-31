//! `insert` (gap 6, rule 7): what the Insert tab puts in the text, as one
//! command with flat inputs, for the window, `dgd` and agents alike. Page,
//! column and line breaks, pictures, tables, charts, equations, contents lists,
//! the bibliography, the index and the boxes beside the text.
//!
//! One undo step; a field that `kind` doesn't take is refused, not ignored.

use docugrid_ast::{Block, BlockId, Color, FrameLine, Sidebar, SidebarText};
use serde_json::{Value, json};

use super::calc_ops::no_such;
use super::figure_ops::box_of;
use super::text_ops::{insert, line, new_block, place_for};
use super::{Result, Session};
use crate::host::Host;
use crate::ipc::{InsertKind, Response};

/// What `insert` was given, as the request has it.
#[derive(Debug, Default)]
pub(super) struct Insertion {
    pub after: Option<String>,
    pub under: Option<String>,
    pub picture: Option<String>,
    pub table: Option<String>,
    pub chart: Option<String>,
    pub latex: Option<String>,
    pub list: Option<docugrid_ast::ContentsList>,
    pub title: Option<String>,
    pub levels: Option<u8>,
    pub caption: Option<String>,
    pub alt: Option<String>,
    pub text: Option<String>,
    pub color: Option<String>,
    pub ids: Vec<BlockId>,
    pub line_after: bool,
}

/// The command's name of `kind`, as it is written.
fn kind_name(kind: InsertKind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// The fields that `kind` takes, besides `after`, `under` and `ids`.
fn fields_of(kind: InsertKind) -> &'static [&'static str] {
    use InsertKind as K;
    match kind {
        K::PageBreak | K::ColumnBreak | K::Divider | K::Bibliography | K::Index => &[],
        K::Picture => &["picture", "caption", "alt"],
        K::Table => &["table", "caption"],
        K::Chart => &["chart", "caption"],
        K::Equation => &["latex"],
        K::Contents => &["list", "title", "levels"],
        K::Sidebar => &["text"],
        K::PullQuote | K::KeyFigure => &["text", "color"],
    }
}

/// The text of a sidebar of this kind, or `None` for what isn't one.
fn sidebar_text(kind: InsertKind) -> Option<SidebarText> {
    match kind {
        InsertKind::Sidebar => Some(SidebarText::Normal),
        InsertKind::PullQuote => Some(SidebarText::Quote),
        InsertKind::KeyFigure => Some(SidebarText::KeyFigure),
        _ => None,
    }
}

fn needs(kind: InsertKind, field: &str, value: Option<&String>) -> Result<String> {
    match value.map(|v| v.trim()).filter(|v| !v.is_empty()) {
        Some(v) => Ok(v.to_owned()),
        None => Err(format!(
            "A {} needs {field}.",
            kind_name(kind).replace('_', " ")
        )),
    }
}

/// A block of `content` (as it is written in a file) with a new ID.
fn block_of(content: Value) -> Result<Block> {
    let id = BlockId::generate().map_err(|e| e.to_string())?;
    serde_json::from_value(json!({ "id": id, "content": content })).map_err(|e| e.to_string())
}

/// The caption's words, with live values, as `add_text` reads them.
fn caption_of(text: Option<&String>) -> Result<Value> {
    let inlines = match text.map(|t| t.trim()).filter(|t| !t.is_empty()) {
        Some(t) => line(t)?,
        None => Vec::new(),
    };
    serde_json::to_value(inlines).map_err(|e| e.to_string())
}

impl<H: Host> Session<H> {
    pub(super) fn insert(&mut self, kind: InsertKind, given: Insertion) -> Result<Response> {
        let used = [
            ("picture", given.picture.is_some()),
            ("table", given.table.is_some()),
            ("chart", given.chart.is_some()),
            ("latex", given.latex.is_some()),
            ("list", given.list.is_some()),
            ("title", given.title.is_some()),
            ("levels", given.levels.is_some()),
            ("caption", given.caption.is_some()),
            ("alt", given.alt.is_some()),
            ("text", given.text.is_some()),
            ("color", given.color.is_some()),
        ];
        let takes = fields_of(kind);
        if let Some((field, _)) = used.iter().find(|(f, set)| *set && !takes.contains(f)) {
            let mut all = vec!["after", "under"];
            all.extend(takes);
            return Err(format!(
                "A {} takes no {field}. It takes: {}.",
                kind_name(kind).replace('_', " "),
                all.join(", ")
            ));
        }

        // Read before the document is looked at, as it works out values.
        if kind == InsertKind::Equation
            && let Some(latex) = given
                .latex
                .as_deref()
                .map(str::trim)
                .filter(|l| !l.is_empty())
            && let Some(problem) = self.equation_problem(latex)
        {
            return Err(format!("That equation can't be read: {problem}"));
        }
        let doc = self.doc.document();
        let (si, mut index) = place_for(doc, given.after.as_deref(), given.under.as_deref())?;
        let section = &doc.sections[si];
        let anchor = index.checked_sub(1).map(|i| &section.blocks[i]);
        let mut blocks = Vec::new();
        let label = match kind {
            InsertKind::PageBreak => {
                blocks.push(block_of(json!({ "type": "page_break" }))?);
                "Insert page break"
            }
            InsertKind::ColumnBreak => {
                if section.columns.is_none() {
                    return Err(
                        "That section has one column. Set page columns for it first \
                         (Layout > Columns), or put in a page_break."
                            .into(),
                    );
                }
                blocks.push(block_of(json!({ "type": "column_break" }))?);
                "Insert column break"
            }
            InsertKind::Divider => {
                let mut block = new_block(Vec::new())?;
                block.format.border =
                    serde_json::from_value(json!({ "bottom": true, "width_tenths_pt": 10 }))
                        .map_err(|e| e.to_string())?;
                // In a box, it is part of the box, as typing is.
                block.sidebar = anchor.and_then(|b| b.sidebar.clone());
                blocks.push(block);
                "Insert divider"
            }
            InsertKind::Picture => {
                let asset = needs(kind, "picture", given.picture.as_ref())?;
                if self.doc.assets.get(&asset).is_none() {
                    return Err(format!(
                        "No picture {asset} in this file. add_image (its bytes) or insert_image \
                         (a file) puts one in and answers with its asset."
                    ));
                }
                blocks.push(block_of(json!({
                    "type": "image",
                    "asset": asset,
                    "alt": given.alt.as_deref().unwrap_or("").trim(),
                    "caption": caption_of(given.caption.as_ref())?,
                }))?);
                "Insert picture"
            }
            InsertKind::Table => {
                let name = needs(kind, "table", given.table.as_ref())?;
                let Some(table) = self.doc.calc.table(&name) else {
                    let names: Vec<String> =
                        self.doc.calc.tables().map(|t| t.name.clone()).collect();
                    return Err(no_such("table", &name, "Tables here", &names));
                };
                blocks.push(block_of(json!({
                    "type": "table",
                    "table": table.name,
                    "caption": caption_of(given.caption.as_ref())?,
                }))?);
                "Insert table"
            }
            InsertKind::Chart => {
                let name = needs(kind, "chart", given.chart.as_ref())?;
                let charts = &self.doc.charts.charts;
                let found = charts.get(&name).map(|_| name.clone()).or_else(|| {
                    let named = |s: &docugrid_charts::ChartSpec| {
                        s.name.as_deref().or(s.title.as_deref()) == Some(name.as_str())
                    };
                    let mut hits = charts.iter().filter(|(_, s)| named(s));
                    match (hits.next(), hits.next()) {
                        (Some((id, _)), None) => Some(id.clone()),
                        _ => None,
                    }
                });
                let Some(chart) = found else {
                    let names: Vec<String> = charts
                        .iter()
                        .map(|(id, s)| match s.name.as_deref().or(s.title.as_deref()) {
                            Some(n) => format!("{id} ({n})"),
                            None => id.clone(),
                        })
                        .collect();
                    return Err(no_such("chart", &name, "Charts here", &names));
                };
                blocks.push(block_of(json!({
                    "type": "chart",
                    "chart": chart,
                    "caption": caption_of(given.caption.as_ref())?,
                }))?);
                "Insert chart"
            }
            InsertKind::Equation => {
                let latex = needs(kind, "latex", given.latex.as_ref())?;
                blocks.push(block_of(json!({ "type": "equation", "latex": latex }))?);
                "Insert equation"
            }
            InsertKind::Contents => {
                let list = given.list.unwrap_or_default();
                if given.levels.is_some_and(|l| !(1..=3).contains(&l)) {
                    return Err("levels is 1, 2 or 3: the lowest heading level listed.".into());
                }
                if given.levels.is_some() && list != docugrid_ast::ContentsList::Headings {
                    return Err("levels is for a contents list of headings.".into());
                }
                let mut content = json!({ "type": "contents", "list": list });
                if let Some(title) = &given.title {
                    content["title"] = json!(title.trim());
                }
                if let Some(levels) = given.levels {
                    content["levels"] = json!(levels);
                }
                blocks.push(block_of(content)?);
                "Insert contents"
            }
            InsertKind::Bibliography => {
                blocks.push(block_of(json!({ "type": "bibliography" }))?);
                "Insert bibliography"
            }
            InsertKind::Index => {
                blocks.push(block_of(json!({ "type": "index" }))?);
                "Insert index"
            }
            InsertKind::Sidebar | InsertKind::PullQuote | InsertKind::KeyFigure => {
                return self.insert_box(kind, si, index, given);
            }
        };
        // What isn't text goes below the box that `after` is in.
        if kind != InsertKind::Divider && anchor.is_some_and(|b| b.sidebar.is_some()) {
            index = box_of(&section.blocks, index - 1).end;
        }
        if given.line_after {
            blocks.push(new_block(Vec::new())?);
        }
        self.put_in(label, si, index, blocks, given.ids)
    }

    /// A sidebar, pull quote or key figure beside the block before `index`.
    fn insert_box(
        &mut self,
        kind: InsertKind,
        si: usize,
        mut index: usize,
        given: Insertion,
    ) -> Result<Response> {
        let section = &self.doc.document().sections[si];
        if section.canvas.is_some() {
            return Err(
                "Sidebars stand beside text that runs down the page. On a free-layout \
                 page, add a frame with add_frame."
                    .into(),
            );
        }
        let Some(anchor) = index.checked_sub(1).map(|i| &section.blocks[i]) else {
            return Err("A sidebar stands beside a paragraph: give after, its ID.".into());
        };
        if anchor.sidebar.is_some() {
            return Err(format!(
                "{} is in a sidebar already. Give after: the paragraph that the new one should \
                 stand beside.",
                anchor.id
            ));
        }
        // After the boxes that stand beside it already.
        while section
            .blocks
            .get(index)
            .is_some_and(|b| b.sidebar.is_some())
        {
            index += 1;
        }
        let text = sidebar_text(kind).unwrap_or_default();
        let mut look: Sidebar = self.new_sidebar(text);
        if let Some(c) = given.color.as_deref() {
            let color = Color::new(c.trim()).map_err(|_| {
                format!("{c} is not a colour. Write it as #RRGGBB, such as #0B3D6B.")
            })?;
            look.line = Some(FrameLine { color, width: 5 });
        }
        let words = given.text.as_deref().unwrap_or("");
        let lines: Vec<&str> = words.trim_matches(['\r', '\n']).lines().collect();
        let mut blocks = Vec::new();
        for l in if lines.is_empty() { vec![""] } else { lines } {
            let mut block = new_block(line(l.trim())?)?;
            block.sidebar = Some(look.clone());
            blocks.push(block);
        }
        let label = match kind {
            InsertKind::PullQuote => "Insert pull quote",
            InsertKind::KeyFigure => "Insert key figure",
            _ => "Insert sidebar",
        };
        self.put_in(label, si, index, blocks, given.ids)
    }

    /// Puts `blocks` in at `index` of section `si`, with the IDs the
    /// editor gave, tracked when changes are, as one step.
    fn put_in(
        &mut self,
        label: &str,
        si: usize,
        index: usize,
        mut blocks: Vec<Block>,
        ids: Vec<BlockId>,
    ) -> Result<Response> {
        self.one_value_each(&blocks)?;
        if !ids.is_empty() {
            if ids.len() != blocks.len() {
                return Err(format!(
                    "Give one ID for each new block: {} here, or none.",
                    blocks.len()
                ));
            }
            let doc = self.doc.document();
            if let Some(id) = ids.iter().find(|id| doc.locate(id).is_some()) {
                return Err(format!(
                    "The ID {id} is taken. Leave ids out, or make up others."
                ));
            }
            for (block, id) in blocks.iter_mut().zip(ids) {
                block.id = id;
            }
        }
        if let Some(who) = self.tracked_now() {
            blocks.iter_mut().for_each(|b| b.track_as_new(&who));
        }
        let doc = self.doc.document();
        let section = &doc.sections[si];
        let before = index
            .checked_sub(1)
            .map(|i| section.blocks[i].id.to_string());
        let commands = insert(section, index, before.as_deref(), &blocks);
        let ids: Vec<BlockId> = blocks.into_iter().map(|b| b.id).collect();
        self.text_step(label, commands, &ids)
    }
}
