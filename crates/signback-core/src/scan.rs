//! Reading the scan or photo: PNG or JPEG, size limits, camera rotation
//! (EXIF), scaled down to a working size.

use std::io::Cursor;

use image::{DynamicImage, ImageDecoder, ImageReader, Limits, imageops::FilterType};

use crate::SignbackError;
use crate::raster::Rgb;

/// Largest scan file read.
pub const MAX_SCAN_BYTES: usize = 80 * 1024 * 1024;
/// Longest side kept for analysis (about 260 dpi for an A4 page).
pub const WORK_LONG_SIDE: u32 = 3000;

/// Decodes a PNG or JPEG scan and scales it to at most
/// [`WORK_LONG_SIDE`] pixels on its longest side.
///
/// # Errors
/// [`SignbackError::Scan`] for files that are too big or not PNG/JPEG.
pub fn load(bytes: &[u8]) -> Result<Rgb, SignbackError> {
    if bytes.len() > MAX_SCAN_BYTES {
        return Err(SignbackError::Scan("the scan is larger than 80 MB".into()));
    }
    let bad =
        |e: &dyn std::fmt::Display| SignbackError::Scan(format!("could not read the scan: {e}"));
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| bad(&e))?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(20_000);
    limits.max_image_height = Some(20_000);
    limits.max_alloc = Some(1024 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|e| bad(&e))?;
    let orientation = decoder.orientation().map_err(|e| bad(&e))?;
    let mut img = DynamicImage::from_decoder(decoder).map_err(|e| bad(&e))?;
    img.apply_orientation(orientation);
    let (w, h) = (img.width(), img.height());
    if w < 200 || h < 200 {
        return Err(SignbackError::Scan(
            "the scan is too small (under 200 pixels on a side)".into(),
        ));
    }
    let long = w.max(h);
    if long > WORK_LONG_SIDE {
        let s = f64::from(WORK_LONG_SIDE) / f64::from(long);
        let nw = (f64::from(w) * s).round() as u32;
        let nh = (f64::from(h) * s).round() as u32;
        img = img.resize_exact(nw, nh, FilterType::Triangle);
    }
    let rgb = img.to_rgb8();
    let (w, h) = (rgb.width() as usize, rgb.height() as usize);
    let mut out = Rgb::new(w, h);
    for (px, p) in out.v.iter_mut().zip(rgb.pixels()) {
        *px = [
            f32::from(p[0]) / 255.0,
            f32::from(p[1]) / 255.0,
            f32::from(p[2]) / 255.0,
        ];
    }
    Ok(out)
}

/// Encodes a colour image as PNG (for the aligned-page preview).
pub fn png(img: &Rgb) -> Vec<u8> {
    let mut buf = image::RgbImage::new(img.w as u32, img.h as u32);
    for (p, c) in buf.pixels_mut().zip(&img.v) {
        *p = image::Rgb(c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8));
    }
    let mut out = Vec::new();
    // Writing to memory cannot fail for a valid buffer.
    let _ =
        DynamicImage::ImageRgb8(buf).write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png);
    out
}
