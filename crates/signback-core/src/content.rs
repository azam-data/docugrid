//! Lining a scan up with a PDF page by what is printed on it, for PDFs
//! without corner marks (Phase 16).
//!
//! 1. **Points.** On the page, drawn at 75 dpi, and on the scan in several
//!    sizes, the corners of the print are picked out, spread over the page.
//!    Each is described by 256 light/dark comparisons in the 10 mm around
//!    it, turned to the way its print leans (the ORB method), so it is known
//!    again on a turned, resized or shaded picture.
//! 2. **Agreement.** Every point of the page gets its closest look-alike on
//!    the scan. Text repeats itself, so many of these pairs are wrong; pairs
//!    drawn at random each give a way to lay the page on the scan, and the
//!    one that most other pairs agree with wins.
//! 3. **Tightening.** The page is laid on the scan that way, cut into tiles,
//!    and each printed tile is moved to where it fits best; the map is
//!    fitted again to those. How far the print spreads decides what may be
//!    fitted: perspective only when it covers most of the page.
//! 4. **Pages alike.** Forms and templates repeat from page to page. Pages
//!    that fit about as well are compared with the scan only where they
//!    differ from each other.
//! 5. **Doubt.** Too few pairs, too few tiles that fit, print in one small
//!    spot, a map no scanner or camera makes, or two pages that fit alike:
//!    each is refused with its reason. Nothing is guessed.

use crate::analyse::{MIN_MATCH, TileShift, match_score, normalise, tile_shifts, warp};
use crate::geom::Homography;
use crate::raster::{Gray, Mask, Rgb};
use crate::reference::{Exported, PageBox};
use crate::{SignbackError, Spot};

/// Resolution the points of a page are picked at.
const DPI: f64 = 75.0;
/// Resolution the map is tightened at.
const FINE_DPI: f64 = 100.0;
/// Radius of the area that describes a point, pixels.
const REACH: i64 = 15;
/// Most points of a page.
const POINTS: usize = 1000;
/// Sizes of the scan tried: its longer side over the page's.
const SIZES: [f64; 6] = [0.85, 1.02, 1.22, 1.47, 1.76, 2.1];
/// Bits of 256 that may differ between two looks at one point.
const MAX_BITS: u32 = 70;
/// Pairs that must agree on a map.
const MIN_PAIRS: usize = 18;
/// Printed tiles that must fit, and their share of all printed tiles.
const MIN_TILES: usize = 5;
const MIN_TILE_SHARE: f64 = 0.6;
/// Pages whose matches are this close are compared where they differ.
const CLOSE: f64 = 0.1;

/// Where a page lies on the scan.
#[derive(Debug, Clone)]
pub(crate) struct Placed {
    pub page: usize,
    /// From page pixels at 200 dpi to scan pixels.
    pub map: Homography,
    /// Quarter turns clockwise of the page in the picture.
    pub turn: usize,
    /// Centres of the tiles that were found on the scan, mm.
    pub held: Vec<(f64, f64)>,
}

struct Point {
    x: f64,
    y: f64,
    /// Way the print leans, radians.
    lean: f64,
    /// Size of a pixel, in pixels of the picture that was asked about.
    size: f64,
    bits: [u64; 4],
}

/// Finds which of `pages` the scan shows and where it lies.
///
/// # Errors
/// [`SignbackError::NoMatch`] when no page fits, [`SignbackError::Alike`]
/// when more than one does.
pub(crate) fn place(pdf: &Exported, scan: &Rgb, pages: &[usize]) -> Result<Placed, SignbackError> {
    let long = |b: PageBox| b.width_mm().max(b.height_mm()) / 25.4 * DPI;
    let longest = pages
        .iter()
        .filter_map(|&p| pdf.page_box(p))
        .map(long)
        .fold(0.0, f64::max);
    let seen = scan_points(&scan.gray(), longest);

    // Each page on its own: on as many cores as there are, since a long PDF
    // has every page drawn and compared.
    let first_look = |p: usize| -> Look {
        let Some(page) = pdf.render(p, DPI) else {
            return Look::Gone;
        };
        let page = page.gray();
        let points = points(&page, POINTS, 1.0);
        if points.len() < MIN_PAIRS {
            return Look::Empty;
        }
        match agree(&pairs(&points, &seen), page.w as f64, page.h as f64) {
            Some((n, map)) => Look::Fits(n, map),
            None => Look::Gone,
        }
    };
    let looks = on_cores(pages, |&p| first_look(p));
    let empty = looks.iter().filter(|l| matches!(l, Look::Empty)).count();
    let mut first: Vec<(usize, usize, Homography)> = pages
        .iter()
        .zip(looks)
        .filter_map(|(&p, l)| match l {
            Look::Fits(n, map) => Some((n, p, map)),
            _ => None,
        })
        .collect();
    if empty == pages.len() {
        return Err(no_match(match pages {
            [p] => format!(
                "page {} of this PDF has too little print on it to line a scan up with, and no \
                 corner marks",
                p + 1
            ),
            _ => "the pages of this PDF have too little print on them to line a scan up with, \
                  and no corner marks"
                .into(),
        }));
    }
    first.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let most = first.first().map_or(0, |f| f.0);
    // Pages made from one template share most of their print: those that
    // come close are compared in full.
    first.retain(|f| f.0 * 2 >= most);
    first.truncate(6);

    let tightened = on_cores(&first, |(_, p, map)| {
        tighten(pdf, scan, *p, map, &[8, 5, 3])
    });
    let mut doubt = None;
    let mut fits: Vec<Fit> = Vec::new();
    for t in tightened {
        match t {
            Ok(fit) => fits.push(fit),
            Err(e) => doubt = doubt.or(Some(e)),
        }
    }
    fits.sort_by(|a, b| b.score.total_cmp(&a.score));
    let Some(best) = fits.first().map(|f| f.score) else {
        return Err(doubt.unwrap_or_else(|| {
            no_match(format!(
                "the print on the scan was not found on {} of this PDF, so it can't be lined up. \
                 Scan the whole page flat and in focus, and check that it was printed from this PDF",
                named(pages)
            ))
        }));
    };
    fits.retain(|f| f.score > best - CLOSE);
    // The page that no other one is as likely as.
    let unbeaten: Vec<usize> = (0..fits.len())
        .filter(|&i| (0..fits.len()).all(|j| i == j || !fits[j].beats(&fits[i])))
        .collect();
    match unbeaten[..] {
        [i] => Ok(fits.swap_remove(i).placed),
        _ => {
            let mut alike: Vec<usize> = match unbeaten[..] {
                [] => (0..fits.len()).collect(),
                _ => unbeaten,
            };
            for i in &mut alike {
                *i = fits[*i].placed.page;
            }
            alike.sort_unstable();
            Err(SignbackError::Alike(alike))
        }
    }
}

/// What the first look at a page found.
enum Look {
    Gone,
    Empty,
    Fits(usize, Homography),
}

/// `f` of each of `items`, in their order, on up to 8 cores.
fn on_cores<I: Sync, T: Send>(items: &[I], f: impl Fn(&I) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .clamp(1, 8)
        .min(items.len());
    if threads <= 1 {
        return items.iter().map(f).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut done: Vec<(usize, T)> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(item) = items.get(i) else {
                            return mine;
                        };
                        mine.push((i, f(item)));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    });
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

/// A page laid on the scan.
struct Fit {
    score: f64,
    placed: Placed,
    /// The page and the straightened scan at [`FINE_DPI`].
    page: Gray,
    laid: Gray,
}

impl Fit {
    /// The scan shows this page and not `other`, going by the print that
    /// only one of them has.
    fn beats(&self, other: &Self) -> bool {
        if (self.page.w, self.page.h) != (other.page.w, other.page.h) {
            return self.score > other.score;
        }
        let (mine, theirs) = (self.page.threshold(0.5), other.page.threshold(0.5));
        let only_mine = mine.and_not(&theirs.dilate(2));
        let only_theirs = theirs.and_not(&mine.dilate(2));
        let there = self.laid.threshold(0.65).dilate(1);
        let share = |m: &Mask, none: f64| match m.count() {
            // Less than a letter or two.
            0..12 => none,
            n => m.and(&there).count() as f64 / n as f64,
        };
        let (own, foreign) = (share(&only_mine, 1.0), share(&only_theirs, 0.0));
        let differ = only_mine.count().max(only_theirs.count()) >= 12;
        differ && own >= 0.6 && foreign <= 0.4
    }
}

fn no_match(m: String) -> SignbackError {
    SignbackError::NoMatch(m)
}

fn named(pages: &[usize]) -> String {
    match pages {
        [p] => format!("page {}", p + 1),
        _ => "any page".into(),
    }
}

// ---- By hand ---------------------------------------------------------------

/// Most a spot given by hand may be off from where the print puts it, mm.
const SPOT_OFF_MM: f64 = 5.0;
/// Least distance of a spot from another one, and from the line through two
/// others, mm: closer, they can't show how the page lies.
const SPOT_SPREAD_MM: f64 = 15.0;

/// Lays page `p` on the scan by `spots` that a person matched, then tightens
/// and checks it by the print as [`place`] does. `scale` is the size of
/// `scan` against the picture the spots were given on.
///
/// # Errors
/// [`SignbackError::Spots`] when the spots can't be used or the print does
/// not agree with them; the person may pick them again.
pub(crate) fn place_by_hand(
    pdf: &Exported,
    scan: &Rgb,
    scale: f64,
    p: usize,
    spots: &[Spot],
) -> Result<Placed, SignbackError> {
    let bad = SignbackError::Spots;
    let n = p + 1;
    if !(3..=4).contains(&spots.len()) {
        return Err(bad(format!(
            "give 3 or 4 spots to line a scan up by hand, not {}",
            spots.len()
        )));
    }
    let pb = pdf
        .page_box(p)
        .ok_or_else(|| SignbackError::Pdf(format!("the PDF has no page {n}")))?;
    let (wmm, hmm) = (pb.width_mm(), pb.height_mm());
    let (sw, sh) = (scan.w as f64 / scale, scan.h as f64 / scale);
    for (i, s) in spots.iter().enumerate() {
        let k = i + 1;
        if ![s.page_x_mm, s.page_y_mm, s.scan_x, s.scan_y]
            .iter()
            .all(|v| v.is_finite())
        {
            return Err(bad(format!("spot {k} has a value that is not a number")));
        }
        if !(0.0..=wmm).contains(&s.page_x_mm) || !(0.0..=hmm).contains(&s.page_y_mm) {
            return Err(bad(format!(
                "spot {k} is off page {n}: page_x_mm goes from 0 to {wmm:.0} and page_y_mm from 0 \
                 to {hmm:.0}"
            )));
        }
        if !(0.0..=sw).contains(&s.scan_x) || !(0.0..=sh).contains(&s.scan_y) {
            return Err(bad(format!(
                "spot {k} is off the scan: scan_x goes from 0 to {sw:.0} and scan_y from 0 to \
                 {sh:.0} pixels"
            )));
        }
    }
    let page_mm: Vec<(f64, f64)> = spots.iter().map(|s| (s.page_x_mm, s.page_y_mm)).collect();
    if let Some(m) = crowded(&page_mm) {
        return Err(bad(format!(
            "{m}, so the spots can't show how the page lies. Spread them out over the page, near \
             the corners of the print"
        )));
    }
    let k = DPI / 25.4;
    let from: Vec<_> = page_mm.iter().map(|&(x, y)| (x * k, y * k)).collect();
    let to: Vec<_> = spots
        .iter()
        .map(|s| (s.scan_x * scale, s.scan_y * scale))
        .collect();
    let laid_wrong = || {
        bad(
            "these spots would lay the page on the scan mirrored, bent or stretched. Check that \
             each spot on the scan is the same place as its spot on the page"
                .into(),
        )
    };
    let map = Homography::fit(&from, &to).ok_or_else(laid_wrong)?;
    turn_of(&map, wmm * k, hmm * k).ok_or_else(laid_wrong)?;
    // The spots are as exact as a click: a wider first search.
    let fit = tighten(pdf, scan, p, &map, &[16, 8, 5, 3]).map_err(|e| match e {
        SignbackError::NoMatch(m) => bad(format!(
            "lined up by these spots, {m}. If the scan is of this page, pick the spots again, \
             more exactly"
        )),
        other => other,
    })?;
    let map = &fit.placed.map;
    let k = crate::analyse::DPI / 25.4;
    for (i, s) in spots.iter().enumerate() {
        let (x, y) = (s.page_x_mm * k, s.page_y_mm * k);
        let at = map.apply(x, y);
        let next = map.apply(x + k, y);
        let per_mm = (next.0 - at.0).hypot(next.1 - at.1);
        let off = (at.0 - s.scan_x * scale).hypot(at.1 - s.scan_y * scale) / per_mm;
        if off > SPOT_OFF_MM {
            return Err(bad(format!(
                "spot {} is about {off:.0} mm from where the print puts it on the scan. Pick it \
                 again, on a sharp corner of the print such as the start of a line or the corner \
                 of a table",
                i + 1
            )));
        }
    }
    Ok(fit.placed)
}

/// What is wrong with spots that lie too close together or on one line.
fn crowded(spots: &[(f64, f64)]) -> Option<String> {
    let far = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1);
    for i in 0..spots.len() {
        for j in i + 1..spots.len() {
            if far(spots[i], spots[j]) < SPOT_SPREAD_MM {
                return Some(format!(
                    "spots {} and {} are less than {SPOT_SPREAD_MM:.0} mm apart on the page",
                    i + 1,
                    j + 1
                ));
            }
        }
    }
    for i in 0..spots.len() {
        for j in i + 1..spots.len() {
            for l in (0..spots.len()).filter(|&l| l != i && l != j) {
                let (a, b, c) = (spots[i], spots[j], spots[l]);
                let cross = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
                if cross.abs() / far(a, b) < SPOT_SPREAD_MM {
                    return Some(format!(
                        "spot {} is almost on the line through spots {} and {}",
                        l + 1,
                        i + 1,
                        j + 1
                    ));
                }
            }
        }
    }
    None
}

// ---- Points ----------------------------------------------------------------

fn scan_points(scan: &Gray, page_long: f64) -> Vec<Point> {
    let long = scan.w.max(scan.h) as f64;
    // A picture is not blown up by more than half: that adds nothing.
    let sizes: Vec<f64> = SIZES
        .into_iter()
        .filter(|size| long / (page_long * size) >= 0.65)
        .collect();
    let each = on_cores(&sizes, |&size| {
        let step = long / (page_long * size);
        let most = (POINTS as f64 * 1.3 * size * size) as usize;
        points(&resized(scan, step), most, step)
    });
    each.into_iter().flatten().collect()
}

/// `img` with `step` of its pixels to each new one, averaged.
fn resized(img: &Gray, step: f64) -> Gray {
    let w = ((img.w as f64 / step) as usize).max(1);
    let h = ((img.h as f64 / step) as usize).max(1);
    let span = |i: usize, n: usize| {
        let a = ((i as f64 * step) as usize).min(n - 1);
        let b = (((i + 1) as f64 * step).ceil() as usize).clamp(a + 1, n);
        (a, b)
    };
    let mut v = Vec::with_capacity(w * h);
    for y in 0..h {
        let (y0, y1) = span(y, img.h);
        for x in 0..w {
            let (x0, x1) = span(x, img.w);
            let sum: f32 = (y0..y1)
                .map(|yy| img.v[yy * img.w + x0..yy * img.w + x1].iter().sum::<f32>())
                .sum();
            v.push(sum / ((y1 - y0) * (x1 - x0)) as f32);
        }
    }
    Gray { w, h, v }
}

/// Mean over the (2r+1)² square around each pixel.
fn blurred(img: &Gray, r: usize) -> Gray {
    /// One pass along `lines` lines of `n` pixels; `at` gives a pixel's place.
    fn pass(
        src: &[f32],
        n: usize,
        lines: usize,
        r: usize,
        at: impl Fn(usize, usize) -> usize,
    ) -> Vec<f32> {
        let mut out = vec![0.0f32; src.len()];
        for l in 0..lines {
            let mut sum = 0.0f64;
            let mut count = 0.0f64;
            for i in 0..r.min(n) {
                sum += f64::from(src[at(l, i)]);
                count += 1.0;
            }
            for i in 0..n {
                if i + r < n {
                    sum += f64::from(src[at(l, i + r)]);
                    count += 1.0;
                }
                if i > r {
                    sum -= f64::from(src[at(l, i - r - 1)]);
                    count -= 1.0;
                }
                out[at(l, i)] = (sum / count) as f32;
            }
        }
        out
    }
    let (w, h) = (img.w, img.h);
    let across = pass(&img.v, w, h, r, |y, x| y * w + x);
    let v = pass(&across, h, w, r, |x, y| y * w + x);
    Gray { w, h, v }
}

/// The corners of the print in `img`, at most about `most`, the strongest of
/// each part of the picture; `size` is noted on each and scales its place.
fn points(img: &Gray, most: usize, size: f64) -> Vec<Point> {
    let edge = REACH as usize + 6;
    let (w, h) = (img.w, img.h);
    if w <= 2 * edge || h <= 2 * edge {
        return Vec::new();
    }
    let soft = blurred(img, 1);
    // How much the light changes in both directions (the smaller eigenvalue
    // of the structure tensor).
    let mut xx = Gray {
        w,
        h,
        v: vec![0.0; w * h],
    };
    let (mut yy, mut xy) = (xx.clone(), xx.clone());
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let i = y * w + x;
            let dx = soft.v[i + 1] - soft.v[i - 1];
            let dy = soft.v[i + w] - soft.v[i - w];
            xx.v[i] = dx * dx;
            yy.v[i] = dy * dy;
            xy.v[i] = dx * dy;
        }
    }
    let [xx, yy, xy] = [xx, yy, xy].map(|g| blurred(&g, 2));
    let strength: Vec<f32> = (0..w * h)
        .map(|i| {
            let (a, b, c) = (xx.v[i], yy.v[i], xy.v[i]);
            0.5 * (a + b) - (0.25 * (a - b) * (a - b) + c * c).sqrt()
        })
        .collect();
    let mut found: Vec<(f32, usize, usize)> = Vec::new();
    for y in edge..h - edge {
        for x in edge..w - edge {
            let s = strength[y * w + x];
            if s < 4e-4 {
                continue;
            }
            let top = (y - 2..=y + 2).all(|yy| {
                (x - 2..=x + 2).all(|xx| {
                    let o = strength[yy * w + xx];
                    o < s || (o == s && (yy, xx) >= (y, x))
                })
            });
            if top {
                found.push((s, x, y));
            }
        }
    }
    // The same number from every part, so that one dense table doesn't take
    // them all.
    const PARTS: usize = 10;
    let mut parts: Vec<Vec<(f32, usize, usize)>> = vec![Vec::new(); PARTS * PARTS];
    for f in found {
        parts[f.2 * PARTS / h * PARTS + f.1 * PARTS / w].push(f);
    }
    let used = parts.iter().filter(|p| !p.is_empty()).count().max(1);
    let each = most.div_ceil(used);
    let smooth = blurred(img, 2);
    let mut out = Vec::new();
    for mut part in parts {
        part.sort_by(|a, b| b.0.total_cmp(&a.0));
        part.truncate(each);
        for (_, x, y) in part {
            let lean = lean(&smooth, x, y);
            out.push(Point {
                x: (x as f64 + 0.5) * size,
                y: (y as f64 + 0.5) * size,
                lean,
                size,
                bits: describe(&smooth, x, y, lean),
            });
        }
    }
    out
}

/// The way from a point to the middle of the ink around it.
fn lean(img: &Gray, x: usize, y: usize) -> f64 {
    let (mut mx, mut my) = (0.0f64, 0.0f64);
    for dy in -REACH..=REACH {
        for dx in -REACH..=REACH {
            if dx * dx + dy * dy <= REACH * REACH {
                let p = img.get((x as i64 + dx) as usize, (y as i64 + dy) as usize);
                mx -= dx as f64 * f64::from(p);
                my -= dy as f64 * f64::from(p);
            }
        }
    }
    my.atan2(mx)
}

/// The pairs of spots compared, the same on every machine.
fn spots() -> &'static [[(f64, f64); 2]; 256] {
    static SPOTS: std::sync::OnceLock<[[(f64, f64); 2]; 256]> = std::sync::OnceLock::new();
    SPOTS.get_or_init(|| {
        let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
        let mut spot = || loop {
            // Denser near the middle.
            let mut one = || (dice.unit() + dice.unit() + dice.unit()) / 1.5 - 1.0;
            let p = (one() * REACH as f64, one() * REACH as f64);
            if p.0.hypot(p.1) <= REACH as f64 - 1.0 {
                return p;
            }
        };
        std::array::from_fn(|_| [spot(), spot()])
    })
}

fn describe(img: &Gray, x: usize, y: usize, lean: f64) -> [u64; 4] {
    let (s, c) = lean.sin_cos();
    let at = |(u, v): (f64, f64)| {
        let px = (x as f64 + c * u - s * v).round() as usize;
        let py = (y as f64 + s * u + c * v).round() as usize;
        img.get(px, py)
    };
    let mut bits = [0u64; 4];
    for (i, [a, b]) in spots().iter().enumerate() {
        if at(*a) < at(*b) {
            bits[i / 64] |= 1 << (i % 64);
        }
    }
    bits
}

/// A small random number maker, so that the same files always give the same
/// answer.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

// ---- Agreement -------------------------------------------------------------

struct Pair {
    page: (f64, f64),
    scan: (f64, f64),
    /// Size and turn of the scan's print against the page's, as this pair
    /// alone has it.
    size: f64,
    turn: f64,
}

fn pairs(page: &[Point], scan: &[Point]) -> Vec<Pair> {
    page.iter()
        .filter_map(|p| {
            // The closest look-alike; a point is left as soon as it is
            // further than the closest so far.
            let mut best: Option<(u32, &Point)> = None;
            for s in scan {
                let most = best.map_or(u32::MAX, |b| b.0);
                let mut bits = 0;
                for k in 0..4 {
                    bits += (p.bits[k] ^ s.bits[k]).count_ones();
                    if bits >= most {
                        break;
                    }
                }
                if bits < most {
                    best = Some((bits, s));
                }
            }
            let (bits, s) = best?;
            (bits <= MAX_BITS).then_some(Pair {
                page: (p.x, p.y),
                scan: (s.x, s.y),
                size: s.size,
                turn: s.lean - p.lean,
            })
        })
        .collect()
}

/// The smallest difference between two angles, radians.
fn apart(a: f64, b: f64) -> f64 {
    use std::f64::consts::{PI, TAU};
    ((a - b + PI).rem_euclid(TAU) - PI).abs()
}

/// The map from the page to the scan that most pairs agree with, and how
/// many do.
fn agree(pairs: &[Pair], w: f64, h: f64) -> Option<(usize, Homography)> {
    const TRIES: usize = 60_000;
    /// Page pixels a pair may be off, before perspective is fitted.
    const NEAR: f64 = 9.0;
    if pairs.len() < MIN_PAIRS {
        return None;
    }
    let agreeing = |map: &Homography, size: f64, near: f64| -> Vec<usize> {
        let near = near * size;
        (0..pairs.len())
            .filter(|&i| {
                let (x, y) = map.apply(pairs[i].page.0, pairs[i].page.1);
                (x - pairs[i].scan.0).hypot(y - pairs[i].scan.1) <= near
            })
            .collect()
    };
    let mut dice = Dice(0x2545_f491_4f6c_dd1d);
    let mut best: (usize, Option<(Homography, f64)>) = (0, None);
    for _ in 0..TRIES {
        let (a, b) = (dice.below(pairs.len()), dice.below(pairs.len()));
        let (a, b) = (&pairs[a], &pairs[b]);
        let (px, py) = (b.page.0 - a.page.0, b.page.1 - a.page.1);
        let (sx, sy) = (b.scan.0 - a.scan.0, b.scan.1 - a.scan.1);
        let long = px.hypot(py);
        if long < 60.0 {
            continue;
        }
        // Cheap to see that most pairs of pairs can't both be right.
        let size = sx.hypot(sy) / long;
        let turn = sy.atan2(sx) - py.atan2(px);
        if [a, b]
            .iter()
            .any(|p| !(0.75..1.33).contains(&(size / p.size)) || apart(turn, p.turn) > 0.45)
        {
            continue;
        }
        let (s, c) = turn.sin_cos();
        let (s, c) = (s * size, c * size);
        let map = Homography {
            m: [
                c,
                -s,
                a.scan.0 - c * a.page.0 + s * a.page.1,
                s,
                c,
                a.scan.1 - s * a.page.0 - c * a.page.1,
                0.0,
                0.0,
                1.0,
            ],
        };
        let n = agreeing(&map, size, NEAR).len();
        if n > best.0 {
            best = (n, Some((map, size)));
        }
    }
    let (mut map, size) = best.1?;
    let mut count = best.0;
    for near in [14.0, 10.0, 6.0, 4.0, 4.0] {
        let with = agreeing(&map, size, near);
        let from: Vec<_> = with.iter().map(|&i| pairs[i].page).collect();
        let to: Vec<_> = with.iter().map(|&i| pairs[i].scan).collect();
        map = fit(&from, &to, w, h)?;
        count = agreeing(&map, size, near).len();
    }
    (count >= MIN_PAIRS).then_some((count, map))
}

/// A map from `from` (on a page of `w` × `h`) to `to`, as free as the spread
/// of the points allows: one fitted with perspective to points in one spot
/// goes far wrong away from it.
fn fit(from: &[(f64, f64)], to: &[(f64, f64)], w: f64, h: f64) -> Option<Homography> {
    let spread = |v: fn(&(f64, f64)) -> f64| {
        let (lo, hi) = from
            .iter()
            .map(v)
            .fold((f64::MAX, f64::MIN), |(l, h), x| (l.min(x), h.max(x)));
        hi - lo
    };
    let least = (spread(|p| p.0) / w).min(spread(|p| p.1) / h);
    if least > 0.5 && from.len() >= 12 {
        Homography::fit(from, to)
    } else if least > 0.3 && from.len() >= 8 {
        Homography::affine(from, to)
    } else {
        Homography::similar(from, to)
    }
}

// ---- Tightening ------------------------------------------------------------

/// `reaches` are the widths searched around each tile, pixels at
/// [`FINE_DPI`], one round each.
fn tighten(
    pdf: &Exported,
    scan: &Rgb,
    p: usize,
    map: &Homography,
    reaches: &[i64],
) -> Result<Fit, SignbackError> {
    let gone = || SignbackError::Pdf(format!("could not draw page {}", p + 1));
    let page = pdf.render(p, FINE_DPI).ok_or_else(gone)?.gray();
    let (w, h) = (page.w as f64, page.h as f64);
    let mut map = map.after_scaling(DPI / FINE_DPI);
    // The search gets narrower as the page falls into place.
    let mut reaches = reaches.iter().peekable();
    let (laid, tiles) = loop {
        let laid = normalise(&warp(scan, &map, page.w, page.h, None), &page).gray();
        let reach = reaches.next().copied().unwrap_or(3);
        let tiles = tile_shifts(&page, &laid, 60, reach);
        if reaches.peek().is_none() {
            break (laid, tiles);
        }
        let firm: Vec<&TileShift> = tiles.iter().filter(|t| t.fits && t.firm).collect();
        if firm.len() < MIN_TILES {
            break (laid, tiles);
        }
        let from: Vec<_> = firm.iter().map(|t| (t.x, t.y)).collect();
        let to: Vec<_> = firm
            .iter()
            .map(|t| map.apply(t.x + t.dx, t.y + t.dy))
            .collect();
        match fit(&from, &to, w, h) {
            Some(next) => map = next,
            None => break (laid, tiles),
        }
    };
    let score = match_score(&page, &laid);

    let held: Vec<&TileShift> = tiles.iter().filter(|t| t.fits).collect();
    let n = p + 1;
    if held.len() < MIN_TILES || (held.len() as f64) < MIN_TILE_SHARE * tiles.len() as f64 {
        return Err(no_match(format!(
            "the scan looks a little like page {n}, but only {} of the {} printed parts of the \
             page were found on it, so it can't be lined up safely. Check that it was printed \
             from this PDF, and scan the whole page flat and in focus",
            held.len(),
            tiles.len()
        )));
    }
    if score < MIN_MATCH {
        return Err(no_match(format!(
            "the scan does not look like page {n} of this PDF (match {:.0} %)",
            score * 100.0
        )));
    }
    let Some(turn) = turn_of(&map, w, h) else {
        return Err(no_match(format!(
            "page {n} could only be laid on the scan bent or stretched, so it can't be lined up \
             safely. Scan the page flat, or take the photo from straight above"
        )));
    };
    let mm = 25.4 / FINE_DPI;
    let placed = Placed {
        page: p,
        map: map.after_scaling(FINE_DPI / crate::analyse::DPI),
        turn,
        held: held.iter().map(|t| (t.x * mm, t.y * mm)).collect(),
    };
    Ok(Fit {
        score,
        placed,
        page,
        laid,
    })
}

/// How a page of `w` × `h` is turned by `map`, in quarter turns; `None` when
/// the map is not one that a scan or a photo from above makes.
fn turn_of(map: &Homography, w: f64, h: f64) -> Option<usize> {
    let [a, b, c, d] = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)].map(|(x, y)| map.apply(x, y));
    let side = |p: (f64, f64), q: (f64, f64)| (q.0 - p.0, q.1 - p.1);
    let len = |v: (f64, f64)| v.0.hypot(v.1);
    let sides = [
        (side(a, b), w),
        (side(b, c), h),
        (side(c, d), w),
        (side(d, a), h),
    ];
    let sizes = sides.map(|(v, l)| len(v) / l);
    let most = sizes.iter().copied().fold(f64::MIN, f64::max);
    let least = sizes.iter().copied().fold(f64::MAX, f64::min);
    // Each corner turns the same way (not mirrored, not folded) and is close
    // to square.
    let square = (0..4).all(|i| {
        let (u, v) = (sides[i].0, sides[(i + 1) % 4].0);
        (u.0 * v.1 - u.1 * v.0) / (len(u) * len(v)) > 0.94
    });
    if !(square && least > 0.0 && most / least < 1.35) {
        return None;
    }
    let top = sides[0].0;
    let quarter = (top.1.atan2(top.0) / std::f64::consts::FRAC_PI_2).round() as i64;
    Some(quarter.rem_euclid(4) as usize)
}
