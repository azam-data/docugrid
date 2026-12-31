//! The exported PDF as a picture: each page drawn with hayro (a pure-Rust
//! PDF rasteriser), plus where its corner marks are, if it has them.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::hayro_syntax::page::Rotation;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{RenderCache, RenderSettings};

use crate::raster::Rgb;
use crate::{MARK_INSET_MM, MARK_SIZE_MM, SignbackError};

pub const PT_PER_MM: f64 = 72.0 / 25.4;
/// Largest PDF the tool opens.
pub const MAX_PDF_BYTES: usize = 300 * 1024 * 1024;

/// Page geometry in PDF points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageBox {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl PageBox {
    pub fn width_mm(&self) -> f64 {
        (self.x1 - self.x0) / PT_PER_MM
    }
    pub fn height_mm(&self) -> f64 {
        (self.y1 - self.y0) / PT_PER_MM
    }

    /// Pixel size of the page drawn at `dpi`.
    pub fn pixels(&self, dpi: f64) -> (usize, usize) {
        let s = dpi / 72.0;
        (
            ((self.x1 - self.x0) * s).floor().max(1.0) as usize,
            ((self.y1 - self.y0) * s).floor().max(1.0) as usize,
        )
    }

    /// Mark centres in pixels at `dpi`: top-left, top-right, bottom-left,
    /// bottom-right.
    pub fn marks_px(&self, dpi: f64) -> [(f64, f64); 4] {
        let ppm = dpi / 25.4;
        let (w, h) = (self.width_mm() * ppm, self.height_mm() * ppm);
        let i = f64::from(MARK_INSET_MM) * ppm;
        [(i, i), (w - i, i), (i, h - i), (w - i, h - i)]
    }
}

/// An exported PDF opened for sign-back.
pub struct Exported {
    pdf: Pdf,
    boxes: Vec<PageBox>,
    /// A page drawn so far uses a font that is not in the file.
    lacks_fonts: Arc<AtomicBool>,
}

impl std::fmt::Debug for Exported {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Exported")
            .field("pages", &self.boxes.len())
            .finish()
    }
}

impl Exported {
    /// Opens the PDF bytes.
    ///
    /// # Errors
    /// [`SignbackError::Pdf`] when the file is too big, is not a PDF hayro
    /// can read, has no pages or has rotated pages.
    pub fn open(bytes: &[u8]) -> Result<Self, SignbackError> {
        if bytes.len() > MAX_PDF_BYTES {
            return Err(SignbackError::Pdf("the PDF is larger than 300 MB".into()));
        }
        let pdf = Pdf::new(Arc::new(bytes.to_vec()))
            .map_err(|e| SignbackError::Pdf(format!("could not read the PDF: {e:?}")))?;
        let mut boxes = Vec::new();
        for page in pdf.pages().iter() {
            if !matches!(page.rotation(), Rotation::None) {
                return Err(SignbackError::Pdf(
                    "the PDF has rotated pages, which sign-back can't line up".into(),
                ));
            }
            let r = page.intersected_crop_box();
            boxes.push(PageBox {
                x0: r.x0,
                y0: r.y0,
                x1: r.x1,
                y1: r.y1,
            });
        }
        if boxes.is_empty() {
            return Err(SignbackError::Pdf("the PDF has no pages".into()));
        }
        Ok(Self {
            pdf,
            boxes,
            lacks_fonts: Arc::default(),
        })
    }

    /// A page drawn so far uses a font that the PDF doesn't carry, so another
    /// one stands in for it.
    pub fn lacks_fonts(&self) -> bool {
        self.lacks_fonts.load(Ordering::Relaxed)
    }

    pub fn page_count(&self) -> usize {
        self.boxes.len()
    }

    pub fn page_box(&self, index: usize) -> Option<PageBox> {
        self.boxes.get(index).copied()
    }

    /// Do `pages` carry the corner marks of a DocuGrid export? An export has
    /// them on every page, so the first few tell.
    pub fn has_marks(&self, pages: &[usize]) -> bool {
        const DPI: f64 = 100.0;
        !pages.is_empty()
            && pages.iter().take(3).all(|&p| {
                let (Some(pb), Some(page)) = (self.page_box(p), self.render(p, DPI)) else {
                    return false;
                };
                let g = page.gray();
                let half = f64::from(MARK_SIZE_MM) / 2.0 / 25.4 * DPI;
                // Dark in the middle, blank paper all around.
                let at = |x: f64, y: f64| {
                    let (x, y) = (x as usize, y as usize);
                    (x < g.w && y < g.h).then(|| g.get(x, y))
                };
                pb.marks_px(DPI).iter().all(|&(x, y)| {
                    at(x, y).is_some_and(|v| v < 0.3)
                        && (0..16).all(|k| {
                            let a = f64::from(k) / 16.0 * std::f64::consts::TAU;
                            let r = half * 2.2;
                            at(x + r * a.cos(), y + r * a.sin()).is_some_and(|v| v > 0.8)
                        })
                })
            })
    }

    /// Draws page `index` (0-based) at `dpi` on white.
    pub fn render(&self, index: usize, dpi: f64) -> Option<Rgb> {
        let (w, h, data) = self.render_rgba(index, dpi)?;
        let mut out = Rgb::new(w, h);
        for (px, chunk) in out.v.iter_mut().zip(data.chunks_exact(4)) {
            *px = [
                f32::from(chunk[0]) / 255.0,
                f32::from(chunk[1]) / 255.0,
                f32::from(chunk[2]) / 255.0,
            ];
        }
        Some(out)
    }

    /// Draws page `index` (0-based) at `dpi` on white, as width, height and
    /// rows of RGBA bytes from the top. The background is opaque white, so
    /// premultiplied and straight colours are the same.
    pub fn render_rgba(&self, index: usize, dpi: f64) -> Option<(usize, usize, Vec<u8>)> {
        let page = self.pdf.pages().get(index)?;
        let pb = self.boxes[index];
        let (w, h) = pb.pixels(dpi);
        let scale = (dpi / 72.0) as f32;
        let settings = RenderSettings {
            x_scale: scale,
            y_scale: scale,
            width: Some(u16::try_from(w).ok()?),
            height: Some(u16::try_from(h).ok()?),
            bg_color: WHITE,
        };
        let cache = RenderCache::new();
        let mut interpreter = InterpreterSettings::default();
        let (stand_in, lacks) = (interpreter.font_resolver, Arc::clone(&self.lacks_fonts));
        interpreter.font_resolver = Arc::new(move |query| {
            lacks.store(true, Ordering::Relaxed);
            stand_in(query)
        });
        let pixmap = hayro::render(page, &cache, &interpreter, &settings);
        Some((w, h, pixmap.data_as_u8_slice().to_vec()))
    }
}
