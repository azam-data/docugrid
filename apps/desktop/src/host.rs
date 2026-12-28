//! Native dialogs, the printer and the system browser, from Rust only.
//!
//! The web view never sees a path: Rust opens the dialog, keeps the path and
//! tells the UI the file name.

use std::path::PathBuf;

#[cfg(windows)]
use docugrid_core::print::{PrintAsk, Printer};
use docugrid_core::{FileKind, Host};

/// Dialogs parented to the main window.
pub struct DesktopHost {
    #[cfg_attr(not(windows), allow(dead_code))]
    window: tauri::WebviewWindow,
}

impl std::fmt::Debug for DesktopHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DesktopHost")
    }
}

impl DesktopHost {
    /// Dialogs for `window`.
    pub fn new(window: tauri::WebviewWindow) -> Self {
        Self { window }
    }
}

#[cfg(windows)]
fn dialog(window: &tauri::WebviewWindow, kind: FileKind) -> rfd::FileDialog {
    rfd::FileDialog::new()
        .set_parent(window)
        .add_filter(kind.label(), kind.extensions())
}

#[cfg(windows)]
impl Host for DesktopHost {
    fn pick_open(&mut self, kind: FileKind) -> Option<PathBuf> {
        dialog(&self.window, kind).pick_file()
    }

    fn pick_save(&mut self, kind: FileKind, suggested: &str) -> Option<PathBuf> {
        let mut path = dialog(&self.window, kind)
            .set_file_name(suggested)
            .save_file()?;
        // Add the extension when the user typed a bare name.
        if path.extension().is_none()
            && let Some(ext) = kind.extensions().first()
        {
            path.set_extension(ext);
        }
        Some(path)
    }

    fn open_link(&mut self, url: &str) -> Result<(), String> {
        open::that_detached(url).map_err(|_| "Windows could not open the link".to_owned())
    }

    fn choose_printer(&mut self, ask: &PrintAsk) -> Result<Option<Box<dyn Printer>>, String> {
        let owner = self
            .window
            .hwnd()
            .map_err(|_| "The print dialog needs the DocuGrid window.".to_owned())?;
        crate::printer::choose(owner.0 as isize, ask)
    }
}

/// Other systems are for development only: no dialogs.
#[cfg(not(windows))]
impl Host for DesktopHost {
    fn pick_open(&mut self, _kind: FileKind) -> Option<PathBuf> {
        None
    }

    fn pick_save(&mut self, _kind: FileKind, _suggested: &str) -> Option<PathBuf> {
        None
    }

    fn open_link(&mut self, _url: &str) -> Result<(), String> {
        Err("links open only on Windows".into())
    }
}
