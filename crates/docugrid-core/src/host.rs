//! What the session needs from the window it runs in.

use std::path::PathBuf;

use crate::print::{NO_PRINTER, PrintAsk, Printer};

/// Kinds of file the user can be asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    /// A `.dgd` document.
    Document,
    /// A CSV file to link as a data source.
    Csv,
    /// A Parquet file to link as a data source.
    Parquet,
    /// An Excel workbook to link as a data source.
    Excel,
    /// A picture to insert (PNG, JPEG or SVG).
    Image,
    /// A DocuGrid keyfile.
    Keyfile,
    /// A PDF export.
    Pdf,
    /// A Word (.docx) export.
    Docx,
    /// A scan or photo of a printed, signed page (sign-back).
    Scan,
    /// A template (part 6-6): JSON, with its pictures in the same folder.
    Template,
}

impl FileKind {
    /// File-name extensions offered in the dialog filter.
    #[must_use]
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Document => &["dgd"],
            Self::Csv => &["csv", "tsv", "txt"],
            Self::Parquet => &["parquet"],
            Self::Excel => &["xlsx", "xlsm", "xls"],
            Self::Image => &["png", "jpg", "jpeg", "svg"],
            Self::Keyfile => &["dgkey"],
            Self::Pdf => &["pdf"],
            Self::Docx => &["docx"],
            Self::Scan => &["png", "jpg", "jpeg"],
            Self::Template => &["json"],
        }
    }

    /// Filter label for the dialog.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Document => "DocuGrid document",
            Self::Csv => "CSV file",
            Self::Parquet => "Parquet file",
            Self::Excel => "Excel workbook",
            Self::Image => "Picture",
            Self::Keyfile => "DocuGrid keyfile",
            Self::Pdf => "PDF document",
            Self::Docx => "Word document",
            Self::Scan => "Scan or photo",
            Self::Template => "DocuGrid template",
        }
    }
}

/// Native services: file dialogs, the print dialog and the system browser. The desktop app
/// implements this with real dialogs; tests use fixed answers.
pub trait Host: Send {
    /// Asks the user for an existing file. `None` when they cancel.
    fn pick_open(&mut self, kind: FileKind) -> Option<PathBuf>;
    /// Asks the user where to save. `None` when they cancel.
    fn pick_save(&mut self, kind: FileKind, suggested_name: &str) -> Option<PathBuf>;
    /// Opens an already validated `https:` or `mailto:` link outside the app.
    ///
    /// # Errors
    /// A message for the user when the link cannot be opened.
    fn open_link(&mut self, url: &str) -> Result<(), String>;

    /// Shows the print dialog: the printer, pages and copies. `None` when
    /// the user cancels. Only the Windows app has printers.
    ///
    /// # Errors
    /// A message for the user when there is no printer or the dialog fails.
    fn choose_printer(&mut self, ask: &PrintAsk) -> Result<Option<Box<dyn Printer>>, String> {
        let _ = ask;
        Err(NO_PRINTER.to_owned())
    }
}
