//! What the compiler needs from the rest of the document.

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
}

/// Values the document refers to by name. In the app this is backed by the
/// IronCalc workbook (`model.xlsx`); tests and the CI gate use fixed data.
pub trait DocumentData: Sync {
    /// The formatted value of a Data Pill (`Capital[TierTotal]`,
    /// `Summary!C2`). `None` marks the pill as broken.
    fn pill(&self, reference: &str) -> Option<String>;

    /// A table by name. `None` marks the table as broken.
    fn table(&self, name: &str) -> Option<TableData>;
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
