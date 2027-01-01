//! The exported PDF as a picture: each page drawn with hayro (a pure-Rust
//! PDF rasteriser), plus where its corner marks are, if it has them.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::object::dict::keys::USER_UNIT;
use hayro::hayro_syntax::page::{Page, Rotation};
use hayro::hayro_syntax::{LoadPdfError, Pdf};
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{RenderCache, RenderSettings};

use crate::raster::Rgb;
use crate::{MARK_INSET_MM, MARK_SIZE_MM, SignbackError};

pub const PT_PER_MM: f64 = 72.0 / 25.4;
/// Largest PDF the tool opens.
pub const MAX_PDF_BYTES: usize = 300 * 1024 * 1024;

/// Size of a page as it is shown and printed, in PDF points: its crop box,
/// after its rotation and its user unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageBox {
    pub width_pt: f64,
    pub height_pt: f64,
}

impl PageBox {
    pub fn width_mm(&self) -> f64 {
        self.width_pt / PT_PER_MM
    }
    pub fn height_mm(&self) -> f64 {
        self.height_pt / PT_PER_MM
    }

    /// Pixel size of the page drawn at `dpi`.
    pub fn pixels(&self, dpi: f64) -> (usize, usize) {
        let s = dpi / 72.0;
        (
            (self.width_pt * s).floor().max(1.0) as usize,
            (self.height_pt * s).floor().max(1.0) as usize,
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

/// How a page's own coordinates relate to the page as it is shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct UserSpace {
    /// The part that is shown, in the page's own units: left, bottom, right,
    /// top, before it is turned.
    pub(crate) shown: [f64; 4],
    /// Quarter turns clockwise that a reader gives the page.
    turn: u8,
    /// Points in one of the page's own units (`UserUnit`).
    unit: f64,
}

impl UserSpace {
    fn of(page: &Page<'_>) -> Self {
        let r = page.intersected_crop_box();
        let unit = page.raw().get::<f32>(USER_UNIT).map_or(1.0, f64::from);
        Self {
            shown: [r.x0, r.y0, r.x1, r.y1],
            turn: match page.rotation() {
                Rotation::None => 0,
                Rotation::Horizontal => 1,
                Rotation::Flipped => 2,
                Rotation::FlippedHorizontal => 3,
            },
            unit: if unit.is_finite() && unit > 0.0 {
                unit
            } else {
                1.0
            },
        }
    }

    fn page_box(&self) -> PageBox {
        let [x0, y0, x1, y1] = self.shown;
        let (w, h) = ((x1 - x0) * self.unit, (y1 - y0) * self.unit);
        let (width_pt, height_pt) = if self.turn.is_multiple_of(2) {
            (w, h)
        } else {
            (h, w)
        };
        PageBox {
            width_pt,
            height_pt,
        }
    }

    /// Where the spot `x_mm` from the left and `y_mm` from the top of the
    /// page as shown is, in the page's own coordinates.
    pub(crate) fn at(&self, x_mm: f64, y_mm: f64) -> (f64, f64) {
        let [x0, y0, x1, y1] = self.shown;
        let (x, y) = (x_mm * PT_PER_MM / self.unit, y_mm * PT_PER_MM / self.unit);
        match self.turn {
            0 => (x0 + x, y1 - y),
            1 => (x0 + y, y0 + x),
            2 => (x1 - x, y0 + y),
            _ => (x1 - y, y1 - x),
        }
    }
}

/// What a page's content leaves behind for what is drawn after it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Leftover {
    /// Saved graphics states (`q`) that are never restored.
    pub(crate) saved: usize,
    /// Restores (`Q`) of a state that was never saved. Readers skip them.
    pub(crate) unsaved: usize,
    /// A text object is left open.
    pub(crate) in_text: bool,
    /// Marked content (layers, tags) left open.
    pub(crate) marked: usize,
    /// The page's look depends on readers skipping such a restore: nothing
    /// can be put around its content.
    pub(crate) tangled: bool,
}

/// An exported PDF opened for sign-back.
pub struct Exported {
    pdf: Pdf,
    spaces: Vec<UserSpace>,
    /// A page drawn so far uses a font that is not in the file.
    lacks_fonts: Arc<AtomicBool>,
}

impl std::fmt::Debug for Exported {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Exported")
            .field("pages", &self.spaces.len())
            .finish()
    }
}

impl Exported {
    /// Opens the PDF bytes.
    ///
    /// # Errors
    /// [`SignbackError::Pdf`] when the file is too big, is not a PDF hayro
    /// can read, needs a password or has no pages.
    pub fn open(bytes: &[u8]) -> Result<Self, SignbackError> {
        if bytes.len() > MAX_PDF_BYTES {
            return Err(SignbackError::Pdf("the PDF is larger than 300 MB".into()));
        }
        let pdf = Pdf::new(Arc::new(bytes.to_vec())).map_err(|e| {
            SignbackError::Pdf(match e {
                LoadPdfError::Decryption(_) => {
                    "This PDF needs a password to open. Save a copy without a password in the \
                     program it came from, and use that one."
                        .into()
                }
                LoadPdfError::Invalid => "could not read the PDF".into(),
            })
        })?;
        let spaces: Vec<UserSpace> = pdf.pages().iter().map(UserSpace::of).collect();
        if spaces.is_empty() {
            return Err(SignbackError::Pdf("the PDF has no pages".into()));
        }
        Ok(Self {
            pdf,
            spaces,
            lacks_fonts: Arc::default(),
        })
    }

    /// A page drawn so far uses a font that the PDF doesn't carry, so another
    /// one stands in for it.
    pub fn lacks_fonts(&self) -> bool {
        self.lacks_fonts.load(Ordering::Relaxed)
    }

    pub fn page_count(&self) -> usize {
        self.spaces.len()
    }

    pub fn page_box(&self, index: usize) -> Option<PageBox> {
        self.user_space(index).map(|s| s.page_box())
    }

    pub(crate) fn user_space(&self, index: usize) -> Option<UserSpace> {
        self.spaces.get(index).copied()
    }

    /// What the content of page `index` leaves open at its end.
    pub(crate) fn leftover(&self, index: usize) -> Option<Leftover> {
        let page = self.pdf.pages().get(index)?;
        let mut left = Leftover::default();
        // Something was drawn or set outside any saved state; and a restore
        // was skipped after that.
        let (mut loose, mut skipped) = (false, false);
        let mut operations = page.operations();
        while let Some(op) = operations.next() {
            match &**op.operator {
                b"q" => left.saved += 1,
                b"Q" if left.saved > 0 => left.saved -= 1,
                b"Q" => {
                    left.unsaved += 1;
                    skipped |= loose;
                }
                b"BMC" | b"BDC" => left.marked += 1,
                b"EMC" => left.marked = left.marked.saturating_sub(1),
                b"MP" | b"DP" | b"BX" | b"EX" => {}
                name => {
                    match name {
                        b"BT" => left.in_text = true,
                        b"ET" => left.in_text = false,
                        _ => {}
                    }
                    loose |= left.saved == 0;
                    left.tangled |= skipped;
                }
            }
        }
        Some(left)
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
        let space = self.spaces[index];
        let (w, h) = space.page_box().pixels(dpi);
        let scale = (dpi / 72.0 * space.unit) as f32;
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
