//! What the compiler needs from the rest of the document.

use std::collections::HashMap;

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

/// The row (0 the column names) and column of a cell in its Calc table.
pub type CellPlace = Option<(usize, usize)>;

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
    /// The merged cells.
    pub merges: Merges,
    /// For a table that isn't laid out as in Calc (a pivot table's own look):
    /// the row (0 the column names) and column there that each cell shows.
    /// `None` for a cell that is only in the report.
    pub places: Option<Vec<Vec<CellPlace>>>,
}

/// A merged cell of a table. Row 0 is the column names, which are only ever
/// merged with each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellSpan {
    pub row: usize,
    pub col: usize,
    pub rows: usize,
    pub cols: usize,
}

impl CellSpan {
    /// A cell of its own.
    fn single((row, col): (usize, usize)) -> Self {
        Self {
            row,
            col,
            rows: 1,
            cols: 1,
        }
    }

    /// Whether this is its first cell, the one that is drawn.
    #[must_use]
    pub fn starts_at(&self, row: usize, col: usize) -> bool {
        (self.row, self.col) == (row, col)
    }
}

/// A table's merged cells, by each cell they are over.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Merges(HashMap<(usize, usize), CellSpan>);

impl Merges {
    #[must_use]
    pub fn new(spans: impl IntoIterator<Item = CellSpan>) -> Self {
        let cells = spans.into_iter().flat_map(|s| {
            (s.row..s.row + s.rows)
                .flat_map(move |r| (s.col..s.col + s.cols).map(move |c| ((r, c), s)))
        });
        Self(cells.collect())
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The merged cell that a cell is part of; itself when it is not.
    #[must_use]
    pub fn at(&self, row: usize, col: usize) -> CellSpan {
        self.0
            .get(&(row, col))
            .copied()
            .unwrap_or_else(|| CellSpan::single((row, col)))
    }

    /// Whether a cell is under a merged cell, so not drawn.
    #[must_use]
    pub fn covers(&self, row: usize, col: usize) -> bool {
        !self.at(row, col).starts_at(row, col)
    }

    /// Whether two cells are parts of one merged cell.
    fn joins(&self, a: (usize, usize), b: (usize, usize)) -> bool {
        !self.is_empty() && self.at(a.0, a.1) == self.at(b.0, b.1)
    }
}

/// How one table cell looks, as set in Calc.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CellStyle {
    /// How far the text is moved in, in steps.
    pub indent: u8,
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

/// One step of a cell's indent, in millimetres.
pub const INDENT_MM: f64 = 4.0;

impl TableData {
    /// The cell in Calc that a cell of the report shows, as its row (0 the
    /// column names) and column in the table.
    #[must_use]
    pub fn place(&self, row: usize, col: usize) -> Option<(usize, usize)> {
        match (&self.places, row.checked_sub(1)) {
            (Some(places), Some(r)) => *places.get(r)?.get(col)?,
            _ => Some((row, col)),
        }
    }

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
    /// `lines`. Those of `All` and `Rows` are the table's to draw. There are
    /// none between the parts of a merged cell.
    #[must_use]
    pub fn edges(&self, row: usize, col: usize, lines: TableLines) -> CellEdges {
        let own = self.style(row, col).map(|s| &s.edges);
        let beside = |r: Option<usize>, c: Option<usize>| Some(&self.style(r?, c?)?.edges);
        let inside = |r: Option<usize>, c: Option<usize>| {
            r.zip(c)
                .is_some_and(|other| self.merges.joins((row, col), other))
        };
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
        let mut edges = CellEdges {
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
        };
        for (edge, r, c) in [
            (&mut edges.top, row.checked_sub(1), Some(col)),
            (&mut edges.bottom, Some(row + 1), Some(col)),
            (&mut edges.left, Some(row), col.checked_sub(1)),
            (&mut edges.right, Some(row), Some(col + 1)),
        ] {
            if inside(r, c) {
                *edge = None;
            }
        }
        edges
    }

    /// The lines round a merged cell (or a plain one): on each side, the
    /// line that all of its parts have there. Where they differ, the cells
    /// beside it draw theirs, but at the table's own edge there are none, and
    /// the first line counts.
    #[must_use]
    pub fn span_edges(&self, span: CellSpan, lines: TableLines) -> CellEdges {
        let (bottom, right) = (span.row + span.rows - 1, span.col + span.cols - 1);
        let along =
            |down: bool, line: usize, pick: fn(CellEdges) -> Option<CellEdge>, end: bool| {
                let (from, count) = if down {
                    (span.row, span.rows)
                } else {
                    (span.col, span.cols)
                };
                let mut parts = (from..from + count).map(|n| {
                    let (r, c) = if down { (n, line) } else { (line, n) };
                    pick(self.edges(r, c, lines))
                });
                if end {
                    return parts.flatten().next();
                }
                let first = parts.next()?;
                parts.all(|p| p == first).then_some(first)?
            };
        CellEdges {
            top: along(false, span.row, |e| e.top, span.row == 0),
            bottom: along(false, bottom, |e| e.bottom, bottom == self.rows.len()),
            left: along(true, span.col, |e| e.left, span.col == 0),
            right: along(true, right, |e| e.right, right + 1 == self.columns.len()),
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
