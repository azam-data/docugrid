//! Fonts installed on the PC (page view part 3).
//!
//! The typesetter still never scans font folders by itself: the app passes
//! the folders in, lists what is there with [`scan`], and hands the faces of
//! the families a document uses to the sandbox with [`load_family`]. Each
//! family's embedding permission (OpenType `OS/2` `fsType`) decides what may
//! happen to it:
//!
//! * [`Embedding::Free`]: installable or editable. It may go into a PDF and
//!   be kept inside the `.dgd` file.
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
pub use typst::text::Font;
use typst::text::FontInfo;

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
        match table_in(font.data(), font.index(), *b"OS/2") {
            Ok(os2) => Self::of_os2(os2),
            Err(()) => Self::Never,
        }
    }
}

/// Finds table `tag` of face `index` in a font file held in memory.
/// `Ok(None)`: the face has no such table. `Err`: the file is malformed.
fn table_in(data: &[u8], index: u32, tag: [u8; 4]) -> Result<Option<&[u8]>, ()> {
    let slice = |at: usize, len: usize| data.get(at..at.checked_add(len).ok_or(())?).ok_or(());
    let face = if slice(0, 4)? == b"ttcf" {
        let at = 12
            + usize::try_from(index)
                .map_err(|_| ())?
                .checked_mul(4)
                .ok_or(())?;
        be32(slice(at, 4)?) as usize
    } else if index == 0 {
        0
    } else {
        return Err(());
    };
    let count = usize::from(be16(slice(face + 4, 2)?));
    for i in 0..count {
        let rec = slice(face + 12 + i * 16, 16)?;
        if rec[..4] == tag {
            let (start, len) = (be32(&rec[8..12]) as usize, be32(&rec[12..16]) as usize);
            return slice(start, len).map(Some);
        }
    }
    Ok(None)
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
    let version = &header[..4];
    if !matches!(version, [0, 1, 0, 0] | b"OTTO" | b"true") {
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
    let mini = build_sfnt(version, &mut tables);
    Some((FontInfo::new(&mini, 0)?, embedding))
}

/// A font file holding only `tables` (sorted by tag, as readers expect).
fn build_sfnt(version: &[u8], tables: &mut [([u8; 4], Vec<u8>)]) -> Vec<u8> {
    tables.sort_by_key(|a| a.0);
    let n = u16::try_from(tables.len()).unwrap_or(0);
    let mut out = Vec::new();
    out.extend_from_slice(version);
    out.extend_from_slice(&n.to_be_bytes());
    out.extend_from_slice(&[0; 6]); // searchRange etc.: not used by readers
    let mut at = 12 + 16 * tables.len();
    let mut body = Vec::new();
    for (tag, data) in tables.iter() {
        out.extend_from_slice(tag);
        out.extend_from_slice(&[0; 4]); // checksum: not checked
        out.extend_from_slice(&u32::try_from(at).unwrap_or(0).to_be_bytes());
        out.extend_from_slice(&u32::try_from(data.len()).unwrap_or(0).to_be_bytes());
        body.extend_from_slice(data);
        let pad = (4 - data.len() % 4) % 4;
        body.extend(std::iter::repeat_n(0, pad));
        at += data.len() + pad;
    }
    out.extend(body);
    out
}

fn read_at(file: &mut File, at: u64, len: u32) -> Option<Vec<u8>> {
    file.seek(SeekFrom::Start(at)).ok()?;
    let mut buf = vec![0; usize::try_from(len).ok()?];
    file.read_exact(&mut buf).ok()?;
    Some(buf)
}

fn be16(b: &[u8]) -> u16 {
    u16::from_be_bytes([b[0], b[1]])
}

fn be32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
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

/// The file extension a font file is kept under (`fonts/<hash>.<ext>`).
#[must_use]
pub fn extension(bytes: &[u8]) -> &'static str {
    match bytes.get(..4) {
        Some(b"ttcf") => "ttc",
        Some(b"OTTO") => "otf",
        _ => "ttf",
    }
}

/// The family names in one font file (to read the fonts kept in a `.dgd`).
#[must_use]
pub fn families_in(bytes: &[u8]) -> Vec<String> {
    let mut out: Vec<String> = FontInfo::iter(bytes).map(|i| i.family).collect();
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
