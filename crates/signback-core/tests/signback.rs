//! End-to-end sign-back tests on synthetic scans (see `support/synth.rs`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation
)]

#[path = "support/synth.rs"]
mod synth;

use signback_core::raster::Rgb;
use signback_core::{Exported, FindingKind, SignbackError, SignedPage};
use synth::*;

#[test]
fn marks_match_the_exporter() {
    assert!((signback_core::MARK_SIZE_MM - docugrid_typeset::marks::MARK_SIZE_MM).abs() < 1e-6);
    assert!((signback_core::MARK_INSET_MM - docugrid_typeset::marks::MARK_INSET_MM).abs() < 1e-6);
}

#[test]
fn clean_signature_is_found_and_nothing_flagged() {
    let mut p = page(0);
    signature(&mut p, 120.0, 240.0, BLUE, 0.5);
    let c = signback_core::check_with(opened(), &shoot(&p, &FLATBED), None).expect("check");
    assert_eq!(c.page, 0);
    assert_eq!(c.quarter_turns, 0);
    assert_eq!(c.marks_found, 4);
    assert!(c.match_score > 0.8, "match {}", c.match_score);
    let ink = c.ink.as_ref().expect("ink found");
    assert!(
        (ink.x_mm - 120.0).abs() < 4.0 && (ink.y_mm - 238.0).abs() < 5.0,
        "{ink:?}"
    );
    assert!(ink.w_mm > 45.0 && ink.w_mm < 60.0, "{ink:?}");
    assert!(!c.has_tamper_findings(), "{:?}", c.findings);
}

#[test]
fn the_right_page_is_picked_and_upside_down_works() {
    let mut p = page(1);
    signature(&mut p, 30.0, 245.0, BLACK, 0.45);
    let c =
        signback_core::check_with(opened(), &shoot(&rotate180(&p), &FLATBED), None).expect("check");
    assert_eq!(c.page, 1);
    assert_eq!(c.quarter_turns, 2);
    assert!(c.ink.is_some());
    assert!(!c.has_tamper_findings(), "{:?}", c.findings);
}

#[test]
fn a_phone_photo_with_three_marks_still_lines_up() {
    let mut p = page(0);
    signature(&mut p, 120.0, 240.0, BLUE, 0.5);
    // Cover the bottom-right mark, as a thumb or a fold would.
    let (w, h) = (p.w as f64, p.h as f64);
    dot(&mut p, w - px(7.0), h - px(7.0), px(2.5), [1.0, 1.0, 1.0]);
    let photo = Camera {
        angle_deg: -3.0,
        scale: 0.85,
        shade: 0.2,
        noise: 0.05,
        background: 0.35,
    };
    let c = signback_core::check_with(opened(), &shoot(&p, &photo), None).expect("check");
    assert_eq!(c.marks_found, 3);
    assert!(c.notes.iter().any(|n| n.contains("three")), "{:?}", c.notes);
    assert!(c.ink.is_some());
    assert!(!c.has_tamper_findings(), "{:?}", c.findings);
}

#[test]
fn a_strike_through_is_reported_as_marks_over_print() {
    let mut p = page(0);
    let (y, x0, _) = text_line(&p, 60.0);
    line(&mut p, (x0 + 5.0, y), (x0 + 60.0, y), 0.4, BLACK);
    let c = signback_core::check_with(opened(), &shoot(&p, &FLATBED), Some(0)).expect("check");
    assert!(
        c.findings
            .iter()
            .any(|f| f.kind == FindingKind::MarksOverPrint
                && (f.y_mm - y).abs() < 4.0
                && f.w_mm > 40.0),
        "{:?}",
        c.findings
    );
}

#[test]
fn white_out_is_reported_as_missing_print() {
    let mut p = page(0);
    let (y, x0, _) = text_line(&p, 80.0);
    let (ax, bx) = (px(x0 + 10.0) as usize, px(x0 + 30.0) as usize);
    let (ay, by) = (px(y - 2.5) as usize, px(y + 2.5) as usize);
    for yy in ay..by {
        for xx in ax..bx {
            p.v[yy * p.w + xx] = [0.99, 0.99, 0.98];
        }
    }
    let c = signback_core::check_with(opened(), &shoot(&p, &FLATBED), Some(0)).expect("check");
    assert!(
        c.findings
            .iter()
            .any(|f| f.kind == FindingKind::PrintMissing && (f.y_mm - (y - 2.5)).abs() < 4.0),
        "{:?}",
        c.findings
    );
}

#[test]
fn a_changed_figure_is_reported() {
    let mut p = page(0);
    let (y, _, x1) = text_line(&p, 40.0);
    // White out the last few characters of a line and write others.
    let (ax, bx) = (px(x1 - 6.0) as usize, px(x1 + 0.5) as usize);
    let (ay, by) = (px(y - 2.0) as usize, px(y + 2.0) as usize);
    for yy in ay..by {
        for xx in ax..bx {
            p.v[yy * p.w + xx] = [0.99, 0.99, 0.98];
        }
    }
    line(&mut p, (x1 - 5.5, y - 1.2), (x1 - 3.5, y - 1.2), 0.3, BLACK);
    line(&mut p, (x1 - 3.5, y - 1.2), (x1 - 5.0, y + 1.2), 0.3, BLACK);
    let c = signback_core::check_with(opened(), &shoot(&p, &FLATBED), None).expect("check");
    assert_eq!(c.page, 0);
    assert!(c.has_tamper_findings(), "{:?}", c.findings);
    assert!(
        c.findings.iter().all(|f| (f.y_mm - y).abs() < 6.0),
        "{:?}",
        c.findings
    );
}

#[test]
fn the_wrong_page_is_refused() {
    let p = page(1);
    let err =
        signback_core::check_with(opened(), &shoot(&p, &FLATBED), Some(0)).expect_err("wrong page");
    assert!(matches!(err, SignbackError::NoMatch(_)), "{err}");
}

#[test]
fn a_blank_picture_says_which_marks_are_missing() {
    let blank = Rgb::new(1200, 1700);
    let mut white = blank.clone();
    for v in &mut white.v {
        *v = [0.95, 0.95, 0.95];
    }
    let err = signback_core::check_with(opened(), &signback_core::scan::png(&white), None)
        .expect_err("no marks");
    assert!(
        matches!(err, SignbackError::Marks(ref m) if m.contains("top-left")),
        "{err}"
    );
}

/// Known limit: faint pencil is not picked up as ink.
#[test]
fn limit_faint_pencil_is_not_ink() {
    let mut p = page(0);
    signature(&mut p, 120.0, 240.0, [0.78, 0.78, 0.78], 0.3);
    let c = signback_core::check_with(opened(), &shoot(&p, &FLATBED), Some(0)).expect("check");
    assert!(
        c.ink.is_none(),
        "{:?}",
        c.ink.as_ref().map(|i| (i.x_mm, i.y_mm, i.w_mm))
    );
}

#[test]
fn merge_then_verify_and_tamper_after_signing() {
    let pdf = exported();
    let mut p0 = page(0);
    signature(&mut p0, 120.0, 240.0, BLUE, 0.5);
    let mut p1 = page(1);
    signature(&mut p1, 30.0, 245.0, BLACK, 0.45);
    let scans = [shoot(&p0, &FLATBED), shoot(&rotate180(&p1), &FLATBED)];
    let checks = [
        signback_core::check_with(opened(), &scans[0], None).unwrap(),
        signback_core::check_with(opened(), &scans[1], None).unwrap(),
    ];
    let pages: Vec<SignedPage> = checks
        .iter()
        .map(|c| SignedPage::from_check(c).unwrap())
        .collect();
    let signed = signback_core::merge(pdf, &pages).expect("merges");
    if let Some(dir) = std::env::var_os("SIGNBACK_TEST_OUT") {
        std::fs::write(std::path::Path::new(&dir).join("signed.pdf"), &signed).unwrap();
        std::fs::write(std::path::Path::new(&dir).join("exported.pdf"), pdf).unwrap();
        for (i, scan) in scans.iter().enumerate() {
            std::fs::write(
                std::path::Path::new(&dir).join(format!("scan{}.png", i + 1)),
                scan,
            )
            .unwrap();
        }
    }

    // The export is a byte-for-byte prefix.
    assert_eq!(&signed[..pdf.len()], pdf);
    let v = signback_core::verify(&signed).expect("verifies");
    assert!(v.ok(), "{v:?}");
    assert_eq!(v.pages.len(), 2);
    assert_eq!(v.pages[0].scan_sha256, checks[0].scan_sha256);
    assert_eq!(v.updates_after_original, 1);

    // The ink shows on the page, and the original page is unchanged elsewhere.
    let after = Exported::open(&signed).expect("opens signed");
    assert_eq!(after.page_count(), opened().page_count());
    let before = opened().render(0, 100.0).unwrap().gray();
    let now = after.render(0, 100.0).unwrap().gray();
    let changed: Vec<usize> = (0..before.v.len())
        .filter(|&i| (before.v[i] - now.v[i]).abs() > 0.2)
        .collect();
    assert!(changed.len() > 200, "ink not drawn ({} px)", changed.len());
    for &i in &changed {
        let y_mm = (i / before.w) as f64 * 25.4 / 100.0;
        assert!(
            (225.0..265.0).contains(&y_mm),
            "change outside the signature at {y_mm} mm"
        );
    }

    // A second merge is refused.
    let again = signback_core::merge(&signed, &pages[..1]).expect_err("already signed");
    assert!(matches!(again, SignbackError::Merge(_)));

    // Saving the file again afterwards is noticed.
    let mut resaved = signed.clone();
    let mut doc = lopdf::Document::load_mem(&signed).unwrap();
    let mut inc = lopdf::IncrementalDocument::create_from(signed.clone(), doc.clone());
    let info = inc.new_document.add_object(lopdf::Dictionary::from_iter([(
        "Title",
        lopdf::Object::string_literal("edited"),
    )]));
    inc.new_document.trailer.set("Info", info);
    resaved.clear();
    inc.save_to(&mut resaved).unwrap();
    let v = signback_core::verify(&resaved).unwrap();
    assert!(
        !v.ok() && v.original_intact && v.updates_after_original == 2,
        "{v:?}"
    );

    // Editing a byte of the original part is caught.
    let mut edited = signed.clone();
    let at = edited
        .windows(4)
        .position(|w| w == b"Item")
        .unwrap_or(pdf.len() / 2);
    edited[at] ^= 0x20;
    if let Ok(v) = signback_core::verify(&edited) {
        assert!(!v.original_intact, "{v:?}");
    }

    // Rewriting the whole file (as many editors do) breaks the record too.
    let mut rewritten = Vec::new();
    doc.save_to(&mut rewritten).unwrap();
    if let Ok(v) = signback_core::verify(&rewritten) {
        assert!(!v.ok(), "{v:?}");
    }
}

#[test]
fn a_signature_touching_text_is_not_called_tampering() {
    let mut p = page(0);
    let (y, x0, _) = text_line(&p, 40.0);
    // The scrawl's lower loops cross the line of text above which it sits.
    signature(&mut p, x0 + 60.0, y - 12.0, BLUE, 0.5);
    let c = signback_core::check_with(opened(), &shoot(&p, &FLATBED), None).expect("check");
    assert!(c.ink.is_some());
    assert!(
        !c.findings
            .iter()
            .any(|f| f.kind == FindingKind::PrintMissing),
        "{:?}",
        c.findings
    );
}
