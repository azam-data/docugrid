use std::io::Cursor;

use fast_image_resize as fr;
use image::{DynamicImage, ImageDecoder, ImageReader, RgbaImage};

use crate::{
    Asset, Format, MAX_DECODE_ALLOC, MAX_DIMENSION, MAX_INPUT_BYTES, MediaError, Track, asset_name,
};

/// Import settings.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportOptions {
    /// Force a track; `None` lets the pipeline decide from the pixels.
    pub track: Option<Track>,
    /// Longest side kept for photos, in pixels. The default (2,480) is an A4
    /// page width at 300 DPI: nothing larger can ever be printed sharper.
    pub max_photo_px: u32,
    /// JPEG quality stored for photos (export re-encodes per preset).
    pub photo_quality: u8,
    /// Largest SVG a vectorised logo may become before the pipeline keeps it
    /// as PNG instead (a photo traced by mistake makes a huge SVG).
    pub max_vector_bytes: usize,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            track: None,
            max_photo_px: 2_480,
            photo_quality: 90,
            max_vector_bytes: 256 * 1024,
        }
    }
}

/// Imports an image file through the 3-track pipeline.
///
/// # Errors
/// [`MediaError`] for unsupported, oversized, corrupt or hostile input.
pub fn import(bytes: &[u8], options: &ImportOptions) -> Result<Asset, MediaError> {
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(MediaError::TooLarge(format!(
            "{} bytes (limit {MAX_INPUT_BYTES})",
            bytes.len()
        )));
    }
    match Format::sniff(bytes).ok_or(MediaError::Unsupported)? {
        Format::Svg => import_svg(bytes),
        Format::Png | Format::Jpeg => {
            let img = decode(bytes)?;
            let track = options.track.unwrap_or_else(|| classify(&img));
            match track {
                Track::Vector => match vectorise(&img, options) {
                    Ok(asset) => Ok(asset),
                    // Too complex to trace well: keep the pixels.
                    Err(_) => encode_png(&img, Track::Screenshot),
                },
                Track::Photo if has_alpha(&img) => encode_png(&img, Track::Screenshot),
                Track::Photo => {
                    let img = downsample(img, options.max_photo_px)?;
                    encode_jpeg(&img, options.photo_quality, Track::Photo)
                }
                Track::Screenshot => encode_png(&img, Track::Screenshot),
            }
        }
    }
}

fn import_svg(bytes: &[u8]) -> Result<Asset, MediaError> {
    let clean = docugrid_svg::sanitize_bytes(bytes)?;
    let (width, height) = svg_size(&clean.svg).unwrap_or((0, 0));
    let out = clean.svg.into_bytes();
    Ok(Asset {
        name: asset_name(&out, Format::Svg),
        bytes: out,
        track: Track::Vector,
        format: Format::Svg,
        width,
        height,
    })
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

/// Decodes PNG or JPEG under the size limits, with EXIF orientation applied.
pub(crate) fn decode(bytes: &[u8]) -> Result<DynamicImage, MediaError> {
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
    let orientation = decoder.orientation().ok();
    let mut img =
        DynamicImage::from_decoder(decoder).map_err(|e| MediaError::Decode(e.to_string()))?;
    if let Some(o) = orientation {
        img.apply_orientation(o);
    }
    Ok(img)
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
        return Err(MediaError::Encode("vector too complex".into()));
    }
    let clean = docugrid_svg::sanitize(&svg)?;
    let out = clean.svg.into_bytes();
    if out.len() > options.max_vector_bytes {
        return Err(MediaError::Encode("vector too complex".into()));
    }
    Ok(Asset {
        name: asset_name(&out, Format::Svg),
        bytes: out,
        track: Track::Vector,
        format: Format::Svg,
        width: w,
        height: h,
    })
}

/// Lanczos3 downsampling so the longest side is at most `max_px`.
pub(crate) fn downsample(img: DynamicImage, max_px: u32) -> Result<DynamicImage, MediaError> {
    let (w, h) = (img.width(), img.height());
    let longest = w.max(h);
    if longest <= max_px || max_px == 0 {
        return Ok(img);
    }
    let scale = f64::from(max_px) / f64::from(longest);
    let nw = ((f64::from(w) * scale).round() as u32).max(1);
    let nh = ((f64::from(h) * scale).round() as u32).max(1);
    resize_exact(img, nw, nh)
}

/// `img` at another size. It is taken, so that its pixels aren't kept beside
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
    Ok(Asset {
        name: asset_name(&bytes, Format::Jpeg),
        bytes,
        track,
        format: Format::Jpeg,
        width: w,
        height: h,
    })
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
    let mut opts = oxipng::Options::from_preset(2);
    opts.strip = oxipng::StripChunks::All;
    let bytes =
        oxipng::optimize_from_memory(&raw, &opts).map_err(|e| MediaError::Encode(e.to_string()))?;
    Ok(Asset {
        name: asset_name(&bytes, Format::Png),
        bytes,
        track,
        format: Format::Png,
        width: w,
        height: h,
    })
}
