//! Fonts compiled into the binary.
//!
//! DocuGrid never scans system font folders while typesetting: a document must
//! render identically on every machine and must not be able to probe what is
//! installed. Phase 0 bundled the Noto families for Latin, Bangla and Arabic;
//! Phase 3 adds Noto Sans Math for equations. All are SIL Open Font License 1.1 (see `fonts/README.md`).

use typst::foundations::Bytes;
use typst::text::Font;

/// Font family names available to documents, in fallback order.
pub const FAMILIES: [&str; 3] = ["Noto Sans", "Noto Sans Bengali", "Noto Naskh Arabic"];

/// Font used for equations (has an OpenType MATH table).
pub const MATH_FAMILY: &str = "Noto Sans Math";

static FONT_FILES: [&[u8]; 7] = [
    include_bytes!("../fonts/NotoSans-Regular.ttf"),
    include_bytes!("../fonts/NotoSans-Bold.ttf"),
    include_bytes!("../fonts/NotoSansBengali-Regular.ttf"),
    include_bytes!("../fonts/NotoSansBengali-Bold.ttf"),
    include_bytes!("../fonts/NotoNaskhArabic-Regular.ttf"),
    include_bytes!("../fonts/NotoNaskhArabic-Bold.ttf"),
    include_bytes!("../fonts/NotoSansMath-Regular.ttf"),
];

/// The raw bundled font files.
pub(crate) fn font_files() -> &'static [&'static [u8]] {
    &FONT_FILES
}

/// Parses every bundled font face.
pub fn bundled_fonts() -> Vec<Font> {
    FONT_FILES
        .iter()
        .flat_map(|data| Font::iter(Bytes::new(*data)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bundled_file_parses_and_all_families_exist() {
        let fonts = bundled_fonts();
        assert_eq!(fonts.len(), FONT_FILES.len());
        for family in FAMILIES.into_iter().chain([MATH_FAMILY]) {
            assert!(
                fonts.iter().any(|f| f.info().family == family),
                "missing font family {family}"
            );
        }
    }
}
