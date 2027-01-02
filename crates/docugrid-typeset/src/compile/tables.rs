//! Tables: the figure, its cells with the looks set in Calc, and the lines.
//!
//! Every edge that has a line of its own is written once, by the cell above
//! or before it, so two cells never draw over each other; beside a merged
//! cell, which can have several cells along one side, both write it.

use std::fmt::Write as _;

use docugrid_ast::{Block, Inline, TableLayout, TableLines};

use super::{CompileError, Ctx, MAX_TABLE_CELLS, is_hex_colour, needs_landscape, num, rgb};
use crate::data::{
    CellAlign, CellEdge, CellLine, CellSpan, CellVAlign, ColumnAlign, INDENT_MM, TableData,
};
use crate::theme::{MasterPage, Orientation};

impl Ctx<'_> {
    pub(super) fn table(
        &mut self,
        name: &str,
        (layout, lines): (TableLayout, TableLines),
        caption: &[Inline],
        block: &Block,
        mp: &MasterPage,
    ) -> Result<String, CompileError> {
        let Some(data) = self.data().table(name) else {
            self.broken.insert(format!("table {name}"));
            return Ok(String::new());
        };
        let TableData { columns, rows, .. } = &data;
        let n = columns.len();
        if n == 0 {
            return Err(CompileError::Invalid(format!(
                "table {name} has no columns"
            )));
        }
        if n.saturating_mul(rows.len() + 1) > MAX_TABLE_CELLS {
            return Err(CompileError::Invalid(format!(
                "table {name} has too many cells"
            )));
        }
        let landscape = layout == TableLayout::AutoLandscape
            && mp.orientation == Orientation::Portrait
            && !self.in_frame
            && needs_landscape(
                &data,
                mp.text_width_mm(),
                self.input.theme.typography.body_size_pt,
            );
        let widths = match layout {
            TableLayout::FitMargin => format!("({})", vec!["1fr"; n].join(", ")),
            TableLayout::RepeatHeader | TableLayout::AutoLandscape => {
                format!("({})", vec!["auto"; n].join(", "))
            }
        };
        let aligns: Vec<&str> = columns
            .iter()
            .map(|c| match c.align {
                ColumnAlign::Start => "start",
                ColumnAlign::End => "end",
            })
            .collect();
        let mut t = String::new();
        let _ = write!(
            t,
            "table(columns: {widths}, align: ({},), {}table.header(repeat: true, ",
            aligns.join(", "),
            table_lines(lines),
        );
        let heads: Vec<String> = columns
            .iter()
            .enumerate()
            .filter(|(k, _)| !data.merges.covers(0, *k))
            .map(|(k, c)| {
                let body = self.cell_text(&c.header, &block.id, Some((0, k)));
                self.styled_cell(body, &data, (0, k), lines)
            })
            .collect();
        t.push_str(&heads.join(", "));
        t.push_str("), ");
        for (r, row) in rows.iter().enumerate() {
            for (k, col) in columns.iter().enumerate() {
                if data.merges.covers(r + 1, k) {
                    continue;
                }
                let cell = row.get(k).map_or("", String::as_str);
                let cell = self.cell_text(cell, &block.id, data.place(r + 1, k));
                let body = if col.align == ColumnAlign::End {
                    format!("#text(number-width: \"tabular\")[{cell}]")
                } else {
                    cell
                };
                let cell = self.styled_cell(body, &data, (r + 1, k), lines);
                let _ = write!(t, "{cell}, ");
            }
        }
        t.push(')');
        let cap = self.caption(caption, &block.id)?;
        let small = if n > 6 {
            "#set text(size: 0.85em)\n"
        } else {
            ""
        };
        let fig = format!(
            "#[{small}#figure(kind: table, {}, caption: {cap}, {t}) <{}>]",
            self.figure_args(),
            block.id
        );
        Ok(if landscape {
            format!("#page(flipped: true)[{fig}]")
        } else {
            fig
        })
    }

    /// One table cell with its look and lines.
    fn styled_cell(
        &self,
        body: String,
        data: &TableData,
        (row, col): (usize, usize),
        lines: TableLines,
    ) -> String {
        let mut body = body;
        let mut args = Vec::new();
        let span = data.merges.at(row, col);
        if span.cols > 1 {
            args.push(format!("colspan: {}", span.cols));
        }
        if span.rows > 1 {
            args.push(format!("rowspan: {}", span.rows));
        }
        if let Some(st) = data.style(row, col) {
            if st.bold {
                body = format!("#strong[{body}]");
            }
            if st.italic {
                body = format!("#emph[{body}]");
            }
            if let Some(c) = st.color.as_deref().filter(|c| is_hex_colour(c)) {
                body = format!("#text(fill: {})[{body}]", rgb(c));
            }
            if st.indent > 0 {
                let by = num(f64::from(st.indent) * INDENT_MM);
                body = format!("#pad(left: {by}mm)[{body}]");
            }
            if let Some(fill) = st.fill.as_deref().filter(|f| is_hex_colour(f)) {
                args.push(format!("fill: {}", rgb(fill)));
            }
            let across = st.align.map(|a| match a {
                CellAlign::Left => "start",
                CellAlign::Center => "center",
                CellAlign::Right => "end",
            });
            let down = st.valign.map(|a| match a {
                CellVAlign::Top => "top",
                CellVAlign::Middle => "horizon",
                CellVAlign::Bottom => "bottom",
            });
            let align: Vec<&str> = across.into_iter().chain(down).collect();
            if !align.is_empty() {
                args.push(format!("align: {}", align.join(" + ")));
            }
        }
        let edges = data.span_edges(span, lines);
        let merged = |s: CellSpan| s.rows > 1 || s.cols > 1;
        let after_merged = |r: usize, c: usize| merged(span) || merged(data.merges.at(r, c));
        let mut strokes = Vec::new();
        for (side, edge) in [
            (
                "top",
                edges.top.filter(|_| row == 0 || after_merged(row - 1, col)),
            ),
            (
                "left",
                edges
                    .left
                    .filter(|_| col == 0 || after_merged(row, col - 1)),
            ),
            ("bottom", edges.bottom),
            ("right", edges.right),
        ] {
            let Some(edge) = edge else { continue };
            strokes.push(format!("{side}: {}", self.edge_stroke(&edge)));
        }
        if !strokes.is_empty() {
            args.push(format!("stroke: ({})", strokes.join(", ")));
        }
        if args.is_empty() {
            format!("[{body}]")
        } else {
            format!("table.cell({})[{body}]", args.join(", "))
        }
    }

    fn edge_stroke(&self, edge: &CellEdge) -> String {
        let dash = match edge.line {
            CellLine::Dashed => "dashed",
            CellLine::Dotted => "dotted",
            _ => "solid",
        };
        // Drawn as two lines by `split_double_lines` in vendor/typst-layout.
        let double = if edge.line == CellLine::Double {
            ", miter-limit: 2.0"
        } else {
            ""
        };
        let color = edge
            .color
            .as_deref()
            .filter(|c| is_hex_colour(c))
            .unwrap_or(&self.input.theme.typography.text_color);
        format!(
            "(paint: {}, thickness: {}pt, dash: \"{dash}\"{double})",
            rgb(color),
            num(edge.line.width_pt())
        )
    }
}

/// The table's own lines, as an argument of `table`; all round every cell
/// is what `#set table` gives.
fn table_lines(lines: TableLines) -> &'static str {
    match lines {
        TableLines::All => "",
        TableLines::Rows => "stroke: (x: none, y: 0.5pt + rgb(\"#C9CED6\")), ",
        TableLines::Header | TableLines::None => "stroke: none, ",
    }
}
