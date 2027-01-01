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
//! **Used:** this PC's font where it is the one the copy was cut from. Where
//! it is another version of it, the copy, so that the report looks as it was
//! saved, with this PC's font for the letters the copy lacks. Without the
//! font, the copy, with Noto Sans for those letters and a note.

use std::collections::{BTreeMap, BTreeSet};

use docugrid_ast::DocumentId;
use docugrid_typeset::cutfont::{self, CutInfo, FaceId, face_id};
use docugrid_typeset::pcfonts::{self, DocFonts, Embedding, Font, InstalledFamily};
use docugrid_typeset::{ExportPreset, woff2};

use super::Session;
use crate::host::Host;
use crate::ipc::Response;

/// Most font bytes kept inside one `.dgd` file.
const MAX_KEPT_FONTS: usize = 60 * 1024 * 1024;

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

    fn is_packed(&self) -> bool {
        has_ending(&self.part, "woff2")
    }
}

fn has_ending(part: &str, ending: &str) -> bool {
    part.rsplit_once('.').is_some_and(|(_, e)| e == ending)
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
        for k in self.faces_kept() {
            if k.font.info().family != family || own.iter().any(|(id, _)| *id == k.source()) {
                continue;
            }
            if k.cut.is_some() {
                copied.insert(k.font.info().variant);
            }
            faces.push(k.font);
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
            any |= if k.is_packed() {
                let bytes = self.doc.package.part(&k.part).unwrap_or_default();
                keeping.add(k.part.clone(), bytes.to_vec())
            } else {
                cutfont::whole(k.font.data(), k.font.index()).is_some_and(|f| keeping.pack(&f))
            };
        }
        if unknown && !any {
            for (_, font) in own {
                if let Some(file) = cutfont::whole(font.data(), font.index()) {
                    keeping.pack(&file);
                }
            }
        }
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
            let bytes = self.doc.package.part(&k.part).unwrap_or_default();
            return keeping.add(k.part.clone(), bytes.to_vec());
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
