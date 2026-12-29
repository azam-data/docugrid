use crate::import::{decode, encode_jpeg, encode_png, resize_exact, svg_size};
use crate::{Format, MediaError, Track};

/// PDF export presets (blueprint §5.2 "Publish").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExportPreset {
    /// 300 DPI, JPEG quality 85.
    #[default]
    Print,
    /// 150 DPI, JPEG quality 78.
    Digital,
    /// For a print shop: 300 DPI, JPEG quality 92, with room round the page
    /// to trim it ([`BLEED_MM`]) and marks that show where.
    PrintShop,
}

/// How far a print shop's page goes past its edges, in millimetres.
pub const BLEED_MM: f64 = 3.0;

impl ExportPreset {
    /// Pixels per inch.
    #[must_use]
    pub fn dpi(self) -> f64 {
        match self {
            Self::Print | Self::PrintShop => 300.0,
            Self::Digital => 150.0,
        }
    }

    /// JPEG quality.
    #[must_use]
    pub fn jpeg_quality(self) -> u8 {
        match self {
            Self::Print => 85,
            Self::Digital => 78,
            Self::PrintShop => 92,
        }
    }

    /// How far the page goes past its edges, in millimetres.
    #[must_use]
    pub fn bleed_mm(self) -> f64 {
        match self {
            Self::Print | Self::Digital => 0.0,
            Self::PrintShop => BLEED_MM,
        }
    }
}

/// A non-destructive crop, in thousandths of the image from each edge (the
/// same units as the `crop` of an image block in `document.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Crop {
    pub left: u16,
    pub top: u16,
    pub right: u16,
    pub bottom: u16,
}

impl Crop {
    fn validate(self) -> Result<(), MediaError> {
        if u32::from(self.left) + u32::from(self.right) >= 1000
            || u32::from(self.top) + u32::from(self.bottom) >= 1000
        {
            return Err(MediaError::Invalid("crop removes the whole image"));
        }
        Ok(())
    }

    fn is_none(self) -> bool {
        self == Self::default()
    }
}

/// An image ready for the PDF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared {
    /// Encoded bytes (same format as the stored asset).
    pub bytes: Vec<u8>,
    /// Format of `bytes`.
    pub format: Format,
    /// Pixel size after crop and resampling.
    pub width: u32,
    /// Pixel size after crop and resampling.
    pub height: u32,
}

/// Bakes the crop and resamples a stored asset for the width it is shown
/// at in the PDF (in millimetres) under `preset`.
///
/// Raster crops are applied to the pixels, so the cut-away parts are not in
/// the PDF. SVG crops set the viewBox: what is outside is not drawn, but its
/// shapes stay in the vector data (see the Phase 3 notes).
///
/// A JPEG that needs neither cropping nor shrinking is passed through as is,
/// to avoid a second round of compression.
///
/// # Errors
/// [`MediaError`] for an invalid crop or an asset that no longer decodes.
pub fn prepare_for_export(
    bytes: &[u8],
    shown_width_mm: f64,
    crop: Option<Crop>,
    preset: ExportPreset,
) -> Result<Prepared, MediaError> {
    let crop = crop.unwrap_or_default();
    crop.validate()?;
    if !(shown_width_mm.is_finite() && shown_width_mm > 0.0 && shown_width_mm < 10_000.0) {
        return Err(MediaError::Invalid("shown width out of range"));
    }
    let format = Format::sniff(bytes).ok_or(MediaError::Unsupported)?;
    if format == Format::Svg {
        return crop_svg(bytes, crop);
    }
    let img = decode(bytes)?;
    let (w, h) = (img.width(), img.height());
    let x0 = (u64::from(w) * u64::from(crop.left) / 1000) as u32;
    let y0 = (u64::from(h) * u64::from(crop.top) / 1000) as u32;
    let x1 = w - (u64::from(w) * u64::from(crop.right) / 1000) as u32;
    let y1 = h - (u64::from(h) * u64::from(crop.bottom) / 1000) as u32;
    let (cw, ch) = ((x1 - x0).max(1), (y1 - y0).max(1));
    let target_w = ((shown_width_mm / 25.4) * preset.dpi()).round().max(1.0) as u32;

    if crop.is_none() && cw <= target_w && format == Format::Jpeg {
        return Ok(Prepared {
            bytes: bytes.to_vec(),
            format,
            width: w,
            height: h,
        });
    }
    // One copy at a time: a large picture is most of what an export holds.
    let mut img = if crop.is_none() {
        img
    } else {
        img.crop_imm(x0, y0, cw, ch)
    };
    if cw > target_w {
        let th = ((f64::from(ch) * f64::from(target_w) / f64::from(cw)).round() as u32).max(1);
        img = resize_exact(img, target_w, th)?;
    }
    let asset = match format {
        Format::Jpeg => encode_jpeg(&img, preset.jpeg_quality(), Track::Photo)?,
        _ => encode_png(&img, Track::Screenshot)?,
    };
    Ok(Prepared {
        bytes: asset.bytes,
        format: asset.format,
        width: asset.width,
        height: asset.height,
    })
}

/// Fades a prepared picture to `percent` of its strength. One with parts
/// that can be seen through (PNG), or with nothing known behind it (`over`
/// is `None`), comes out as a PNG that can be seen through; a photo over the
/// colour `over` is mixed with it and stays a photo, which is much smaller.
/// An SVG has to be drawn as a PNG first.
///
/// # Errors
/// [`MediaError`] when `picture` does not decode or is an SVG.
pub fn fade(
    picture: Prepared,
    percent: u8,
    over: Option<[u8; 3]>,
    preset: ExportPreset,
) -> Result<Prepared, MediaError> {
    if percent >= 100 {
        return Ok(picture);
    }
    let part = u32::from(percent);
    let share =
        |v: u8, rest: u8| ((u32::from(v) * part + u32::from(rest) * (100 - part)) / 100) as u8;
    let asset = match (picture.format, over) {
        (Format::Svg, _) => return Err(MediaError::Unsupported),
        (Format::Jpeg, Some(over)) => {
            let mut img = decode(&picture.bytes)?.to_rgb8();
            for px in img.pixels_mut() {
                for (v, rest) in px.0.iter_mut().zip(over) {
                    *v = share(*v, rest);
                }
            }
            encode_jpeg(&img.into(), preset.jpeg_quality(), Track::Photo)?
        }
        _ => {
            let mut img = decode(&picture.bytes)?.to_rgba8();
            for px in img.pixels_mut() {
                px.0[3] = share(px.0[3], 0);
            }
            encode_png(&img.into(), Track::Screenshot)?
        }
    };
    Ok(Prepared {
        bytes: asset.bytes,
        format: asset.format,
        width: asset.width,
        height: asset.height,
    })
}

/// Turns a prepared picture clockwise by `quarters` of a full turn, for a
/// file format that is best given the picture already turned (Word).
///
/// # Errors
/// [`MediaError`] when `picture` does not decode.
pub fn turn(picture: Prepared, quarters: u8, preset: ExportPreset) -> Result<Prepared, MediaError> {
    let quarters = quarters % 4;
    if quarters == 0 {
        return Ok(picture);
    }
    if picture.format == Format::Svg {
        return turn_svg(&picture, quarters);
    }
    let img = decode(&picture.bytes)?;
    let img = match quarters {
        1 => img.rotate90(),
        2 => img.rotate180(),
        _ => img.rotate270(),
    };
    let asset = match picture.format {
        Format::Jpeg => encode_jpeg(&img, preset.jpeg_quality(), Track::Photo)?,
        _ => encode_png(&img, Track::Screenshot)?,
    };
    Ok(Prepared {
        bytes: asset.bytes,
        format: asset.format,
        width: asset.width,
        height: asset.height,
    })
}

fn turn_svg(picture: &Prepared, quarters: u8) -> Result<Prepared, MediaError> {
    let svg = std::str::from_utf8(&picture.bytes).map_err(|_| MediaError::Unsupported)?;
    let (w, h) = (picture.width, picture.height);
    let (tw, th) = if quarters == 2 { (w, h) } else { (h, w) };
    let matrix = match quarters {
        1 => format!("0 1 -1 0 {h} 0"),
        2 => format!("-1 0 0 -1 {w} {h}"),
        _ => format!("0 -1 1 0 0 {w}"),
    };
    let inner = nested_svg(svg, w, h)?;
    let outer = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {tw} {th}" width="{tw}" height="{th}"><g transform="matrix({matrix})">{inner}</g></svg>"#
    );
    let clean = docugrid_svg::sanitize(&outer)?;
    Ok(Prepared {
        bytes: clean.svg.into_bytes(),
        format: Format::Svg,
        width: tw,
        height: th,
    })
}

/// A sanitized SVG as an element of another, `w` by `h` of its units.
fn nested_svg(svg: &str, w: u32, h: u32) -> Result<String, MediaError> {
    let (tag, body) = svg
        .strip_prefix("<svg xmlns=\"http://www.w3.org/2000/svg\"")
        .and_then(|rest| rest.split_once('>'))
        .ok_or(MediaError::Invalid("unexpected SVG root"))?;
    let tag = drop_attr(&drop_attr(tag, "width"), "height");
    Ok(format!("<svg width=\"{w}\" height=\"{h}\"{tag}>{body}"))
}

fn crop_svg(bytes: &[u8], crop: Crop) -> Result<Prepared, MediaError> {
    let clean = docugrid_svg::sanitize_bytes(bytes)?;
    let (w, h) = svg_size(&clean.svg).unwrap_or((0, 0));
    if crop.is_none() || w == 0 || h == 0 {
        return Ok(Prepared {
            bytes: clean.svg.into_bytes(),
            format: Format::Svg,
            width: w,
            height: h,
        });
    }
    let (fw, fh) = (f64::from(w), f64::from(h));
    let x = fw * f64::from(crop.left) / 1000.0;
    let y = fh * f64::from(crop.top) / 1000.0;
    let cw = fw * f64::from(1000 - crop.left - crop.right) / 1000.0;
    let ch = fh * f64::from(1000 - crop.top - crop.bottom) / 1000.0;
    // Nest the original (sized to its full box) inside a viewport that shows
    // only the cropped window.
    let inner = nested_svg(&clean.svg, w, h)?;
    let outer = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x:.3} {y:.3} {cw:.3} {ch:.3}" width="{cw:.3}" height="{ch:.3}">{inner}</svg>"#
    );
    let clean = docugrid_svg::sanitize(&outer)?;
    Ok(Prepared {
        bytes: clean.svg.into_bytes(),
        format: Format::Svg,
        width: cw.round() as u32,
        height: ch.round() as u32,
    })
}

/// Removes ` name="..."` from a sanitized start tag (the sanitizer always
/// writes attributes in that form, with `"` escaped inside values).
fn drop_attr(tag: &str, name: &str) -> String {
    let needle = format!(" {name}=\"");
    let Some(start) = tag.find(&needle) else {
        return tag.to_string();
    };
    let after = start + needle.len();
    match tag[after..].find('"') {
        Some(end) => format!("{}{}", &tag[..start], &tag[after + end + 1..]),
        None => tag.to_string(),
    }
}
