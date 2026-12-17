//! Finding the four 1 mm corner marks on a scan or photo.
//!
//! Each corner of the picture is searched (the outer 32 % of its width and
//! height). Dark pixels are those below half the paper brightness there.
//! A mark is a solid, roughly square blob of about the expected size with
//! empty paper around it; of those, the one nearest the picture's corner
//! wins. Its centre is the darkness-weighted centroid, which is accurate to
//! a fraction of a pixel.

use crate::MARK_SIZE_MM;
use crate::raster::{Mask, Rgb, components};

/// Share of the picture's width and height searched at each corner.
const WINDOW: f64 = 0.32;

/// Mark centres in scan pixels: top-left, top-right, bottom-left,
/// bottom-right of the picture. `None` where nothing mark-like was found.
pub type Corners = [Option<(f64, f64)>; 4];

/// Finds the marks. `page_long_mm` is the page's longer side, used to guess
/// the mark size in pixels (assuming the page fills most of the picture).
pub fn find_marks(scan: &Rgb, page_long_mm: f64) -> Corners {
    let g = scan.gray();
    let (w, h) = (g.w, g.h);
    let ppm = w.max(h) as f64 / page_long_mm;
    let side = f64::from(MARK_SIZE_MM) * ppm;
    let min_side = (0.35 * side).max(2.0);
    let max_side = 3.0 * side + 2.0;
    let ww = ((w as f64) * WINDOW) as usize;
    let wh = ((h as f64) * WINDOW) as usize;
    let mut out: Corners = [None; 4];
    for (k, slot) in out.iter_mut().enumerate() {
        let ox = if k % 2 == 0 { 0 } else { w - ww };
        let oy = if k < 2 { 0 } else { h - wh };
        // Paper brightness: 90th percentile of the window.
        let mut hist = [0usize; 256];
        for y in oy..oy + wh {
            for x in ox..ox + ww {
                hist[(g.get(x, y).clamp(0.0, 1.0) * 255.0) as usize] += 1;
            }
        }
        let paper = percentile(&hist, 0.9);
        if paper < 0.15 {
            continue;
        }
        let dark = 0.5 * paper;
        let mut mask = Mask::new(ww, wh);
        for y in 0..wh {
            for x in 0..ww {
                mask.v[y * ww + x] = g.get(ox + x, oy + y) < dark;
            }
        }
        let corner = (
            if k % 2 == 0 { 0.0 } else { ww as f64 },
            if k < 2 { 0.0 } else { wh as f64 },
        );
        let max_area = (max_side * max_side) as usize + 4;
        let mut best: Option<(f64, (f64, f64))> = None;
        for c in components(&mask, max_area) {
            let (bw, bh) = (c.width() as f64, c.height() as f64);
            if bw < min_side || bh < min_side || bw > max_side || bh > max_side {
                continue;
            }
            if bw.max(bh) / bw.min(bh) > 1.8 || (c.area as f64) < 0.5 * bw * bh {
                continue;
            }
            // Empty paper around it: a ring as wide as the mark.
            let m = bw.max(bh).ceil() as usize + 1;
            let (rx0, ry0) = (c.x0.saturating_sub(m), c.y0.saturating_sub(m));
            let (rx1, ry1) = ((c.x1 + m).min(ww - 1), (c.y1 + m).min(wh - 1));
            let mut ring_dark = 0usize;
            for y in ry0..=ry1 {
                for x in rx0..=rx1 {
                    ring_dark += usize::from(mask.v[y * ww + x]);
                }
            }
            let ring_area = (rx1 - rx0 + 1) * (ry1 - ry0 + 1) - c.width() * c.height();
            if (ring_dark - c.area) as f64 > 0.04 * ring_area as f64 + 1.0 {
                continue;
            }
            // Darkness-weighted centre.
            let (mut sx, mut sy, mut sw) = (0.0f64, 0.0f64, 0.0f64);
            for y in c.y0.saturating_sub(1)..=(c.y1 + 1).min(wh - 1) {
                for x in c.x0.saturating_sub(1)..=(c.x1 + 1).min(ww - 1) {
                    let wgt = f64::from((paper - g.get(ox + x, oy + y)).max(0.0));
                    sx += wgt * (x as f64 + 0.5);
                    sy += wgt * (y as f64 + 0.5);
                    sw += wgt;
                }
            }
            if sw <= 0.0 {
                continue;
            }
            let centre = (sx / sw, sy / sw);
            let d = (centre.0 - corner.0).hypot(centre.1 - corner.1);
            if best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, (centre.0 + ox as f64, centre.1 + oy as f64)));
            }
        }
        *slot = best.map(|(_, c)| c);
    }
    out
}

fn percentile(hist: &[usize; 256], p: f64) -> f32 {
    let total: usize = hist.iter().sum();
    let target = (total as f64 * p) as usize;
    let mut acc = 0;
    for (i, &n) in hist.iter().enumerate() {
        acc += n;
        if acc > target {
            return i as f32 / 255.0;
        }
    }
    1.0
}
