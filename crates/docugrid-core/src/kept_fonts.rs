//! The fonts of a report beyond the bundled ones: which copies it is laid
//! out with, and which are kept in its file (page view part 3, Phase 17).
//!
//! **Kept:** only the styles (weight, italic) that text is drawn with, and of
//! each only the letters the report uses ([`cutfont`]), packed as WOFF2. A
//! family's styles are all cut to the same letters, so a word made bold
//! still has them. Fonts are cut only from this PC's own: a copy that came
//! with the file stays as it is where the font isn't installed, since what
//! is cut away there could not come back.
//!
//! **Kept whole** where the report says so ([`Session::set_whole_fonts`]), in
//! the styles used and the [usual ones](is_usual), as far as this PC or the
//! file has them whole. A copy that is cut already stays cut until the
//! report is saved on a PC with the font, and is never called whole
//! ([`Session::fonts_in_file`]).
//!
//! **Used:** this PC's font where it is the one the copy was cut from. Where
//! it is another version of it, the copy, so that the report looks as it was
//! saved, with this PC's font for the letters the copy lacks. Without the
//! font, the copy, with Noto Sans for those letters and a note.

use std::collections::{BTreeMap, BTreeSet};

use dgd_vault::Package;
use docugrid_ast::DocumentId;
use docugrid_typeset::cutfont::{self, CutInfo, FaceId, face_id};
use docugrid_typeset::pcfonts::{
    self, DocFonts, Embedding, Font, FontStretch, FontVariant, InstalledFamily,
};
use docugrid_typeset::{ExportPreset, woff2};

use super::{Result, Session};
use crate::host::Host;
use crate::ipc::{FontInFile, Response};

/// Most font bytes kept inside one `.dgd` file.
const MAX_KEPT_FONTS: usize = 60 * 1024 * 1024;

// What `fonts_in_file` says of a font.
const ONLY_BUNDLED: &str = "The report uses only fonts that come with DocuGrid, so this changes nothing until it uses another.";
const NOT_IN_PDF: &str = "its licence doesn't allow it in a PDF, so Noto Sans is used.";
const NOT_IN_FILE: &str = "its licence allows it in the PDF, but not in the report's file.";
const NOWHERE: &str = "it is neither on this PC nor in the file, so Noto Sans is used.";
const NO_ROOM: &str =
    "only the letters used are kept, since the whole fonts would take more than 60 MB.";
const WHOLE: &str = "it is kept whole.";
const WHOLE_SOON: &str = "it is kept whole from the next save on.";
const WHOLE_PARTLY: &str =
    "the styles that this PC has are kept whole. Of the others the file holds only some letters.";
const WHOLE_ELSEWHERE: &str = "it is whole in the file, and is cut down to the letters used once the report is saved on a PC that has the same font.";
const CANNOT_CUT: &str = "it is kept whole, as a font of its kind can't be cut down.";
const CUT: &str = "only the letters that the report uses are kept.";
const CUT_SOON: &str = "only the letters that the report uses are kept from the next save on.";
const CUT_ELSEWHERE: &str = "the file holds only some of its letters, and this PC doesn't have the font. It is kept whole once the report is saved on a PC that has it.";

/// A face kept in the file.
struct Kept {
    /// The part that holds it.
    part: String,
    font: Font,
    id: FaceId,
    /// What it says about itself when it is a cut copy.
    cut: Option<CutInfo>,
}

impl Kept {
    /// The font it is, or was cut from.
    fn source(&self) -> FaceId {
        self.cut.as_ref().map_or(self.id, |c| c.source)
    }

    fn variant(&self) -> FontVariant {
        self.font.info().variant
    }

    /// How many letters were cut away: none from a whole font.
    fn left_out(&self) -> u64 {
        let ranges = self.cut.iter().flat_map(|c| &c.left_out);
        ranges.map(|(from, to)| u64::from(to - from) + 1).sum()
    }

    fn is_packed(&self) -> bool {
        has_ending(&self.part, "woff2")
    }
}

fn has_ending(part: &str, ending: &str) -> bool {
    part.rsplit_once('.').is_some_and(|(_, e)| e == ending)
}

/// Of the copies of one family, the one with the most letters for each
/// style: older versions of the report may have others.
fn fullest<'a>(copies: impl Iterator<Item = &'a Kept>) -> BTreeMap<FontVariant, &'a Kept> {
    let mut best: BTreeMap<FontVariant, &Kept> = BTreeMap::new();
    for k in copies {
        let place = best.entry(k.variant()).or_insert(k);
        if k.left_out() < place.left_out() {
            *place = k;
        }
    }
    best
}

/// A style that someone who goes on writing may need, used already or not:
/// regular and bold, upright and italic.
fn is_usual(style: FontVariant) -> bool {
    matches!(style.weight.to_number(), 400 | 700) && style.stretch == FontStretch::NORMAL
}

/// The faces that documents draw text with, and the letters.
type Drawn = BTreeMap<FaceId, (Font, BTreeSet<char>)>;

/// Font parts to keep, by name, within the size limit.
#[derive(Default)]
struct Keeping {
    parts: BTreeMap<String, Vec<u8>>,
    total: usize,
}

impl Keeping {
    /// Whether there was room.
    fn add(&mut self, name: String, bytes: Vec<u8>) -> bool {
        if self.parts.contains_key(&name) {
            return true;
        }
        if self.total + bytes.len() > MAX_KEPT_FONTS {
            return false;
        }
        self.total += bytes.len();
        self.parts.insert(name, bytes);
        true
    }

    /// Keeps a copy that the file has, packed if it isn't yet.
    fn keep(&mut self, package: &Package, kept: &Kept) -> bool {
        if kept.is_packed() {
            let bytes = package.part(&kept.part).unwrap_or_default();
            self.add(kept.part.clone(), bytes.to_vec())
        } else {
            cutfont::whole(kept.font.data(), kept.font.index()).is_some_and(|f| self.pack(&f))
        }
    }

    /// Packs the font file `font` and keeps it.
    fn pack(&mut self, font: &[u8]) -> bool {
        let Some(packed) = woff2::pack(font) else {
            return false;
        };
        let name = format!("fonts/{}.woff2", blake3::hash(&packed).to_hex());
        self.add(name, packed)
    }
}

impl<H: Host> Session<H> {
    /// Families installed on this PC (listed once, then kept).
    pub(super) fn installed(&mut self) -> &[InstalledFamily] {
        let dirs = &self.config.font_dirs;
        self.installed.get_or_insert_with(|| pcfonts::scan(dirs))
    }

    /// The font list for the editor: bundled families, then the PC's.
    /// Listing again picks up fonts installed since.
    pub(super) fn fonts(&mut self) -> Response {
        self.installed = Some(pcfonts::scan(&self.config.font_dirs));
        self.doc.font_faces.clear();
        let installed = self.installed().to_vec();
        Response::Fonts {
            families: docugrid_typeset::fonts::FAMILIES
                .iter()
                .map(|s| (*s).to_owned())
                .collect(),
            installed,
            keep_whole: self.doc.theme.keep_whole_fonts,
            in_file: self.fonts_in_file(),
        }
    }

    /// This PC's faces of `family`, and whether they may be kept in a file.
    fn own_faces(&mut self, family: &str) -> (Vec<(FaceId, Font)>, bool) {
        let Some(found) = self.installed().iter().find(|f| f.family == family) else {
            return (Vec::new(), false);
        };
        let free = found.embedding == Embedding::Free;
        let files = found.files.clone();
        let faces = pcfonts::load_family(family, &files)
            .into_iter()
            .flat_map(|(_, faces)| faces)
            .filter_map(|f| Some((face_id(&f)?, f)))
            .collect();
        (faces, free)
    }

    /// The faces kept in the file.
    fn faces_kept(&self) -> Vec<Kept> {
        let package = &self.doc.package;
        let mut out = Vec::new();
        for part in package.part_names().filter(|n| n.starts_with("fonts/")) {
            for font in pcfonts::kept_faces(package.part(part).unwrap_or_default()) {
                if let Some(id) = face_id(&font) {
                    out.push(Kept {
                        part: part.to_owned(),
                        id,
                        cut: CutInfo::of(&font),
                        font,
                    });
                }
            }
        }
        out
    }

    /// The faces to lay text in `family` out with.
    fn find_family(&mut self, family: &str) -> Vec<Font> {
        let (own, _) = self.own_faces(family);
        let mut faces: Vec<Font> = Vec::new();
        let mut copied = BTreeSet::new();
        let kept = self.faces_kept();
        let copies = kept.iter().filter(|k| k.font.info().family == family);
        for (style, k) in fullest(copies) {
            if own.iter().any(|(id, _)| *id == k.source()) {
                continue;
            }
            if k.cut.is_some() {
                copied.insert(style);
            }
            faces.push(k.font.clone());
        }
        for (_, font) in own {
            // Beside a copy of another version, under a name of its own.
            if copied.contains(&font.info().variant)
                && let Some(renamed) = pcfonts::as_own(&font)
            {
                faces.push(renamed);
            } else {
                faces.push(font);
            }
        }
        faces
    }

    /// The non-bundled fonts the document names, for the sandbox.
    pub(super) fn doc_fonts(&mut self) -> DocFonts {
        self.fonts_of(self.doc.wanted_families(self.doc.document()))
    }

    pub(super) fn fonts_of(&mut self, wanted: BTreeSet<String>) -> DocFonts {
        let mut out = DocFonts::default();
        for family in wanted {
            let faces = match self.doc.font_faces.get(&family) {
                Some(faces) => faces.clone(),
                None => {
                    let faces = self.find_family(&family);
                    self.doc.font_faces.insert(family.clone(), faces.clone());
                    faces
                }
            };
            out.add_faces(&family, faces);
        }
        out
    }

    /// Font files to keep in the package, by part name: those of the faces
    /// that the open document, and any other changed since the last save,
    /// draws text with, where the font's licence allows keeping them. At
    /// most [`MAX_KEPT_FONTS`] bytes in all.
    ///
    /// For a document that cannot be laid out (an error or the time limit),
    /// or that is as the last save left it, the faces and letters are not
    /// known: what is kept of its families stays, and a family of which
    /// nothing is kept is kept whole, rather than lose anything.
    ///
    /// Where the report keeps whole fonts, one that there is no room for is
    /// cut all the same, and [`Self::fonts_in_file`] says so.
    pub(super) fn kept_fonts(&mut self) -> BTreeMap<String, Vec<u8>> {
        let families: Vec<(DocumentId, BTreeSet<String>)> = self
            .doc
            .package
            .documents()
            .map(|(id, d)| (id.clone(), self.doc.wanted_families(d)))
            .filter(|(_, families)| !families.is_empty())
            .collect();
        let wanted: BTreeSet<String> = families.iter().flat_map(|(_, f)| f.clone()).collect();
        let mut keeping = Keeping::default();
        let keep_whole = self.doc.theme.keep_whole_fonts;
        self.doc.no_room_for.clear();
        if wanted.is_empty() {
            return keeping.parts;
        }
        let kept = self.faces_kept();
        let own: BTreeMap<String, (Vec<(FaceId, Font)>, bool)> = wanted
            .iter()
            .map(|f| (f.clone(), self.own_faces(f)))
            .collect();
        // A whole font that an older version kept can be cut now: then every
        // document that uses it is looked at, once.
        let to_cut: BTreeSet<&String> = own
            .iter()
            .filter(|(_, (faces, free))| {
                *free
                    && !keep_whole
                    && kept.iter().any(|k| {
                        k.cut.is_none()
                            && cutfont::can_cut(&k.font)
                            && faces.iter().any(|(id, _)| *id == k.id)
                    })
            })
            .map(|(family, _)| family)
            .collect();
        let mut drawn = Drawn::new();
        let mut unknown = BTreeSet::new();
        for (id, its) in &families {
            let look = id == self.doc.package.open_id()
                || self.doc.edited_elsewhere().contains(id)
                || its.iter().any(|f| to_cut.contains(f));
            match look.then(|| self.used_faces(id)).flatten() {
                Some(faces) => {
                    for (font, letters) in faces {
                        if let Some(id) = face_id(&font) {
                            let entry = drawn.entry(id).or_insert((font, BTreeSet::new()));
                            entry.1.extend(letters);
                        }
                    }
                }
                None => unknown.extend(its.iter().cloned()),
            }
        }
        for (family, (own, free)) in &own {
            let own = if *free { own.as_slice() } else { &[] };
            let kept: Vec<&Kept> = kept
                .iter()
                .filter(|k| k.font.info().family == *family)
                .collect();
            if keep_whole {
                if Self::keep_family_whole(
                    &self.doc.package,
                    family,
                    own,
                    &kept,
                    &drawn,
                    &mut keeping,
                ) {
                    continue;
                }
                self.doc.no_room_for.insert(family.clone());
            }
            self.keep_family(
                family,
                own,
                &kept,
                &drawn,
                unknown.contains(family),
                &mut keeping,
            );
        }
        keeping.parts
    }

    /// Chooses what to keep of one family. `own`: this PC's faces that may
    /// be kept. `unknown`: a document that uses the family wasn't looked at.
    fn keep_family(
        &self,
        family: &str,
        own: &[(FaceId, Font)],
        kept: &[&Kept],
        drawn: &Drawn,
        unknown: bool,
        keeping: &mut Keeping,
    ) {
        let own_name = pcfonts::own_name(family);
        let mut letters: BTreeSet<char> = drawn
            .values()
            .filter(|(f, _)| f.info().family == *family || f.info().family == own_name)
            .flat_map(|(_, letters)| letters)
            .copied()
            .collect();
        if unknown {
            let copies = kept.iter().filter_map(|k| k.cut.as_ref());
            letters.extend(copies.flat_map(|c| &c.letters));
        }
        // A document that wasn't looked at may use any letter of it.
        let stays_whole =
            |id: &FaceId| unknown && kept.iter().any(|k| k.cut.is_none() && k.id == *id);

        let (mut cut, mut styles) = (BTreeSet::new(), BTreeSet::new());
        for (id, font) in own {
            if !drawn.contains_key(id) || stays_whole(id) {
                continue;
            }
            if self.keep_smaller(*id, font, &letters, kept, keeping) {
                cut.insert(*id);
                styles.insert(font.info().variant);
            }
        }
        let mut any = !cut.is_empty();
        for k in kept {
            let replaced = cut.contains(&k.source())
                || (k.cut.is_some() && styles.contains(&k.font.info().variant));
            if replaced || !(unknown || drawn.contains_key(&k.id)) {
                continue;
            }
            any |= keeping.keep(&self.doc.package, k);
        }
        if unknown && !any {
            for (_, font) in own {
                if let Some(file) = cutfont::whole(font.data(), font.index()) {
                    keeping.pack(&file);
                }
            }
        }
    }

    /// Keeps one family whole, as far as this PC (`own`) or the file has it
    /// so. False when there is no room: then nothing was added.
    fn keep_family_whole(
        package: &Package,
        family: &str,
        own: &[(FaceId, Font)],
        kept: &[&Kept],
        drawn: &Drawn,
        keeping: &mut Keeping,
    ) -> bool {
        let own_name = pcfonts::own_name(family);
        let used = drawn.values().map(|(font, _)| font.info());
        let used = used.filter(|i| i.family == *family || i.family == own_name);
        let copies = fullest(kept.iter().copied());
        let own: BTreeMap<FontVariant, &(FaceId, Font)> =
            own.iter().rev().map(|f| (f.1.info().variant, f)).collect();
        let usual = own.keys().copied().filter(|style| is_usual(*style));
        let styles: BTreeSet<FontVariant> = used
            .map(|i| i.variant)
            .chain(copies.keys().copied())
            .chain(usual)
            .collect();
        let mut more = Keeping {
            total: keeping.total,
            ..Keeping::default()
        };
        for style in styles {
            let copy = copies.get(&style);
            let fits = match (copy, own.get(&style)) {
                (Some(k), own) if k.cut.is_none() || own.is_none() => more.keep(package, k),
                (_, Some((_, font))) => {
                    cutfont::whole(font.data(), font.index()).is_none_or(|f| more.pack(&f))
                }
                _ => true,
            };
            if !fits {
                return false;
            }
        }
        keeping.total = more.total;
        keeping.parts.extend(more.parts);
        true
    }

    /// Keeps whole fonts in the file, or only the letters used (Phase 17).
    /// It is done at the next save; the answer says what comes of it.
    pub(super) fn set_whole_fonts(&mut self, on: bool) -> Result<Response> {
        let mut theme = self.doc.theme.clone();
        theme.keep_whole_fonts = on;
        self.change_theme("Keep whole fonts", theme, None)?;
        let fonts = self.fonts_in_file();
        let notes = if fonts.is_empty() {
            vec![ONLY_BUNDLED.to_owned()]
        } else {
            fonts
                .into_iter()
                .map(|f| format!("{}: {}", f.family, f.note))
                .collect()
        };
        Ok(self.document_with(notes))
    }

    /// The fonts that the report names beyond the bundled ones, and how the
    /// file holds each, as the last save left it.
    fn fonts_in_file(&mut self) -> Vec<FontInFile> {
        let documents = self.doc.package.documents();
        let wanted: BTreeSet<String> = documents
            .flat_map(|(_, d)| self.doc.wanted_families(d))
            .collect();
        let kept = self.faces_kept();
        let mut out = Vec::new();
        for family in wanted {
            let (own, _) = self.own_faces(&family);
            let installed = self.installed().iter().find(|f| f.family == family);
            let embedding = installed.map(|f| f.embedding);
            let copies = fullest(kept.iter().filter(|k| k.font.info().family == family));
            let whole = !copies.is_empty() && copies.values().all(|k| k.cut.is_none());
            let on = self.doc.theme.keep_whole_fonts;
            let note = match embedding {
                Some(Embedding::Never) => NOT_IN_PDF,
                Some(Embedding::PdfOnly) => NOT_IN_FILE,
                Some(Embedding::Free) if on => {
                    let here: BTreeSet<FontVariant> =
                        own.iter().map(|(_, f)| f.info().variant).collect();
                    let mut usual = here.iter().filter(|style| is_usual(**style));
                    let stays_cut = |k: &&Kept| k.cut.is_some() && !here.contains(&k.variant());
                    if self.doc.no_room_for.contains(&family) {
                        NO_ROOM
                    } else if whole && usual.all(|s| copies.contains_key(s)) {
                        WHOLE
                    } else if copies.values().any(stays_cut) {
                        WHOLE_PARTLY
                    } else {
                        WHOLE_SOON
                    }
                }
                Some(Embedding::Free) if whole => {
                    // One that is cut already can be whole in an older version.
                    let is_cut = kept.iter().any(|k| {
                        k.cut.is_some()
                            && copies.get(&k.variant()).is_some_and(|w| w.id == k.source())
                    });
                    if !copies.values().any(|k| cutfont::can_cut(&k.font)) {
                        CANNOT_CUT
                    } else if is_cut {
                        CUT
                    } else if copies
                        .values()
                        .any(|k| own.iter().any(|(id, _)| *id == k.id))
                    {
                        CUT_SOON
                    } else {
                        WHOLE_ELSEWHERE
                    }
                }
                Some(Embedding::Free) => CUT,
                None if copies.is_empty() => NOWHERE,
                None if whole && on => WHOLE,
                None if whole => WHOLE_ELSEWHERE,
                None if on => CUT_ELSEWHERE,
                None => CUT,
            };
            out.push(FontInFile {
                family,
                whole,
                note: note.to_owned(),
            });
        }
        out
    }

    /// Keeps this PC's `font` with `letters` only, or whole where it can't
    /// be cut. A copy already kept that does is taken as it is, so that
    /// saving again changes nothing and versions share it.
    fn keep_smaller(
        &self,
        id: FaceId,
        font: &Font,
        letters: &BTreeSet<char>,
        kept: &[&Kept],
        keeping: &mut Keeping,
    ) -> bool {
        let does = |k: &&&Kept| match &k.cut {
            Some(cut) => cut.source == id && cut.suits(letters),
            None => k.id == id && !cutfont::can_cut(font),
        };
        if let Some(k) = kept.iter().filter(|k| k.is_packed()).find(does) {
            return keeping.keep(&self.doc.package, k);
        }
        let (data, index) = (font.data(), font.index());
        cutfont::cut(data, index, letters)
            .or_else(|| cutfont::whole(data, index))
            .is_some_and(|file| keeping.pack(&file))
    }

    /// Lets go of the faces at hand when a copy among them is no longer
    /// what the file keeps (see [`Self::find_family`]).
    pub(super) fn forget_old_copies(&mut self, kept: &BTreeMap<String, Vec<u8>>) {
        let gone = self
            .doc
            .package
            .part_names()
            .any(|n| n.starts_with("fonts/") && !kept.contains_key(n));
        let copies = self.doc.font_faces.values().flatten();
        if gone && copies.into_iter().any(|f| CutInfo::of(f).is_some()) {
            self.doc.font_faces.clear();
        }
    }

    /// The faces beyond the bundled ones that the document `id` draws text
    /// with, and the letters; `None` when it can't be laid out.
    fn used_faces(&mut self, id: &DocumentId) -> Option<Vec<(Font, BTreeSet<char>)>> {
        let open = self.doc.package.open_id().clone();
        self.doc.package.switch_to(id);
        let input = self.snapshot(true, true);
        self.doc.package.switch_to(&open);
        let fonts = docugrid_typeset::used_fonts_with(
            &*self.runner,
            input.input(ExportPreset::Digital),
            self.config.preview_timeout,
        )
        .ok()?;
        let mut fonts = fonts;
        fonts.retain(|(f, _)| !pcfonts::is_bundled(&f.info().family));
        Some(fonts)
    }
}
