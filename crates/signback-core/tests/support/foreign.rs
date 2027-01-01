//! Sample PDFs that DocuGrid did not make (`tests/samples`), and scans and
//! photos of their pages.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation
)]

use signback_core::Exported;
use signback_core::geom::Homography;
use signback_core::raster::Rgb;

use crate::synth::{SCAN_DPI, px};

/// A letter from LibreOffice, US Letter, two pages.
pub const LETTER: &[u8] = include_bytes!("../samples/letter.pdf");
/// Forms from ReportLab, A4, fonts not embedded; see `samples/make.py`.
pub const FORMS: &[u8] = include_bytes!("../samples/forms.pdf");
/// Page 1 of `FORMS` drawn by Poppler at 150 dpi, so with other fonts than
/// the ones it is compared with, as from a printer.
pub const FORM_BY_POPPLER: &[u8] = include_bytes!("../samples/forms-p1-poppler.png");

/// Page `index` (0-based) of `pdf` on paper.
pub fn paper(pdf: &[u8], index: usize) -> Rgb {
    Exported::open(pdf)
        .unwrap()
        .render(index, SCAN_DPI)
        .unwrap()
}

/// A phone photo of `page` on a dark desk: turned by `quarter` quarter turns
/// and `degrees` more, seen from an angle (`tilt`, 0 to about 0.1), smaller
/// in the picture (`fill`), with uneven light, blur and noise.
pub fn photo(page: &Rgb, quarter: usize, degrees: f64, tilt: f64, fill: f64) -> Vec<u8> {
    let (w, h) = (page.w as f64, page.h as f64);
    let (cw, ch) = if quarter.is_multiple_of(2) {
        (w, h)
    } else {
        (h, w)
    };
    let (cw, ch) = (cw * 1.15, ch * 1.15);
    let turn = (quarter as f64 * 90.0 + degrees).to_radians();
    let (s, c) = turn.sin_cos();
    let corners = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)];
    let seen = corners.map(|(x, y)| {
        let (x, y) = ((x - w / 2.0) * fill, (y - h / 2.0) * fill);
        let (x, y) = (c * x - s * y, s * x + c * y);
        // The far edge is smaller.
        let away = 1.0 + tilt * y / ch - 0.4 * tilt * x / cw;
        (x * away + cw / 2.0, y * away + ch / 2.0)
    });
    let back = Homography::fit(&seen, &corners).unwrap();
    let mut out = Rgb::new(cw as usize, ch as usize);
    let mut seed: u32 = 0x1234_5679;
    let mut dice = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32 - 0.5
    };
    for y in 0..out.h {
        for x in 0..out.w {
            let (u, v) = back.apply(x as f64 + 0.5, y as f64 + 0.5);
            // A desk with a grain.
            let desk = 0.3 + 0.08 * ((x as f32 * 0.13).sin() * (y as f32 * 0.021).cos());
            let p = page.sample(u, v).unwrap_or([desk, desk * 0.8, desk * 0.6]);
            let light = 0.92 - 0.3 * (x as f32 / out.w as f32) * (y as f32 / out.h as f32);
            let n = dice() * 0.05;
            out.v[y * out.w + x] = p.map(|k| (k * light + n).clamp(0.0, 1.0));
        }
    }
    let src = out.clone();
    for y in 1..out.h - 1 {
        for x in 1..out.w - 1 {
            let mut acc = [0.0f32; 3];
            for dy in 0..3 {
                for dx in 0..3 {
                    let q = src.v[(y + dy - 1) * src.w + x + dx - 1];
                    for k in 0..3 {
                        acc[k] += q[k] / 9.0;
                    }
                }
            }
            out.v[y * out.w + x] = acc;
        }
    }
    signback_core::scan::png(&out)
}

/// Whites out a box given in mm.
pub fn white_out(img: &mut Rgb, x: f64, y: f64, w: f64, h: f64) {
    for yy in px(y) as usize..px(y + h) as usize {
        for xx in px(x) as usize..px(x + w) as usize {
            img.v[yy * img.w + xx] = [0.99, 0.99, 0.98];
        }
    }
}
