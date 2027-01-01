//! Fonts installed on the PC (page view part 3).
//!
//! The typesetter still never scans font folders by itself: the app passes
//! the folders in, lists what is there with [`scan`], and hands the faces of
//! the families a document uses to the sandbox with [`load_family`]. Each
//! family's embedding permission (OpenType `OS/2` `fsType`) decides what may
//! happen to it:
//!
//! * [`Embedding::Free`]: installable or editable. It may go into a PDF and
//!   be kept inside the `.dgd` file, cut down to the letters used
//!   ([`crate::cutfont`]).
//! * [`Embedding::PdfOnly`]: preview & print. It may go into a PDF (Typst
//!   always embeds a subset), but is not copied into the `.dgd` file.
//! * [`Embedding::Never`]: restricted, no subsetting, or bitmaps only. It is
//!   not used; the document falls back to Noto with a warning.
//!
//! Listing reads only a few small tables of each file (`head`, `hhea`,
//! `maxp`, `name`, `OS/2`, `cmap`, `post`), so a large Windows font folder
//! lists quickly. Only the names reach the editor.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde::Serialize;
use typst::foundations::Bytes;
use typst::text::FontInfo;
pub use typst::text::{Font, FontStretch, FontVariant};

use crate::cutfont::CutInfo;
use crate::sfnt::{self, Tables, be16, be32};

/// Largest font file read in full when a document uses it.
pub const MAX_FONT_FILE: u64 = 40 * 1024 * 1024;
/// Largest single table read while listing.
const MAX_TABLE: u32 = 16 * 1024 * 1024;
/// Most faces read from one collection (`.ttc`).
const MAX_FACES: u32 = 64;
/// Most files looked at in one folder.
const MAX_FILES: usize = 20_000;
/// The tables listing needs (Typst's `FontInfo` parses from these alone).
const TABLES: [&[u8; 4]; 7] = [
    b"OS/2", b"cmap", b"head", b"hhea", b"maxp", b"name", b"post",
];
/// A Bangla letter (ক): a family that has it needs no Bangla fallback.
const BANGLA_PROBE: u32 = 0x0995;

/// What a font's licence lets DocuGrid do with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Embedding {
    /// May not be put in a PDF.
    Never,
    /// May be put in a PDF, not kept in the `.dgd` file.
    PdfOnly,
    /// May be put in a PDF and kept in the `.dgd` file.
    Free,
}

impl Embedding {
    /// Reads the `OS/2` table's `fsType` (byte 8). No `OS/2` table: no
    /// restriction is declared. A table too short to hold `fsType` is
    /// treated as the strictest case.
    #[must_use]
    pub fn of_os2(os2: Option<&[u8]>) -> Self {
        let Some(table) = os2 else {
            return Self::Free;
        };
        if table.len() < 10 {
            return Self::Never;
        }
        let version = be16(&table[0..2]);
        let fs_type = be16(&table[8..10]);
        // Bit 8: no subsetting. Bit 9: bitmaps only. Either rules out a
        // subset outline font in a PDF.
        if fs_type & 0x0300 != 0 {
            return Self::Never;
        }
        let usage = fs_type & 0x000F;
        // From version 3 the usage bits are exclusive; more than one set is
        // malformed. Before that, the least restrictive bit wins.
        if version >= 3 && usage.count_ones() > 1 {
            return Self::Never;
        }
        if usage == 0 || usage & 0x0008 != 0 {
            Self::Free
        } else if usage & 0x0004 != 0 {
            Self::PdfOnly
        } else {
            Self::Never
        }
    }

    /// The permission of a parsed font.
    #[must_use]
    pub fn of_font(font: &Font) -> Self {
        match Tables::read(font.data(), font.index()) {
            Some(tables) => Self::of_os2(tables.get(*b"OS/2")),
            None => Self::Never,
        }
    }
}

/// One family installed on the PC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InstalledFamily {
    /// Family name, exactly as the typesetter names it.
    pub family: String,
    /// The strictest permission among its faces.
    pub embedding: Embedding,
    /// Whether it has Bangla letters (otherwise Bangla text falls back to
    /// Noto Sans Bengali).
    pub bangla: bool,
    /// Its files, for [`load_family`]. Never sent to the editor.
    #[serde(skip)]
    pub files: Vec<PathBuf>,
}

/// Lists the families in `dirs` (not their subfolders), by name. Bundled
/// families are left out: the bundled copy always wins. Unreadable files are
/// passed over.
#[must_use]
pub fn scan(dirs: &[PathBuf]) -> Vec<InstalledFamily> {
    let mut by_name: BTreeMap<String, InstalledFamily> = BTreeMap::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten().take(MAX_FILES) {
            let path = entry.path();
            if !is_font_file(&path) || !entry.file_type().is_ok_and(|t| t.is_file()) {
                continue;
            }
            for (info, embedding) in read_faces(&path).unwrap_or_default() {
                if is_bundled(&info.family) {
                    continue;
                }
                let bangla = info.coverage.contains(BANGLA_PROBE);
                let fam = by_name
                    .entry(info.family.clone())
                    .or_insert_with(|| InstalledFamily {
                        family: info.family.clone(),
                        embedding,
                        bangla: false,
                        files: Vec::new(),
                    });
                fam.embedding = fam.embedding.min(embedding);
                fam.bangla |= bangla;
                if !fam.files.contains(&path) {
                    fam.files.push(path.clone());
                }
            }
        }
    }
    by_name.into_values().collect()
}

/// Whether `family` is one of the fonts compiled into the app.
#[must_use]
pub fn is_bundled(family: &str) -> bool {
    crate::fonts::FAMILIES.contains(&family) || family == crate::fonts::MATH_FAMILY
}

fn is_font_file(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        matches!(
            e.to_ascii_lowercase().as_str(),
            "ttf" | "otf" | "ttc" | "otc"
        )
    })
}

/// Reads the face infos of one file from its small tables only.
fn read_faces(path: &Path) -> Option<Vec<(FontInfo, Embedding)>> {
    let mut file = File::open(path).ok()?;
    let head = read_at(&mut file, 0, 12)?;
    let offsets: Vec<u32> = if &head[..4] == b"ttcf" {
        let count = be32(&head[8..12]).min(MAX_FACES);
        let list = read_at(&mut file, 12, count.checked_mul(4)?)?;
        list.chunks_exact(4).map(be32).collect()
    } else {
        vec![0]
    };
    let mut out = Vec::new();
    for offset in offsets {
        if let Some(face) = read_face(&mut file, offset) {
            out.push(face);
        }
    }
    Some(out)
}

fn read_face(file: &mut File, offset: u32) -> Option<(FontInfo, Embedding)> {
    let header = read_at(file, u64::from(offset), 12)?;
    let version = [header[0], header[1], header[2], header[3]];
    if !matches!(&version, [0, 1, 0, 0] | b"OTTO" | b"true") {
        return None;
    }
    let count = u32::from(be16(&header[4..6])).min(256);
    let records = read_at(file, u64::from(offset) + 12, count * 16)?;
    let mut tables: Vec<([u8; 4], Vec<u8>)> = Vec::new();
    for rec in records.chunks_exact(16) {
        let tag: [u8; 4] = rec[..4].try_into().ok()?;
        if !TABLES.iter().any(|t| **t == tag) || tables.iter().any(|(t, _)| *t == tag) {
            continue;
        }
        let (start, len) = (be32(&rec[8..12]), be32(&rec[12..16]));
        if len > MAX_TABLE {
            return None;
        }
        tables.push((tag, read_at(file, u64::from(start), len)?));
    }
    let os2 = tables
        .iter()
        .find(|(t, _)| t == b"OS/2")
        .map(|(_, d)| d.as_slice());
    let embedding = Embedding::of_os2(os2);
    let tables: Vec<_> = tables.iter().map(|(t, d)| (*t, d.as_slice())).collect();
    let mini = sfnt::build(version, &tables);
    Some((FontInfo::new(&mini, 0)?, embedding))
}

fn read_at(file: &mut File, at: u64, len: u32) -> Option<Vec<u8>> {
    file.seek(SeekFrom::Start(at)).ok()?;
    let mut buf = vec![0; usize::try_from(len).ok()?];
    file.read_exact(&mut buf).ok()?;
    Some(buf)
}

/// The faces of `family` from `files` read in full: each file's bytes, and
/// the faces in it that belong to the family. Files over [`MAX_FONT_FILE`]
/// or that no longer parse are passed over.
#[must_use]
pub fn load_family(family: &str, files: &[PathBuf]) -> Vec<(Vec<u8>, Vec<Font>)> {
    let mut out = Vec::new();
    for path in files {
        let ok_size = std::fs::metadata(path).is_ok_and(|m| m.len() <= MAX_FONT_FILE);
        let Some(bytes) = ok_size.then(|| std::fs::read(path).ok()).flatten() else {
            continue;
        };
        let faces = faces_of(family, &bytes);
        if !faces.is_empty() {
            out.push((bytes, faces));
        }
    }
    out
}

/// The faces of `family` in one font file.
#[must_use]
pub fn faces_of(family: &str, bytes: &[u8]) -> Vec<Font> {
    Font::iter(Bytes::new(bytes.to_vec()))
        .filter(|f| f.info().family == family)
        .collect()
}

/// The faces in a font file kept in a `.dgd`: WOFF2, or as older versions
/// kept them, the file from the PC.
#[must_use]
pub fn kept_faces(bytes: &[u8]) -> Vec<Font> {
    if bytes.starts_with(crate::woff2::MAGIC) {
        let font = crate::woff2::unpack(bytes);
        return font.map_or_else(Vec::new, |f| Font::iter(Bytes::new(f)).collect());
    }
    Font::iter(Bytes::new(bytes.to_vec())).collect()
}

/// The name that this PC's own `family` goes by beside a copy of it kept in
/// the file that was cut from another version of the font. The copy comes
/// first, so the report looks as it was saved; letters it lacks come from
/// this PC's.
#[must_use]
pub fn own_name(family: &str) -> String {
    format!("{family} (this PC)")
}

/// `font` under the name [`own_name`]. `None` when it can't be renamed.
#[must_use]
pub fn as_own(font: &Font) -> Option<Font> {
    renamed(font, &own_name(&font.info().family))
}

/// `font` as a family called `family`.
#[must_use]
pub fn renamed(font: &Font, family: &str) -> Option<Font> {
    use skrifa::MetadataProvider;
    use skrifa::string::StringId;
    let (data, index) = (font.data(), font.index());
    let face = skrifa::FontRef::from_index(data, index).ok()?;
    // The PDF goes by the PostScript name, which stays.
    let postscript = face
        .localized_strings(StringId::POSTSCRIPT_NAME)
        .english_or_first()
        .map(|s| s.to_string());
    let names = [(1u16, Some(family)), (6, postscript.as_deref())];
    let (mut records, mut texts) = (Vec::new(), Vec::new());
    let mut count = 0u16;
    for (id, text) in names {
        let Some(text) = text else { continue };
        let text: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
        let (len, at) = (text.len().try_into().ok()?, texts.len().try_into().ok()?);
        // For Windows (3), in Unicode (1), in English (0x409).
        for n in [3u16, 1, 0x409, id, len, at] {
            records.extend_from_slice(&n.to_be_bytes());
        }
        texts.extend(text);
        count += 1;
    }
    let mut name = Vec::new();
    for n in [0u16, count, 6 + 12 * count] {
        name.extend_from_slice(&n.to_be_bytes());
    }
    name.extend(records);
    name.extend(texts);
    let mut tables = Tables::read(data, index)?;
    tables.list.retain(|(tag, _)| tag != b"name");
    tables.list.push((*b"name", &name));
    let font = Font::new(Bytes::new(sfnt::build(tables.flavor, &tables.list)), 0)?;
    (font.info().family == family).then_some(font)
}

/// The family names in one font file.
#[must_use]
pub fn families_in(bytes: &[u8]) -> Vec<String> {
    let mut out: Vec<String> = kept_faces(bytes)
        .iter()
        .map(|f| f.info().family.clone())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Fonts a document uses beyond the bundled ones, for the sandbox, and the
/// reason each wanted family that is not among them was left out.
#[derive(Debug, Clone, Default)]
pub struct DocFonts {
    /// Faces put in the sandbox next to the bundled fonts.
    pub fonts: Vec<Font>,
    /// Family name to why it falls back to Noto.
    pub missing: BTreeMap<String, Missing>,
    /// Family name to the letters (as ranges) that the font has and the
    /// copies used here haven't, cut down as they were to what a report
    /// used. Not when this PC's own font is there to help out.
    pub left_out: BTreeMap<String, Vec<(u32, u32)>>,
}

/// Why a family the document names is not used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// Not on this PC and not kept in the file.
    NotInstalled,
    /// Its licence does not allow putting it in a PDF.
    NoEmbedding,
}

static NO_FONTS: DocFonts = DocFonts {
    fonts: Vec::new(),
    missing: BTreeMap::new(),
    left_out: BTreeMap::new(),
};

impl DocFonts {
    /// No extra fonts: only the bundled ones.
    #[must_use]
    pub fn none() -> &'static Self {
        &NO_FONTS
    }

    /// Whether the sandbox has `family`, bundled or extra.
    #[must_use]
    pub fn has(&self, family: &str) -> bool {
        is_bundled(family) || self.fonts.iter().any(|f| f.info().family == family)
    }

    /// Adds the faces of `family` found in `files` (each a whole font file),
    /// when its licence allows a PDF; otherwise records why not. A family
    /// with no faces in `files` is recorded as not installed.
    pub fn add(&mut self, family: &str, files: &[Vec<u8>]) {
        let faces: Vec<Font> = files.iter().flat_map(|b| faces_of(family, b)).collect();
        self.add_faces(family, faces);
    }

    /// As [`DocFonts::add`], for faces already parsed.
    pub fn add_faces(&mut self, family: &str, faces: Vec<Font>) {
        if faces.is_empty() {
            self.missing
                .insert(family.to_owned(), Missing::NotInstalled);
        } else if faces
            .iter()
            .any(|f| Embedding::of_font(f) == Embedding::Never)
        {
            self.missing.insert(family.to_owned(), Missing::NoEmbedding);
        } else {
            self.missing.remove(family);
            let own = own_name(family);
            if !faces.iter().any(|f| f.info().family == own) {
                let left: Vec<(u32, u32)> = faces
                    .iter()
                    .filter_map(CutInfo::of)
                    .flat_map(|c| c.left_out)
                    .collect();
                if !left.is_empty() {
                    self.left_out.insert(family.to_owned(), left);
                }
            }
            self.fonts.extend(faces);
        }
    }
}

/// The families a document names (the theme font and inline fonts) that
/// are not bundled: the ones to find on the PC or in the file.
#[must_use]
pub fn wanted_families(
    doc: &docugrid_ast::Document,
    theme: &crate::theme::Theme,
) -> std::collections::BTreeSet<String> {
    use docugrid_ast::{BlockContent, Inline, ListItem};
    fn inlines(list: &[Inline], out: &mut std::collections::BTreeSet<String>) {
        for i in list {
            match i {
                Inline::Text { marks, .. } => {
                    if let Some(f) = &marks.font {
                        out.insert(f.clone());
                    }
                }
                Inline::Footnote { inlines: inner, .. } => inlines(inner, out),
                _ => {}
            }
        }
    }
    fn items(list: &[ListItem], out: &mut std::collections::BTreeSet<String>) {
        for it in list {
            inlines(&it.inlines, out);
            items(&it.children, out);
        }
    }
    let mut out = std::collections::BTreeSet::new();
    if let Some(f) = &theme.typography.font {
        out.insert(f.clone());
    }
    out.extend(theme.styles.values().filter_map(|s| s.text.font.clone()));
    for s in &doc.sections {
        for b in &s.blocks {
            match &b.content {
                BlockContent::Paragraph { inlines: i, .. }
                | BlockContent::Heading { inlines: i, .. } => inlines(i, &mut out),
                BlockContent::List { items: i, .. } => items(i, &mut out),
                BlockContent::Table { caption, .. }
                | BlockContent::Chart { caption, .. }
                | BlockContent::Image { caption, .. } => inlines(caption, &mut out),
                _ => {}
            }
        }
    }
    out.retain(|f| !is_bundled(f));
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn embedding_reads_fs_type() {
        // OS/2 version 4: fsType at byte 8.
        let mut os2 = vec![0u8; 100];
        os2[1] = 4;
        let with = |v: u16| {
            let mut t = os2.clone();
            t[8..10].copy_from_slice(&v.to_be_bytes());
            Embedding::of_os2(Some(&t))
        };
        assert_eq!(with(0x0000), Embedding::Free);
        assert_eq!(with(0x0008), Embedding::Free);
        assert_eq!(with(0x0004), Embedding::PdfOnly);
        assert_eq!(with(0x0002), Embedding::Never);
        assert_eq!(with(0x0100), Embedding::Never, "no subsetting");
        assert_eq!(with(0x0200), Embedding::Never, "bitmaps only");
        assert_eq!(with(0x0006), Embedding::Never, "malformed in version 4");
        assert_eq!(Embedding::of_os2(None), Embedding::Free);
    }

    #[test]
    fn bundled_fonts_are_listed_by_their_tables_alone() {
        let dir = std::env::temp_dir().join(format!("dg-pcfonts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let noto = crate::fonts::font_files()[0];
        std::fs::write(dir.join("NotoSans.ttf"), noto).unwrap();
        std::fs::write(dir.join("readme.txt"), b"not a font").unwrap();
        std::fs::write(dir.join("broken.ttf"), b"\0\x01\0\0garbage").unwrap();
        let faces = read_faces(&dir.join("NotoSans.ttf")).unwrap();
        let full = FontInfo::new(noto, 0).unwrap();
        assert_eq!(faces[0].0.family, full.family);
        assert_eq!(faces[0].0.variant, full.variant);
        // Bundled families are not listed as installed.
        assert!(scan(std::slice::from_ref(&dir)).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
