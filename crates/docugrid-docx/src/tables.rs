//! A Calc table as Word's own: its lines, and the look of each cell.

use std::fmt::Write as _;

use docugrid_ast::{Color, Lang, Marks, TableLines};
use docugrid_typeset::{
    CellAlign, CellEdge, CellEdges, CellLine, CellVAlign, ColumnAlign, TableData,
};

use super::{Writer, hex, twips};

impl Writer<'_> {
    pub(super) fn table_xml(
        &self,
        data: &TableData,
        lines: TableLines,
        lang: Option<Lang>,
    ) -> String {
        let mut t = format!(
            "<w:tbl><w:tblPr><w:tblStyle w:val=\"DocuGridTable\"/><w:tblW w:w=\"5000\" w:type=\"pct\"/>{}<w:tblLook w:val=\"04A0\" w:firstRow=\"1\" w:lastRow=\"0\" w:firstColumn=\"0\" w:lastColumn=\"0\" w:noHBand=\"1\" w:noVBand=\"1\"/></w:tblPr><w:tblGrid>",
            table_lines(lines)
        );
        let cols = data.columns.len().max(1);
        #[allow(clippy::cast_possible_wrap, clippy::cast_possible_truncation)]
        let col_w = twips(self.text_width_mm) / cols as i64;
        for _ in 0..cols {
            let _ = write!(t, "<w:gridCol w:w=\"{col_w}\"/>");
        }
        t.push_str("</w:tblGrid>");
        for row in 0..=data.rows.len() {
            let head = if row == 0 { "<w:tblHeader/>" } else { "" };
            let _ = write!(t, "<w:tr><w:trPr><w:cantSplit/>{head}</w:trPr>");
            for col in 0..data.columns.len() {
                t.push_str(&self.cell_xml(data, (row, col), lines, lang));
            }
            t.push_str("</w:tr>");
        }
        t.push_str("</w:tbl>");
        t
    }

    /// One cell; row 0 is the column names.
    fn cell_xml(
        &self,
        data: &TableData,
        (row, col): (usize, usize),
        lines: TableLines,
        lang: Option<Lang>,
    ) -> String {
        let column = &data.columns[col];
        let text = match row.checked_sub(1) {
            None => column.header.as_str(),
            Some(r) => data.rows[r].get(col).map_or("", String::as_str),
        };
        let style = data.style(row, col).cloned().unwrap_or_default();
        let marks = Marks {
            bold: row == 0 || style.bold,
            italic: style.italic,
            color: style.color.and_then(|c| Color::new(c).ok()),
            ..Marks::default()
        };
        let jc = match (style.align, column.align) {
            (Some(CellAlign::Center), _) => "<w:jc w:val=\"center\"/>",
            (Some(CellAlign::Right), _) | (None, ColumnAlign::End) => "<w:jc w:val=\"end\"/>",
            (Some(CellAlign::Left), _) | (None, ColumnAlign::Start) => "",
        };
        let mut props = borders(&data.edges(row, col, lines));
        let fill = match &style.fill {
            Some(f) => Some(hex(f)),
            None => (row == 0).then(|| "EEF1F4".to_owned()),
        };
        if let Some(fill) = fill {
            let _ = write!(
                props,
                "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{fill}\"/>"
            );
        }
        props.push_str(match style.valign {
            Some(CellVAlign::Middle) => "<w:vAlign w:val=\"center\"/>",
            Some(CellVAlign::Bottom) => "<w:vAlign w:val=\"bottom\"/>",
            Some(CellVAlign::Top) | None => "",
        });
        format!(
            "<w:tc><w:tcPr>{props}</w:tcPr><w:p><w:pPr><w:pStyle w:val=\"TableText\"/>{jc}</w:pPr>{}</w:p></w:tc>",
            self.text_run(text, &marks, lang)
        )
    }
}

/// The table's own lines, as the PDF draws them.
fn table_lines(lines: TableLines) -> String {
    let mut out = String::from("<w:tblBorders>");
    for (name, across) in [
        ("top", true),
        ("left", false),
        ("bottom", true),
        ("right", false),
        ("insideH", true),
        ("insideV", false),
    ] {
        let drawn = match lines {
            TableLines::All => true,
            TableLines::Rows => across,
            TableLines::Header | TableLines::None => false,
        };
        let _ = if drawn {
            write!(
                out,
                "<w:{name} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"C9CED6\"/>"
            )
        } else {
            write!(out, "<w:{name} w:val=\"nil\"/>")
        };
    }
    out.push_str("</w:tblBorders>");
    out
}

fn borders(edges: &CellEdges) -> String {
    let mut out = String::new();
    for (name, edge) in [
        ("top", &edges.top),
        ("left", &edges.left),
        ("bottom", &edges.bottom),
        ("right", &edges.right),
    ] {
        if let Some(edge) = edge {
            out.push_str(&border(name, edge));
        }
    }
    if out.is_empty() {
        out
    } else {
        format!("<w:tcBorders>{out}</w:tcBorders>")
    }
}

/// Word counts a line's thickness in eighths of a point.
fn border(name: &str, edge: &CellEdge) -> String {
    let val = match edge.line {
        CellLine::Thin | CellLine::Medium | CellLine::Thick => "single",
        CellLine::Dashed => "dashed",
        CellLine::Dotted => "dotted",
        CellLine::Double => "double",
    };
    let color = edge.color.as_deref().map_or_else(|| "auto".to_owned(), hex);
    format!(
        "<w:{name} w:val=\"{val}\" w:sz=\"{:.0}\" w:space=\"0\" w:color=\"{color}\"/>",
        edge.line.width_pt() * 8.0
    )
}
