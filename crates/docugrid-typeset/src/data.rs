//! What the compiler needs from the rest of the document.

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
    /// How each cell looks (bold, italic, fill, alignment), row by row.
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
