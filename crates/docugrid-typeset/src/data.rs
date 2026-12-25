//! What the compiler needs from the rest of the document.

use docugrid_ast::TableLines;

use crate::theme::Day;

/// Alignment of a table column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColumnAlign {
    /// Text: aligned to the start of the line (left in LTR, right in RTL).
    #[default]
    Start,
    /// Numbers: aligned to the end, with tabular digits.
    End,
}

/// A table column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableColumn {
    /// Header text.
    pub header: String,
    /// How cells line up.
    pub align: ColumnAlign,
}

/// A calculation table as it is shown in the document: formatted text.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TableData {
    pub columns: Vec<TableColumn>,
    /// Rows of formatted cells; each row has one cell per column.
    pub rows: Vec<Vec<String>>,
    /// How each cell looks (bold, italic, colours, alignment,
    /// borders), row by row.
    /// Empty, or shorter than `rows`, means plain cells.
    pub styles: Vec<Vec<CellStyle>>,
    /// How each header cell looks; empty means the theme's header.
    pub header_styles: Vec<CellStyle>,
}

/// How one table cell looks, as set in Calc.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CellStyle {
    pub bold: bool,
    pub italic: bool,
    /// Fill colour; only `#RRGGBB` is drawn.
    pub fill: Option<String>,
    /// Alignment override.
    pub align: Option<CellAlign>,
    /// Text colour; only `#RRGGBB` is drawn.
    pub color: Option<String>,
    /// Vertical alignment; the top when not set.
    pub valign: Option<CellVAlign>,
    /// The cell's own borders. Draw `TableData::edges`, not these.
    pub edges: CellEdges,
}

/// A cell's own vertical alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellVAlign {
    Top,
    Middle,
    Bottom,
}

/// How a cell's border line is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellLine {
    Thin,
    Medium,
    Thick,
    Dashed,
    Dotted,
    /// Two thin lines.
    Double,
}

impl CellLine {
    /// Thickness of the line (of each line of a double one).
    #[must_use]
    pub fn width_pt(self) -> f64 {
        match self {
            Self::Medium => 1.5,
            Self::Thick => 2.25,
            Self::Thin | Self::Dashed | Self::Dotted | Self::Double => 0.75,
        }
    }

    /// Which of two lines on one edge shows: the heavier.
    fn weight(self) -> u8 {
        match self {
            Self::Dotted => 0,
            Self::Dashed => 1,
            Self::Thin => 2,
            Self::Medium => 3,
            Self::Double => 4,
            Self::Thick => 5,
        }
    }
}

/// One edge of a cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellEdge {
    pub line: CellLine,
    /// `#RRGGBB`; `None` is the text's colour.
    pub color: Option<String>,
}

/// The edges of a cell that have a line. Left is the side the first column
/// is at.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CellEdges {
    pub top: Option<CellEdge>,
    pub bottom: Option<CellEdge>,
    pub left: Option<CellEdge>,
    pub right: Option<CellEdge>,
}

impl TableData {
    /// The look of a cell; row 0 is the column names.
    #[must_use]
    pub fn style(&self, row: usize, col: usize) -> Option<&CellStyle> {
        match row.checked_sub(1) {
            None => self.header_styles.get(col),
            Some(r) => self.styles.get(r)?.get(col),
        }
    }

    /// The lines round a cell, as drawn: its own and those of the cells
    /// beside it (the heavier where both have one), over the table's own
    /// `lines`. Those of `All` and `Rows` are the table's to draw.
    #[must_use]
    pub fn edges(&self, row: usize, col: usize, lines: TableLines) -> CellEdges {
        let own = self.style(row, col).map(|s| &s.edges);
        let beside = |r: Option<usize>, c: Option<usize>| Some(&self.style(r?, c?)?.edges);
        let (above, below) = (
            beside(row.checked_sub(1), Some(col)),
            beside(Some(row + 1), Some(col)),
        );
        let (before, after) = (
            beside(Some(row), col.checked_sub(1)),
            beside(Some(row), Some(col + 1)),
        );
        let base = |at: bool| {
            (lines == TableLines::Header && at).then_some(CellEdge {
                line: CellLine::Thin,
                color: None,
            })
        };
        let last = self.rows.len();
        CellEdges {
            top: heavier(
                own.and_then(|e| e.top.as_ref()),
                above.and_then(|e| e.bottom.as_ref()),
            )
            .or_else(|| base(row <= 1)),
            bottom: heavier(
                own.and_then(|e| e.bottom.as_ref()),
                below.and_then(|e| e.top.as_ref()),
            )
            .or_else(|| base(row == 0 || row == last)),
            left: heavier(
                own.and_then(|e| e.left.as_ref()),
                before.and_then(|e| e.right.as_ref()),
            ),
            right: heavier(
                own.and_then(|e| e.right.as_ref()),
                after.and_then(|e| e.left.as_ref()),
            ),
        }
    }
}

fn heavier(a: Option<&CellEdge>, b: Option<&CellEdge>) -> Option<CellEdge> {
    match (a, b) {
        (Some(a), Some(b)) if b.line.weight() > a.line.weight() => Some(b.clone()),
        (a, b) => a.or(b).cloned(),
    }
}

/// A cell's own horizontal alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellAlign {
    Left,
    Center,
    Right,
}

impl CellStyle {
    /// Whether the cell has no style of its own.
    #[must_use]
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }
}

/// Values the document refers to by name. In the app this is backed by the
/// IronCalc workbook (`model.xlsx`); tests and the CI gate use fixed data.
pub trait DocumentData: Sync {
    /// The formatted value of a Data Pill (`Capital[TierTotal]`,
    /// `Summary!C2`). `None` marks the pill as broken.
    fn pill(&self, reference: &str) -> Option<String>;

    /// A table by name. `None` marks the table as broken.
    fn table(&self, name: &str) -> Option<TableData>;

    /// The numbers behind an inline sparkline (`Loans[Balance]`,
    /// `Summary!B2:M2`). `None` marks it as broken; an empty list shows
    /// `#REF!` in its place, as the live view does.
    fn series(&self, reference: &str) -> Option<Vec<f64>> {
        let _ = reference;
        None
    }

    /// The day it is, for dates in headers and footers. `None` leaves them
    /// empty.
    fn today(&self) -> Option<Day> {
        None
    }
}

/// No data at all: every pill and table is broken.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoData;

impl DocumentData for NoData {
    fn pill(&self, _reference: &str) -> Option<String> {
        None
    }
    fn table(&self, _name: &str) -> Option<TableData> {
        None
    }
}
