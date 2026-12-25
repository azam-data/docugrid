//! Tables: the figure, its cells with the looks set in Calc, and the lines.
//!
//! Every edge that has a line of its own is written once, by the cell above
//! or before it, so two cells never draw over each other. Typst has no
//! double line: the edge gets no stroke, and two lines are placed over it
//! from the cell (as artifacts, which a screen reader passes over).

use std::fmt::Write as _;

use docugrid_ast::{Block, Inline, TableLayout, TableLines};

use super::{CompileError, Ctx, MAX_TABLE_CELLS, is_hex_colour, needs_landscape, num, rgb};
use crate::data::{CellAlign, CellEdge, CellLine, CellVAlign, ColumnAlign, TableData};
use crate::theme::{MasterPage, Orientation};

/// What the cells of one table share.
struct Look<'a> {
    data: &'a TableData,
    lines: TableLines,
    rtl: bool,
}

/// Room between a cell's text and its edges, as `#set table` gives it.
const INSET_PT: f64 = 5.0;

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
        let look = Look {
            data: &data,
            lines,
            rtl: block.is_rtl(),
        };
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
            && needs_landscape(
                columns,
                rows,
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
            .map(|(k, c)| {
                let body = self.cell_text(&c.header, &block.id, 0, k);
                self.styled_cell(body, &look, (0, k))
            })
            .collect();
        t.push_str(&heads.join(", "));
        t.push_str("), ");
        for (r, row) in rows.iter().enumerate() {
            for (k, col) in columns.iter().enumerate() {
                let cell = row.get(k).map_or("", String::as_str);
                let cell = self.cell_text(cell, &block.id, r + 1, k);
                let body = if col.align == ColumnAlign::End {
                    format!("#text(number-width: \"tabular\")[{cell}]")
                } else {
                    cell
                };
                let cell = self.styled_cell(body, &look, (r + 1, k));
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
            "#[{small}#figure(kind: table, ..dg-fx, caption: {cap}, {t}) <{}>]",
            block.id
        );
        Ok(if landscape {
            format!("#page(flipped: true)[{fig}]")
        } else {
            fig
        })
    }

    /// One table cell with its look and lines.
    fn styled_cell(&self, body: String, look: &Look, (row, col): (usize, usize)) -> String {
        let mut body = body;
        let mut args = Vec::new();
        if let Some(st) = look.data.style(row, col) {
            if st.bold {
                body = format!("#strong[{body}]");
            }
            if st.italic {
                body = format!("#emph[{body}]");
            }
            if let Some(c) = st.color.as_deref().filter(|c| is_hex_colour(c)) {
                body = format!("#text(fill: {})[{body}]", rgb(c));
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
        let edges = look.data.edges(row, col, look.lines);
        let mut strokes = Vec::new();
        let mut doubles = String::new();
        for (side, edge) in [
            ("top", edges.top.filter(|_| row == 0)),
            ("left", edges.left.filter(|_| col == 0)),
            ("bottom", edges.bottom),
            ("right", edges.right),
        ] {
            let Some(edge) = edge else { continue };
            if edge.line == CellLine::Double {
                strokes.push(format!("{side}: none"));
                doubles.push_str(&self.double_line(side, &edge, look.rtl));
            } else {
                strokes.push(format!("{side}: {}", self.edge_stroke(&edge)));
            }
        }
        if !strokes.is_empty() {
            args.push(format!("stroke: ({})", strokes.join(", ")));
        }
        if args.is_empty() {
            format!("[{body}]")
        } else {
            format!("table.cell({})[{doubles}{body}]", args.join(", "))
        }
    }

    fn edge_stroke(&self, edge: &CellEdge) -> String {
        let dash = match edge.line {
            CellLine::Dashed => "dashed",
            CellLine::Dotted => "dotted",
            _ => "solid",
        };
        let color = edge
            .color
            .as_deref()
            .filter(|c| is_hex_colour(c))
            .unwrap_or(&self.input.theme.typography.text_color);
        format!(
            "(paint: {}, thickness: {}pt, dash: \"{dash}\")",
            rgb(color),
            num(edge.line.width_pt())
        )
    }

    /// Two lines over an edge, one each side of it. In a table that runs
    /// right to left the first column, and so its left edge, is at the
    /// right.
    fn double_line(&self, side: &str, edge: &CellEdge, rtl: bool) -> String {
        let side = match (side, rtl) {
            ("left", true) => "right",
            ("right", true) => "left",
            (side, _) => side,
        };
        let width = edge.line.width_pt();
        let stroke = self.edge_stroke(edge);
        let mut out = String::new();
        for off in [INSET_PT - width, INSET_PT + width] {
            let long = format!("100% + {}pt", num(2.0 * INSET_PT));
            let (at, angle, along) = match side {
                "top" | "bottom" => (format!("{side} + left"), "0deg", "dx"),
                _ => (format!("top + {side}"), "90deg", "dy"),
            };
            let (across, sign) = match side {
                "top" => ("dy", "-"),
                "bottom" => ("dy", ""),
                "left" => ("dx", "-"),
                _ => ("dx", ""),
            };
            let _ = write!(
                out,
                "#place({at}, {along}: -{}pt, {across}: {sign}{}pt, \
                 pdf.artifact(line(angle: {angle}, length: {long}, stroke: {stroke})))",
                num(INSET_PT),
                num(off)
            );
        }
        out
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
