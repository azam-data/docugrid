//! A sandboxed, purely in-memory Typst [`World`].
//!
//! Security invariants (blueprint §1 "Zero-Trust Document Opening" and §4.1
//! "Typst & Media Sandboxing"):
//!
//! * The only source file that exists is the in-memory main file. Every other
//!   [`World::source`] or [`World::file`] request (relative paths, absolute
//!   paths, `C:\…` paths, `@preview/…` packages) is answered with
//!   [`FileError::AccessDenied`]. Nothing ever touches the real filesystem or
//!   the network.
//! * Fonts come only from the bundle compiled into the binary
//!   ([`crate::fonts`]); system fonts are never scanned.
//! * `datetime.today()` is unavailable, so output is deterministic.

use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};

/// Name of the single virtual file that holds the document being compiled.
pub const MAIN_FILE: &str = "main.typ";

/// An isolated compilation environment holding one in-memory source file.
pub struct SandboxWorld {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    main: Source,
}

impl std::fmt::Debug for SandboxWorld {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SandboxWorld")
            .field("fonts", &self.fonts.len())
            .field("main_len", &self.main.text().len())
            .finish_non_exhaustive()
    }
}

impl SandboxWorld {
    /// Builds a world whose only file is `markup`, using the bundled fonts.
    pub fn new(markup: impl Into<String>) -> Self {
        let fonts = crate::fonts::bundled_fonts();
        let book = FontBook::from_fonts(&fonts);
        let vpath = VirtualPath::new(MAIN_FILE).expect("static path is valid");
        let id = FileId::new(RootedPath::new(VirtualRoot::Project, vpath));
        Self {
            library: LazyHash::new(Library::default()),
            book: LazyHash::new(book),
            fonts,
            main: Source::new(id, markup.into()),
        }
    }
}

impl World for SandboxWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }

    fn main(&self) -> FileId {
        self.main.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main.id() {
            Ok(self.main.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }

    fn file(&self, _id: FileId) -> FileResult<Bytes> {
        // No images, data files or packages exist in the Phase 0 sandbox.
        // Phase 3 will serve validated assets from the open `.dgd` archive only.
        Err(FileError::AccessDenied)
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        None
    }
}
