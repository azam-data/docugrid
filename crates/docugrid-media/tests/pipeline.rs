//! 3-track pipeline: tracks, metadata stripping, limits, dedupe, crops.

use std::io::Cursor;

use docugrid_media::{
    AssetStore, Crop, ExportPreset, Format, ImportOptions, MediaError, Track, import,
    is_asset_name, prepare_for_export, turn,
};
use image::{DynamicImage, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};

fn png_bytes(img: &DynamicImage) -> Vec<u8> {
    let mut out = Vec::new();
    img.write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .expect("png");
    out
}

fn jpeg_bytes(img: &DynamicImage) -> Vec<u8> {
    let mut out = Vec::new();
    DynamicImage::ImageRgb8(img.to_rgb8())
        .write_to(&mut Cursor::new(&mut out), ImageFormat::Jpeg)
        .expect("jpeg");
    out
}

/// Two-colour logo: a red disc on white.
fn logo() -> DynamicImage {
    let mut img = RgbImage::from_pixel(200, 120, Rgb([255, 255, 255]));
    for (x, y, p) in img.enumerate_pixels_mut() {
        let (dx, dy) = (x as i32 - 100, y as i32 - 60);
        if dx * dx + dy * dy < 40 * 40 {
            *p = Rgb([200, 20, 30]);
        }
    }
    DynamicImage::ImageRgb8(img)
}

/// Noisy gradient: behaves like a photograph.
fn photo(w: u32, h: u32) -> DynamicImage {
    let mut seed = 12_345u32;
    let img = RgbImage::from_fn(w, h, |x, y| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let n = (seed >> 16) as u8 % 40;
        Rgb([
            ((x * 255 / w) as u8).saturating_add(n),
            ((y * 255 / h) as u8).saturating_add(n / 2),
            (((x + y) * 127 / (w + h)) as u8).saturating_add(n),
        ])
    });
    DynamicImage::ImageRgb8(img)
}

/// UI-like screenshot: many flat panels in many colours, with text-ish lines.
fn screenshot() -> DynamicImage {
    let img = RgbImage::from_fn(640, 400, |x, y| {
        let panel = (x / 40 + y / 25 * 16) as u8;
        if y % 25 == 12 && x % 40 < 30 {
            Rgb([20, 20, 20])
        } else {
            Rgb([
                panel.wrapping_mul(7),
                panel.wrapping_mul(13),
                panel.wrapping_mul(29),
            ])
        }
    });
    DynamicImage::ImageRgb8(img)
}

fn as_shapes() -> ImportOptions {
    ImportOptions {
        track: Some(Track::Vector),
        ..ImportOptions::default()
    }
}

fn full() -> ImportOptions {
    ImportOptions {
        keep_full: true,
        ..ImportOptions::default()
    }
}

/// A file with `segment` right after the start of `jpeg`.
fn with_segment(jpeg: &[u8], marker: u8, segment: &[u8]) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8, 0xFF, marker];
    out.extend_from_slice(&(segment.len() as u16 + 2).to_be_bytes());
    out.extend_from_slice(segment);
    out.extend_from_slice(&jpeg[2..]);
    out
}

/// EXIF data with the orientation `turn` and a place in it.
fn exif(turn: u8) -> Vec<u8> {
    let mut out = b"Exif\0\0MM\0\x2A\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0".to_vec();
    out.extend_from_slice(&[turn, 0, 0, 0, 0, 0, 0]);
    out.extend_from_slice(b"GPS-SECRET-PLACE");
    out
}

fn holds(bytes: &[u8], what: &[u8]) -> bool {
    bytes.windows(what.len()).any(|w| w == what)
}

fn pixels(bytes: &[u8]) -> RgbaImage {
    image::load_from_memory(bytes).expect("picture").to_rgba8()
}

#[test]
fn a_photo_keeps_what_the_largest_page_can_show() {
    let size = |w, h, page_mm| {
        let options = ImportOptions {
            page_mm,
            ..ImportOptions::default()
        };
        let asset = import(&jpeg_bytes(&photo(w, h)), &options).expect("photo");
        assert_eq!((asset.came.width, asset.came.height), (w, h));
        assert!(asset.bytes.len() < asset.came.bytes);
        (asset.width, asset.height)
    };
    let a4 = (210.0, 297.0);
    assert_eq!(size(4_000, 3_000, a4), (2_480, 1_860));
    assert_eq!(size(3_000, 4_000, a4), (2_480, 3_307));
    // A report with a wide page too.
    assert_eq!(size(4_000, 3_000, (297.0, 297.0)), (3_508, 2_631));
    // Never made larger.
    assert_eq!(size(600, 400, a4), (600, 400));
}

#[test]
fn a_full_picture_keeps_its_pixels_and_nothing_else() {
    let plain = jpeg_bytes(&photo(3_000, 2_000));
    let mut came = with_segment(&with_segment(&plain, 0xFE, b"SECRET note"), 0xE1, &exif(1));
    came.extend_from_slice(b"SECRET film");
    let asset = import(&came, &full()).expect("full");
    assert!(!holds(&asset.bytes, b"SECRET"));
    assert_eq!((asset.width, asset.height), (3_000, 2_000));
    assert_eq!(pixels(&asset.bytes), pixels(&plain));

    // A PNG photo stays a PNG.
    let png = png_bytes(&photo(900, 600));
    let asset = import(&png, &full()).expect("full png");
    assert_eq!(asset.format, Format::Png);
    assert!(asset.bytes.len() <= png.len());
    assert_eq!(pixels(&asset.bytes), pixels(&png));
}

#[test]
fn a_picture_that_would_get_larger_stays_as_it_is() {
    // Packed hard already, at a size that fits.
    let mut small = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut small, 40)
        .encode_image(&photo(1_200, 800))
        .expect("jpeg");
    let asset = import(
        &with_segment(&small, 0xE1, &exif(1)),
        &ImportOptions::default(),
    );
    let asset = asset.expect("small");
    assert!(asset.bytes.len() <= small.len());
    assert!(!holds(&asset.bytes, b"SECRET"));
    assert_eq!(pixels(&asset.bytes), pixels(&small));
    // Added again, it is the same picture.
    let again = import(&asset.bytes, &ImportOptions::default()).expect("again");
    assert_eq!(again.name, asset.name);

    // Thin lines that shrinking would blur into many more colours.
    let lines = RgbImage::from_fn(3_000, 3_000, |x, y| {
        let on = x % 7 == 0 || y % 11 == 0;
        Rgb(if on { [0; 3] } else { [255; 3] })
    });
    let lines = png_bytes(&DynamicImage::ImageRgb8(lines));
    let asset = import(&lines, &ImportOptions::default()).expect("lines");
    assert!(asset.bytes.len() <= lines.len());
    assert_eq!((asset.width, asset.height), (3_000, 3_000));
}

#[test]
fn a_turned_phone_photo_stands_upright() {
    let came = with_segment(&jpeg_bytes(&photo(600, 400)), 0xE1, &exif(6));
    for options in [ImportOptions::default(), full()] {
        let asset = import(&came, &options).expect("turned");
        assert_eq!((asset.width, asset.height), (400, 600));
        assert_eq!((asset.came.width, asset.came.height), (400, 600));
        assert!(!holds(&asset.bytes, b"SECRET"));
        let now = pixels(&asset.bytes);
        assert_eq!(now.dimensions(), (400, 600));
        // What was on the left is at the top.
        assert!(now.get_pixel(200, 590).0[0] > now.get_pixel(200, 10).0[0] + 100);
    }
}

#[test]
fn the_colours_of_a_profile_are_kept_without_it() {
    let red = RgbImage::from_pixel(64, 64, Rgb([200, 60, 50]));
    let plain = jpeg_bytes(&DynamicImage::ImageRgb8(red));
    let with = |profile: &moxcms::ColorProfile| {
        let mut segment = b"ICC_PROFILE\0\x01\x01".to_vec();
        segment.extend(profile.encode().expect("profile"));
        with_segment(&plain, 0xE2, &segment)
    };
    let was = pixels(&plain).get_pixel(30, 30).0;
    for options in [ImportOptions::default(), full()] {
        // A phone's: the same numbers are a stronger red.
        let asset = import(&with(&moxcms::ColorProfile::new_display_p3()), &options);
        let asset = asset.expect("p3");
        assert!(!holds(&asset.bytes, b"ICC_PROFILE"));
        let now = pixels(&asset.bytes).get_pixel(30, 30).0;
        assert!(now[0] > was[0] + 8 && now[1] < was[1], "{was:?} {now:?}");
        // The usual one changes nothing.
        let asset = import(&with(&moxcms::ColorProfile::new_srgb()), &options).expect("srgb");
        assert!(!holds(&asset.bytes, b"ICC_PROFILE"));
        assert!(pixels(&asset.bytes).get_pixel(30, 30).0[0].abs_diff(was[0]) <= 2);
    }
    // One that is broken is left out.
    let broken = with_segment(&plain, 0xE2, b"ICC_PROFILE\0\x01\x01not a profile");
    assert!(import(&broken, &ImportOptions::default()).is_ok());
}

#[test]
fn a_large_picture_with_see_through_parts_keeps_them() {
    let img = photo(3_000, 1_000).to_rgba8();
    let img = RgbaImage::from_fn(3_000, 1_000, |x, y| {
        let mut px = *img.get_pixel(x, y);
        px.0[3] = if x < 1_500 { 0 } else { 255 };
        px
    });
    let came = png_bytes(&DynamicImage::ImageRgba8(img));
    let asset = import(&came, &ImportOptions::default()).expect("see-through");
    assert_eq!((asset.format, asset.width), (Format::Png, 2_480));
    let now = pixels(&asset.bytes);
    assert_eq!(
        (now.get_pixel(100, 100).0[3], now.get_pixel(2_400, 100).0[3]),
        (0, 255)
    );
}

#[test]
fn only_a_simple_logo_is_redrawn_as_shapes() {
    let asset = import(&png_bytes(&logo()), &ImportOptions::default()).expect("logo");
    assert_eq!(asset.format, Format::Png);
    for other in [photo(300, 200), screenshot()] {
        let refused = import(&png_bytes(&other), &as_shapes());
        assert!(matches!(refused, Err(MediaError::NotALogo)), "{refused:?}");
    }
}

#[test]
fn logo_becomes_clean_vector() {
    let asset = import(&png_bytes(&logo()), &as_shapes()).expect("logo");
    assert_eq!(asset.track, Track::Vector);
    assert_eq!(asset.format, Format::Svg);
    assert!(asset.name.ends_with(".svg") && is_asset_name(&asset.name));
    let svg = String::from_utf8(asset.bytes.clone()).expect("utf8");
    assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(svg.contains("<path"));
    // Re-sanitizing changes nothing: output is already clean.
    assert_eq!(docugrid_svg::sanitize(&svg).expect("clean").svg, svg);
}

#[test]
fn photo_becomes_downsampled_jpeg() {
    let big = photo(3_600, 2_400);
    let asset = import(&jpeg_bytes(&big), &ImportOptions::default()).expect("photo");
    assert_eq!(asset.track, Track::Photo);
    assert_eq!(asset.format, Format::Jpeg);
    assert_eq!((asset.width, asset.height), (2_480, 1_653));
    assert!(asset.name.ends_with(".jpg"));
}

#[test]
fn screenshot_becomes_png() {
    let asset = import(&png_bytes(&screenshot()), &ImportOptions::default()).expect("shot");
    assert_eq!(asset.track, Track::Screenshot);
    assert_eq!(asset.format, Format::Png);
    assert_eq!((asset.width, asset.height), (640, 400));
}

#[test]
fn transparency_forces_png() {
    let img = RgbaImage::from_fn(300, 200, |x, y| {
        Rgba([(x % 255) as u8, (y % 255) as u8, 90, (x % 200) as u8 + 20])
    });
    let options = ImportOptions {
        track: Some(Track::Photo),
        ..ImportOptions::default()
    };
    let asset = import(&png_bytes(&DynamicImage::ImageRgba8(img)), &options).expect("alpha");
    assert_eq!(asset.format, Format::Png);
}

#[test]
fn metadata_is_stripped() {
    // A JPEG with an APP1 Exif block holding a fake GPS marker string.
    let plain = jpeg_bytes(&photo(400, 300));
    let marker = b"GPSLatitude-SECRET-LOCATION";
    let mut app1 = b"Exif\0\0".to_vec();
    app1.extend_from_slice(marker);
    let len = (app1.len() + 2) as u16;
    let mut with_exif = vec![0xFF, 0xD8, 0xFF, 0xE1];
    with_exif.extend_from_slice(&len.to_be_bytes());
    with_exif.extend_from_slice(&app1);
    with_exif.extend_from_slice(&plain[2..]);
    let options = ImportOptions {
        track: Some(Track::Photo),
        ..ImportOptions::default()
    };
    let asset = import(&with_exif, &options).expect("exif photo");
    assert!(
        !asset
            .bytes
            .windows(marker.len())
            .any(|w| w == marker.as_slice())
    );

    // PNG text chunk is removed too.
    let mut png = png_bytes(&screenshot());
    let text = b"tEXtComment\0SECRET-PNG-NOTE";
    let mut chunk = (text.len() as u32 - 4).to_be_bytes().to_vec();
    chunk.extend_from_slice(text);
    chunk.extend_from_slice(&[0, 0, 0, 0]); // CRC is checked below by the decoder
    // Insert after IHDR (8-byte signature + 25-byte IHDR chunk).
    let crc = crc32(text);
    let n = chunk.len();
    chunk[n - 4..].copy_from_slice(&crc.to_be_bytes());
    png.splice(33..33, chunk);
    let asset = import(&png, &ImportOptions::default()).expect("png with text");
    assert!(!asset.bytes.windows(10).any(|w| w == b"SECRET-PNG"));
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[test]
fn hostile_and_unsupported_inputs_are_refused() {
    // GIF, BMP, WebP and random bytes are not accepted.
    for bytes in [
        b"GIF89a\x01\x00\x01\x00".to_vec(),
        b"BM\x00\x00\x00\x00".to_vec(),
        b"RIFF\x00\x00\x00\x00WEBPVP8 ".to_vec(),
        vec![0u8; 64],
    ] {
        assert!(matches!(
            import(&bytes, &ImportOptions::default()),
            Err(MediaError::Unsupported)
        ));
    }
    // A PNG header claiming 100,000 × 100,000 pixels is refused before decoding.
    let mut ihdr = b"IHDR".to_vec();
    ihdr.extend_from_slice(&100_000u32.to_be_bytes());
    ihdr.extend_from_slice(&100_000u32.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    let mut bomb = b"\x89PNG\r\n\x1a\n".to_vec();
    bomb.extend_from_slice(&13u32.to_be_bytes());
    bomb.extend_from_slice(&ihdr);
    bomb.extend_from_slice(&crc32(&ihdr).to_be_bytes());
    let err = import(&bomb, &ImportOptions::default()).expect_err("bomb");
    assert!(matches!(err, MediaError::TooLarge(_)), "{err:?}");
    // Truncated files: a PNG is refused; a JPEG decoder may fill in the
    // missing rows, but must not crash.
    let png = png_bytes(&screenshot());
    assert!(import(&png[..png.len() / 3], &ImportOptions::default()).is_err());
    let jpeg = jpeg_bytes(&photo(200, 200));
    let _ = import(&jpeg[..jpeg.len() / 3], &ImportOptions::default());
    // Hostile SVG is refused or cleaned by the sanitizer.
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script><rect width="5" height="5"/></svg>"#;
    let asset = import(svg, &ImportOptions::default()).expect("svg");
    assert!(!String::from_utf8_lossy(&asset.bytes).contains("script"));
    let xxe = br#"<?xml version="1.0"?><!DOCTYPE svg [<!ENTITY x SYSTEM "file:///c:/windows/win.ini">]><svg xmlns="http://www.w3.org/2000/svg">&x;</svg>"#;
    assert!(import(xxe, &ImportOptions::default()).is_err());
}

#[test]
fn same_picture_is_stored_once() {
    let bytes = png_bytes(&screenshot());
    let a = import(&bytes, &ImportOptions::default()).expect("a");
    let b = import(&bytes, &ImportOptions::default()).expect("b");
    assert_eq!(a.name, b.name);
    let mut store = AssetStore::new();
    let n1 = store.insert(a.clone());
    let n2 = store.insert(b);
    assert_eq!(n1, n2);
    assert_eq!(store.len(), 1);
    // Archive reads verify the BLAKE3 name.
    let mut other = AssetStore::new();
    assert!(other.insert_verified(&a.name, a.bytes.clone()));
    let mut tampered = a.bytes.clone();
    let last = tampered.len() - 1;
    tampered[last] ^= 1;
    assert!(!other.insert_verified(&a.name, tampered));
    assert!(!other.insert_verified("../evil.png", a.bytes.clone()));
}

#[test]
fn crops_are_baked_and_presets_resample() {
    let asset =
        import(&jpeg_bytes(&photo(2_400, 1_600)), &ImportOptions::default()).expect("photo");
    // 160 mm wide: Print = 1,890 px, Digital = 945 px.
    let print = prepare_for_export(&asset.bytes, 160.0, None, ExportPreset::Print).expect("print");
    let digital =
        prepare_for_export(&asset.bytes, 160.0, None, ExportPreset::Digital).expect("digital");
    assert_eq!(print.width, 1_890);
    assert_eq!(digital.width, 945);
    assert!(digital.bytes.len() < print.bytes.len());
    // Crop half from the left: pixels are removed, not hidden.
    let crop = Crop {
        left: 500,
        ..Crop::default()
    };
    let cropped =
        prepare_for_export(&asset.bytes, 80.0, Some(crop), ExportPreset::Print).expect("crop");
    assert_eq!((cropped.width, cropped.height), (945, 1_260));
    // Whole-image crop is refused.
    let bad = Crop {
        top: 600,
        bottom: 400,
        ..Crop::default()
    };
    assert!(prepare_for_export(&asset.bytes, 80.0, Some(bad), ExportPreset::Print).is_err());

    // SVG crop narrows the viewport.
    let logo = import(&png_bytes(&logo()), &as_shapes()).expect("logo");
    let crop = Crop {
        left: 250,
        right: 250,
        ..Crop::default()
    };
    let svg = prepare_for_export(&logo.bytes, 50.0, Some(crop), ExportPreset::Print).expect("svg");
    assert_eq!(svg.format, Format::Svg);
    assert_eq!((svg.width, svg.height), (100, 120));
    let turned = turn(svg, 3, ExportPreset::Print).expect("turned");
    assert_eq!((turned.width, turned.height), (120, 100));
    assert!(
        String::from_utf8(turned.bytes)
            .expect("text")
            .contains("matrix(0 -1 1 0 0 100)")
    );
}
