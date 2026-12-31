//! DocuGrid Smart Sign-Back.
//!
//! A DocuGrid PDF exported with sign-back marks carries four small black
//! squares near its corners. Someone prints it, signs it, and scans or
//! photographs the page. This crate:
//!
//! 1. finds the four marks in the picture ([`detect`]),
//! 2. works out which page of the PDF it is and how it is turned, and
//!    straightens it onto the page ([`analyse`]),
//! 3. keeps only the ink that was added by hand,
//! 4. checks both ways for changes to the printed content (marks over the
//!    print, and print that is missing from the paper),
//! 5. merges the ink back into the PDF as an incremental update, on a locked
//!    layer named "Signed Validation Overlay" drawn with Multiply, and records
//!    SHA-256 fingerprints in the XMP metadata ([`merge`]),
//! 6. checks those fingerprints later ([`merge::verify`]).
//!
//! A PDF that DocuGrid did not make has no corner marks: its scans are lined
//! up by what is printed on the page ([`content`]), which is a weaker check
//! and says so.
//!
//! The signed PDF can go round again for the next signature: it is then what
//! the next scan is compared with ([`check_signed`]).
//!
//! The SHA-256 record shows whether the original export is still intact
//! byte for byte at the start of the signed file. It is **not** a proof
//! against a determined forger: anyone can rebuild a file and write new
//! fingerprints into it. A PAdES digital signature with a certificate is
//! the real protection; see `docs/phase-5-2a.md`.

pub mod analyse;
pub mod content;
pub mod detect;
pub mod geom;
mod landing;
pub mod merge;
pub mod raster;
pub mod reference;
pub mod scan;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub use merge::{Ready, Round, SignedPage, Verified, merge, ready, rounds, verify};
pub use reference::Exported;

/// Side of each corner mark, in millimetres. Must match
/// `docugrid_typeset::marks::MARK_SIZE_MM`.
pub const MARK_SIZE_MM: f32 = 1.0;
/// Distance from each page edge to the centre of the corner mark, in
/// millimetres. Must match `docugrid_typeset::marks::MARK_INSET_MM`.
pub const MARK_INSET_MM: f32 = 7.0;

/// Everything that can go wrong. Each message is written for the person
/// using the tool.
#[derive(Debug, thiserror::Error)]
pub enum SignbackError {
    #[error("{0}")]
    Pdf(String),
    #[error("{0}")]
    Scan(String),
    #[error("{0}")]
    /// The corner marks are not there, or what they line up does not match:
    /// lining up by content may still work.
    Marks(String),
    #[error("{0}")]
    NoMatch(String),
    /// The scan fits all of these pages (0-based) equally well.
    #[error("the scan fits more than one page of this PDF equally well: pages {}. Say which page \
             it is", numbers(.0))]
    Alike(Vec<usize>),
    #[error("{0}")]
    Merge(String),
    /// The spots given to line a scan up by hand are not usable, or the print
    /// doesn't agree with them: they can be picked again.
    #[error("{0}")]
    Spots(String),
}

/// Page numbers as people count them.
fn numbers(pages: &[usize]) -> String {
    let list: Vec<String> = pages.iter().map(|p| (p + 1).to_string()).collect();
    list.join(", ")
}

/// What a scan is to be lined up by.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum LineUp {
    /// The corner marks when the PDF has them, else what is printed.
    #[default]
    Auto,
    /// The corner marks only.
    Marks,
    /// What is printed on the page, also when it has corner marks (they may
    /// be cut off on the scan). A weaker check.
    Content,
    /// Spots that a person matched on the page and on the scan, 3 or 4,
    /// then tightened and checked by the print as for [`Self::Content`]:
    /// for a page that can't be lined up by itself. A weaker check.
    Hand(Vec<Spot>),
}

/// One place that a person found on both the page and the scan, such as the
/// corner of a table or the start of a line.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    /// On the page as shown, mm from its left edge.
    pub page_x_mm: f64,
    /// On the page, mm from its top edge.
    pub page_y_mm: f64,
    /// On the scan, pixels from the left edge of the picture as it is shown
    /// upright (a camera's turn applied).
    pub scan_x: f64,
    /// On the scan, pixels from its top edge.
    pub scan_y: f64,
}

impl LineUp {
    /// `marks` or `content`, as people and scripts write it.
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "marks" => Some(Self::Marks),
            "content" => Some(Self::Content),
            _ => None,
        }
    }
}

impl LinedUpBy {
    pub fn is_marks(&self) -> bool {
        *self == Self::Marks
    }
}

/// What a scan was lined up by.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinedUpBy {
    /// The four corner marks of a DocuGrid export.
    #[default]
    Marks,
    /// What is printed on the page; a weaker check.
    Content,
}

/// What [`check`] found on one scan. Its JSON leaves out the pictures: the
/// pixels of the ink come back with [`Ink::read_png`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Check {
    /// Page of the PDF, 0-based (`page_index` in JSON; add 1 for the page number).
    #[serde(rename = "page_index")]
    pub page: usize,
    /// How the page was turned in the picture, in quarter turns clockwise.
    pub quarter_turns: u8,
    /// What the scan was lined up by.
    #[serde(default)]
    pub lined_up_by: LinedUpBy,
    /// Corner marks found (3 or 4); 0 when it was lined up by content.
    pub marks_found: usize,
    /// Spots a person matched to line it up (3 or 4); 0 when it lined itself
    /// up. `lined_up_by` is then `content`: the print checked them.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub spots_by_hand: usize,
    /// How well the straightened scan matches the page (0 to 1).
    pub match_score: f64,
    /// Share of the page that was outside the picture.
    pub outside_share: f64,
    /// The ink, if any was found.
    pub ink: Option<Ink>,
    /// Possible changes to the printed content.
    pub findings: Vec<Finding>,
    /// Plain-language notes for the person.
    pub notes: Vec<String>,
    /// SHA-256 of the scan file, in hex.
    pub scan_sha256: String,
    /// The straightened, light-corrected scan at 200 dpi.
    #[serde(skip, default = "raster::Rgb::empty")]
    pub aligned: raster::Rgb,
}

impl Check {
    /// Does any finding say the print was changed?
    pub fn has_tamper_findings(&self) -> bool {
        self.findings.iter().any(|f| {
            matches!(
                f.kind,
                FindingKind::MarksOverPrint | FindingKind::PrintMissing
            )
        })
    }
}

/// The ink cut out of a scan, placed on the page.
#[derive(Clone, Serialize, Deserialize)]
pub struct Ink {
    /// Left edge from the page's left edge, mm.
    pub x_mm: f64,
    /// Top edge from the page's top edge, mm.
    pub y_mm: f64,
    pub w_mm: f64,
    pub h_mm: f64,
    /// Share of the page area covered by the ink's bounding box.
    pub page_share: f64,
    pub width_px: usize,
    pub height_px: usize,
    /// Straight (not premultiplied) RGBA, row by row, 200 dpi.
    #[serde(skip)]
    pub rgba: Vec<u8>,
    pub page_width_mm: f64,
    pub page_height_mm: f64,
}

impl Ink {
    /// SHA-256 of the ink pixels, in hex.
    pub fn sha256(&self) -> String {
        let mut h = Sha256::new();
        h.update((self.width_px as u64).to_le_bytes());
        h.update((self.height_px as u64).to_le_bytes());
        h.update(&self.rgba);
        hex(&h.finalize())
    }

    /// Clears ink inside a circle centred at (`cx_mm`, `cy_mm`) from the
    /// page's top-left corner, radius `r_mm`. Returns the pixels cleared.
    pub fn erase(&mut self, cx_mm: f64, cy_mm: f64, r_mm: f64) -> usize {
        if self.width_px == 0 || self.height_px == 0 || r_mm.is_nan() || r_mm <= 0.0 {
            return 0;
        }
        let sx = self.width_px as f64 / self.w_mm;
        let sy = self.height_px as f64 / self.h_mm;
        let px = (cx_mm - self.x_mm) * sx;
        let py = (cy_mm - self.y_mm) * sy;
        let (rx, ry) = (r_mm * sx, r_mm * sy);
        if !(px.is_finite() && py.is_finite() && rx.is_finite() && ry.is_finite()) {
            return 0;
        }
        let x0 = (px - rx).floor().max(0.0) as usize;
        let y0 = (py - ry).floor().max(0.0) as usize;
        let x1 = ((px + rx).ceil().max(0.0) as usize).min(self.width_px);
        let y1 = ((py + ry).ceil().max(0.0) as usize).min(self.height_px);
        let mut cleared = 0;
        for y in y0..y1 {
            for x in x0..x1 {
                let dx = (x as f64 + 0.5 - px) / rx;
                let dy = (y as f64 + 0.5 - py) / ry;
                if dx * dx + dy * dy > 1.0 {
                    continue;
                }
                let a = &mut self.rgba[(y * self.width_px + x) * 4 + 3];
                if *a > 0 {
                    *a = 0;
                    cleared += 1;
                }
            }
        }
        cleared
    }

    /// No visible ink is left.
    pub fn is_blank(&self) -> bool {
        self.rgba.chunks_exact(4).all(|p| p[3] == 0)
    }

    /// The ink as a PNG with transparency.
    pub fn png(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let enc = image::codecs::png::PngEncoder::new(&mut out);
        let ok = image::ImageEncoder::write_image(
            enc,
            &self.rgba,
            self.width_px as u32,
            self.height_px as u32,
            image::ExtendedColorType::Rgba8,
        );
        if ok.is_err() {
            out.clear();
        }
        out
    }

    /// Puts back the pixels that [`Self::png`] wrote. False when the
    /// picture isn't this ink's.
    pub fn read_png(&mut self, png: &[u8]) -> bool {
        let Ok(img) = image::load_from_memory_with_format(png, image::ImageFormat::Png) else {
            return false;
        };
        if (img.width() as usize, img.height() as usize) != (self.width_px, self.height_px) {
            return false;
        }
        self.rgba = img.into_rgba8().into_raw();
        true
    }
}

impl std::fmt::Debug for Ink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ink")
            .field("x_mm", &self.x_mm)
            .field("y_mm", &self.y_mm)
            .field("w_mm", &self.w_mm)
            .field("h_mm", &self.h_mm)
            .field("width_px", &self.width_px)
            .field("height_px", &self.height_px)
            .finish_non_exhaustive()
    }
}

/// A possible change to the printed content.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub kind: FindingKind,
    /// Box from the page's top-left corner, mm.
    pub x_mm: f64,
    pub y_mm: f64,
    pub w_mm: f64,
    pub h_mm: f64,
    /// Area of the changed pixels, mm².
    pub area_mm2: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingKind {
    /// Dark marks that are not in the PDF, on or right next to printed
    /// content: a strike-through, a changed or added figure.
    MarksOverPrint,
    /// Solid printed content that is not on the paper: whited out, scraped
    /// off, or a different page.
    PrintMissing,
    /// Ink that partly touches printed content, such as a signature that
    /// crosses a signature line. Usually fine; worth a look.
    InkTouchesPrint,
}

impl FindingKind {
    pub fn describe(self) -> &'static str {
        match self {
            Self::MarksOverPrint => "marks over printed content",
            Self::PrintMissing => "printed content missing",
            Self::InkTouchesPrint => "ink touches printed content",
        }
    }
}

/// Reads the exported PDF and the scan, and checks the scan.
///
/// `page` (0-based) limits the search to one page; `None` tries them all.
///
/// # Errors
/// See [`SignbackError`]; every message is meant for the person.
pub fn check(pdf: &[u8], scan_bytes: &[u8], page: Option<usize>) -> Result<Check, SignbackError> {
    let exported = Exported::open(pdf)?;
    check_with(&exported, scan_bytes, page)
}

/// Like [`check`], with a PDF that is already open.
///
/// # Errors
/// See [`SignbackError`].
pub fn check_with(
    pdf: &Exported,
    scan_bytes: &[u8],
    page: Option<usize>,
) -> Result<Check, SignbackError> {
    check_by(pdf, scan_bytes, page, LineUp::Auto)
}

/// Like [`check_with`], lined up in the way that `by` says.
///
/// # Errors
/// See [`SignbackError`].
pub fn check_by(
    pdf: &Exported,
    scan_bytes: &[u8],
    page: Option<usize>,
    by: LineUp,
) -> Result<Check, SignbackError> {
    let (picture, shown) = scan::load_sized(scan_bytes)?;
    let mut c = analyse::check(pdf, &picture, shown, page, &by)?;
    c.scan_sha256 = sha256_hex(scan_bytes);
    Ok(c)
}

/// Like [`check_with`], with a PDF that went through `rounds` already
/// (`bytes` are the file that `pdf` was opened from).
///
/// The sheet in the scan may be a copy printed before the last round, when
/// several people each sign their own. The page it shows is then compared as
/// it was at that time, so that the ink that isn't on it doesn't count as
/// missing print.
///
/// # Errors
/// See [`SignbackError`].
pub fn check_signed(
    pdf: &Exported,
    bytes: &[u8],
    rounds: &[Round],
    scan_bytes: &[u8],
    page: Option<usize>,
    by: LineUp,
) -> Result<Check, SignbackError> {
    let mut best = check_by(pdf, scan_bytes, page, by.clone())?;
    let signed_in = |r: &&Round| r.pages.iter().any(|p| p.page == best.page + 1);
    let signed: Vec<usize> = rounds
        .iter()
        .filter(signed_in)
        .map(|r| r.length_before)
        .collect();
    for before in signed.into_iter().rev().filter_map(|n| bytes.get(..n)) {
        let earlier = Exported::open(before)
            .and_then(|pdf| check_by(&pdf, scan_bytes, Some(best.page), by.clone()))
            .ok()
            .filter(|c| c.match_score > best.match_score);
        if let Some(mut c) = earlier {
            c.notes.push(
                "This sheet was printed before the last signatures were added, so they are not \
                 on it. It was compared with the PDF as it was then."
                    .into(),
            );
            best = c;
        }
    }
    Ok(best)
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// SHA-256 of `bytes`, in lower-case hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(s, "{b:02x}");
    }
    s
}
