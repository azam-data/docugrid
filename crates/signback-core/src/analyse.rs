//! Lining a scan up with its PDF page, keeping only the ink and checking
//! for changes to the printed content.
//!
//! Steps 1 and 2 are for a PDF with corner marks; one without is lined up by
//! its print ([`crate::content`]), and goes on from step 2.
//!
//! 1. **Page and turn.** The marks give up to four point pairs. Every page
//!    whose shape fits, in each of the four quarter turns, is drawn small
//!    and compared with the straightened scan; the best match wins.
//! 2. **Straighten.** A homography from the marks maps the page onto the
//!    scan. Paper and lens are not perfectly flat, so the page is then cut
//!    into 20 mm tiles and each tile's small leftover shift (up to 6 px at
//!    200 dpi) is found by comparing it with the PDF, refined to a fraction
//!    of a pixel and smoothed.
//! 3. **Even out the light.** The paper brightness is measured where the PDF
//!    page is blank, tile by tile, and the scan is divided by it, which
//!    removes shading from a phone photo or a scanner lid.
//! 4. **Ink.** A pixel is ink when it is clearly darker than anything printed
//!    within 4 px (0.5 mm) of it (this skips the halo of printed text that
//!    slight misalignment and toner spread leave), or clearly coloured where
//!    the PDF has no colour nearby (blue or red pen over black text). Specks
//!    under 0.3 mm² are dropped as dust.
//! 5. **Tamper checks, both ways.** Dark marks in the scan that are not in
//!    the PDF and lie mostly within 1.5 mm of printed content are reported
//!    as marks over print (strike-throughs, changed or added figures).
//!    Solid printed content that is missing from the scan is reported as
//!    missing print (whited out, scraped off or a replaced page).

use crate::detect::{Corners, find_marks};
use crate::geom::Homography;
use crate::raster::{Component, Gray, Mask, Rgb, chroma, components, luma};
use crate::reference::{Exported, PageBox};
use crate::{Check, Finding, FindingKind, Ink, LineUp, LinedUpBy, SignbackError};

/// Resolution the page is compared at.
pub const DPI: f64 = 200.0;
/// Resolution used to pick the page and the turn.
const ID_DPI: f64 = 40.0;
/// Halo of printed content ignored when looking for ink (pixels at 200 dpi).
const HALO: usize = 4;
/// Tile side for the local shift search (pixels at 200 dpi, 20 mm).
const TILE: usize = 160;
/// Largest local shift searched (pixels at 200 dpi).
const SHIFT: i64 = 6;
/// Told with every check of a PDF without corner marks.
pub const CONTENT_NOTE: &str = "This PDF has no corner marks, so the scan was lined up by what is \
     printed on the page. That makes this check weaker: a small change to the print can be missed, \
     and the ink can sit up to about a millimetre off. Compare the scan with the page yourself.";
/// Lowest page match accepted.
pub const MIN_MATCH: f64 = 0.55;

/// Which scan corner each page corner (TL, TR, BL, BR) lands on, for 0, 1,
/// 2 and 3 quarter turns clockwise of the page in the picture.
const TURNS: [[usize; 4]; 4] = [[0, 1, 2, 3], [1, 3, 0, 2], [3, 2, 1, 0], [2, 0, 3, 1]];

/// The largest page looked at, mm²: a little over A0. A larger one would take
/// all the memory there is.
const MAX_PAGE_MM2: f64 = 1.1e6;

/// Lines `scan` up with a page of `pdf` in the way `by` says and checks it.
///
/// # Errors
/// See [`SignbackError`].
/// `shown` is the size of the picture before it was scaled down to `scan`,
/// what spots given by hand count in.
pub fn check(
    pdf: &Exported,
    scan: &Rgb,
    shown: (u32, u32),
    page: Option<usize>,
    by: &LineUp,
) -> Result<Check, SignbackError> {
    let pages: Vec<usize> = match page {
        Some(p) if p < pdf.page_count() => vec![p],
        Some(p) => {
            return Err(SignbackError::Pdf(format!(
                "the PDF has {} pages, not {}",
                pdf.page_count(),
                p + 1
            )));
        }
        None => (0..pdf.page_count()).collect(),
    };
    let pages: Vec<usize> = pages
        .into_iter()
        .filter(|&p| {
            let size = pdf.page_box(p).map(|b| b.width_mm() * b.height_mm());
            size.is_some_and(|mm2| mm2 <= MAX_PAGE_MM2)
        })
        .collect();
    if pages.is_empty() {
        return Err(SignbackError::Pdf(
            "the page is larger than an A0 poster, too large for sign-back".into(),
        ));
    }

    if let LineUp::Hand(spots) = by {
        let p = match (page, pdf.page_count()) {
            (Some(p), _) => p,
            (None, 1) => 0,
            (None, n) => {
                return Err(SignbackError::Spots(format!(
                    "say which page the spots are on: page 1 to {n}"
                )));
            }
        };
        let scale = scan.w as f64 / f64::from(shown.0);
        let placed = crate::content::place_by_hand(pdf, scan, scale, p, spots)?;
        let laid = Laid {
            page: placed.page,
            turn: placed.turn,
            map: placed.map,
            marks: 0,
            held: placed.held,
        };
        let mut c = compare(pdf, scan, laid)?;
        c.spots_by_hand = spots.len();
        c.notes.insert(
            1,
            format!(
                "It was lined up from the {} spots that were matched by hand, then checked against \
                 the print.",
                spots.len()
            ),
        );
        return Ok(c);
    }
    let marked = pdf.has_marks(&pages);
    if *by == LineUp::Marks && !marked {
        return Err(SignbackError::Marks(
            "this PDF has no corner marks. It can be lined up by content, which is a weaker check"
                .into(),
        ));
    }
    let laid = if marked && *by != LineUp::Content {
        by_marks(pdf, scan, &pages)?
    } else {
        by_content(pdf, scan, &pages)?
    };
    compare(pdf, scan, laid)
}

/// Where a page lies on the scan, and how that was found.
struct Laid {
    page: usize,
    turn: usize,
    /// From page pixels at [`DPI`] to scan pixels.
    map: Homography,
    /// Corner marks used; 0 when it was the page's content.
    marks: usize,
    /// Centres of the printed parts found on the scan, mm (content only).
    held: Vec<(f64, f64)>,
}

fn by_content(pdf: &Exported, scan: &Rgb, pages: &[usize]) -> Result<Laid, SignbackError> {
    let p = crate::content::place(pdf, scan, pages)?;
    Ok(Laid {
        page: p.page,
        turn: p.turn,
        map: p.map,
        marks: 0,
        held: p.held,
    })
}

fn by_marks(pdf: &Exported, scan: &Rgb, pages: &[usize]) -> Result<Laid, SignbackError> {
    let long_mm = (0..pdf.page_count())
        .filter_map(|i| pdf.page_box(i))
        .map(|b| b.width_mm().max(b.height_mm()))
        .fold(0.0, f64::max);
    let corners = find_marks(scan, long_mm);
    let found = corners.iter().filter(|c| c.is_some()).count();
    if found < 3 {
        let names = ["top-left", "top-right", "bottom-left", "bottom-right"];
        let missing: Vec<&str> = corners
            .iter()
            .zip(names)
            .filter(|(c, _)| c.is_none())
            .map(|(_, n)| n)
            .collect();
        return Err(SignbackError::Marks(format!(
            "could not find the corner marks at the {} of the picture. Scan the whole page \
             (all four corners, with a little space around them), flat and in focus. If the \
             corners are cut off, it can be lined up by content, which is a weaker check",
            missing.join(", ")
        )));
    }
    // 1. Page and turn.
    let mut scored: Vec<(f64, usize, usize)> = Vec::new();
    for &p in pages {
        let Some(pb) = pdf.page_box(p) else { continue };
        let fits: Vec<usize> = (0..4).filter(|&t| shape_fits(&corners, &pb, t)).collect();
        if fits.is_empty() {
            continue;
        }
        let Some(reference) = pdf.render(p, ID_DPI) else {
            continue;
        };
        let rg = reference.gray();
        for t in fits {
            let Some(h) = homography(&corners, &pb, t, ID_DPI) else {
                continue;
            };
            let wn = normalise(&warp(scan, &h, rg.w, rg.h, None), &rg).gray();
            scored.push((match_score(&rg, &wn), p, t));
        }
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    // Pages built from the same template look alike when drawn small. When
    // several come close, compare them again at full detail.
    let mut best = scored.first().copied();
    if let Some((top, _, _)) = best {
        let close: Vec<(f64, usize, usize)> = scored
            .iter()
            .copied()
            .filter(|c| c.0 >= top - 0.05)
            .take(4)
            .collect();
        if close.len() > 1 {
            let mut fine: Option<(f64, usize, usize)> = None;
            for (_, p, t) in close {
                let (Some(pb), Some(reference)) = (pdf.page_box(p), pdf.render(p, DPI)) else {
                    continue;
                };
                let Some(h) = homography(&corners, &pb, t, DPI) else {
                    continue;
                };
                let rg = reference.gray();
                let warped = warp(scan, &h, rg.w, rg.h, None);
                let s = match_score(&rg, &normalise(&warped, &rg).gray());
                if fine.is_none_or(|(b, _, _)| s > b) {
                    fine = Some((s, p, t));
                }
            }
            if let Some((_, p, t)) = fine {
                best = scored.iter().copied().find(|c| c.1 == p && c.2 == t);
            }
        }
    }
    let Some((score, p, turn)) = best else {
        return Err(SignbackError::Marks(
            "the scan's corner marks do not fit any page of this PDF. If the corners are cut \
             off, it can be lined up by content, which is a weaker check"
                .into(),
        ));
    };
    if score < MIN_MATCH {
        return Err(SignbackError::Marks(format!(
            "lined up by its corner marks, the scan does not look like {} of this PDF (match \
             {:.0} %). If the corners are cut off, it can be lined up by content, which is a \
             weaker check",
            if pages.len() == 1 {
                format!("page {}", p + 1)
            } else {
                "any page".into()
            },
            score * 100.0
        )));
    }
    let pb = pdf
        .page_box(p)
        .ok_or_else(|| SignbackError::Pdf("page vanished".into()))?;
    let h = homography(&corners, &pb, turn, DPI)
        .ok_or_else(|| SignbackError::Marks("the corner marks do not form a page".into()))?;
    Ok(Laid {
        page: p,
        turn,
        map: h,
        marks: found,
        held: Vec::new(),
    })
}

/// Straightens the scan and compares it with the page it was laid on.
fn compare(pdf: &Exported, scan: &Rgb, laid: Laid) -> Result<Check, SignbackError> {
    let (p, h, found) = (laid.page, laid.map, laid.marks);
    let pb = pdf
        .page_box(p)
        .ok_or_else(|| SignbackError::Pdf("page vanished".into()))?;
    let reference = pdf
        .render(p, DPI)
        .ok_or_else(|| SignbackError::Pdf(format!("could not draw page {}", p + 1)))?;
    let rg = reference.gray();
    // 2. Straighten, then refine locally.
    let first = warp(scan, &h, rg.w, rg.h, None);
    let field = shift_field(&rg, &normalise(&first, &rg).gray());
    let warped = warp(scan, &h, rg.w, rg.h, Some(&field));
    // 3. Even out the light.
    let wn = normalise(&warped, &rg);
    let outside = warped.1;
    let wg = wn.gray();
    let match_score_full = match_score(&rg, &wg);

    // 4. Ink.
    let ink_mask = ink_mask(&reference, &rg, &wn, &outside);
    let ink = cut_ink(&ink_mask, &wn, &pb);
    // 5. Tamper checks.
    let colour = colour_ink(&reference, &wn);
    let marks = (found > 0).then(|| pb.marks_px(DPI));
    let findings = tamper(&rg, &wg, &colour, &outside, marks.as_ref());

    let mut notes = Vec::new();
    if found == 0 {
        content_notes(&laid.held, ink.as_ref(), &mut notes);
        if pdf.lacks_fonts() {
            notes.push(
                "This PDF leaves out some of its fonts, so the letters on the paper may be shaped \
                 a little differently from those they are compared with. Small warnings can come \
                 from that; look at each."
                    .to_owned(),
            );
        }
        let (a, b) = (h.apply(0.0, 0.0), h.apply(rg.w as f64, rg.h as f64));
        let across = (rg.w as f64).hypot(rg.h as f64);
        let dpi = (a.0 - b.0).hypot(a.1 - b.1) / across * DPI;
        if dpi < 130.0 {
            notes.push(format!(
                "The page has only about {dpi:.0} dots per inch in this picture, so thin lines may \
                 be reported as missing. 200 or more is better."
            ));
        }
    }
    if found == 3 {
        notes.push(
            "Only three corner marks were found; the page was straightened from those three \
             (fine for a flatbed scan, less exact for a photo)."
                .to_string(),
        );
    }
    let out_share = outside.count() as f64 / (outside.w * outside.h) as f64;
    if out_share > 0.002 {
        notes.push(format!(
            "{:.1} % of the page is outside the picture and was not checked.",
            out_share * 100.0
        ));
    }
    if let Some(i) = &ink
        && i.page_share > 0.15
    {
        notes.push(format!(
            "The ink covers {:.0} % of the page, more than a signature usually does \
             (3 to 8 %). Look at the ink before merging it.",
            i.page_share * 100.0
        ));
    }
    Ok(Check {
        page: p,
        quarter_turns: laid.turn as u8,
        lined_up_by: if found == 0 {
            LinedUpBy::Content
        } else {
            LinedUpBy::Marks
        },
        marks_found: found,
        spots_by_hand: 0,
        match_score: match_score_full,
        outside_share: out_share,
        ink,
        findings,
        notes,
        scan_sha256: String::new(),
        aligned: wn,
    })
}

/// What a check without corner marks can't promise.
fn content_notes(held: &[(f64, f64)], ink: Option<&Ink>, notes: &mut Vec<String>) {
    /// How far from the print the place of the ink is still sure, mm.
    const SURE_MM: f64 = 45.0;
    notes.push(CONTENT_NOTE.to_owned());
    let Some(ink) = ink else { return };
    let (sx, sy) = (
        ink.w_mm / ink.width_px as f64,
        ink.h_mm / ink.height_px as f64,
    );
    let (mut all, mut far) = (0usize, 0usize);
    for y in (0..ink.height_px).step_by(4) {
        for x in (0..ink.width_px).step_by(4) {
            if ink.rgba[(y * ink.width_px + x) * 4 + 3] < 128 {
                continue;
            }
            all += 1;
            let (mx, my) = (ink.x_mm + x as f64 * sx, ink.y_mm + y as f64 * sy);
            let near = held.iter().any(|h| (h.0 - mx).hypot(h.1 - my) <= SURE_MM);
            far += usize::from(!near);
        }
    }
    if far * 10 > all {
        notes.push(
            "Some of the ink is far from any print, so it may sit a few millimetres off on the \
             page. Compare its place with the paper."
                .to_owned(),
        );
    }
}

/// Does the quadrilateral of found marks have this page's shape in turn
/// `t`? Compares side ratios within 12 %.
fn shape_fits(c: &Corners, pb: &PageBox, t: usize) -> bool {
    let m = pb.marks_px(DPI);
    let page_w = m[1].0 - m[0].0;
    let page_h = m[2].1 - m[0].1;
    // Page corners as they land in the picture.
    let at = |pc: usize| c[TURNS[t][pc]];
    let dist = |a: Option<(f64, f64)>, b: Option<(f64, f64)>| match (a, b) {
        (Some(a), Some(b)) => Some((a.0 - b.0).hypot(a.1 - b.1)),
        _ => None,
    };
    let across = [dist(at(0), at(1)), dist(at(2), at(3))];
    let down = [dist(at(0), at(2)), dist(at(1), at(3))];
    let avg = |v: [Option<f64>; 2]| {
        let s: Vec<f64> = v.into_iter().flatten().collect();
        (!s.is_empty()).then(|| s.iter().sum::<f64>() / s.len() as f64)
    };
    let (Some(a), Some(d)) = (avg(across), avg(down)) else {
        return false;
    };
    let r = (a / d) / (page_w / page_h);
    (0.88..=1.12).contains(&r)
}

/// Homography from page pixels at `dpi` to scan pixels, for turn `t`.
fn homography(c: &Corners, pb: &PageBox, t: usize, dpi: f64) -> Option<Homography> {
    let m = pb.marks_px(dpi);
    let mut from = Vec::new();
    let mut to = Vec::new();
    for (pc, &mark) in m.iter().enumerate() {
        if let Some(s) = c[TURNS[t][pc]] {
            from.push(mark);
            to.push(s);
        }
    }
    Homography::fit(&from, &to)
}

/// A smooth field of small shifts, one per tile, in page pixels.
#[derive(Debug, Clone)]
pub struct ShiftField {
    cols: usize,
    rows: usize,
    d: Vec<(f64, f64)>,
}

impl ShiftField {
    fn at(&self, x: f64, y: f64) -> (f64, f64) {
        let fx = (x / TILE as f64 - 0.5).clamp(0.0, (self.cols - 1) as f64);
        let fy = (y / TILE as f64 - 0.5).clamp(0.0, (self.rows - 1) as f64);
        let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(self.cols - 1), (y0 + 1).min(self.rows - 1));
        let (ax, ay) = (fx - x0 as f64, fy - y0 as f64);
        let g = |x: usize, y: usize| self.d[y * self.cols + x];
        let lerp =
            |a: (f64, f64), b: (f64, f64), t: f64| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        lerp(
            lerp(g(x0, y0), g(x1, y0), ax),
            lerp(g(x0, y1), g(x1, y1), ax),
            ay,
        )
    }
}

/// Samples the scan for every page pixel. Returns the picture and the mask
/// of page pixels that fall outside the scan.
pub(crate) fn warp(
    scan: &Rgb,
    h: &Homography,
    w: usize,
    ht: usize,
    field: Option<&ShiftField>,
) -> (Rgb, Mask) {
    let mut out = Rgb::new(w, ht);
    let mut outside = Mask::new(w, ht);
    for y in 0..ht {
        for x in 0..w {
            let (mut u, mut v) = (x as f64 + 0.5, y as f64 + 0.5);
            if let Some(f) = field {
                let (dx, dy) = f.at(u, v);
                u += dx;
                v += dy;
            }
            let (sx, sy) = h.apply(u, v);
            match scan.sample(sx, sy) {
                Some(c) => out.v[y * w + x] = c,
                None => outside.v[y * w + x] = true,
            }
        }
    }
    (out, outside)
}

/// Divides the picture by the paper brightness, measured tile by tile where
/// the PDF page is blank and the scan reaches.
pub(crate) fn normalise((img, outside): &(Rgb, Mask), reference: &Gray) -> Rgb {
    let tile = (img.w.max(img.h) / 24).max(8);
    let cols = img.w.div_ceil(tile);
    let rows = img.h.div_ceil(tile);
    let mut bg: Vec<Option<f32>> = vec![None; cols * rows];
    let mut all = Vec::new();
    for ty in 0..rows {
        for tx in 0..cols {
            let mut vals = Vec::new();
            for y in ty * tile..((ty + 1) * tile).min(img.h) {
                for x in tx * tile..((tx + 1) * tile).min(img.w) {
                    let i = y * img.w + x;
                    if reference.v[i] > 0.95 && !outside.v[i] {
                        vals.push(luma(img.v[i]));
                    }
                }
            }
            if vals.len() * 10 >= tile * tile {
                vals.sort_by(f32::total_cmp);
                // Upper part of the blank paper: robust to ink and dust.
                let b = vals[vals.len() * 3 / 4];
                bg[ty * cols + tx] = Some(b);
                all.push(b);
            }
        }
    }
    all.sort_by(f32::total_cmp);
    let global = all.get(all.len() / 2).copied().unwrap_or(1.0).max(0.2);
    // Fill tiles without blank paper from their neighbours.
    for _ in 0..cols.max(rows) {
        if bg.iter().all(Option::is_some) {
            break;
        }
        let prev = bg.clone();
        for ty in 0..rows {
            for tx in 0..cols {
                if prev[ty * cols + tx].is_some() {
                    continue;
                }
                let mut s = 0.0;
                let mut n = 0;
                for (dx, dy) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)] {
                    let (nx, ny) = (tx as i64 + dx, ty as i64 + dy);
                    if nx >= 0
                        && ny >= 0
                        && (nx as usize) < cols
                        && (ny as usize) < rows
                        && let Some(v) = prev[ny as usize * cols + nx as usize]
                    {
                        s += v;
                        n += 1;
                    }
                }
                if n > 0 {
                    bg[ty * cols + tx] = Some(s / n as f32);
                }
            }
        }
    }
    let grid: Vec<f32> = bg
        .into_iter()
        .map(|v| v.unwrap_or(global).max(0.2))
        .collect();
    let mut out = img.clone();
    for y in 0..img.h {
        let fy = (y as f32 + 0.5) / tile as f32 - 0.5;
        let fy = fy.clamp(0.0, (rows - 1) as f32);
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(rows - 1);
        let ay = fy - y0 as f32;
        for x in 0..img.w {
            let fx = ((x as f32 + 0.5) / tile as f32 - 0.5).clamp(0.0, (cols - 1) as f32);
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(cols - 1);
            let ax = fx - x0 as f32;
            let g = |x: usize, y: usize| grid[y * cols + x];
            let top = g(x0, y0) + (g(x1, y0) - g(x0, y0)) * ax;
            let bottom = g(x0, y1) + (g(x1, y1) - g(x0, y1)) * ax;
            let b = top + (bottom - top) * ay;
            let i = y * img.w + x;
            out.v[i] = img.v[i].map(|c| (c / b).min(1.0));
        }
    }
    out
}

/// How well the scan shows the PDF page: F1 of dark-pixel overlap,
/// allowing one pixel of slack.
pub(crate) fn match_score(reference: &Gray, scan: &Gray) -> f64 {
    let p = reference.threshold(0.5);
    let s = scan.threshold(0.55);
    let (pc, sc) = (p.count(), s.count());
    if pc == 0 {
        return if sc * 1000 < s.v.len() { 1.0 } else { 0.0 };
    }
    if sc == 0 {
        return 0.0;
    }
    let recall = p.and(&s.dilate(1)).count() as f64 / pc as f64;
    let precision = s.and(&p.dilate(1)).count() as f64 / sc as f64;
    if recall + precision == 0.0 {
        0.0
    } else {
        2.0 * recall * precision / (recall + precision)
    }
}

/// A printed tile of the page and where it fits best on the straightened scan.
pub(crate) struct TileShift {
    /// Its centre, page pixels.
    pub x: f64,
    pub y: f64,
    /// How far off it is.
    pub dx: f64,
    pub dy: f64,
    /// It is on the scan.
    pub fits: bool,
    /// Its place is sure in both directions; along a rule it isn't.
    pub firm: bool,
}

/// Looks for each printed tile of the page, `side` pixels wide, on the
/// straightened scan, up to `reach` pixels around its place.
pub(crate) fn tile_shifts(page: &Gray, scan: &Gray, side: usize, reach: i64) -> Vec<TileShift> {
    /// Correlation of a tile that is there.
    const FITS: f64 = 0.6;
    let n = (2 * reach + 1) as usize;
    let mut out = Vec::new();
    for ty in 0..page.h / side {
        for tx in 0..page.w / side {
            let (x0, y0) = (tx * side, ty * side);
            let spots: Vec<(usize, usize, f64)> = (y0..y0 + side)
                .step_by(2)
                .flat_map(|y| (x0..x0 + side).step_by(2).map(move |x| (x, y)))
                .map(|(x, y)| (x, y, f64::from(page.get(x, y))))
                .collect();
            let count = spots.len() as f64;
            let printed = spots.iter().filter(|s| s.2 < 0.6).count();
            let mean = spots.iter().map(|s| s.2).sum::<f64>() / count;
            let var: f64 = spots.iter().map(|s| (s.2 - mean).powi(2)).sum();
            // Needs some print, and some paper beside it.
            if printed * 40 < spots.len() || var < count * 0.01 {
                continue;
            }
            let mut like = vec![-1.0f64; n * n];
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    let (mut s, mut ss, mut sp) = (0.0f64, 0.0f64, 0.0f64);
                    for &(x, y, p) in &spots {
                        let (u, v) = (x as i64 + dx, y as i64 + dy);
                        let q = if u < 0 || v < 0 || u >= scan.w as i64 || v >= scan.h as i64 {
                            1.0
                        } else {
                            f64::from(scan.get(u as usize, v as usize))
                        };
                        s += q;
                        ss += q * q;
                        sp += p * q;
                    }
                    let own = (ss - s * s / count).max(1e-9);
                    like[((dy + reach) as usize) * n + (dx + reach) as usize] =
                        (sp - mean * s) / (var * own).sqrt();
                }
            }
            let Some((best, &top)) = like.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1))
            else {
                continue;
            };
            let (bx, by) = (best % n, best / n);
            let inner = (1..n - 1).contains(&bx) && (1..n - 1).contains(&by);
            let mut shift = (bx as f64 - reach as f64, by as f64 - reach as f64);
            let mut firm = false;
            if inner {
                let peak = |l: f64, r: f64| {
                    let den = l - 2.0 * top + r;
                    if den.abs() < 1e-9 {
                        0.0
                    } else {
                        (0.5 * (l - r) / den).clamp(-0.5, 0.5)
                    }
                };
                shift.0 += peak(like[best - 1], like[best + 1]);
                shift.1 += peak(like[best - n], like[best + n]);
                let at = |x: usize, y: usize| like[y.min(n - 1) * n + x.min(n - 1)];
                // Within reach; near its end, only one side can tell.
                let across = at(bx.saturating_sub(3), by).max(at(bx + 3, by));
                let down = at(bx, by.saturating_sub(3)).max(at(bx, by + 3));
                firm = top - across > 0.12 && top - down > 0.12;
            }
            out.push(TileShift {
                x: (x0 as f64) + side as f64 / 2.0,
                y: (y0 as f64) + side as f64 / 2.0,
                dx: shift.0,
                dy: shift.1,
                fits: top >= FITS,
                firm,
            });
        }
    }
    out
}

/// Leftover shift per 20 mm tile, by brute-force search of whole-pixel
/// shifts and a parabola fit for the fraction.
fn shift_field(reference: &Gray, scan: &Gray) -> ShiftField {
    let cols = reference.w.div_ceil(TILE);
    let rows = reference.h.div_ceil(TILE);
    let mut d: Vec<Option<(f64, f64)>> = vec![None; cols * rows];
    let n = (2 * SHIFT + 1) as usize;
    for ty in 0..rows {
        for tx in 0..cols {
            let (x0, y0) = (tx * TILE, ty * TILE);
            let (x1, y1) = ((x0 + TILE).min(reference.w), (y0 + TILE).min(reference.h));
            let mut printed = 0usize;
            let mut samples = 0usize;
            for y in (y0..y1).step_by(2) {
                for x in (x0..x1).step_by(2) {
                    samples += 1;
                    printed += usize::from(reference.get(x, y) < 0.6);
                }
            }
            // Needs enough printed detail to lock on to.
            if printed * 50 < samples {
                continue;
            }
            let mut cost = vec![f64::MAX; n * n];
            for dy in -SHIFT..=SHIFT {
                for dx in -SHIFT..=SHIFT {
                    let mut c = 0.0f64;
                    for y in (y0..y1).step_by(2) {
                        let sy = y as i64 + dy;
                        if sy < 0 || sy >= scan.h as i64 {
                            c += 1.0;
                            continue;
                        }
                        for x in (x0..x1).step_by(2) {
                            let sx = x as i64 + dx;
                            let s = if sx < 0 || sx >= scan.w as i64 {
                                1.0
                            } else {
                                scan.get(sx as usize, sy as usize)
                            };
                            c += f64::from((reference.get(x, y) - s).abs());
                        }
                    }
                    cost[((dy + SHIFT) as usize) * n + (dx + SHIFT) as usize] = c;
                }
            }
            let (bi, _) = cost
                .iter()
                .enumerate()
                .min_by(|a, b| a.1.total_cmp(b.1))
                .unwrap_or((n * n / 2, &0.0));
            let (bx, by) = (bi % n, bi / n);
            let frac = |l: f64, m: f64, r: f64| {
                let den = l - 2.0 * m + r;
                if den.abs() < 1e-9 {
                    0.0
                } else {
                    (0.5 * (l - r) / den).clamp(-0.5, 0.5)
                }
            };
            let fx = if bx > 0 && bx + 1 < n {
                frac(
                    cost[by * n + bx - 1],
                    cost[by * n + bx],
                    cost[by * n + bx + 1],
                )
            } else {
                0.0
            };
            let fy = if by > 0 && by + 1 < n {
                frac(
                    cost[(by - 1) * n + bx],
                    cost[by * n + bx],
                    cost[(by + 1) * n + bx],
                )
            } else {
                0.0
            };
            d[ty * cols + tx] =
                Some((bx as f64 - SHIFT as f64 + fx, by as f64 - SHIFT as f64 + fy));
        }
    }
    // Tiles without detail take the mean of the others; then a 3×3 median
    // per component removes single bad tiles.
    let known: Vec<(f64, f64)> = d.iter().flatten().copied().collect();
    let mean = if known.is_empty() {
        (0.0, 0.0)
    } else {
        (
            known.iter().map(|v| v.0).sum::<f64>() / known.len() as f64,
            known.iter().map(|v| v.1).sum::<f64>() / known.len() as f64,
        )
    };
    let filled: Vec<(f64, f64)> = d.iter().map(|v| v.unwrap_or(mean)).collect();
    let mut smooth = filled.clone();
    for ty in 0..rows {
        for tx in 0..cols {
            let mut xs = Vec::new();
            let mut ys = Vec::new();
            for yy in ty.saturating_sub(1)..=(ty + 1).min(rows - 1) {
                for xx in tx.saturating_sub(1)..=(tx + 1).min(cols - 1) {
                    let v = filled[yy * cols + xx];
                    xs.push(v.0);
                    ys.push(v.1);
                }
            }
            xs.sort_by(f64::total_cmp);
            ys.sort_by(f64::total_cmp);
            smooth[ty * cols + tx] = (xs[xs.len() / 2], ys[ys.len() / 2]);
        }
    }
    ShiftField {
        cols,
        rows,
        d: smooth,
    }
}

/// Pixels clearly coloured in the scan where the PDF has no colour within
/// the halo.
fn colour_ink(reference: &Rgb, scan: &Rgb) -> Mask {
    let ref_chroma = Gray {
        w: reference.w,
        h: reference.h,
        v: reference.v.iter().map(|&c| 1.0 - chroma(c)).collect(),
    }
    .min_filter(HALO);
    let mut m = Mask::new(scan.w, scan.h);
    for (i, c) in scan.v.iter().enumerate() {
        let near_colour = 1.0 - ref_chroma.v[i];
        m.v[i] = chroma(*c) > 0.2 && luma(*c) < 0.85 && near_colour < 0.08;
    }
    m
}

fn ink_mask(reference: &Rgb, rg: &Gray, scan: &Rgb, outside: &Mask) -> Mask {
    let rmin = rg.min_filter(HALO);
    let colour = colour_ink(reference, scan);
    let mut m = Mask::new(scan.w, scan.h);
    for (i, c) in scan.v.iter().enumerate() {
        let l = luma(*c);
        m.v[i] = !outside.v[i] && ((rmin.v[i] - l > 0.28 && l < 0.75) || colour.v[i]);
    }
    // Drop dust: specks under 0.3 mm². Drop the desk too, where it shows as a
    // strip along the edge of the page.
    let ppm = DPI / 25.4;
    let strip = (6.0 * ppm) as usize;
    let near = (1.5 * ppm) as usize;
    let along_edge = |c: &Component| {
        let touches = c.x0 < near || c.y0 < near || c.x1 + near >= m.w || c.y1 + near >= m.h;
        let inner = |&&i: &&usize| {
            let (x, y) = (i % m.w, i / m.w);
            x >= strip && y >= strip && x + strip < m.w && y + strip < m.h
        };
        touches && c.pixels.iter().filter(inner).count() * 20 < c.area
    };
    let min_area = (0.3 * ppm * ppm) as usize;
    let mut clean = Mask::new(m.w, m.h);
    for c in components(&m, usize::MAX) {
        if c.area >= min_area && !along_edge(&c) {
            for &p in &c.pixels {
                clean.v[p] = true;
            }
        }
    }
    clean
}

fn cut_ink(mask: &Mask, scan: &Rgb, pb: &PageBox) -> Option<Ink> {
    let (w, h) = (mask.w, mask.h);
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if mask.v[y * w + x] {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    if x0 == usize::MAX {
        return None;
    }
    let ppm = DPI / 25.4;
    let pad = (1.5 * ppm) as usize;
    let (x0, y0) = (x0.saturating_sub(pad), y0.saturating_sub(pad));
    let (x1, y1) = ((x1 + pad).min(w - 1), (y1 + pad).min(h - 1));
    let (cw, ch) = (x1 - x0 + 1, y1 - y0 + 1);
    let soft = mask.dilate(1);
    let mut rgba = vec![0u8; cw * ch * 4];
    for y in 0..ch {
        for x in 0..cw {
            let i = (y0 + y) * w + (x0 + x);
            if !soft.v[i] {
                continue;
            }
            let c = scan.v[i];
            let a = ((1.0 - luma(c)) / 0.5).clamp(0.0, 1.0);
            let o = (y * cw + x) * 4;
            for k in 0..3 {
                rgba[o + k] = (c[k].clamp(0.0, 1.0) * 255.0).round() as u8;
            }
            rgba[o + 3] = (a * 255.0).round() as u8;
        }
    }
    let page_area = (w * h) as f64;
    Some(Ink {
        x_mm: x0 as f64 / ppm,
        y_mm: y0 as f64 / ppm,
        w_mm: cw as f64 / ppm,
        h_mm: ch as f64 / ppm,
        page_share: (cw * ch) as f64 / page_area,
        width_px: cw,
        height_px: ch,
        rgba,
        page_width_mm: pb.width_mm(),
        page_height_mm: pb.height_mm(),
    })
}

/// Marks over print and missing print.
fn tamper(
    rg: &Gray,
    wg: &Gray,
    colour: &Mask,
    outside: &Mask,
    marks: Option<&[(f64, f64); 4]>,
) -> Vec<Finding> {
    let ppm = DPI / 25.4;
    // The corner marks are not content: a thumb or a fold over one is fine.
    let mut skip = outside.dilate(4);
    let r = (2.5 * ppm) as i64;
    for &(mx, my) in marks.into_iter().flatten() {
        for y in (my as i64 - r).max(0)..(my as i64 + r).min(skip.h as i64) {
            for x in (mx as i64 - r).max(0)..(mx as i64 + r).min(skip.w as i64) {
                skip.v[y as usize * skip.w + x as usize] = true;
            }
        }
    }
    let printed = rg.threshold(0.6);
    let solid = rg.threshold(0.4);
    let dark = wg.threshold(0.55);
    let present = wg.threshold(0.7);
    let zone = printed.dilate((1.5 * ppm) as usize);
    let near_print = printed.dilate(2);
    let inside = skip;
    // Added: dark in the scan, not printed, plus coloured ink on print.
    let added = dark
        .and_not(&near_print)
        .or(&colour.and(&near_print))
        .and_not(&inside);
    // Missing: solid print with nothing dark nearby in the scan.
    let missing = solid.and_not(&present.dilate(2)).and_not(&inside);
    let mut out = Vec::new();
    // Group nearby pieces: a strike-through is cut up by the letters into
    // short pieces between them, up to a word space (about 2 mm) apart.
    let join = (1.5 * ppm) as usize;
    for (mask, kind, min_mm2, gap) in [
        (&added, FindingKind::MarksOverPrint, 1.0, join),
        (&missing, FindingKind::PrintMissing, 0.4, 3),
    ] {
        for g in components(&mask.dilate(gap), usize::MAX) {
            let px: Vec<usize> = g.pixels.iter().copied().filter(|&i| mask.v[i]).collect();
            let area_mm2 = px.len() as f64 / (ppm * ppm);
            if area_mm2 < min_mm2 {
                continue;
            }
            let kind = if kind == FindingKind::MarksOverPrint {
                let in_zone = px.iter().filter(|&&i| zone.v[i]).count();
                if in_zone * 10 >= px.len() * 6 {
                    FindingKind::MarksOverPrint
                } else if in_zone > 0 {
                    FindingKind::InkTouchesPrint
                } else {
                    continue;
                }
            } else {
                kind
            };
            out.push(Finding {
                kind,
                x_mm: g.x0 as f64 / ppm,
                y_mm: g.y0 as f64 / ppm,
                w_mm: g.width() as f64 / ppm,
                h_mm: g.height() as f64 / ppm,
                area_mm2,
            });
            if out.len() >= 200 {
                return out;
            }
        }
    }
    out
}
