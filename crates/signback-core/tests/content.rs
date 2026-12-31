//! Phase 16: scans of PDFs that DocuGrid did not make, lined up by what is
//! printed on the page.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation
)]

#[path = "support/foreign.rs"]
mod foreign;
#[path = "support/synth.rs"]
mod synth;

use foreign::*;
use signback_core::raster::Rgb;
use signback_core::{Check, Exported, FindingKind, LineUp, LinedUpBy, SignbackError, SignedPage};
use synth::{BLACK, BLUE, FLATBED, line, shoot, signature, text_line};

fn look(pdf: &[u8], scan: &[u8], page: Option<usize>) -> Result<Check, SignbackError> {
    let r = signback_core::check(pdf, scan, page);
    match &r {
        Ok(c) => eprintln!(
            "page {} turn {} match {:.3} ink {:?} findings {:?}\n  {:?}",
            c.page + 1,
            c.quarter_turns,
            c.match_score,
            c.ink,
            c.findings,
            c.notes
        ),
        Err(e) => eprintln!("refused: {e}"),
    }
    r
}

/// The ink's box is where the signature was put, to within `off` mm.
fn at(c: &Check, x: f64, y: f64, off: f64) {
    let ink = c.ink.as_ref().expect("ink found");
    // `signature` starts at x and is about 14 mm high and 50 wide; the box has 1.5 mm to spare.
    let (dx, dy) = (ink.x_mm + 1.75 - x, ink.y_mm + ink.h_mm / 2.0 - (y + 7.0));
    assert!(
        dx.abs() < off && dy.abs() < off,
        "off by {dx:.1}, {dy:.1}: {ink:?}"
    );
    assert!((ink.w_mm - 53.5).abs() < 2.0 && ink.h_mm < 18.0, "{ink:?}");
}

fn refused(pdf: &[u8], scan: &[u8], page: Option<usize>) -> String {
    let e = look(pdf, scan, page).expect_err("must be refused");
    assert!(
        matches!(e, SignbackError::NoMatch(_) | SignbackError::Alike(_)),
        "{e:?}"
    );
    e.to_string()
}

fn signed_letter() -> Rgb {
    let mut p = paper(LETTER, 0);
    signature(&mut p, 45.0, 176.0, BLUE, 0.5);
    p
}

#[test]
fn a_flat_scan_is_lined_up_by_its_print() {
    let c = look(LETTER, &shoot(&signed_letter(), &FLATBED), None).unwrap();
    assert_eq!((c.page, c.quarter_turns, c.marks_found), (0, 0, 0));
    assert_eq!(c.lined_up_by, LinedUpBy::Content);
    assert!(c.match_score > 0.9 && c.findings.is_empty());
    assert_eq!(c.notes.len(), 1, "{:?}", c.notes);
    assert!(c.notes[0].contains("no corner marks") && c.notes[0].contains("weaker"));
    at(&c, 45.0, 176.0, 1.0);
}

#[test]
fn photos_from_an_angle_and_turned() {
    let p = signed_letter();
    for (quarter, degrees, tilt, fill) in [(0, 3.0, 0.05, 0.98), (1, -4.0, 0.08, 0.9)] {
        let c = look(LETTER, &photo(&p, quarter, degrees, tilt, fill), None).unwrap();
        assert_eq!((c.page, usize::from(c.quarter_turns)), (0, quarter));
        assert!(!c.has_tamper_findings(), "{:?}", c.findings);
        at(&c, 45.0, 176.0, 1.5);
    }
}

#[test]
fn photos_small_and_upside_down() {
    let p = signed_letter();
    for (quarter, degrees, tilt, fill) in [(2, 8.0, 0.1, 0.75), (3, 14.0, 0.0, 0.95)] {
        let c = look(LETTER, &photo(&p, quarter, degrees, tilt, fill), None).unwrap();
        assert_eq!((c.page, usize::from(c.quarter_turns)), (0, quarter));
        at(&c, 45.0, 176.0, 1.5);
        let coarse = c.notes.iter().any(|n| n.contains("dots per inch"));
        assert_eq!(coarse, fill < 0.8, "{:?}", c.notes);
    }
}

#[test]
fn another_programs_fonts_still_match() {
    let c = look(FORMS, FORM_BY_POPPLER, None).unwrap();
    assert_eq!((c.page, c.quarter_turns), (0, 0));
    assert!(c.match_score > 0.95 && c.ink.is_none(), "{:?}", c.ink);
    // The typewriter font is shaped differently enough for a small warning,
    // so the check says where those can come from.
    assert!(
        c.findings.iter().all(|f| f.area_mm2 < 2.0),
        "{:?}",
        c.findings
    );
    assert!(
        c.notes
            .iter()
            .any(|n| n.contains("leaves out some of its fonts")),
        "{:?}",
        c.notes
    );
}

#[test]
fn the_same_form_filled_in_differently_is_told_apart() {
    let mut p = paper(FORMS, 1);
    signature(&mut p, 125.0, 246.0, BLACK, 0.5);
    let c = look(FORMS, &shoot(&p, &FLATBED), None).unwrap();
    assert_eq!(c.page, 1);
    assert!(!c.has_tamper_findings(), "{:?}", c.findings);
}

#[test]
fn pages_that_look_the_same_are_asked_about() {
    let mut p = paper(FORMS, 3);
    signature(&mut p, 125.0, 246.0, BLUE, 0.5);
    let scan = shoot(&p, &FLATBED);
    let e = refused(FORMS, &scan, None);
    assert!(
        e.contains("pages 3, 4") && e.contains("Say which page"),
        "{e}"
    );
    let c = look(FORMS, &scan, Some(3)).unwrap();
    assert_eq!(c.page, 3);
}

#[test]
fn a_landscape_table_is_lined_up() {
    let mut p = paper(FORMS, 4);
    signature(&mut p, 35.0, 168.0, BLUE, 0.5);
    let c = look(FORMS, &photo(&p, 1, 2.0, 0.05, 1.0), None).unwrap();
    assert_eq!((c.page, c.quarter_turns), (4, 1));
    at(&c, 35.0, 168.0, 1.5);
}

#[test]
fn a_page_with_too_little_print_is_refused() {
    for page in [5, 6] {
        let e = refused(FORMS, &shoot(&paper(FORMS, page), &FLATBED), Some(page));
        assert!(e.contains("too little print"), "{e}");
    }
    // Looked for among all pages, it is not taken for another one.
    refused(FORMS, &shoot(&paper(FORMS, 5), &FLATBED), None);
}

#[test]
fn another_paper_is_refused() {
    let letter = shoot(&signed_letter(), &FLATBED);
    refused(FORMS, &letter, None);
    refused(LETTER, FORM_BY_POPPLER, None);
    // The other page of the same letter, asked for by number.
    refused(LETTER, &letter, Some(1));
}

#[test]
fn half_a_page_is_refused_or_told() {
    let whole = shoot(&signed_letter(), &FLATBED);
    let img = image::load_from_memory(&whole).unwrap();
    let (w, h) = (img.width(), img.height());
    let mut half = std::io::Cursor::new(Vec::new());
    img.crop_imm(0, h * 2 / 5, w, h * 3 / 5)
        .write_to(&mut half, image::ImageFormat::Png)
        .unwrap();
    refused(LETTER, half.get_ref(), None);
}

#[test]
fn changes_to_the_print_are_reported() {
    let mut p = signed_letter();
    let (y, x0, _) = text_line(&p, 62.0);
    line(&mut p, (x0 + 5.0, y), (x0 + 60.0, y), 0.4, BLACK);
    let (y2, x2, _) = text_line(&p, 80.0);
    white_out(&mut p, x2 + 10.0, y2 - 2.5, 20.0, 5.0);
    let c = look(LETTER, &shoot(&p, &FLATBED), None).unwrap();
    for kind in [FindingKind::MarksOverPrint, FindingKind::PrintMissing] {
        assert!(
            c.findings.iter().any(|f| f.kind == kind),
            "{kind:?}: {:?}",
            c.findings
        );
    }
}

#[test]
fn an_export_is_lined_up_by_its_marks_unless_told_otherwise() {
    let mut p = synth::page(0);
    signature(&mut p, 120.0, 240.0, BLUE, 0.5);
    let scan = shoot(&p, &FLATBED);
    let by = |by| signback_core::check_by(synth::opened(), &scan, None, by);
    assert_eq!(by(LineUp::Auto).unwrap().lined_up_by, LinedUpBy::Marks);
    let c = by(LineUp::Content).unwrap();
    assert_eq!((c.lined_up_by, c.page), (LinedUpBy::Content, 0));
    assert!(!c.has_tamper_findings(), "{:?}", c.findings);
    // Its text ends far above the signature.
    assert!(
        c.notes.iter().any(|n| n.contains("far from any print")),
        "{:?}",
        c.notes
    );

    let letter = Exported::open(LETTER).unwrap();
    let e = signback_core::check_by(&letter, &scan, None, LineUp::Marks).expect_err("no marks");
    assert!(e.to_string().contains("has no corner marks"), "{e}");
}

#[test]
fn the_record_says_how_it_was_lined_up() {
    let c = look(LETTER, &shoot(&signed_letter(), &FLATBED), None).unwrap();
    let signed = signback_core::merge(LETTER, &[SignedPage::from_check(&c).unwrap()]).unwrap();
    assert!(signed.starts_with(LETTER));
    let v = signback_core::verify(&signed).unwrap();
    assert!(v.ok(), "{v:?}");
    assert_eq!(v.rounds[0].pages[0].lined_up_by, LinedUpBy::Content);
    let ink = ink_on(LETTER, &signed);
    assert!(
        ink.iter()
            .all(|p| (43.0..98.0).contains(&p.0) && (174.0..192.0).contains(&p.1)),
        "ink elsewhere"
    );
}

/// Where the signed PDF's first page has ink that `pdf` hasn't, mm.
fn ink_on(pdf: &[u8], signed: &[u8]) -> Vec<(f64, f64)> {
    let draw = |b: &[u8]| Exported::open(b).unwrap().render(0, 100.0).unwrap();
    let (before, page) = (draw(pdf), draw(signed));
    let changed: Vec<(f64, f64)> = (0..page.v.len())
        .filter(|&i| page.v[i][0] < before.v[i][0] - 0.3)
        .map(|i| ((i % page.w) as f64 * 0.254, (i / page.w) as f64 * 0.254))
        .collect();
    assert!(changed.len() > 200, "no ink");
    changed
}

#[test]
fn ink_lands_right_on_a_cropped_page() {
    // Other programs trim pages by a crop box: 20 mm off the left and 15 off the top.
    let mut doc = lopdf::Document::load_mem(LETTER).unwrap();
    let pt = |mm: f32| mm * 72.0 / 25.4;
    for id in doc.get_pages().into_values() {
        let crop = [pt(20.0), 0.0, 612.0, 792.0 - pt(15.0)];
        doc.get_object_mut(id)
            .and_then(|o| o.as_dict_mut())
            .unwrap()
            .set("CropBox", crop.map(lopdf::Object::from).to_vec());
    }
    let mut cropped = Vec::new();
    doc.save_to(&mut cropped).unwrap();
    let mut p = paper(&cropped, 0);
    signature(&mut p, 25.0, 161.0, BLUE, 0.5);
    let c = look(&cropped, &shoot(&p, &FLATBED), None).unwrap();
    at(&c, 25.0, 161.0, 1.0);
    let signed = signback_core::merge(&cropped, &[SignedPage::from_check(&c).unwrap()]).unwrap();
    assert!(
        ink_on(&cropped, &signed)
            .iter()
            .all(|p| (23.0..78.0).contains(&p.0) && (159.0..177.0).contains(&p.1)),
        "ink elsewhere"
    );
}
