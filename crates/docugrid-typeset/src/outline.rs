//! Turns the text inside SVG pictures into outlines before typesetting,
//! when it needs complex shaping.
//!
//! Typst places SVG text through the PDF writer's SVG converter, which
//! cannot record which characters a shaped Bangla or Arabic glyph stands
//! for. PDF/A-2a and PDF/UA-1 refuse such glyphs ("text with missing
//! codepoints"). Charts and pictures are tagged figures whose meaning is
//! carried by their alt text, so in an SVG that holds such text the
//! lettering is drawn as shapes: the result looks the same and exports
//! cleanly. SVGs with only Latin-script text keep real text, which is
//! smaller and stays selectable.
//!
//! Only the bundled fonts are used, and any external reference (file or
//! web link) is refused, so this step cannot read anything either.

use std::sync::{Arc, OnceLock};

use usvg::fontdb;

fn font_db() -> Arc<fontdb::Database> {
    static DB: OnceLock<Arc<fontdb::Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = fontdb::Database::new();
        for data in crate::fonts::font_files() {
            db.load_font_data(data.to_vec());
        }
        db.set_sans_serif_family(crate::fonts::FAMILIES[0]);
        Arc::new(db)
    })
    .clone()
}

/// Scripts whose glyphs cannot be mapped back to characters one by one
/// (Hebrew, Arabic, Syriac, Thaana, all Indic scripts including Bangla,
/// Thai, Lao, Tibetan, Myanmar, Khmer, presentation forms, ...).
fn needs_shaping(c: char) -> bool {
    matches!(
        u32::from(c),
        0x0590..=0x1CFF | 0xA800..=0xABFF | 0xFB1D..=0xFEFF | 0x1_0800..=0x1_FFFF
    )
}

/// Returns the SVG with every `<text>` drawn as paths and cleaned again,
/// if any of its text needs complex shaping; otherwise unchanged.
pub fn outline_text(svg: &[u8]) -> Result<Vec<u8>, String> {
    let Ok(source) = std::str::from_utf8(svg) else {
        return Err("SVG is not UTF-8".into());
    };
    if !source.contains("<text") || !source.chars().any(needs_shaping) {
        return Ok(svg.to_vec());
    }
    let options = usvg::Options {
        resources_dir: None,
        font_family: crate::fonts::FAMILIES[0].to_string(),
        fontdb: font_db(),
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..usvg::Options::default()
    };
    let tree = usvg::Tree::from_str(source, &options).map_err(|e| e.to_string())?;
    // Two decimals in chart units (pixels) is far below print resolution
    // and keeps the outlines small.
    let written = tree.to_string(&usvg::WriteOptions {
        coordinates_precision: 2,
        transforms_precision: 4,
        indent: usvg::Indent::None,
        ..usvg::WriteOptions::default()
    });
    let clean = docugrid_svg::sanitize(&written).map_err(|e| e.to_string())?;
    Ok(clean.svg.into_bytes())
}

/// Draws an SVG (bundled fonts only, no external references) as a PNG
/// `width_px` wide. Returns the PNG and its pixel size. Used for the
/// picture Word shows when it cannot draw the SVG itself.
pub fn rasterize_svg(svg: &[u8], width_px: u32) -> Result<(Vec<u8>, u32, u32), String> {
    draw(svg, width_px, resvg::tiny_skia::Color::WHITE)
}

/// As [`rasterize_svg`], but what the SVG leaves empty can be seen through.
pub(crate) fn draw_svg(svg: &[u8], width_px: u32) -> Result<(Vec<u8>, u32, u32), String> {
    draw(svg, width_px, resvg::tiny_skia::Color::TRANSPARENT)
}

fn draw(
    svg: &[u8],
    width_px: u32,
    paper: resvg::tiny_skia::Color,
) -> Result<(Vec<u8>, u32, u32), String> {
    let options = usvg::Options {
        resources_dir: None,
        font_family: crate::fonts::FAMILIES[0].to_string(),
        fontdb: font_db(),
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..usvg::Options::default()
    };
    let tree = usvg::Tree::from_data(svg, &options).map_err(|e| e.to_string())?;
    let size = tree.size();
    if !(size.width() > 0.0 && size.height() > 0.0) {
        return Err("SVG has no size".into());
    }
    let width_px = width_px.clamp(16, 4000);
    let scale = f64::from(width_px) / f64::from(size.width());
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let height_px = ((f64::from(size.height()) * scale).round() as u32).clamp(1, 8000);
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width_px, height_px)
        .ok_or_else(|| "picture too large".to_string())?;
    pixmap.fill(paper);
    #[allow(clippy::cast_possible_truncation)]
    let transform = resvg::tiny_skia::Transform::from_scale(scale as f32, scale as f32);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    let png = pixmap.encode_png().map_err(|e| e.to_string())?;
    Ok((png, width_px, height_px))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn text_in_every_script_becomes_paths() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="300" height="60" viewBox="0 0 300 60" font-family="Noto Sans, Noto Sans Bengali, Noto Naskh Arabic"><text x="5" y="20" font-size="14">Loan mix</text><text x="5" y="40" font-size="14">ঋণের মিশ্রণ</text><text x="150" y="40" font-size="14">الودائع</text></svg>"#;
        let out = String::from_utf8(outline_text(svg.as_bytes()).unwrap()).unwrap();
        assert!(!out.contains("<text"), "{out}");
        assert!(out.matches("<path").count() >= 3, "{out}");
    }

    #[test]
    fn external_references_are_not_followed() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><image href="file:///etc/passwd" width="10" height="10"/><text x="1" y="5">ক</text></svg>"#;
        let out = String::from_utf8(outline_text(svg.as_bytes()).unwrap()).unwrap();
        assert!(!out.contains("passwd"));
        assert!(!out.contains("<image"));
    }

    #[test]
    fn latin_only_text_stays_text() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="20"><text x="1" y="15">Q1 2026 – 12.5% €</text></svg>"#;
        assert_eq!(
            outline_text(svg.as_bytes()).unwrap(),
            svg.as_bytes().to_vec()
        );
    }

    #[test]
    fn svg_becomes_png_of_the_asked_width() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100"><rect width="100" height="50" fill="red"/><text x="5" y="80" font-size="14">ঋণ</text></svg>"#;
        let (png, w, h) = rasterize_svg(svg.as_bytes(), 400).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        assert_eq!((w, h), (400, 200));
    }

    #[test]
    fn svg_without_text_is_unchanged() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="5" height="5"/></svg>"#;
        assert_eq!(outline_text(svg).unwrap(), svg.to_vec());
    }
}
