//! Putting ink on a page of any PDF, and seeing that it got there.
//!
//! What is added at the end of a page's content is drawn in the state that
//! the content leaves behind. PDFs of other programs don't always tidy up: a
//! saved state left open moves or shrinks the ink, a layer left open can hide
//! it. [`wrap`] reads the content, closes what is open and places the ink by
//! the page's rotation and user unit. [`landed`] then draws the page before
//! and after, and compares: the ink is where it was put, and nothing else
//! changed.

use crate::merge::NEW_PDF;
use crate::raster::Mask;
use crate::{Exported, Ink, SignbackError, SignedPage, raster::Rgb};

/// Resolution the pages are drawn at to compare them.
const DPI: f64 = 100.0;
/// A change that anyone would see, of a colour from 0 to 1.
const PLAIN: f32 = 0.2;
/// A change that may be no more than another rounding.
const FAINT: f32 = 0.06;
/// How far ink may be from its place, in pixels at [`DPI`] (0.5 mm).
const REACH: usize = 2;
/// Pixels that may be off for reasons of their own.
const SPARE: usize = 8;

/// What goes around a page's content, and where the ink goes.
pub(crate) struct Wrap {
    /// Before the content.
    pub(crate) open: String,
    /// After it, ahead of the ink.
    pub(crate) close: String,
    /// Puts the unit square on the ink's place, in the page's coordinates.
    pub(crate) matrix: [f64; 6],
    /// The part of the page that is shown, in its own coordinates.
    pub(crate) shown: [f64; 4],
}

/// How the ink of `p` is added to its page.
///
/// # Errors
/// [`SignbackError::Merge`] when nothing can be added to the page safely.
pub(crate) fn wrap(pdf: &Exported, p: &SignedPage) -> Result<Wrap, SignbackError> {
    let (Some(space), Some(left)) = (pdf.user_space(p.page), pdf.leftover(p.page)) else {
        return Err(SignbackError::Merge(format!(
            "the PDF has no page {}",
            p.page + 1
        )));
    };
    if left.tangled {
        return Err(not_safe(p.page));
    }
    let mut close = String::from("\n");
    if left.in_text {
        close += "ET\n";
    }
    close += &"EMC\n".repeat(left.marked);
    close += &"Q\n".repeat(left.saved + 1);

    let Ink {
        x_mm,
        y_mm,
        w_mm,
        h_mm,
        ..
    } = p.ink;
    // The square's lower left corner, and where its sides go.
    let (e, f) = space.at(x_mm, y_mm + h_mm);
    let (right, up) = (space.at(x_mm + w_mm, y_mm + h_mm), space.at(x_mm, y_mm));
    Ok(Wrap {
        // A restore that readers skip would undo the state saved here.
        open: "q\n".repeat(left.unsaved + 1),
        close,
        matrix: [right.0 - e, right.1 - f, up.0 - e, up.1 - f, e, f],
        shown: space.shown,
    })
}

fn not_safe(page: usize) -> SignbackError {
    SignbackError::Merge(format!(
        "Page {} of this PDF is put together in a way that would move or change what is on it if \
         ink were added, so no signed PDF was made. {NEW_PDF}",
        page + 1
    ))
}

/// Draws the pages of `signed` that got ink and compares them with `before`.
///
/// # Errors
/// [`SignbackError::Merge`] when the ink isn't where it was put, or something
/// else on the page changed.
pub(crate) fn landed(
    before: &Exported,
    signed: &[u8],
    pages: &[SignedPage],
) -> Result<(), SignbackError> {
    let after = Exported::open(signed)
        .map_err(|e| SignbackError::Merge(format!("the signed PDF could not be read back: {e}")))?;
    if after.page_count() != before.page_count() {
        return Err(SignbackError::Merge(
            "the signed PDF doesn't have the pages of the one you opened, so it was not saved"
                .into(),
        ));
    }
    for p in pages {
        let (Some(was), Some(is)) = (before.render(p.page, DPI), after.render(p.page, DPI)) else {
            return Err(not_safe(p.page));
        };
        if !as_put(&was, &is, &p.ink) {
            return Err(not_safe(p.page));
        }
    }
    Ok(())
}

/// Whether `is` is the page `was` with `ink` on it, and nothing else.
fn as_put(was: &Rgb, is: &Rgb, ink: &Ink) -> bool {
    if (was.w, was.h) != (is.w, is.h) {
        return false;
    }
    let expected = with_ink(was, ink);
    let changed = |to: &Rgb, by: f32| {
        let mut m = Mask::new(was.w, was.h);
        for (i, (a, b)) in was.v.iter().zip(&to.v).enumerate() {
            m.v[i] = (0..3).any(|k| (a[k] - b[k]).abs() > by);
        }
        m
    };
    // Pencil and thin lines are faint at this size.
    let mut seen = changed(&expected, PLAIN);
    if seen.count() < 50 {
        seen = changed(&expected, FAINT * 2.0);
    }
    let missing = seen.and_not(&changed(is, FAINT).dilate(REACH));
    let strays = changed(is, PLAIN).and_not(&changed(&expected, FAINT).dilate(REACH));
    missing.count() <= SPARE && strays.count() <= SPARE
}

/// The page with the ink on it, as a reader draws it: multiplied.
fn with_ink(page: &Rgb, ink: &Ink) -> Rgb {
    let mut out = page.clone();
    let ppm = DPI / 25.4;
    let (sx, sy) = (
        ink.width_px as f64 / ink.w_mm,
        ink.height_px as f64 / ink.h_mm,
    );
    let across = |from: f64, size: f64, most: usize| {
        let start = (from * ppm).floor().max(0.0) as usize;
        start..(((from + size) * ppm).ceil().max(0.0) as usize).min(most)
    };
    for y in across(ink.y_mm, ink.h_mm, page.h) {
        for x in across(ink.x_mm, ink.w_mm, page.w) {
            // Four spots in the pixel.
            let mut sum = [0.0f32; 3];
            for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let u = ((x as f64 + dx) / ppm - ink.x_mm) * sx;
                let v = ((y as f64 + dy) / ppm - ink.y_mm) * sy;
                let inside =
                    u >= 0.0 && v >= 0.0 && u < ink.width_px as f64 && v < ink.height_px as f64;
                let at = (v as usize * ink.width_px + u as usize) * 4;
                let px = inside.then(|| ink.rgba.get(at..at + 4)).flatten();
                for (k, s) in sum.iter_mut().enumerate() {
                    *s += px.map_or(1.0, |px| {
                        let a = f32::from(px[3]) / 255.0;
                        1.0 - a + a * f32::from(px[k]) / 255.0
                    }) / 4.0;
                }
            }
            for (v, s) in out.v[y * page.w + x].iter_mut().zip(sum) {
                *v *= s;
            }
        }
    }
    out
}
