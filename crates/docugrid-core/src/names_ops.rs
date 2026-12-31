//! Rule 3 for edits of the report (gap fix 3, 2026-12-30): an edit that
//! brings in a Data Pill, sparkline or equation reference, a table block, a
//! cross-reference or a font that names something not here changes nothing
//! and says what is wrong, with the names that are here. A name the
//! document already uses is let through, so a file that already holds a
//! broken name still opens and can be edited.

use std::collections::BTreeSet;

use docugrid_ast::{Block, BlockContent, BlockId, Command, Inline, ListItem};
use docugrid_calc::CellRange;
use docugrid_typeset::fonts::{FAMILIES, MATH_FAMILY};

use super::calc_ops::no_such;
use super::{Result, Session};
use crate::calcdoc::{self};
use crate::host::Host;

/// The names some blocks use.
#[derive(Debug, Default)]
struct Names {
    /// Data Pill, sparkline and `{{...}}` references, trimmed.
    refs: BTreeSet<String>,
    /// Tables of table blocks, as written.
    tables: BTreeSet<String>,
    /// Cross-reference and `#` link targets.
    targets: BTreeSet<String>,
    /// Fonts of marked text.
    fonts: BTreeSet<String>,
}

impl Names {
    fn add(&mut self, b: &Block) {
        self.refs.extend(calcdoc::block_refs(b));
        if let Some(t) = calcdoc::block_table(b) {
            self.tables.insert(t.to_owned());
        }
        let (targets, fonts) = (&mut self.targets, &mut self.fonts);
        walk_block(b, &mut |i| match i {
            Inline::CrossRef { target, .. } => {
                targets.insert(target.as_str().to_owned());
            }
            Inline::Text { marks, .. } => {
                if let Some(id) = marks
                    .link
                    .as_ref()
                    .and_then(|l| l.as_str().strip_prefix('#'))
                {
                    targets.insert(id.to_owned());
                }
                if let Some(f) = &marks.font {
                    fonts.insert(f.clone());
                }
            }
            _ => {}
        });
    }

    fn is_empty(&self) -> bool {
        self.refs.is_empty()
            && self.tables.is_empty()
            && self.targets.is_empty()
            && self.fonts.is_empty()
    }

    /// Drops what `other` uses too.
    fn without(&mut self, other: &Self) {
        self.refs.retain(|r| !other.refs.contains(r));
        self.tables.retain(|t| !other.tables.contains(t));
        self.targets.retain(|t| !other.targets.contains(t));
        self.fonts.retain(|f| !other.fonts.contains(f));
    }
}

fn walk_inlines(list: &[Inline], f: &mut dyn FnMut(&Inline)) {
    for i in list {
        f(i);
        if let Inline::Footnote { inlines, .. } = i {
            walk_inlines(inlines, f);
        }
    }
}

fn walk_items(items: &[ListItem], f: &mut dyn FnMut(&Inline)) {
    for it in items {
        walk_inlines(&it.inlines, f);
        walk_items(&it.children, f);
    }
}

fn walk_block(b: &Block, f: &mut dyn FnMut(&Inline)) {
    match &b.content {
        BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } => {
            walk_inlines(inlines, f);
        }
        BlockContent::List { items, .. } => walk_items(items, f),
        BlockContent::Table { caption, .. }
        | BlockContent::Chart { caption, .. }
        | BlockContent::Image { caption, .. } => walk_inlines(caption, f),
        _ => {}
    }
}

impl<H: Host> Session<H> {
    /// Refuses `commands` when they bring in a name that isn't here (see
    /// the module). Typing, which only keeps the names its block had, costs
    /// one look at that block.
    pub(super) fn check_new_names(&mut self, commands: &[Command]) -> Result<()> {
        let mut incoming = Names::default();
        let mut inserted: BTreeSet<&str> = BTreeSet::new();
        let mut replaced: Vec<&BlockId> = Vec::new();
        for c in commands {
            match c {
                Command::InsertBlock { block, .. } => {
                    incoming.add(block);
                    inserted.insert(block.id.as_str());
                }
                Command::ReplaceBlock { block } => {
                    incoming.add(block);
                    replaced.push(&block.id);
                }
                Command::SaveText { text, .. } => text.blocks.iter().for_each(|b| incoming.add(b)),
                _ => {}
            }
        }
        if incoming.is_empty() {
            return Ok(());
        }
        let doc = self.doc.document();
        let mut before = Names::default();
        for id in replaced {
            if let Some((si, bi)) = doc.locate(id) {
                before.add(&doc.sections[si].blocks[bi]);
            }
        }
        incoming.without(&before);
        if incoming.is_empty() {
            return Ok(());
        }
        let mut all = Names::default();
        let sections = doc.sections.iter().flat_map(|s| &s.blocks);
        for b in sections.chain(doc.saved_texts.iter().flat_map(|t| &t.blocks)) {
            all.add(b);
        }
        incoming.without(&all);
        for r in &incoming.refs {
            if let Some(problem) = self.doc.calc.name_problem(r) {
                return Err(format!("{r}: {problem}"));
            }
        }
        for t in &incoming.tables {
            if self.doc.calc.table(t).is_none() {
                let names: Vec<String> = self.doc.calc.tables().map(|t| t.name.clone()).collect();
                return Err(no_such("table", t, "Tables here", &names));
            }
        }
        for t in &incoming.targets {
            let found = BlockId::new(t)
                .ok()
                .is_some_and(|id| doc.locate(&id).is_some());
            if !found && !inserted.contains(t.as_str()) {
                let ids = targets(doc);
                let list = no_such("block", t, "IDs you can point to", &ids);
                let list = list.split_once(". ").map_or("", |(_, rest)| rest);
                return Err(format!(
                    "No heading, table or figure has the ID {t}. {list}"
                ));
            }
        }
        if let Some(font) = incoming.fonts.iter().next() {
            self.check_font(font)?;
        }
        Ok(())
    }

    /// Refuses `blocks` when a live value in them stands for several cells,
    /// which would show as broken. For the commands that take live values in
    /// braces.
    pub(super) fn one_value_each(&self, blocks: &[Block]) -> Result<()> {
        let mut names = Names::default();
        let texts = blocks
            .iter()
            .filter(|b| !matches!(b.content, BlockContent::Equation { .. }));
        texts.for_each(|b| names.add(b));
        let calc = &self.doc.calc;
        for r in &names.refs {
            let column = r.strip_suffix(']').and_then(|r| r.split_once('['));
            let column = column.and_then(|(table, column)| {
                let table = calc.table(table)?;
                table
                    .columns
                    .iter()
                    .find(|c| c.eq_ignore_ascii_case(column))?;
                Some((table, column))
            });
            let (cells, first) = if let Some((t, column)) = column {
                let at = t
                    .columns
                    .iter()
                    .position(|c| c.eq_ignore_ascii_case(column));
                let left = t.left_col + at.and_then(|i| i32::try_from(i).ok()).unwrap_or(0);
                let first = CellRange::cell(t.header_row + 1, left).a1();
                (i64::from(t.rows), format!("{}!{first}", t.sheet))
            } else if let Some(l) = calc.locate("", r) {
                let r = l.range;
                let cells = i64::from(r.bottom - r.top + 1) * i64::from(r.right - r.left + 1);
                (
                    cells,
                    format!("{}!{}", l.sheet, CellRange::cell(r.top, r.left).a1()),
                )
            } else {
                continue;
            };
            if cells > 1 {
                return Err(format!(
                    "{{{r}}} is {cells} cells, and a live value is one. Write one of them, such as \
                     {{{first}}}, or put a formula such as =SUM({r}) in a cell and write that cell."
                ));
            }
        }
        Ok(())
    }

    /// Refuses a font that is neither bundled, on this PC nor used in the
    /// file already, with the fonts that are.
    pub(super) fn check_font(&mut self, font: &str) -> Result<()> {
        let known = self.known_fonts();
        if known.iter().any(|f| f == font) {
            return Ok(());
        }
        let names: Vec<String> = known.into_iter().collect();
        Err(no_such("font", font, "Fonts here", &names))
    }

    /// Bundled fonts, this PC's and those the file's documents use.
    fn known_fonts(&mut self) -> BTreeSet<String> {
        let mut known: BTreeSet<String> = FAMILIES.iter().map(|f| (*f).to_owned()).collect();
        known.insert(MATH_FAMILY.to_owned());
        known.extend(self.installed().iter().map(|f| f.family.clone()));
        for (_, d) in self.doc.package.documents() {
            known.extend(self.doc.wanted_families(d));
        }
        known
    }
}

/// IDs of what a cross-reference can point at: headings and captioned
/// blocks.
fn targets(doc: &docugrid_ast::Document) -> Vec<String> {
    doc.sections
        .iter()
        .flat_map(|s| &s.blocks)
        .filter(|b| {
            matches!(
                b.content,
                BlockContent::Heading { .. }
                    | BlockContent::Table { .. }
                    | BlockContent::Chart { .. }
                    | BlockContent::Image { .. }
                    | BlockContent::Equation { .. }
            )
        })
        .map(|b| b.id.as_str().to_owned())
        .collect()
}
