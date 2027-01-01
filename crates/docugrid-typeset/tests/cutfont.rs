//! Fonts cut down to the letters a report uses (Phase 17): the pages must
//! come out the same as with the whole font, whatever is written with the
//! letters kept, and a letter that was left out is never lost.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::time::Duration;

use docugrid_ast::Document;
use docugrid_charts::ChartSet;
use docugrid_media::AssetStore;
use docugrid_typeset::cutfont::{self, CutInfo, face_id};
use docugrid_typeset::pcfonts::{self, DocFonts, Font};
use docugrid_typeset::{ExportPreset, Input, NoData, Theme, render_preview, used_fonts, woff2};
use serde_json::json;

const LIMIT: Duration = Duration::from_secs(600);

fn font(data: &[u8]) -> Font {
    pcfonts::kept_faces(data).remove(0)
}

/// A bundled font under another name, as if it were one of the PC's (the
/// bundled ones are never cut).
fn as_pc_font(file: &str) -> Font {
    let path = format!("{}/fonts/{file}", env!("CARGO_MANIFEST_DIR"));
    pcfonts::renamed(&font(&std::fs::read(path).unwrap()), "Test Font").unwrap()
}

fn asset(family: &str) -> Font {
    typst_assets::fonts()
        .map(font)
        .find(|f| f.info().family == family)
        .unwrap()
}

fn letters(text: &str) -> BTreeSet<char> {
    text.chars().collect()
}

/// `font` cut to the letters of `text`, packed and unpacked.
fn cut(font: &Font, text: &str) -> Font {
    let cut = cutfont::cut(font.data(), font.index(), &letters(text)).expect("can be cut");
    let packed = woff2::pack(&cut).unwrap();
    println!(
        "{}: {} bytes, packed whole {}, cut {}",
        font.info().family,
        font.data().len(),
        woff2::pack(font.data()).unwrap().len(),
        packed.len()
    );
    assert!(packed.len() * 2 < font.data().len());
    self::font(&packed)
}

/// The pages with `text` in `font`, and the notes.
fn pages(text: &str, fonts: Vec<Font>) -> (Vec<String>, Vec<String>) {
    let family = fonts[0].info().family.clone();
    let (doc, theme) = report(text, &family);
    let mut all = DocFonts::default();
    all.add_faces(&family, fonts);
    let (charts, assets) = (ChartSet::default(), AssetStore::new());
    let out = render_preview(input(&doc, &theme, &charts, &assets, &all), LIMIT, 50).unwrap();
    (
        out.pages.iter().map(|p| drawings(p)).collect(),
        out.warnings,
    )
}

/// A page with each letter's drawing in its place: the names the page gives
/// the drawings depend on the font file.
fn drawings(page: &str) -> String {
    let mut out = page.to_owned();
    for symbol in page.split("<symbol id=\"").skip(1) {
        let (id, drawing) = symbol.split_once('"').unwrap();
        let drawing = drawing.split("</symbol>").next().unwrap();
        out = out.replace(&format!("\"#{id}\""), drawing);
    }
    // The list of drawings itself is in no fixed order.
    out.split("<defs").next().unwrap().to_owned()
}

fn report(text: &str, family: &str) -> (Document, Theme) {
    let v = json!({"schema_version": 1, "title": "Fonts", "comments": [], "sections": [
        {"id": "s1", "master_page": "report-body", "title": "Body", "blocks": [
            {"id": "p1", "content": {"type": "paragraph", "inlines": [
                {"type": "text", "text": text}
            ]}}
        ]}
    ]});
    let doc = Document::from_json(&serde_json::to_vec(&v).unwrap()).unwrap();
    let mut theme = Theme::default();
    theme.typography.font = Some(family.to_owned());
    (doc, theme)
}

fn input<'a>(
    document: &'a Document,
    theme: &'a Theme,
    charts: &'a ChartSet,
    assets: &'a AssetStore,
    fonts: &'a DocFonts,
) -> Input<'a> {
    Input {
        document,
        theme,
        data: &NoData,
        charts,
        assets,
        preset: ExportPreset::Print,
        fonts,
    }
}

/// The pages are the same, drawing for drawing, with the whole font and
/// with a copy cut to the letters of `kept`.
fn same_pages(font: &Font, kept: &str, written: &str) {
    let copy = cut(font, kept);
    let (whole, none) = pages(written, vec![font.clone()]);
    let (small, notes) = pages(written, vec![copy]);
    assert!(none.is_empty() && notes.is_empty(), "{none:?} {notes:?}");
    assert!(whole[0].len() > 1000, "{}", whole[0]);
    if whole != small {
        std::fs::write(std::env::temp_dir().join("whole.svg"), &whole[0]).unwrap();
        std::fs::write(std::env::temp_dir().join("small.svg"), &small[0]).unwrap();
        panic!("the pages differ");
    }
}

#[test]
fn bangla_conjuncts_never_written_before_still_join() {
    let kept = "ব্যাংক আমানত ঋণ বেড়েছে কোটি টাকা শতাংশ সুদের হার ক্ষ জ্ঞ গৌরব র্য ৌ ো";
    // Every pair of the consonants kept, joined, with each vowel sign.
    let consonants: Vec<char> = "বযকমনতণড়ছটশদহরষজঞগ"
        .chars()
        .filter(|c| kept.contains(*c))
        .collect();
    let signs = ["", "ি", "ে", "ো", "ৌ", "ু", "া"];
    let mut written = String::from("১২৩,৪৫৬.৭৮ ");
    for (i, a) in consonants.iter().enumerate() {
        for (j, b) in consonants.iter().enumerate() {
            written.push_str(&format!("{a}\u{9cd}{b}{} ", signs[(i + j) % signs.len()]));
        }
    }
    for file in ["NotoSansBengali-Regular.ttf", "NotoSansBengali-Bold.ttf"] {
        let font = as_pc_font(file);
        let missing: Vec<char> = written
            .chars()
            .filter(|c| {
                !kept.contains(*c) && *c != '\u{9cd}' && !c.is_ascii() && !('০'..='৯').contains(c)
            })
            .collect();
        same_pages(
            &font,
            &format!("{kept}{}", String::from_iter(missing)),
            &written,
        );
    }
}

#[test]
fn arabic_letters_join_in_every_place() {
    let kept = "بسم الله الرحمن الرحيم لا إله";
    let base: Vec<char> = "بسملهرحنياإ"
        .chars()
        .filter(|c| kept.contains(*c))
        .collect();
    let mut written = String::from("٠١٢٣ ");
    for a in &base {
        for b in &base {
            written.push_str(&format!("{a}{b}{a} "));
        }
    }
    same_pages(&as_pc_font("NotoNaskhArabic-Regular.ttf"), kept, &written);
}

#[test]
fn latin_text_is_the_same_in_both_kinds_of_font() {
    let kept = "Café naïve €";
    let written = "Office affine fjord, \"quoted\" AVATAR To 1,234.56 (78%) 12/31 Café naïve €5 é";
    same_pages(&asset("Libertinus Serif"), kept, written); // CFF
    same_pages(&asset("DejaVu Sans Mono"), kept, written); // TrueType
}

#[test]
fn a_letter_left_out_is_set_in_noto_and_said() {
    let font = asset("Libertinus Serif");
    let copy = cut(&font, "Café");
    let info = CutInfo::of(&copy).unwrap();
    assert_eq!(Some(info.source), face_id(&font));
    assert!(info.letters.contains(&'é') && info.letters.contains(&'z'));
    assert!(info.lacks('ő') && !info.lacks('é'));
    assert!(!info.lacks('ক'), "the whole font hasn't it either");
    assert!(info.suits(&letters("café")) && !info.suits(&letters("Erdős")));

    let text = "Café Erdős ক";
    let (with_noto, notes) = pages(text, vec![copy.clone()]);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(
        notes[0].contains("\"Libertinus Serif\"") && notes[0].contains("for: ő."),
        "{notes:?}"
    );
    let family = "Libertinus Serif";
    assert!(drawn(text, vec![copy.clone()], "Noto Sans").contains('ő'));
    assert!(drawn(text, vec![copy.clone()], family).contains('é'));

    // With another version of the font on the PC, that one helps out.
    let own = pcfonts::as_own(&font).unwrap();
    let both = vec![copy, own];
    let (with_own, notes) = pages(text, both.clone());
    assert!(notes.is_empty(), "{notes:?}");
    assert!(with_own != with_noto);
    let helped = drawn(text, both.clone(), &pcfonts::own_name(family));
    assert_eq!(helped, "ő", "only what the copy lacks");
    assert_eq!(drawn(text, both, "Noto Sans"), "");
}

#[test]
fn a_letter_and_its_dot_become_one() {
    let font = as_pc_font("NotoSansBengali-Regular.ttf");
    let text = "দ্বিতী\u{9af}\u{9bc} বে\u{9a1}\u{9bc}েছে \u{9a2}\u{9bc}";
    same_pages(&font, text, text);
    let copy = cut(&font, text);
    let has = CutInfo::of(&copy).unwrap().letters;
    assert!(has.contains(&'\u{9df}') && has.contains(&'\u{9dc}'));
}

/// The letters of `text` that the font `name` draws.
fn drawn(text: &str, fonts: Vec<Font>, name: &str) -> String {
    let family = fonts[0].info().family.clone();
    let (doc, theme) = report(text, &family);
    let mut all = DocFonts::default();
    all.add_faces(&family, fonts);
    let (charts, assets) = (ChartSet::default(), AssetStore::new());
    let used = used_fonts(input(&doc, &theme, &charts, &assets, &all), LIMIT).unwrap();
    let by = used.iter().filter(|(f, _)| f.info().family == name);
    by.flat_map(|(_, l)| l).collect()
}

#[test]
fn what_cannot_be_cut_says_no() {
    let has = letters("abc");
    // One that says it has drawings of the variable PostScript kind (its table
    // of maths passed off as that).
    let mut file = asset("New Computer Modern Math").data().to_vec();
    assert!(cutfont::cut(&file, 0, &has).is_some());
    let at = file.windows(4).position(|w| w == b"MATH").unwrap();
    file[at..at + 4].copy_from_slice(b"CFF2");
    assert!(!cutfont::can_cut(&font(&file)));
    assert!(cutfont::cut(&file, 0, &has).is_none());
    // A cut copy is never cut again.
    let copy = cut(&asset("Libertinus Serif"), "abc");
    assert!(cutfont::cut(copy.data(), 0, &has).is_none());
    // A licence that allows a PDF only, or no cutting down at all.
    let mut file = asset("DejaVu Sans Mono").data().to_vec();
    let n = usize::from(u16::from_be_bytes([file[4], file[5]]));
    let record = (0..n)
        .map(|i| 12 + 16 * i)
        .find(|r| &file[*r..*r + 4] == b"OS/2")
        .unwrap();
    let at = u32::from_be_bytes(file[record + 8..record + 12].try_into().unwrap()) as usize;
    for (fs_type, allowed) in [
        (0u16, true),
        (8, true),
        (4, false),
        (2, false),
        (0x100, false),
    ] {
        file[at + 8..at + 10].copy_from_slice(&fs_type.to_be_bytes());
        assert_eq!(
            cutfont::cut(&file, 0, &has).is_some(),
            allowed,
            "{fs_type:#x}"
        );
    }
    assert!(cutfont::cut(b"junk", 0, &has).is_none());
}
