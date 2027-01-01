use std::io::Cursor;

use fast_image_resize as fr;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageReader, RgbaImage};

use crate::asis::{bare_jpeg, bare_png};
use crate::colour::to_srgb;
use crate::{
    Asset, Format, MAX_DECODE_ALLOC, MAX_DIMENSION, MAX_INPUT_BYTES, MediaError, Size, Track,
    asset_name,
};

/// Pixels per inch of a good print: a picture never needs more of them.
pub const PRINT_DPI: f64 = 300.0;
/// A4, upright, in millimetres.
pub const A4_MM: (f64, f64) = (210.0, 297.0);
/// JPEG quality of a photo kept at full size that can't be kept as it came.
const FULL_QUALITY: u8 = 95;

/// Import settings.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportOptions {
    /// Force a track; `None` lets the pipeline decide from the pixels
    /// between [`Track::Photo`] and [`Track::Screenshot`]. A picture is
    /// redrawn as shapes only when [`Track::Vector`] asks for it.
    pub track: Option<Track>,
    /// Width and height of the largest page that can show the picture, in
    /// millimetres. What it has beyond [`PRINT_DPI`] on all of that page is
    /// left out.
    pub page_mm: (f64, f64),
    /// Keep all its pixels, whatever the page.
    pub keep_full: bool,
    /// JPEG quality stored for photos (export re-encodes per preset).
    pub photo_quality: u8,
    /// Largest SVG that a redrawn logo may become (a photo traced by mistake
    /// makes a huge one).
    pub max_vector_bytes: usize,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            track: None,
            page_mm: A4_MM,
            keep_full: false,
            photo_quality: 90,
            max_vector_bytes: 256 * 1024,
        }
    }
}

/// Imports an image file through the 3-track pipeline. [`Asset::came`] of the
/// result says what the file was.
///
/// # Errors
/// [`MediaError`] for unsupported, oversized, corrupt or hostile input, and
/// for a picture that can't be redrawn as shapes when that was asked.
pub fn import(bytes: &[u8], options: &ImportOptions) -> Result<Asset, MediaError> {
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(MediaError::TooLarge(format!(
            "{} bytes (limit {MAX_INPUT_BYTES})",
            bytes.len()
        )));
    }
    let format = Format::sniff(bytes).ok_or(MediaError::Unsupported)?;
    if format == Format::Svg {
        return import_svg(bytes);
    }
    let read = read(bytes)?;
    let (width, height) = (read.img.width(), read.img.height());
    let mut asset = match options.track {
        Some(Track::Vector) => vectorise(&read.img, options)?,
        track => import_pixels(bytes, format, read, track, options)?,
    };
    asset.came = Size {
        bytes: bytes.len(),
        width,
        height,
    };
    Ok(asset)
}

/// Whether the bytes are a picture that [`import`] takes.
///
/// # Errors
/// As [`import`].
pub fn check(bytes: &[u8]) -> Result<(), MediaError> {
    match Format::sniff(bytes).ok_or(MediaError::Unsupported)? {
        Format::Svg => docugrid_svg::sanitize_bytes(bytes).map(drop)?,
        Format::Png | Format::Jpeg => read(bytes).map(drop)?,
    }
    Ok(())
}

fn import_pixels(
    bytes: &[u8],
    format: Format,
    read: Read,
    track: Option<Track>,
    options: &ImportOptions,
) -> Result<Asset, MediaError> {
    let Read { img, as_it_came } = read;
    let (w, h) = (img.width(), img.height());
    let track = track.unwrap_or_else(|| classify(&img));
    // A JPEG never becomes a PNG: what its packing did to flat colours would
    // make that many times larger.
    let photo = format == Format::Jpeg || (track == Track::Photo && !has_alpha(&img));
    let as_it_came = || {
        let bare = match format {
            _ if !as_it_came => None,
            Format::Jpeg => bare_jpeg(bytes),
            _ => bare_png(bytes),
        }?;
        let track = match format {
            Format::Jpeg => Track::Photo,
            _ => Track::Screenshot,
        };
        Some(packed(bare, format, track, w, h))
    };
    if options.keep_full {
        return match as_it_came() {
            Some(asset) => Ok(asset),
            None if format == Format::Jpeg => encode_jpeg(&img, FULL_QUALITY, Track::Photo),
            None => encode_png(&img, Track::Screenshot),
        };
    }
    let (fit_w, fit_h) = fit((w, h), options.page_mm);
    let shrunk = (fit_w, fit_h) != (w, h);
    let img = if shrunk {
        resize_exact(img, fit_w, fit_h)?
    } else {
        img
    };
    let made = if photo {
        encode_jpeg(&img, options.photo_quality, Track::Photo)?
    } else {
        encode_png(&img, Track::Screenshot)?
    };
    let keep = match format {
        // Packing a photo again costs a little of it: that has to be worth it.
        Format::Jpeg if !shrunk => made.bytes.len() > bytes.len() / 5 * 4,
        // Thin lines can take more when shrunk, which only packing both tells.
        _ if shrunk && !photo => true,
        _ => made.bytes.len() > bytes.len(),
    };
    if keep
        && let Some(bare) = as_it_came()
        && (bare.bytes.len() <= made.bytes.len() || (format == Format::Jpeg && !shrunk))
    {
        return Ok(bare);
    }
    Ok(made)
}

/// The size in pixels that a picture of `size` is kept at: as large as fits on
/// all of a page at [`PRINT_DPI`], and never larger than it is.
fn fit(size: (u32, u32), page_mm: (f64, f64)) -> (u32, u32) {
    let room = |mm: f64, px: u32| (mm / 25.4 * PRINT_DPI).round() / f64::from(px);
    let scale = room(page_mm.0, size.0).min(room(page_mm.1, size.1));
    if !(scale > 0.0 && scale < 1.0) {
        return size;
    }
    let part = |px: u32| ((f64::from(px) * scale).round() as u32).max(1);
    (part(size.0), part(size.1))
}

fn import_svg(bytes: &[u8]) -> Result<Asset, MediaError> {
    let clean = docugrid_svg::sanitize_bytes(bytes)?;
    let (width, height) = svg_size(&clean.svg).unwrap_or((0, 0));
    let mut asset = packed(
        clean.svg.into_bytes(),
        Format::Svg,
        Track::Vector,
        width,
        height,
    );
    asset.came.bytes = bytes.len();
    Ok(asset)
}

/// Encoded bytes as an asset.
fn packed(bytes: Vec<u8>, format: Format, track: Track, width: u32, height: u32) -> Asset {
    Asset {
        name: asset_name(&bytes, format),
        track,
        format,
        width,
        height,
        came: Size {
            bytes: bytes.len(),
            width,
            height,
        },
        bytes,
    }
}

/// Size of an SVG from its viewBox (or width/height), rounded.
pub(crate) fn svg_size(svg: &str) -> Option<(u32, u32)> {
    let doc = roxmltree::Document::parse(svg).ok()?;
    let root = doc.root_element();
    if let Some(vb) = root.attribute("viewBox") {
        let n: Vec<f64> = vb
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse().ok())
            .collect();
        if n.len() == 4 && n[2] > 0.0 && n[3] > 0.0 {
            return Some((n[2].round() as u32, n[3].round() as u32));
        }
    }
    let num = |a: &str| -> Option<f64> {
        let v = root.attribute(a)?;
        v.trim_end_matches("px").trim().parse().ok()
    };
    Some((num("width")?.round() as u32, num("height")?.round() as u32))
}

/// A decoded picture, upright and in sRGB.
struct Read {
    img: DynamicImage,
    /// It was so already: its file can be kept with the pixels as they are.
    as_it_came: bool,
}

/// Decodes PNG or JPEG under the size limits, turned as its EXIF data says
/// and with the colours of its profile.
pub(crate) fn decode(bytes: &[u8]) -> Result<DynamicImage, MediaError> {
    read(bytes).map(|read| read.img)
}

fn read(bytes: &[u8]) -> Result<Read, MediaError> {
    // Read the size from the header first, so a "decompression bomb" is
    // refused before any decoder allocates.
    if let Some((w, h)) = header_dimensions(bytes) {
        check_dimensions(w, h)?;
    }
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| MediaError::Decode(e.to_string()))?;
    match reader.format() {
        Some(image::ImageFormat::Png | image::ImageFormat::Jpeg) => {}
        _ => return Err(MediaError::Unsupported),
    }
    let mut decoder = reader
        .into_decoder()
        .map_err(|e| MediaError::Decode(e.to_string()))?;
    let (w, h) = decoder.dimensions();
    check_dimensions(w, h)?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_ALLOC);
    decoder
        .set_limits(limits)
        .map_err(|e| MediaError::TooLarge(e.to_string()))?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let profile = decoder.icc_profile().ok().flatten();
    let mut img =
        DynamicImage::from_decoder(decoder).map_err(|e| MediaError::Decode(e.to_string()))?;
    img.apply_orientation(orientation);
    let (img, recoloured) = match profile {
        Some(profile) => to_srgb(img, &profile),
        None => (img, false),
    };
    Ok(Read {
        img,
        as_it_came: orientation == Orientation::NoTransforms && !recoloured,
    })
}

fn check_dimensions(w: u32, h: u32) -> Result<(), MediaError> {
    if w == 0 || h == 0 || w > MAX_DIMENSION || h > MAX_DIMENSION {
        return Err(MediaError::TooLarge(format!(
            "{w}×{h} pixels (limit {MAX_DIMENSION} per side)"
        )));
    }
    Ok(())
}

/// Width and height from a PNG IHDR or a JPEG SOF segment.
pub(crate) fn header_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    let be32 = |i: usize| -> Option<u32> {
        Some(u32::from_be_bytes(bytes.get(i..i + 4)?.try_into().ok()?))
    };
    let be16 = |i: usize| -> Option<u32> {
        Some(u32::from(u16::from_be_bytes(
            bytes.get(i..i + 2)?.try_into().ok()?,
        )))
    };
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        if bytes.get(12..16)? != b"IHDR" {
            return None;
        }
        return Some((be32(16)?, be32(20)?));
    }
    if bytes.starts_with(&[0xFF, 0xD8]) {
        let mut i = 2;
        while i + 4 <= bytes.len() {
            if bytes[i] != 0xFF {
                return None;
            }
            let marker = bytes[i + 1];
            if marker == 0xFF {
                i += 1;
                continue;
            }
            if matches!(marker, 0xD0..=0xD9 | 0x01) {
                i += 2;
                continue;
            }
            let len = be16(i + 2)? as usize;
            if matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
                return Some((be16(i + 7)?, be16(i + 5)?));
            }
            i += 2 + len;
        }
    }
    None
}

fn has_alpha(img: &DynamicImage) -> bool {
    img.color().has_alpha() && img.to_rgba8().pixels().any(|p| p.0[3] != 255)
}

/// Picks a track from the pixels: few colours and large flat areas mean a
/// logo; large flat areas with many colours a screenshot; otherwise a photo.
fn classify(img: &DynamicImage) -> Track {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let step_x = (w / 256).max(1);
    let step_y = (h / 256).max(1);
    let mut colours = std::collections::HashSet::new();
    let (mut flat, mut pairs) = (0u32, 0u32);
    let mut y = 0;
    while y < h {
        let mut prev: Option<[u8; 4]> = None;
        let mut x = 0;
        while x < w {
            let p = rgba.get_pixel(x, y).0;
            // 5 bits per channel: ignores JPEG noise in flat colours.
            colours.insert([p[0] >> 3, p[1] >> 3, p[2] >> 3, p[3] >> 3]);
            if let Some(q) = prev {
                pairs += 1;
                if p.iter().zip(q).all(|(a, b)| a.abs_diff(b) <= 6) {
                    flat += 1;
                }
            }
            prev = Some(p);
            x += step_x;
        }
        y += step_y;
    }
    let flat_ratio = if pairs == 0 {
        1.0
    } else {
        f64::from(flat) / f64::from(pairs)
    };
    if colours.len() <= 24 && flat_ratio > 0.85 && w.max(h) <= 4_096 {
        Track::Vector
    } else if flat_ratio > 0.6 {
        Track::Screenshot
    } else {
        Track::Photo
    }
}

fn vectorise(img: &DynamicImage, options: &ImportOptions) -> Result<Asset, MediaError> {
    if classify(img) != Track::Vector {
        return Err(MediaError::NotALogo);
    }
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let colour = vtracer::ColorImage {
        pixels: rgba.into_raw(),
        width: w as usize,
        height: h as usize,
    };
    let config = vtracer::Config::from_preset(vtracer::Preset::Poster);
    let svg = config
        .build()
        .and_then(|p| p.to_svg(&colour))
        .map_err(|e| MediaError::Encode(e.to_string()))?;
    if svg.len() > options.max_vector_bytes {
        return Err(MediaError::NotALogo);
    }
    let clean = docugrid_svg::sanitize(&svg)?;
    let out = clean.svg.into_bytes();
    if out.len() > options.max_vector_bytes {
        return Err(MediaError::NotALogo);
    }
    Ok(packed(out, Format::Svg, Track::Vector, w, h))
}

/// `img` at another size (Lanczos3). It is taken, so that its pixels aren't kept beside
/// the copies that resizing makes.
pub(crate) fn resize_exact(
    img: DynamicImage,
    nw: u32,
    nh: u32,
) -> Result<DynamicImage, MediaError> {
    let alpha = img.color().has_alpha();
    let rgba = img.into_rgba8();
    let (w, h) = rgba.dimensions();
    let src = fr::images::Image::from_vec_u8(w, h, rgba.into_raw(), fr::PixelType::U8x4)
        .map_err(|e| MediaError::Encode(e.to_string()))?;
    let mut dst = fr::images::Image::new(nw, nh, fr::PixelType::U8x4);
    // Without alpha there is nothing to multiply by, which takes one more copy.
    let opts = fr::ResizeOptions::new()
        .resize_alg(fr::ResizeAlg::Convolution(fr::FilterType::Lanczos3))
        .use_alpha(alpha);
    fr::Resizer::new()
        .resize(&src, &mut dst, &opts)
        .map_err(|e| MediaError::Encode(e.to_string()))?;
    let out = RgbaImage::from_raw(nw, nh, dst.into_vec())
        .ok_or(MediaError::Encode("resize buffer".into()))?;
    Ok(DynamicImage::ImageRgba8(out))
}

pub(crate) fn encode_jpeg(
    img: &DynamicImage,
    quality: u8,
    track: Track,
) -> Result<Asset, MediaError> {
    let rgb = img.to_rgb8();
    let (w, h) = rgb.dimensions();
    let bytes = mozjpeg_rs::Encoder::new(mozjpeg_rs::Preset::BaselineBalanced)
        .quality(quality)
        .encode_rgb(rgb.as_raw(), w, h)
        .map_err(|e| MediaError::Encode(e.to_string()))?;
    Ok(packed(bytes, Format::Jpeg, track, w, h))
}

pub(crate) fn encode_png(img: &DynamicImage, track: Track) -> Result<Asset, MediaError> {
    let (w, h) = (img.width(), img.height());
    let mut raw = Vec::new();
    let img = if img.color().has_alpha() {
        DynamicImage::ImageRgba8(img.to_rgba8())
    } else {
        DynamicImage::ImageRgb8(img.to_rgb8())
    };
    img.write_to(&mut Cursor::new(&mut raw), image::ImageFormat::Png)
        .map_err(|e| MediaError::Encode(e.to_string()))?;
    let bytes = oxipng::optimize_from_memory(&raw, &png_options())
        .map_err(|e| MediaError::Encode(e.to_string()))?;
    Ok(packed(bytes, Format::Png, track, w, h))
}

/// How PNGs are packed: nothing but the picture stays.
pub(crate) fn png_options() -> oxipng::Options {
    let mut options = oxipng::Options::from_preset(2);
    options.strip = oxipng::StripChunks::All;
    options
}
