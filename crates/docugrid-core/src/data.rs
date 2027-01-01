//! Data Pills and calculation tables, resolved for the typesetter.

use std::collections::{BTreeMap, BTreeSet};

use docugrid_ast::{BlockContent, Document, Inline, ListItem};
use docugrid_calc::{CalcValue, CalcWorkbook, LineStyle, TableGeometry};
use docugrid_pipeline::DataQueries;
use docugrid_typeset::theme::Day;
use docugrid_typeset::{
    CellAlign, CellEdge, CellEdges, CellLine, CellSpan, CellStyle, CellVAlign, ColumnAlign,
    DocumentData, Merges, TableColumn, TableData,
};

use crate::pivot_look::{lay_out, pivot_of};

/// Pill values and table contents taken from the workbook at one moment,
/// so rendering can run without holding the session.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ResolvedData {
    pills: BTreeMap<String, Option<String>>,
    /// The numbers behind the sparklines.
    series: BTreeMap<String, Option<Vec<f64>>>,
    tables: BTreeMap<String, TableData>,
    /// For the live preview: show `#REF!` and an empty table instead of
    /// failing on a broken reference. Export never sets this.
    lenient: bool,
}

impl ResolvedData {
    /// Resolves every pill and copies every table that the document uses.
    pub fn from_workbook(
        document: &Document,
        calc: &mut CalcWorkbook,
        queries: &DataQueries,
    ) -> Self {
        let used = references(document);
        let series = used
            .series
            .into_iter()
            .map(|r| {
                let numbers = calc.series(&r);
                (r, numbers)
            })
            .collect();
        let list: Vec<&str> = used.pills.iter().map(String::as_str).collect();
        let values = calc.resolve_references(&list);
        let pills = used.pills.into_iter().zip(values).collect();
        let mut tables = BTreeMap::new();
        let shown = |t: &&TableGeometry| used.tables.contains(&t.name.to_lowercase());
        let geometries: Vec<_> = calc.tables().filter(shown).cloned().collect();
        for t in geometries {
            let merges = Merges::new(table_spans(calc, &t));
            let mut rows = Vec::new();
            let mut styles = Vec::new();
            let mut numeric = vec![true; t.columns.len()];
            let mut seen = vec![false; t.columns.len()];
            for r in 0..t.rows {
                let row = t.header_row + 1 + r;
                let mut out = Vec::with_capacity(t.columns.len());
                let mut looks = Vec::with_capacity(t.columns.len());
                for c in 0..t.columns.len() {
                    let col = t.left_col + i32::try_from(c).unwrap_or(0);
                    looks.push(cell_style(&calc.look(&t.sheet, row, col)));
                    let text = calc.formatted(&t.sheet, row, col).unwrap_or_default();
                    let r = usize::try_from(r).unwrap_or(0);
                    match calc.value(&t.sheet, row, col) {
                        // Text across several columns says nothing of one.
                        _ if merges.at(r + 1, c).cols > 1 => {}
                        Ok(CalcValue::Number(_)) => seen[c] = true,
                        Ok(CalcValue::Empty) => {}
                        _ => numeric[c] = false,
                    }
                    out.push(text);
                }
                rows.push(out);
                styles.push(looks);
            }
            if styles.iter().flatten().all(CellStyle::is_plain) {
                styles.clear();
            }
            let mut header_styles: Vec<CellStyle> = (0..t.columns.len())
                .map(|c| {
                    let col = t.left_col + i32::try_from(c).unwrap_or(0);
                    cell_style(&calc.look(&t.sheet, t.header_row, col))
                })
                .collect();
            if header_styles.iter().all(CellStyle::is_plain) {
                header_styles.clear();
            }
            let columns = t
                .columns
                .iter()
                .enumerate()
                .map(|(i, h)| TableColumn {
                    header: h.clone(),
                    align: if numeric[i] && seen[i] {
                        ColumnAlign::End
                    } else {
                        ColumnAlign::Start
                    },
                })
                .collect();
            let mut data = TableData {
                columns,
                rows,
                styles,
                header_styles,
                merges,
                places: None,
            };
            if let Some((_, layout)) = pivot_of(queries, &t) {
                data = lay_out(&t, &layout, data);
            }
            tables.insert(t.name.to_lowercase(), data);
        }
        Self {
            pills,
            series,
            tables,
            lenient: false,
        }
    }

    /// The same data, tolerant of broken pills and tables (live preview).
    #[must_use]
    pub fn lenient(mut self) -> Self {
        self.lenient = true;
        self
    }

    /// Pill references that do not resolve.
    #[must_use]
    pub fn broken_pills(&self) -> Vec<String> {
        self.pills
            .iter()
            .filter(|(_, v)| v.is_none())
            .map(|(k, _)| k.clone())
            .collect()
    }

    /// Sparkline references that are not one row or column of numbers.
    #[must_use]
    pub fn broken_series(&self) -> Vec<String> {
        self.series
            .iter()
            .filter(|(_, v)| v.is_none())
            .map(|(k, _)| k.clone())
            .collect()
    }

    /// The value of one pill, if it resolves.
    #[must_use]
    pub fn value(&self, reference: &str) -> Option<&str> {
        self.pills.get(reference.trim()).and_then(Option::as_deref)
    }

    /// Whether a calculation table that the document uses exists.
    #[must_use]
    pub fn has_table(&self, name: &str) -> bool {
        self.tables.contains_key(&name.to_lowercase())
    }
}

impl DocumentData for ResolvedData {
    fn pill(&self, reference: &str) -> Option<String> {
        match self.pills.get(reference.trim()) {
            Some(Some(v)) => Some(v.clone()),
            _ if self.lenient => Some("#REF!".into()),
            _ => None,
        }
    }

    fn table(&self, name: &str) -> Option<TableData> {
        match self.tables.get(&name.to_lowercase()) {
            Some(t) => Some(t.clone()),
            None if self.lenient => Some(TableData {
                columns: vec![TableColumn {
                    header: format!("Missing table {name}"),
                    align: ColumnAlign::Start,
                }],
                ..TableData::default()
            }),
            None => None,
        }
    }

    fn series(&self, reference: &str) -> Option<Vec<f64>> {
        match self.series.get(reference.trim()) {
            Some(Some(numbers)) => Some(numbers.clone()),
            _ if self.lenient => Some(Vec::new()),
            _ => None,
        }
    }

    fn today(&self) -> Option<Day> {
        Some(crate::util::today())
    }
}

/// Every Data Pill reference in the document: pill inlines and `{{...}}`
/// placeholders inside equations and inline math. Sorted, without repeats.
#[must_use]
pub fn collect_references(document: &Document) -> Vec<String> {
    references(document).pills.into_iter().collect()
}

/// What a document takes from Calc.
#[derive(Default)]
struct Found {
    /// Data Pill references (see [`collect_references`]).
    pills: BTreeSet<String>,
    /// Sparkline references.
    series: BTreeSet<String>,
    /// Tables, by lower-case name.
    tables: BTreeSet<String>,
}

fn references(document: &Document) -> Found {
    let mut out = Found::default();
    fn latex(s: &str, out: &mut Found) {
        let mut rest = s;
        while let Some(start) = rest.find("{{") {
            let after = &rest[start + 2..];
            let Some(end) = after.find("}}") else { break };
            let r = after[..end].trim();
            if !r.is_empty() {
                out.pills.insert(r.to_owned());
            }
            rest = &after[end + 2..];
        }
    }
    fn inlines(list: &[Inline], out: &mut Found) {
        for i in list {
            match i {
                Inline::DataPill { reference, .. } => {
                    out.pills.insert(reference.trim().to_owned());
                }
                Inline::Sparkline(s) => {
                    out.series.insert(s.reference.trim().to_owned());
                }
                Inline::Math { latex: l, .. } => latex(l, out),
                Inline::Footnote { inlines: inner, .. } => inlines(inner, out),
                _ => {}
            }
        }
    }
    fn items(list: &[ListItem], out: &mut Found) {
        for it in list {
            inlines(&it.inlines, out);
            items(&it.children, out);
        }
    }
    for s in &document.sections {
        for b in &s.blocks {
            match &b.content {
                BlockContent::Paragraph { inlines: i, .. }
                | BlockContent::Heading { inlines: i, .. } => inlines(i, &mut out),
                BlockContent::List { items: i, .. } => items(i, &mut out),
                BlockContent::Table { table, caption, .. } => {
                    out.tables.insert(table.to_lowercase());
                    inlines(caption, &mut out);
                }
                BlockContent::Chart { caption, .. } | BlockContent::Image { caption, .. } => {
                    inlines(caption, &mut out)
                }
                BlockContent::Equation { latex: l } => latex(l, &mut out),
                BlockContent::PageBreak
                | BlockContent::ColumnBreak
                | BlockContent::Bibliography { .. }
                | BlockContent::Index
                | BlockContent::Contents { .. } => {}
            }
        }
    }
    out
}

/// The merged cells of a table's column names and data, counted in the table
/// (row 0 is the names). Calc keeps a merge within one of the two.
pub(crate) fn table_spans(calc: &CalcWorkbook, t: &TableGeometry) -> Vec<CellSpan> {
    let rows = usize::try_from(t.rows).unwrap_or(0);
    calc.merges(&t.sheet)
        .into_iter()
        .filter_map(|m| {
            let size = |from: i32, to: i32| usize::try_from(to - from + 1).ok();
            let span = CellSpan {
                row: usize::try_from(m.top - t.header_row).ok()?,
                col: usize::try_from(m.left - t.left_col).ok()?,
                rows: size(m.top, m.bottom)?,
                cols: size(m.left, m.right)?,
            };
            (span.row + span.rows <= rows + 1 && span.col + span.cols <= t.columns.len())
                .then_some(span)
        })
        .collect()
}

/// A Calc cell look as the typesetter takes it.
fn cell_style(look: &docugrid_calc::CellLook) -> CellStyle {
    CellStyle {
        indent: 0,
        bold: look.bold,
        italic: look.italic,
        fill: look.fill.clone(),
        align: match look.align.as_deref() {
            Some("left") => Some(CellAlign::Left),
            Some("center") => Some(CellAlign::Center),
            Some("right") => Some(CellAlign::Right),
            _ => None,
        },
        color: look.color.clone(),
        valign: match look.valign.as_deref() {
            Some("top") => Some(CellVAlign::Top),
            Some("middle") => Some(CellVAlign::Middle),
            Some("bottom") => Some(CellVAlign::Bottom),
            _ => None,
        },
        edges: look
            .borders
            .as_ref()
            .map_or_else(CellEdges::default, |b| CellEdges {
                top: b.top.as_ref().map(cell_edge),
                bottom: b.bottom.as_ref().map(cell_edge),
                left: b.left.as_ref().map(cell_edge),
                right: b.right.as_ref().map(cell_edge),
            }),
    }
}

fn cell_edge(edge: &docugrid_calc::CellEdge) -> CellEdge {
    CellEdge {
        line: match edge.style {
            LineStyle::Thin => CellLine::Thin,
            LineStyle::Medium => CellLine::Medium,
            LineStyle::Thick => CellLine::Thick,
            LineStyle::Dashed => CellLine::Dashed,
            LineStyle::Dotted => CellLine::Dotted,
            LineStyle::Double => CellLine::Double,
        },
        color: edge.color.clone(),
    }
}
