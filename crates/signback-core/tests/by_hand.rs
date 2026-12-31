//! Phase 16: a scan that can't line itself up is lined up by spots that a
//! person matched on the page and on the scan, and the print still decides.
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
use signback_core::{Check, Exported, LineUp, LinedUpBy, SignbackError, SignedPage, Spot};
use synth::{BLUE, Camera, FLATBED, SCAN_DPI, shoot, signature};

/// A photo in poor light: grainy and unevenly lit.
const GRAINY: Camera = Camera {
    angle_deg: -2.2,
    scale: 1.0,
    shade: 0.3,
    noise: 0.12,
    background: 0.85,
};

/// Where a page point (mm) lands on a picture made by [`shoot`].
fn on_scan(page: &Rgb, cam: &Camera, (x_mm, y_mm): (f64, f64)) -> (f64, f64) {
    let (pw, ph) = (page.w as f64, page.h as f64);
    let (cw, ch) = (
        (pw * cam.scale * 1.12) as usize,
        (ph * cam.scale * 1.1) as usize,
    );
    let (cx, cy) = (cw as f64 / 2.0 + 9.0, ch as f64 / 2.0 - 6.0);
    let (s, c) = cam.angle_deg.to_radians().sin_cos();
    let (u, v) = (
        x_mm / 25.4 * SCAN_DPI - pw / 2.0,
        y_mm / 25.4 * SCAN_DPI - ph / 2.0,
    );
    (
        cx + (c * u - s * v) * cam.scale,
        cy + (s * u + c * v) * cam.scale,
    )
}

/// Spots at `places` (mm), off by `off` pixels on the scan.
fn spots(page: &Rgb, cam: &Camera, places: &[(f64, f64)], off: f64) -> Vec<Spot> {
    places
        .iter()
        .map(|&p| {
            let (sx, sy) = on_scan(page, cam, p);
            Spot {
                page_x_mm: p.0,
                page_y_mm: p.1,
                scan_x: sx + off,
                scan_y: sy - off,
            }
        })
        .collect()
}

/// Three corners of the letter's print.
const THREE: [(f64, f64); 3] = [(25.0, 25.0), (190.0, 30.0), (30.0, 240.0)];

fn signed_letter() -> Rgb {
    let mut p = paper(LETTER, 0);
    signature(&mut p, 45.0, 176.0, BLUE, 0.5);
    p
}

fn by_hand(
    pdf: &[u8],
    scan: &[u8],
    page: Option<usize>,
    s: Vec<Spot>,
) -> Result<Check, SignbackError> {
    let pdf = Exported::open(pdf).unwrap();
    let r = signback_core::check_by(&pdf, scan, page, LineUp::Hand(s));
    match &r {
        Ok(c) => eprintln!(
            "page {} match {:.3} ink {:?}\n  {:?}",
            c.page + 1,
            c.match_score,
            c.ink,
            c.notes
        ),
        Err(e) => eprintln!("refused: {e}"),
    }
    r
}

fn spots_refused(pdf: &[u8], scan: &[u8], s: Vec<Spot>) -> String {
    match by_hand(pdf, scan, Some(0), s) {
        Err(SignbackError::Spots(m)) => m,
        other => panic!("must be refused for its spots: {other:?}"),
    }
}

#[test]
fn spots_clicked_a_little_off_line_a_scan_up_as_its_print_does() {
    let p = signed_letter();
    let scan = shoot(&p, &GRAINY);
    let by_itself = signback_core::check(LETTER, &scan, None).unwrap();
    // Clicked 2 mm off, as people do.
    let c = by_hand(LETTER, &scan, Some(0), spots(&p, &GRAINY, &THREE, 12.0)).unwrap();
    assert_eq!(
        (c.page, c.lined_up_by, c.spots_by_hand),
        (0, LinedUpBy::Content, 3)
    );
    assert!(
        c.notes
            .iter()
            .any(|n| n.contains("3 spots that were matched by hand")),
        "{:?}",
        c.notes
    );
    assert!(c.notes[0].contains("weaker"));
    let (a, b) = (c.ink.as_ref().unwrap(), by_itself.ink.as_ref().unwrap());
    assert!(
        (a.x_mm - b.x_mm).abs() < 0.5 && (a.y_mm - b.y_mm).abs() < 0.5,
        "{a:?} {b:?}"
    );
    assert!((c.match_score - by_itself.match_score).abs() < 0.01);
}

#[test]
fn four_spots_and_the_record_say_so() {
    let p = signed_letter();
    let four = [(25.0, 25.0), (190.0, 30.0), (30.0, 240.0), (185.0, 235.0)];
    let c = by_hand(
        LETTER,
        &shoot(&p, &FLATBED),
        Some(0),
        spots(&p, &FLATBED, &four, 0.0),
    )
    .unwrap();
    assert_eq!(c.spots_by_hand, 4);
    let signed = signback_core::merge(LETTER, &[SignedPage::from_check(&c).unwrap()]).unwrap();
    let v = signback_core::verify(&signed).unwrap();
    let rec = &v.rounds[0].pages[0];
    assert_eq!(
        (rec.lined_up_by, rec.spots_by_hand),
        (LinedUpBy::Content, 4)
    );
}

#[test]
fn spots_that_cant_be_used_are_refused_with_what_to_do() {
    let p = signed_letter();
    let scan = shoot(&p, &FLATBED);
    let good = spots(&p, &FLATBED, &THREE, 0.0);

    let m = spots_refused(LETTER, &scan, good[..2].to_vec());
    assert!(m.contains("give 3 or 4 spots"), "{m}");
    let line = spots(
        &p,
        &FLATBED,
        &[(25.0, 25.0), (100.0, 27.0), (190.0, 30.0)],
        0.0,
    );
    let m = spots_refused(LETTER, &scan, line);
    assert!(
        m.contains("almost on the line") && m.contains("Spread them out"),
        "{m}"
    );
    let mut off = good.clone();
    off[0].page_x_mm = 400.0;
    assert!(spots_refused(LETTER, &scan, off).contains("spot 1 is off page 1"));
    // Two spots swapped on the scan: the page would be mirrored.
    let mut swapped = good.clone();
    (swapped[1].scan_x, swapped[2].scan_x) = (swapped[2].scan_x, swapped[1].scan_x);
    (swapped[1].scan_y, swapped[2].scan_y) = (swapped[2].scan_y, swapped[1].scan_y);
    let m = spots_refused(LETTER, &scan, swapped);
    assert!(m.contains("mirrored, bent or stretched"), "{m}");
    // One spot picked 12 mm away from its place.
    let mut wrong = good.clone();
    wrong[2].scan_y += 12.0 / 25.4 * SCAN_DPI;
    let m = spots_refused(LETTER, &scan, wrong);
    assert!(
        m.contains("spot 3") || m.contains("pick the spots again"),
        "{m}"
    );
    // A page of more than one needs its number.
    let pdf = Exported::open(LETTER).unwrap();
    let e = signback_core::check_by(&pdf, &scan, None, LineUp::Hand(good)).unwrap_err();
    assert!(e.to_string().contains("say which page"), "{e}");
}

#[test]
fn spots_dont_make_another_paper_fit() {
    let p = signed_letter();
    let scan = shoot(&p, &FLATBED);
    // The letter's spots, said to be on the other page of the letter.
    let e = by_hand(LETTER, &scan, Some(1), spots(&p, &FLATBED, &THREE, 0.0)).unwrap_err();
    assert!(matches!(e, SignbackError::Spots(_)), "{e:?}");
    assert!(e.to_string().contains("pick the spots again"), "{e}");
}
