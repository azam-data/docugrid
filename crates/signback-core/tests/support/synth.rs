//! Shared by the sign-back tests and the `signback_sample` example: a
//! small two-page DocuGrid export with sign-back marks, and synthetic
//! "scans" of it (pen strokes and edits drawn on the page, which is then
//! turned, scaled, shaded, blurred and given noise like a scanner or phone).
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation
)]

use std::sync::OnceLock;
use std::time::Duration;

use docugrid_ast::Document;
use docugrid_charts::ChartSet;
use docugrid_media::AssetStore;
use docugrid_typeset::{
    Conformance, DocumentOptions, ExportPreset, Input, LayerOptions, NoData, PdfDate,
    RenderOptions, Theme, render_document,
};
use serde_json::{Value, json};
use signback_core::Exported;
use signback_core::raster::Rgb;

pub const SCAN_DPI: f64 = 150.0;

pub fn para(id: &str, text: &str) -> Value {
    json!({"id": id, "content": {"type": "paragraph", "inlines": [{"type": "text", "text": text}]}})
}

pub fn heading(id: &str, text: &str) -> Value {
    json!({"id": id, "content": {"type": "heading", "level": 1, "inlines": [{"type": "text", "text": text}]}})
}

/// Two short pages: text at the top, blank space at the bottom for signing.
pub fn exported() -> &'static [u8] {
    static PDF: OnceLock<Vec<u8>> = OnceLock::new();
    PDF.get_or_init(|| {
        let mut sections = Vec::new();
        for (n, title) in [(1, "Board approval"), (2, "Liquidity annex")] {
            let mut blocks = vec![heading(&format!("h{n}"), title)];
            for k in 1..=6 {
                let text = if n == 1 {
                    format!(
                        "Item {k}: deposits grew by 4.{k} % while loans held steady through the \
                         quarter, and the liquidity coverage ratio stayed at 14{k}.2 %, well above the \
                         floor set by the regulator. Total approved limit 1,25{k},500."
                    )
                } else {
                    format!("Annex line {k}. Maturity bucket {k}: 3{k}0 crore.")
                };
                blocks.push(para(&format!("p{n}-{k}"), &text));
            }
            sections.push(json!({"id": format!("s{n}"), "master_page": "report-body", "title": title, "blocks": blocks}));
        }
        let v = json!({"schema_version": 1, "title": "Sign-back test", "sections": sections, "comments": []});
        let document = Document::from_json(&serde_json::to_vec(&v).unwrap()).unwrap();
        let theme = Theme::default();
        let (charts, store) = (ChartSet::default(), AssetStore::new());
        let out = render_document(
            Input {
                document: &document,
                theme: &theme,
                data: &NoData,
                charts: &charts,
                assets: &store,
                preset: ExportPreset::Print,
                fonts: docugrid_typeset::pcfonts::DocFonts::none(),
            },
            &DocumentOptions {
                pdf: RenderOptions {
                    conformance: Conformance::PdfA2aAndUa1,
                    created: PdfDate { year: 2026, month: 12, day: 17, hour: 0, minute: 0, second: 0 },
                },
                timeout: Duration::from_secs(600),
                layers: LayerOptions::default(),
            },
        )
        .expect("renders");
        assert!(out.pages >= 2, "two pages expected, got {}", out.pages);
        out.pdf
    })
}

pub fn opened() -> &'static Exported {
    static E: OnceLock<Exported> = OnceLock::new();
    E.get_or_init(|| Exported::open(exported()).expect("opens"))
}

/// A page drawn at the scan resolution.
pub fn page(index: usize) -> Rgb {
    opened().render(index, SCAN_DPI).expect("draws")
}

pub fn px(mm: f64) -> f64 {
    mm / 25.4 * SCAN_DPI
}

/// Fills a disc of radius `r` px.
pub fn dot(img: &mut Rgb, cx: f64, cy: f64, r: f64, c: [f32; 3]) {
    let (x0, x1) = ((cx - r).floor().max(0.0) as usize, (cx + r).ceil() as usize);
    let (y0, y1) = ((cy - r).floor().max(0.0) as usize, (cy + r).ceil() as usize);
    for y in y0..=y1.min(img.h - 1) {
        for x in x0..=x1.min(img.w - 1) {
            if (x as f64 - cx).hypot(y as f64 - cy) <= r {
                img.v[y * img.w + x] = c;
            }
        }
    }
}

/// A pen line from (x0, y0) to (x1, y1) in mm, `width` mm wide.
pub fn line(img: &mut Rgb, a: (f64, f64), b: (f64, f64), width: f64, c: [f32; 3]) {
    let steps = (px((b.0 - a.0).hypot(b.1 - a.1)) * 2.0).ceil().max(1.0) as usize;
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        dot(
            img,
            px(a.0 + (b.0 - a.0) * t),
            px(a.1 + (b.1 - a.1) * t),
            px(width) / 2.0,
            c,
        );
    }
}

pub const BLUE: [f32; 3] = [0.12, 0.2, 0.62];
pub const BLACK: [f32; 3] = [0.08, 0.08, 0.1];

/// A signature-like scrawl in a 50 × 14 mm box at (x, y) mm.
pub fn signature(img: &mut Rgb, x: f64, y: f64, c: [f32; 3], width: f64) {
    let mut prev = (x, y + 7.0);
    for i in 1..=200 {
        let t = f64::from(i) / 200.0;
        let p = (
            x + 50.0 * t,
            y + 7.0 + 5.5 * (t * 23.0).sin() * (1.0 - 0.5 * t) + 1.5 * (t * 61.0).cos(),
        );
        line(img, prev, p, width, c);
        prev = p;
    }
}

/// Middle of the first line of printed text below `from_mm`, and its
/// left and right ends, in mm.
pub fn text_line(img: &Rgb, from_mm: f64) -> (f64, f64, f64) {
    let g = img.gray();
    let mut y = px(from_mm) as usize;
    let dark_in = |y: usize| (0..g.w).filter(|&x| g.v[y * g.w + x] < 0.5).count();
    while dark_in(y) < 150 {
        y += 1;
    }
    let top = y;
    while dark_in(y) >= 5 {
        y += 1;
    }
    let mid = (top + y) / 2;
    let xs: Vec<usize> = (0..g.w).filter(|&x| g.v[mid * g.w + x] < 0.5).collect();
    let mm = |p: usize| p as f64 * 25.4 / SCAN_DPI;
    (mm(mid), mm(xs[0]), mm(*xs.last().unwrap()))
}

pub struct Camera {
    pub angle_deg: f64,
    pub scale: f64,
    pub shade: f32,
    pub noise: f32,
    pub background: f32,
}

pub const FLATBED: Camera = Camera {
    angle_deg: 1.4,
    scale: 1.0,
    shade: 0.06,
    noise: 0.03,
    background: 0.92,
};

/// Puts the page on a larger background, turned and scaled, with blur,
/// uneven light and noise, and returns PNG bytes.
pub fn shoot(pagepx: &Rgb, cam: &Camera) -> Vec<u8> {
    let (pw, ph) = (pagepx.w as f64, pagepx.h as f64);
    let (cw, ch) = (
        (pw * cam.scale * 1.12) as usize,
        (ph * cam.scale * 1.1) as usize,
    );
    let (cx, cy) = (cw as f64 / 2.0 + 9.0, ch as f64 / 2.0 - 6.0);
    let (s, c) = cam.angle_deg.to_radians().sin_cos();
    let mut out = Rgb::new(cw, ch);
    let mut seed: u32 = 0x2545_f491;
    for y in 0..ch {
        for x in 0..cw {
            // Canvas -> page (inverse of: page centre, rotate, scale, move).
            let (dx, dy) = ((x as f64 - cx) / cam.scale, (y as f64 - cy) / cam.scale);
            let (u, v) = (c * dx + s * dy + pw / 2.0, -s * dx + c * dy + ph / 2.0);
            let mut p = pagepx.sample(u, v).unwrap_or([
                cam.background,
                cam.background,
                cam.background * 0.97,
            ]);
            let light = 1.0 - cam.shade * (x as f32 / cw as f32 + 0.5 * y as f32 / ch as f32);
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let n = (seed as f32 / u32::MAX as f32 - 0.5) * 2.0 * cam.noise;
            for k in &mut p {
                *k = (*k * light + n).clamp(0.0, 1.0);
            }
            out.v[y * cw + x] = p;
        }
    }
    // Light 3 × 3 blur, like a scanner's optics.
    let src = out.v.clone();
    for y in 1..ch - 1 {
        for x in 1..cw - 1 {
            let mut acc = [0.0f32; 3];
            for (dy, dx, w) in [
                (0, 0, 4.0),
                (0, 1, 1.0),
                (0, -1, 1.0),
                (1, 0, 1.0),
                (-1, 0, 1.0),
            ] {
                let q = src[(y as i64 + dy) as usize * cw + (x as i64 + dx) as usize];
                for k in 0..3 {
                    acc[k] += q[k] * w / 8.0;
                }
            }
            out.v[y * cw + x] = acc;
        }
    }
    signback_core::scan::png(&out)
}

pub fn rotate180(img: &Rgb) -> Rgb {
    let mut out = img.clone();
    out.v.reverse();
    out
}

/// The sample scans: page 1 signed in blue, page 2 signed in black and
/// scanned upside down, and page 1 signed with a struck-through line and
/// a whited-out word. Names and PNG bytes.
pub fn sample_scans() -> [(&'static str, Vec<u8>); 3] {
    let mut p1 = page(0);
    signature(&mut p1, 120.0, 240.0, BLUE, 0.5);
    let signed = shoot(&p1, &FLATBED);

    let mut p2 = page(1);
    signature(&mut p2, 30.0, 245.0, BLACK, 0.45);
    let upside_down = shoot(&rotate180(&p2), &FLATBED);

    let mut t = p1;
    let (y, x0, _) = text_line(&t, 60.0);
    line(&mut t, (x0 + 5.0, y), (x0 + 60.0, y), 0.4, BLACK);
    let (y2, x2, _) = text_line(&t, 80.0);
    for yy in px(y2 - 2.5) as usize..px(y2 + 2.5) as usize {
        for xx in px(x2 + 10.0) as usize..px(x2 + 30.0) as usize {
            t.v[yy * t.w + xx] = [0.99, 0.99, 0.98];
        }
    }
    let tampered = shoot(&t, &FLATBED);
    [
        ("signback-scan-p1-signed.png", signed),
        ("signback-scan-p2-upside-down.png", upside_down),
        ("signback-scan-p1-tampered.png", tampered),
    ]
}
