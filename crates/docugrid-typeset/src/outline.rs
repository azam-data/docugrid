//! Turns the text inside SVG pictures into outlines before typesetting.
//!
//! Typst places SVG text through the PDF writer's SVG converter, which
//! cannot record which characters a shaped Bangla or Arabic glyph stands
//! for. PDF/A-2a and PDF/UA-1 refuse such glyphs ("text with missing
//! codepoints"). Charts and pictures are tagged figures whose meaning is
//! carried by their alt text, so their inner lettering is drawn as shapes:
//! the result looks the same, works for every script and exports cleanly.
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

/// Returns the SVG with every `<text>` drawn as paths, cleaned again.
/// SVGs without text are returned unchanged.
pub fn outline_text(svg: &[u8]) -> Result<Vec<u8>, String> {
    let Ok(source) = std::str::from_utf8(svg) else {
        return Err("SVG is not UTF-8".into());
    };
    if !source.contains("<text") {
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
    let written = tree.to_string(&usvg::WriteOptions::default());
    let clean = docugrid_svg::sanitize(&written).map_err(|e| e.to_string())?;
    Ok(clean.svg.into_bytes())
}

#[cfg(test)]
mod tests {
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
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><image href="file:///etc/passwd" width="10" height="10"/><text x="1" y="5">a</text></svg>"#;
        let out = String::from_utf8(outline_text(svg.as_bytes()).unwrap()).unwrap();
        assert!(!out.contains("passwd"));
        assert!(!out.contains("<image"));
    }

    #[test]
    fn svg_without_text_is_unchanged() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="5" height="5"/></svg>"#;
        assert_eq!(outline_text(svg).unwrap(), svg.to_vec());
    }
}
