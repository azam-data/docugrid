//! Fonts cut down to the letters a report uses (Phase 17), for the copy
//! kept in its `.dgd` file.
//!
//! Every glyph keeps its number, and the rules that join, swap and place
//! glyphs (`GSUB`, `GPOS`) stay as they are; only the drawings that can't be
//! reached from the letters kept are emptied. So the letters kept, Bangla
//! conjuncts and Arabic joins in any order included, are set just as with
//! the whole font. A letter that was left out is taken out of the font's
//! list of letters too: it is then set in the next font, and never comes
//! out blank. A variable font keeps all its weights and
//! widths: how the drawings kept change stays, and the rest goes.
//!
//! A cut copy says so itself, in a table of its own ([`CutInfo`]): which
//! font it was cut from and which letters that one has.
//!
//! [`cut`] answers `None` for a font it can't cut safely, which is then kept
//! whole ([`whole`]): one whose licence forbids it, colour fonts, variable
//! fonts of the PostScript kind, symbol fonts, and fonts that join letters in an older way. At the
//! end each glyph kept is drawn from both and compared.

use std::collections::{BTreeMap, BTreeSet};

use skrifa::instance::{Location, LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::raw::TableProvider;
use skrifa::raw::collections::IntSet;
use skrifa::raw::tables::glyf::Glyph;
use skrifa::{FontRef, GlyphId, MetadataProvider};
use typst::text::Font;

use crate::pcfonts::Embedding;
use crate::sfnt::{self, Tables, Tag, be16, be32};

/// The table that a cut copy carries about itself.
const INFO: Tag = *b"DGct";
const INFO_VERSION: u8 = 1;

/// Tables with no use in a copy for the page and the PDF: pictures of
/// letters for small screens, places for text set downwards, measures for
/// equations (always set in Noto Sans Math), a font editor's own notes, and
/// a signature that no longer holds.
const DROPPED: [&Tag; 16] = [
    b"DSIG", b"EBDT", b"EBLC", b"EBSC", b"hdmx", b"VDMX", b"LTSH", b"PCLT", b"JSTF", b"vhea",
    b"vmtx", b"VVAR", b"VORG", b"MATH", b"FFTM", b"BDF ",
];

/// Tables of fonts that are kept whole: colour fonts, variable ones of the
/// PostScript kind, and those with Apple's or Graphite's rules for joining letters.
const NOT_CUT: [&Tag; 9] = [
    b"CFF2", b"COLR", b"CBDT", b"sbix", b"SVG ", b"morx", b"mort", b"Silf", b"bdat",
];

/// Letters kept whatever the report says: those of English, and the signs
/// that a number or a date brings when it is worked out again.
const ALWAYS: &str = "\u{a0}\u{ad}£¥§©®°±²³·×÷–—‘’‚“”„†‡•…‰′″‹›«»€₹৳−≤≥≠≈\
    \u{200c}\u{200d}\u{2010}\u{2011}\u{2012}\u{2015}\u{25cc}";

/// What a font's drawings and rules are known by: the same for two copies
/// of one font, whatever file they come in and whatever they are called.
pub type FaceId = [u8; 32];

/// The [`FaceId`] of a font.
#[must_use]
pub fn face_id(font: &Font) -> Option<FaceId> {
    let tables = Tables::read(font.data(), font.index())?;
    Some(id_of(&tables))
}

fn id_of(tables: &Tables<'_>) -> FaceId {
    let mut list = tables.list.clone();
    list.sort_by_key(|t| t.0);
    let mut hash = blake3::Hasher::new();
    for (tag, data) in list {
        if &tag != b"name" {
            hash.update(&tag);
            hash.update(&(data.len() as u64).to_le_bytes());
            hash.update(data);
        }
    }
    *hash.finalize().as_bytes()
}

/// What a cut copy says about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutInfo {
    /// The font it was cut from.
    pub source: FaceId,
    /// The letters it has.
    pub letters: BTreeSet<char>,
    /// The letters that the font it was cut from has and it hasn't, as
    /// ranges.
    pub left_out: Vec<(u32, u32)>,
}

impl CutInfo {
    /// What `font` says about itself; `None` when it is not a cut copy.
    #[must_use]
    pub fn of(font: &Font) -> Option<Self> {
        let tables = Tables::read(font.data(), font.index())?;
        let info = tables.get(INFO)?;
        let (head, ranges) = info.split_at_checked(33)?;
        if head[0] != INFO_VERSION || ranges.len() % 8 != 0 {
            return None;
        }
        let face = FontRef::from_index(font.data(), font.index()).ok()?;
        Some(Self {
            source: head[1..].try_into().ok()?,
            letters: letters_of(&face).into_keys().collect(),
            left_out: ranges
                .chunks_exact(8)
                .map(|r| (be32(&r[..4]), be32(&r[4..])))
                .collect(),
        })
    }

    /// Whether the letter was in the font it was cut from, and isn't here.
    #[must_use]
    pub fn lacks(&self, c: char) -> bool {
        in_ranges(&self.left_out, c)
    }

    /// Whether it does for a report that uses `letters`: none of them was
    /// left out, and it doesn't hold far more than they need.
    #[must_use]
    pub fn suits(&self, letters: &BTreeSet<char>) -> bool {
        !letters.iter().any(|c| self.lacks(*c))
            && self.letters.len() <= 2 * with_company(letters).len()
    }
}

/// Whether `c` is in one of `ranges`.
#[must_use]
pub fn in_ranges(ranges: &[(u32, u32)], c: char) -> bool {
    let c = u32::from(c);
    ranges.iter().any(|(from, to)| (*from..=*to).contains(&c))
}

/// The letters of a font and their glyphs.
fn letters_of(face: &FontRef<'_>) -> BTreeMap<char, GlyphId> {
    face.charmap()
        .mappings()
        .filter_map(|(c, g)| Some((char::from_u32(c)?, g)))
        .filter(|(_, g)| *g != GlyphId::NOTDEF)
        .collect()
}

/// `letters` with those that come along: [`ALWAYS`], the parts that an
/// accented or a two-part letter is made of, and the digits of its script.
fn with_company(letters: &BTreeSet<char>) -> BTreeSet<char> {
    use unicode_normalization::UnicodeNormalization;
    let mut all: BTreeSet<char> = (' '..='~').chain(ALWAYS.chars()).collect();
    for &c in letters {
        all.insert(c);
        all.extend(std::iter::once(c).nfd());
        match c {
            '\u{980}'..='\u{9ff}' => all.extend('০'..='৯'),
            '\u{600}'..='\u{6ff}' => all.extend(('٠'..='٩').chain('۰'..='۹')),
            '\u{900}'..='\u{97f}' => all.extend('०'..='९'),
            _ => {}
        }
    }
    all
}

/// Whether `letters` has all the parts of `c`. Written one after the other,
/// they are drawn as `c` where the font has it (য and a dot as য়).
fn is_made_of(c: char, letters: &BTreeSet<char>) -> bool {
    use unicode_normalization::UnicodeNormalization;
    !c.is_ascii() && std::iter::once(c).nfd().all(|part| letters.contains(&part))
}

/// The face `index` of a font file as a file of its own, with nothing left
/// out. `None` when it is malformed.
#[must_use]
pub fn whole(data: &[u8], index: u32) -> Option<Vec<u8>> {
    let tables = Tables::read(data, index)?;
    Some(sfnt::build(tables.flavor, &tables.list))
}

/// Whether [`cut`] can cut the font, as far as its list of tables tells.
#[must_use]
pub fn can_cut(font: &Font) -> bool {
    Tables::read(font.data(), font.index()).is_some_and(|t| may_cut(&t))
}

fn may_cut(tables: &Tables<'_>) -> bool {
    Embedding::of_os2(tables.get(*b"OS/2")) == Embedding::Free
        && !NOT_CUT.iter().any(|t| tables.get(**t).is_some())
        && tables.get(INFO).is_none()
}

/// The face `index` of a font file with only the glyphs that `letters` (and
/// [the ones that come along](with_company)) can lead to. `None` when it
/// can't be cut safely.
#[must_use]
pub fn cut(data: &[u8], index: u32, letters: &BTreeSet<char>) -> Option<Vec<u8>> {
    let tables = Tables::read(data, index)?;
    if !may_cut(&tables) {
        return None;
    }
    let face = FontRef::from_index(data, index).ok()?;
    if face.charmap().is_symbol() {
        return None;
    }
    let all = letters_of(&face);
    let wanted = with_company(letters);
    let (kept, left): (BTreeMap<_, _>, BTreeMap<_, _>) = all
        .into_iter()
        .partition(|(c, _)| wanted.contains(c) || is_made_of(*c, &wanted));
    let gsub = tables.get(*b"GSUB");
    if gsub.is_none() && kept.keys().any(|c| joins(*c)) {
        return None; // joined through special letters of an older kind
    }

    let mut glyphs: IntSet<GlyphId> = kept.values().copied().collect();
    glyphs.insert(GlyphId::NOTDEF);
    let gsub = match gsub {
        Some(table) => Some(reach(&face, table, &mut glyphs)?),
        None => None,
    };
    let (drawings, places) = if tables.get(*b"glyf").is_some() {
        add_parts(&face, &mut glyphs)?;
        let (glyf, loca) = empty_glyf(&tables, &glyphs)?;
        ((*b"glyf", glyf), Some(loca))
    } else {
        let cff = empty_cff(tables.get(*b"CFF ")?, &glyphs)?;
        ((*b"CFF ", cff), None)
    };
    let cmap = write_cmap(&kept);
    let info = write_info(id_of(&tables), left.keys().copied());
    // No names of glyphs: version 3 of the table is its first 32 bytes.
    let post = tables.get(*b"post").and_then(|p| p.get(..32)).map(|p| {
        let mut post = p.to_vec();
        post[..4].copy_from_slice(&[0, 3, 0, 0]);
        post
    });
    let hmtx = empty_widths(&tables, &glyphs)?;
    let gvar = match tables.get(*b"gvar") {
        Some(table) => Some(empty_gvar(table, &glyphs)?),
        None => None,
    };

    let mut out: Vec<(Tag, &[u8])> = vec![
        (drawings.0, &drawings.1),
        (*b"cmap", &cmap),
        (*b"hmtx", &hmtx),
        (INFO, &info),
    ];
    out.extend(places.as_deref().map(|l| (*b"loca", l)));
    out.extend(gsub.as_deref().map(|g| (*b"GSUB", g)));
    out.extend(gvar.as_deref().map(|g| (*b"gvar", g)));
    out.extend(post.as_deref().map(|p| (*b"post", p)));
    for (tag, table) in &tables.list {
        let unused = tag == b"kern" && spaces_by_gpos(&face);
        if !unused && !DROPPED.contains(&tag) && !out.iter().any(|(t, _)| t == tag) {
            out.push((*tag, table));
        }
    }
    let file = sfnt::build(tables.flavor, &out);
    same_look(&face, &FontRef::new(&file).ok()?, &kept, &glyphs).then_some(file)
}

/// Whether the font's newer rules set the space between letters, so that
/// its older list for it (`kern`) is never read.
fn spaces_by_gpos(face: &FontRef<'_>) -> bool {
    let features = face.gpos().and_then(|g| g.feature_list());
    features.is_ok_and(|f| {
        let mut records = f.feature_records().iter();
        records.any(|r| r.feature_tag().to_be_bytes() == *b"kern")
    })
}

/// Letters that are joined to their neighbours, or change beside them.
fn joins(c: char) -> bool {
    matches!(u32::from(c), 0x0590..=0x109f | 0x1780..=0x18af | 0x1a00..=0x1cff | 0xa800..=0xabff)
}

/// A feature that DocuGrid's pages never ask for: other shapes of letters
/// picked by hand, small capitals, old figures and so on. Glyphs only they
/// lead to are left out. **A feature that the pages begin to use has to go
/// from this list**; copies cut before then just don't have it.
fn never_asked(tag: Tag) -> bool {
    matches!(
        &tag,
        b"aalt"
            | b"salt"
            | b"swsh"
            | b"cswh"
            | b"hist"
            | b"hlig"
            | b"dlig"
            | b"titl"
            | b"ornm"
            | b"smcp"
            | b"c2sc"
            | b"pcap"
            | b"c2pc"
            | b"unic"
            | b"cpsp"
            | b"zero"
            | b"onum"
            | b"frac"
            | b"afrc"
            | b"numr"
            | b"dnom"
            | b"sups"
            | b"subs"
            | b"sinf"
            | b"ordn"
            | b"nalt"
            | b"ruby"
            | b"trad"
            | b"smpl"
            | b"expt"
            | b"hojo"
            | b"nlck"
            | b"jp78"
            | b"jp83"
            | b"jp90"
            | b"jp04"
            | b"fwid"
            | b"hwid"
            | b"twid"
            | b"qwid"
            | b"vert"
            | b"vrt2"
    ) || (matches!(&tag[..2], b"ss" | b"cv") && tag[2..].iter().all(u8::is_ascii_digit))
}

/// Adds the glyphs that the font's rules can turn `glyphs` into. Answers
/// with the rules, the features of [`never_asked`] renamed so that nothing
/// can ask for them and get an emptied glyph.
fn reach(face: &FontRef<'_>, table: &[u8], glyphs: &mut IntSet<GlyphId>) -> Option<Vec<u8>> {
    let gsub = face.gsub().ok()?;
    let mut required = BTreeSet::new();
    let scripts = gsub.script_list().ok()?;
    for script in scripts.script_records() {
        let script = script.script(scripts.offset_data()).ok()?;
        if let Some(lang) = script.default_lang_sys() {
            required.insert(lang.ok()?.required_feature_index());
        }
        for lang in script.lang_sys_records() {
            let lang = lang.lang_sys(script.offset_data()).ok()?;
            required.insert(lang.required_feature_index());
        }
    }
    let mut out = table.to_vec();
    let records = usize::from(be16(table.get(6..8)?)) + 2;
    let mut asked = IntSet::empty();
    for (i, record) in gsub
        .feature_list()
        .ok()?
        .feature_records()
        .iter()
        .enumerate()
    {
        let n = u16::try_from(i).ok()?;
        if required.contains(&n) || !never_asked(record.feature_tag().to_be_bytes()) {
            asked.insert(n);
        } else {
            out.get_mut(records + 6 * i..records + 6 * i + 4)?
                .copy_from_slice(&INFO);
        }
    }
    let lookups = gsub.collect_lookups(&asked).ok()?;
    gsub.closure_glyphs(&lookups, glyphs).ok()?;
    Some(out)
}

/// Adds the glyphs that those of `glyphs` are put together from.
fn add_parts(face: &FontRef<'_>, glyphs: &mut IntSet<GlyphId>) -> Option<()> {
    let (loca, glyf) = (face.loca(None).ok()?, face.glyf().ok()?);
    let mut todo: Vec<GlyphId> = glyphs.iter().collect();
    while let Some(g) = todo.pop() {
        if let Some(Glyph::Composite(c)) = loca.get_glyf(g, &glyf).ok()? {
            for part in c.components() {
                let part = GlyphId::from(part.glyph);
                if glyphs.insert(part) {
                    todo.push(part);
                }
            }
        }
    }
    Some(())
}

/// `glyf` and `loca` with only the drawings of `glyphs`.
fn empty_glyf(tables: &Tables<'_>, glyphs: &IntSet<GlyphId>) -> Option<(Vec<u8>, Vec<u8>)> {
    let (glyf, loca) = (tables.get(*b"glyf")?, tables.get(*b"loca")?);
    let long = be16(tables.get(*b"head")?.get(50..52)?) != 0;
    let places: Vec<usize> = if long {
        loca.chunks_exact(4).map(|b| be32(b) as usize).collect()
    } else {
        loca.chunks_exact(2)
            .map(|b| usize::from(be16(b)) * 2)
            .collect()
    };
    let mut out = Vec::new();
    let mut at = Vec::with_capacity(loca.len());
    let mut place = |len: usize| {
        if long {
            at.extend_from_slice(&u32::try_from(len).ok()?.to_be_bytes());
        } else {
            at.extend_from_slice(&u16::try_from(len / 2).ok()?.to_be_bytes());
        }
        Some(())
    };
    place(0)?;
    for (g, span) in (0u32..).zip(places.windows(2)) {
        if glyphs.contains(GlyphId::new(g)) {
            out.extend_from_slice(glyf.get(span[0]..span[1])?);
            out.resize(out.len().next_multiple_of(4), 0);
        }
        place(out.len())?;
    }
    Some((out, at))
}

/// `gvar`, the changes of a variable font's drawings, with those of `glyphs`
/// only.
fn empty_gvar(gvar: &[u8], glyphs: &IntSet<GlyphId>) -> Option<Vec<u8>> {
    const HEADER: usize = 20;
    let count = usize::from(be16(gvar.get(12..14)?));
    let data = usize::try_from(be32(gvar.get(16..20)?)).ok()?;
    let long = be16(gvar.get(14..16)?) & 1 != 0;
    let size = if long { 4 } else { 2 };
    let places: Vec<usize> = gvar
        .get(HEADER..HEADER + (count + 1) * size)?
        .chunks_exact(size)
        .map(|b| {
            if long {
                be32(b) as usize
            } else {
                usize::from(be16(b)) * 2
            }
        })
        .collect();
    // The shapes that the glyphs share stand before their own data.
    let shared = usize::try_from(be32(gvar.get(8..12)?)).ok()?;
    if shared > data {
        return None;
    }
    let mut out = gvar.get(..data)?.to_vec();
    let place = |out: &mut Vec<u8>, i: usize| {
        let at = out.len() - data;
        let field = HEADER + i * size;
        if long {
            out[field..field + 4].copy_from_slice(&u32::try_from(at).ok()?.to_be_bytes());
        } else {
            out[field..field + 2].copy_from_slice(&u16::try_from(at / 2).ok()?.to_be_bytes());
        }
        Some(())
    };
    place(&mut out, 0)?;
    for (i, (g, span)) in (0u32..).zip(places.windows(2)).enumerate() {
        if glyphs.contains(GlyphId::new(g)) {
            out.extend_from_slice(gvar.get(data + span[0]..data + span[1])?);
            out.resize(data + (out.len() - data).next_multiple_of(2), 0);
        }
        place(&mut out, i + 1)?;
    }
    Some(out)
}

/// The size of the CFF list (`INDEX`) at `at`, and how many it holds.
fn cff_list(cff: &[u8], at: usize) -> Option<(usize, usize)> {
    let count = usize::from(be16(cff.get(at..at + 2)?));
    if count == 0 {
        return Some((2, 0));
    }
    let size = usize::from(*cff.get(at + 2)?);
    let end = cff_offset(cff, at, size, count)?;
    Some((2 + 1 + (count + 1) * size + end, count))
}

/// Entry `i` of a CFF list's offsets, from the start of its data.
fn cff_offset(cff: &[u8], at: usize, size: usize, i: usize) -> Option<usize> {
    if !(1..=4).contains(&size) {
        return None;
    }
    let from = at + 3 + i * size;
    let bytes = cff.get(from..from + size)?;
    let n = bytes.iter().fold(0usize, |n, b| n << 8 | usize::from(*b));
    n.checked_sub(1)
}

/// Where the glyphs' drawings are, from a CFF font's top dictionary.
fn cff_drawings(dict: &[u8]) -> Option<usize> {
    let mut last = None;
    let mut at = 0;
    while let Some(&b) = dict.get(at) {
        at += 1;
        match b {
            17 => return last,
            12 => at += 1,
            0..=21 => last = None,
            28 => {
                last = Some(usize::from(be16(dict.get(at..at + 2)?)));
                at += 2;
            }
            29 => {
                last = usize::try_from(be32(dict.get(at..at + 4)?)).ok();
                at += 4;
            }
            30 => {
                while dict.get(at)? & 0x0f != 0x0f {
                    at += 1;
                }
                at += 1;
            }
            32..=246 => last = usize::from(b).checked_sub(139),
            247..=250 => {
                let low = usize::from(*dict.get(at)?);
                last = Some((usize::from(b) - 247) * 256 + low + 108);
                at += 1;
            }
            251..=254 => at += 1, // below zero: no place
            _ => return None,
        }
    }
    None
}

/// A `CFF ` table with only the drawings of `glyphs`. Nothing else moves:
/// the shorter list of drawings stands where the old one did, followed by
/// zeros, which pack to nothing.
fn empty_cff(cff: &[u8], glyphs: &IntSet<GlyphId>) -> Option<Vec<u8>> {
    /// A drawing of nothing (`endchar`).
    const EMPTY: &[u8] = &[14];
    let names = usize::from(*cff.get(2)?);
    let tops = names + cff_list(cff, names)?.0;
    let (len, 1) = cff_list(cff, tops)? else {
        return None;
    };
    let size = usize::from(*cff.get(tops + 2)?);
    let drawings = cff_drawings(cff.get(tops + 3 + 2 * size..tops + len)?)?;
    let (len, count) = cff_list(cff, drawings)?;
    let size = usize::from(*cff.get(drawings + 2)?);
    let data = drawings + 3 + (count + 1) * size;

    let mut list = cff.get(drawings..drawings + 3)?.to_vec();
    let mut body = Vec::new();
    let mut offset = |at: usize| {
        let bytes = (at + 1).to_be_bytes();
        list.extend_from_slice(&bytes[bytes.len() - size..]);
    };
    offset(0);
    for (g, i) in (0u32..).zip(0..count) {
        let from = data + cff_offset(cff, drawings, size, i)?;
        let to = data + cff_offset(cff, drawings, size, i + 1)?;
        let drawing = cff.get(from..to)?;
        body.extend_from_slice(if glyphs.contains(GlyphId::new(g)) {
            drawing
        } else {
            EMPTY
        });
        offset(body.len());
    }
    list.extend(body);
    if list.len() > len {
        return None;
    }
    list.resize(len, 0);
    let mut out = cff.to_vec();
    out.get_mut(drawings..drawings + len)?
        .copy_from_slice(&list);
    Some(out)
}

/// `hmtx` with the widths of the glyphs left out set to 0.
fn empty_widths(tables: &Tables<'_>, glyphs: &IntSet<GlyphId>) -> Option<Vec<u8>> {
    let mut hmtx = tables.get(*b"hmtx")?.to_vec();
    let wide = usize::from(be16(tables.get(*b"hhea")?.get(34..36)?));
    let (pairs, bearings) = hmtx.split_at_mut_checked(wide * 4)?;
    for (g, pair) in (0u32..).zip(pairs.chunks_exact_mut(4)) {
        // The last width goes for all glyphs after it too.
        if !glyphs.contains(GlyphId::new(g)) && g as usize + 1 != wide {
            pair.fill(0);
        }
    }
    for (g, bearing) in (u32::try_from(wide).ok()?..).zip(bearings.chunks_exact_mut(2)) {
        if !glyphs.contains(GlyphId::new(g)) {
            bearing.fill(0);
        }
    }
    Some(hmtx)
}

/// Runs of numbers that follow each other.
fn runs(numbers: impl Iterator<Item = u32>) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = Vec::new();
    for n in numbers {
        match out.last_mut() {
            Some((_, to)) if *to + 1 == n => *to = n,
            _ => out.push((n, n)),
        }
    }
    out
}

/// A list of letters (`cmap`, format 12).
fn write_cmap(letters: &BTreeMap<char, GlyphId>) -> Vec<u8> {
    let mut groups: Vec<[u32; 3]> = Vec::new();
    for (c, g) in letters {
        let (c, g) = (u32::from(*c), g.to_u32());
        match groups.last_mut() {
            Some([from, to, first]) if *to + 1 == c && *first + (c - *from) == g => *to = c,
            _ => groups.push([c, c, g]),
        }
    }
    let count = u32::try_from(groups.len()).unwrap_or(0);
    let mut out = Vec::new();
    // One list, for Windows (3), of all of Unicode (10), 12 bytes in.
    for n in [0u16, 1, 3, 10, 0, 12, 12, 0] {
        out.extend_from_slice(&n.to_be_bytes());
    }
    for n in [16 + 12 * count, 0, count]
        .into_iter()
        .chain(groups.concat())
    {
        out.extend_from_slice(&n.to_be_bytes());
    }
    out
}

fn write_info(source: FaceId, left_out: impl Iterator<Item = char>) -> Vec<u8> {
    let mut out = vec![INFO_VERSION];
    out.extend_from_slice(&source);
    for (from, to) in runs(left_out.map(u32::from)) {
        out.extend_from_slice(&from.to_be_bytes());
        out.extend_from_slice(&to.to_be_bytes());
    }
    out
}

/// A drawing, as the steps that make it.
#[derive(Default, PartialEq)]
struct Steps(Vec<(u8, [f32; 6])>);

impl OutlinePen for Steps {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push((0, [x, y, 0.0, 0.0, 0.0, 0.0]));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push((1, [x, y, 0.0, 0.0, 0.0, 0.0]));
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.0.push((2, [a, b, x, y, 0.0, 0.0]));
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.0.push((3, [a, b, c, d, x, y]));
    }
    fn close(&mut self) {
        self.0.push((4, [0.0; 6]));
    }
}

/// Whether `copy` has the letters `kept` and draws `glyphs` as `font` does,
/// with the same widths, and at the [ends](ends_of) of a variable font too.
fn same_look(
    font: &FontRef<'_>,
    copy: &FontRef<'_>,
    kept: &BTreeMap<char, GlyphId>,
    glyphs: &IntSet<GlyphId>,
) -> bool {
    let draw = |face: &FontRef<'_>, place: LocationRef<'_>, g: GlyphId| {
        let mut steps = Steps::default();
        if let Some(glyph) = face.outline_glyphs().get(g) {
            let plain = DrawSettings::unhinted(Size::unscaled(), place);
            glyph.draw(plain, &mut steps).ok()?;
        }
        let widths = face.glyph_metrics(Size::unscaled(), place);
        Some((steps, widths.advance_width(g)))
    };
    letters_of(copy) == *kept
        && ends_of(font).iter().all(|end| {
            glyphs.iter().all(|g| {
                let drawn = draw(font, end.into(), g);
                // One that the whole font can't draw either is no reason to stop.
                drawn.is_none() || drawn == draw(copy, end.into(), g)
            })
        })
}

/// A font as it is, and for a variable one each of its axes (weight, width
/// ...) at its two ends.
fn ends_of(font: &FontRef<'_>) -> Vec<Location> {
    let axes = font.axes();
    let ends = axes
        .iter()
        .flat_map(|a| [(a.tag(), a.min_value()), (a.tag(), a.max_value())]);
    std::iter::once(Location::default())
        .chain(ends.map(|end| axes.location([end])))
        .collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// A font made variable: one axis, weight 300 to 900, which moves every
    /// second point of each drawing.
    fn variable() -> Vec<u8> {
        let font = typst_assets::fonts()
            .find(|f| crate::pcfonts::families_in(f) == ["DejaVu Sans Mono"])
            .unwrap();
        let face = FontRef::new(font).unwrap();
        let be = |list: &[u16]| -> Vec<u8> { list.iter().flat_map(|n| n.to_be_bytes()).collect() };
        // Version, where the axes are, two axes' worth of sizes; the axis.
        let mut fvar = be(&[1, 0, 16, 2, 1, 20, 0, 8]);
        fvar.extend(b"wght");
        fvar.extend(be(&[300, 0, 300, 0, 900, 0, 0, 256]));

        let (loca, glyf) = (face.loca(None).unwrap(), face.glyf().unwrap());
        let count = face.maxp().unwrap().num_glyphs();
        let (mut places, mut data) = (vec![0u32], Vec::new());
        for g in 0..count {
            let points = match loca.get_glyf(GlyphId::from(g), &glyf).unwrap() {
                None => 0,
                Some(Glyph::Simple(s)) => s.num_points(),
                Some(Glyph::Composite(c)) => c.components().count(),
            };
            if points > 0 {
                let mut deltas = vec![0]; // for all points
                let points: Vec<usize> = (0..points + 4).collect();
                for run in points.chunks(64) {
                    deltas.push(0x40 | u8::try_from(run.len() - 1).unwrap());
                    deltas.extend(run.iter().flat_map(|i| [0, 60 * u8::from(i % 2 == 1)]));
                }
                for run in points.chunks(64) {
                    deltas.push(0x80 | u8::try_from(run.len() - 1).unwrap());
                }
                let len = u16::try_from(deltas.len()).unwrap();
                data.extend(be(&[1, 8, len, 0x2000]));
                data.extend(deltas);
                data.resize(data.len().next_multiple_of(4), 0);
            }
            places.push(u32::try_from(data.len()).unwrap());
        }
        let start = 20 + 4 * u16::try_from(places.len()).unwrap();
        let mut gvar = be(&[1, 0, 1, 1, 0, start, count, 1, 0, start + 2]);
        gvar.extend(places.iter().flat_map(|p| p.to_be_bytes()));
        gvar.extend(be(&[0x4000])); // the far end of the axis
        gvar.extend(data);

        let mut tables = Tables::read(font, 0).unwrap();
        tables
            .list
            .extend([(*b"fvar", fvar.as_slice()), (*b"gvar", gvar.as_slice())]);
        sfnt::build(tables.flavor, &tables.list)
    }

    #[test]
    fn a_variable_font_keeps_all_its_weights() {
        let font = variable();
        let copy = cut(&font, 0, &"Café".chars().collect()).unwrap();
        let size = |file| Tables::read(file, 0).unwrap().get(*b"gvar").unwrap().len();
        assert!(size(&copy) * 2 < size(&font), "{}", size(&copy));
        assert!(Font::new(typst::foundations::Bytes::new(copy.clone()), 0).is_some());

        let steps = |file: &[u8], c: char, weight: f32| {
            let face = FontRef::new(file).unwrap();
            let place = face.axes().location([("wght", weight)]);
            let mut steps = Steps::default();
            let g = face.charmap().map(c)?;
            let settings = DrawSettings::unhinted(Size::unscaled(), &place);
            face.outline_glyphs()
                .get(g)?
                .draw(settings, &mut steps)
                .unwrap();
            Some(steps.0)
        };
        for c in ['C', 'é', 'z', '5'] {
            let bold = steps(&copy, c, 700.0);
            assert!(bold.is_some() && bold == steps(&font, c, 700.0), "{c}");
            assert!(
                bold != steps(&copy, c, 300.0),
                "{c} changes with the weight"
            );
        }
        assert!(steps(&copy, 'ő', 700.0).is_none());
    }
}
