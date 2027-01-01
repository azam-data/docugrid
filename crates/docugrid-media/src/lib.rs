//! DocuGrid image pipeline (blueprint §6 "3-Track Image Pipeline").
//!
//! Every image enters a document through [`import`]:
//!
//! 1. **Logos, icons, line art** become vector SVG with `vtracer` when that
//!    is asked for, then pass through [`docugrid_svg::sanitize`].
//! 2. **Photographs** are encoded as perceptual JPEG (`mozjpeg-rs`).
//! 3. **Screenshots** (and anything with transparency) become optimised PNG
//!    (`oxipng`).
//!
//! Of a picture with more pixels than the largest page can show at print
//! resolution ([`PRINT_DPI`]), the rest is left out with Lanczos3
//! (`fast_image_resize`), unless the report keeps full pictures
//! ([`ImportOptions::keep_full`]). One that this or packing it again would
//! make larger keeps its pixels as they came.
//!
//! The file type is decided from the bytes, never from the file name, and
//! only PNG, JPEG and SVG are accepted. Decoding runs under size and memory
//! limits. All metadata goes, also from a picture kept at full size: EXIF
//! with the place it was taken, comments, previews. The EXIF orientation and
//! the colour profile are applied first, so that the picture stays upright
//! and its colours as they were.
//!
//! The result is named by the BLAKE3 hash of its bytes
//! (`<64 hex>.<svg|png|jpg>`), which is exactly the name `document.json` and
//! the `.dgd` archive use, so the same picture is stored once however many
//! times it is inserted ([`AssetStore`]).
//!
//! Crops stay non-destructive in the document. [`prepare_for_export`] bakes
//! them at PDF export time, together with the Print (300 DPI, Q85) or
//! Digital (150 DPI, Q78) preset.

#![forbid(unsafe_code)]

mod asis;
mod colour;
mod export;
mod import;

use std::collections::BTreeMap;

pub use export::{BLEED_MM, Crop, ExportPreset, Prepared, fade, prepare_for_export, turn};
pub use import::{A4_MM, ImportOptions, PRINT_DPI, check, import};

/// Largest image file accepted, in bytes.
pub const MAX_INPUT_BYTES: usize = 50 * 1024 * 1024;
/// Widest or tallest raster accepted, in pixels.
pub const MAX_DIMENSION: u32 = 12_000;
/// Most memory a decoder may allocate.
pub const MAX_DECODE_ALLOC: u64 = 512 * 1024 * 1024;

/// Which track an image took.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Track {
    /// Track 1: vector SVG.
    Vector,
    /// Track 2: JPEG.
    Photo,
    /// Track 3: PNG.
    Screenshot,
}

/// File types the pipeline produces and stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Svg,
    Png,
    Jpeg,
}

impl Format {
    /// File extension used in asset names.
    #[must_use]
    pub fn ext(self) -> &'static str {
        match self {
            Self::Svg => "svg",
            Self::Png => "png",
            Self::Jpeg => "jpg",
        }
    }

    /// Detects the format from the first bytes.
    #[must_use]
    pub fn sniff(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Some(Self::Png);
        }
        if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            return Some(Self::Jpeg);
        }
        let head = &bytes[..bytes.len().min(1024)];
        let text = String::from_utf8_lossy(head);
        let t = text.trim_start_matches('\u{feff}').trim_start();
        if t.starts_with("<svg") || t.starts_with("<?xml") && t.contains("<svg") {
            return Some(Self::Svg);
        }
        None
    }
}

/// Why an image was refused.
#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    /// Not PNG, JPEG or SVG.
    #[error("unsupported image type (only PNG, JPEG and SVG are accepted)")]
    Unsupported,
    /// Over [`MAX_INPUT_BYTES`] or [`MAX_DIMENSION`].
    #[error("image is too large: {0}")]
    TooLarge(String),
    /// The decoder failed (corrupt or hostile file).
    #[error("image could not be read: {0}")]
    Decode(String),
    /// Re-encoding failed.
    #[error("image could not be written: {0}")]
    Encode(String),
    /// SVG refused by the sanitizer.
    #[error(transparent)]
    Svg(#[from] docugrid_svg::SvgError),
    /// Asked to redraw a picture that isn't a simple logo as shapes.
    #[error(
        "this picture has too many colours or details to be redrawn as shapes: insert it as a picture"
    )]
    NotALogo,
    /// Bad crop or preset values.
    #[error("invalid option: {0}")]
    Invalid(&'static str),
}

/// How large a picture is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    /// Of its file.
    pub bytes: usize,
    /// In pixels, upright.
    pub width: u32,
    /// In pixels, upright.
    pub height: u32,
}

/// An image ready to be stored in the archive.
#[derive(Clone, PartialEq, Eq)]
pub struct Asset {
    /// `<blake3 hex>.<ext>`: the archive entry is `assets/<name>`.
    pub name: String,
    /// The encoded file.
    pub bytes: Vec<u8>,
    /// Track taken.
    pub track: Track,
    /// Format of `bytes`.
    pub format: Format,
    /// Pixel size (for SVG: the size of its viewBox, rounded).
    pub width: u32,
    /// Pixel size (for SVG: the size of its viewBox, rounded).
    pub height: u32,
    /// What the file was that it was made from.
    pub came: Size,
}

impl std::fmt::Debug for Asset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Asset")
            .field("name", &self.name)
            .field("bytes", &self.bytes.len())
            .field("track", &self.track)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("came", &self.came)
            .finish()
    }
}

/// The width and height of a stored picture, in pixels (an SVG's in its own
/// units); `None` when it can't be told.
#[must_use]
pub fn picture_size(bytes: &[u8]) -> Option<(u32, u32)> {
    match Format::sniff(bytes)? {
        Format::Svg => import::svg_size(std::str::from_utf8(bytes).ok()?),
        Format::Png | Format::Jpeg => import::header_dimensions(bytes),
    }
}

/// The asset name for encoded bytes.
#[must_use]
pub fn asset_name(bytes: &[u8], format: Format) -> String {
    format!("{}.{}", blake3::hash(bytes).to_hex(), format.ext())
}

/// Checks an asset name (`<64 lowercase hex>.<svg|png|jpg>`).
#[must_use]
pub fn is_asset_name(name: &str) -> bool {
    let Some((hash, ext)) = name.split_once('.') else {
        return false;
    };
    hash.len() == 64
        && hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        && matches!(ext, "svg" | "png" | "jpg")
}

/// BLAKE3-deduplicated assets of one document.
#[derive(Debug, Clone, Default)]
pub struct AssetStore {
    assets: BTreeMap<String, Vec<u8>>,
}

impl AssetStore {
    /// An empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an imported asset; returns its name. Adding the same picture
    /// again stores nothing new.
    pub fn insert(&mut self, asset: Asset) -> String {
        let name = asset.name.clone();
        self.assets.entry(name.clone()).or_insert(asset.bytes);
        name
    }

    /// Adds bytes read from an archive, checking that the name is the BLAKE3
    /// hash of the bytes. Returns `false` (and stores nothing) on a mismatch.
    pub fn insert_verified(&mut self, name: &str, bytes: Vec<u8>) -> bool {
        let Some((_, ext)) = name.split_once('.') else {
            return false;
        };
        let format = match ext {
            "svg" => Format::Svg,
            "png" => Format::Png,
            "jpg" => Format::Jpeg,
            _ => return false,
        };
        if !is_asset_name(name)
            || asset_name(&bytes, format) != name
            || Format::sniff(&bytes) != Some(format)
        {
            return false;
        }
        self.assets.insert(name.to_string(), bytes);
        true
    }

    /// The bytes of an asset.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&[u8]> {
        self.assets.get(name).map(Vec::as_slice)
    }

    /// Number of distinct assets.
    #[must_use]
    pub fn len(&self) -> usize {
        self.assets.len()
    }

    /// Whether the store is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.assets.is_empty()
    }

    /// All assets, by name.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.assets.iter().map(|(k, v)| (k.as_str(), v.as_slice()))
    }
}
