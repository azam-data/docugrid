//! A sandboxed, purely in-memory Typst [`World`].
//!
//! Security invariants (blueprint §1 "Zero-Trust Document Opening" and §4.1
//! "Typst & Media Sandboxing"):
//!
//! * Sources: the in-memory main file, plus (when built for a document) the
//!   MiTeX scope compiled into the binary. Nothing else.
//! * Files: only the exact virtual paths the compiler put in the world:
//!   `assets/<blake3>.<ext>` images prepared from the open archive and
//!   `charts/<id>.svg` charts rendered from `charts.json`. Every other
//!   [`World::source`] or [`World::file`] request (relative or absolute
//!   paths, `..`, `C:\…`, UNC paths, `@preview/…` packages) is answered with
//!   [`FileError::AccessDenied`]. Nothing ever touches the real filesystem
//!   or the network.
//! * Fonts come from the bundle compiled into the binary ([`crate::fonts`])
//!   plus, for a document, the faces the caller hands in (PC fonts whose
//!   licence allows a PDF, see [`crate::pcfonts`]). The sandbox itself never
//!   scans a font folder.
//! * `datetime.today()` is unavailable, so output is deterministic.
//! * A [`Cancel`] flag, set when a compile runs past its time limit, makes
//!   every further request fail so the abandoned compile stops early.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};

/// Name of the single virtual file that holds the document being compiled.
pub const MAIN_FILE: &str = "main.typ";

/// The MiTeX scope (Apache-2.0, `mitex/LICENSE`), compiled in.
const MITEX_SOURCES: [(&str, &str); 3] = [
    (
        "mitex/specs/mod.typ",
        include_str!("../mitex/specs/mod.typ"),
    ),
    (
        "mitex/specs/prelude.typ",
        include_str!("../mitex/specs/prelude.typ"),
    ),
    (
        "mitex/specs/latex/standard.typ",
        include_str!("../mitex/specs/latex/standard.typ"),
    ),
];

/// Shared cancel flag for a compile.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    /// Asks the compile to stop.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Whether [`Cancel::cancel`] was called.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

pub(crate) fn file_id(path: &str) -> Option<FileId> {
    let vpath = VirtualPath::new(path).ok()?;
    Some(FileId::new(RootedPath::new(VirtualRoot::Project, vpath)))
}

/// An isolated compilation environment.
pub struct SandboxWorld {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    main: Source,
    sources: Vec<Source>,
    /// Files the main file includes, made by the live layout (one per
    /// section, see [`SandboxWorld::edit_parts`]).
    parts: Vec<Source>,
    files: HashMap<FileId, Bytes>,
    cancel: Cancel,
}

impl std::fmt::Debug for SandboxWorld {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SandboxWorld")
            .field("fonts", &self.fonts.len())
            .field("main_len", &self.main.text().len())
            .field("files", &self.files.len())
            .finish_non_exhaustive()
    }
}

impl SandboxWorld {
    /// Every font the world serves, in index order: the bundled fonts, then
    /// the extra ones.
    #[must_use]
    pub fn font_list(&self) -> &[Font] {
        &self.fonts
    }

    /// Swaps the main file for `markup`, keeping the fonts and files (a
    /// long report is laid out one piece at a time in one world).
    pub fn set_main(&mut self, markup: String) {
        let id = file_id(MAIN_FILE).expect("static path is valid");
        self.main = Source::new(id, markup);
    }

    /// Puts `main` in place of the main file and `parts` (path and markup)
    /// in place of the files it includes (typing on the pages, see
    /// [`crate::live`]). Each file is parsed again only where it changed; a
    /// file whose markup did not change keeps its parse, so Typst's cache
    /// reuses what was read from it before. Parts no longer named are
    /// dropped.
    ///
    /// # Panics
    /// When a path is not a valid file path (the live layout names them).
    pub fn edit_parts<'a>(
        &mut self,
        main: &str,
        parts: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) {
        self.main.replace(main);
        let mut old = std::mem::take(&mut self.parts);
        for (path, markup) in parts {
            let id = file_id(path).expect("live part paths are valid");
            let source = match old.iter().position(|s| s.id() == id) {
                Some(i) => {
                    let mut source = old.swap_remove(i);
                    source.replace(markup);
                    source
                }
                None => Source::new(id, markup.to_owned()),
            };
            self.parts.push(source);
        }
    }

    /// Builds a world whose only file is `markup`, using the bundled fonts.
    pub fn new(markup: impl Into<String>) -> Self {
        Self::build(
            markup.into(),
            Vec::new(),
            HashMap::new(),
            Vec::new(),
            Cancel::default(),
        )
    }

    /// A copy of this world (the files are shared, not copied) with a
    /// cancel flag of its own, for a layout on another thread while this
    /// world goes on being edited (the live layout's check, see
    /// [`crate::live`]).
    #[must_use]
    pub(crate) fn snapshot(&self, cancel: Cancel) -> Self {
        Self {
            library: self.library.clone(),
            book: self.book.clone(),
            fonts: self.fonts.clone(),
            main: self.main.clone(),
            sources: self.sources.clone(),
            parts: self.parts.clone(),
            files: self.files.clone(),
            cancel,
        }
    }

    /// Builds a world for a compiled document: `markup`, the MiTeX scope and
    /// the given prepared files. Paths must be `assets/<name>` or
    /// `charts/<name>.svg`; any other path is dropped. `extra_fonts` are
    /// added after the bundled fonts.
    pub fn for_document(
        markup: impl Into<String>,
        files: BTreeMap<String, Vec<u8>>,
        extra_fonts: Vec<Font>,
        cancel: Cancel,
    ) -> Self {
        let sources = MITEX_SOURCES
            .iter()
            .filter_map(|(path, text)| Some(Source::new(file_id(path)?, (*text).to_string())))
            .collect();
        let files = files
            .into_iter()
            .filter(|(path, _)| is_served_path(path))
            .filter_map(|(path, bytes)| Some((file_id(&path)?, Bytes::new(bytes))))
            .collect();
        Self::build(markup.into(), sources, files, extra_fonts, cancel)
    }

    fn build(
        markup: String,
        sources: Vec<Source>,
        files: HashMap<FileId, Bytes>,
        extra_fonts: Vec<Font>,
        cancel: Cancel,
    ) -> Self {
        let mut fonts = crate::fonts::bundled_fonts();
        fonts.extend(extra_fonts);
        let book = FontBook::from_fonts(&fonts);
        let id = file_id(MAIN_FILE).expect("static path is valid");
        Self {
            library: LazyHash::new(Library::default()),
            book: LazyHash::new(book),
            fonts,
            main: Source::new(id, markup),
            sources,
            parts: Vec::new(),
            files,
            cancel,
        }
    }
}

/// Whether a virtual path may be served: `assets/<64 hex>.<svg|png|jpg>` or
/// `charts/<id>.svg` with a safe id.
#[must_use]
pub fn is_served_path(path: &str) -> bool {
    if let Some(name) = path.strip_prefix("assets/") {
        return docugrid_media::is_asset_name(name);
    }
    if let Some(name) = path.strip_prefix("charts/")
        && let Some(id) = name.strip_suffix(".svg")
    {
        return (1..=64).contains(&id.len())
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    }
    false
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
        if self.cancel.is_cancelled() {
            return Err(FileError::Other(Some("compile cancelled".into())));
        }
        if id == self.main.id() {
            return Ok(self.main.clone());
        }
        // Packages (`@preview/...`) have a different root and never match.
        self.sources
            .iter()
            .chain(&self.parts)
            .find(|s| s.id() == id)
            .cloned()
            .ok_or(FileError::AccessDenied)
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if self.cancel.is_cancelled() {
            return Err(FileError::Other(Some("compile cancelled".into())));
        }
        self.files.get(&id).cloned().ok_or(FileError::AccessDenied)
    }

    fn font(&self, index: usize) -> Option<Font> {
        if self.cancel.is_cancelled() {
            return None;
        }
        self.fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        None
    }
}
