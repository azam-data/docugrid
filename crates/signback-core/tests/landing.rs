//! Phase 16: ink added to PDFs that other programs put together in odd ways
//! lands where it was put, or no signed PDF is made.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation
)]

#[path = "support/foreign.rs"]
mod foreign;
#[path = "support/synth.rs"]
mod synth;

use foreign::{FORMS, LETTER, paper, photo};
use lopdf::{Dictionary, Document, Object, Stream, dictionary};
use signback_core::{Exported, Ink, LinedUpBy, SignedPage};

const DPI: f64 = 100.0;

/// `pdf` with `change` made to it.
fn with(pdf: &[u8], change: impl FnOnce(&mut Document)) -> Vec<u8> {
    let mut doc = Document::load_mem(pdf).unwrap();
    change(&mut doc);
    let mut out = Vec::new();
    doc.save_to(&mut out).unwrap();
    out
}

/// Sets `key` of page 1.
fn page_key(doc: &mut Document, key: &str, value: impl Into<Object>) {
    let id = doc.get_pages()[&1];
    let page = doc.get_object_mut(id).unwrap().as_dict_mut().unwrap();
    page.set(key, value);
}

/// Page 1 with `before` and `after` around what is in it.
fn content(pdf: &[u8], before: &str, after: &str) -> Vec<u8> {
    with(pdf, |doc| {
        let id = doc.get_pages()[&1];
        let old = doc.get_page_content(id);
        let all = [before.as_bytes(), b"\n", &old, b"\n", after.as_bytes()].concat();
        let new = doc.add_object(Stream::new(Dictionary::new(), all));
        page_key(doc, "Contents", new);
    })
}

/// Ink in the shape of an L, so that a turned or mirrored one shows: 40 by
/// 20 mm, with bars 3 mm wide at the left and at the foot.
fn ell(page: usize, x_mm: f64, y_mm: f64) -> SignedPage {
    let (w, h) = (320, 160);
    let mut rgba = vec![0; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            if x < 24 || y >= h - 24 {
                rgba[(y * w + x) * 4..][..4].copy_from_slice(&[20, 30, 160, 255]);
            }
        }
    }
    SignedPage {
        page,
        ink: Ink {
            x_mm,
            y_mm,
            w_mm: 40.0,
            h_mm: 20.0,
            page_share: 0.01,
            width_px: w,
            height_px: h,
            rgba,
            page_width_mm: 216.0,
            page_height_mm: 279.0,
        },
        scan_sha256: "0".repeat(64),
        match_score: 0.9,
        findings: 0,
        ink_edits: 0,
        lined_up_by: LinedUpBy::Content,
        spots_by_hand: 0,
    }
}

/// Merges an L at 90, 5 mm (clear of the letter's print) and looks for it
/// there, by the test's own measure.
fn lands(pdf: &[u8]) -> Vec<u8> {
    let signed = signback_core::merge(pdf, &[ell(0, 90.0, 5.0)]).expect("merges");
    assert!(signback_core::verify(&signed).unwrap().ok());
    let draw = |b: &[u8]| Exported::open(b).unwrap().render(0, DPI).unwrap();
    let (was, is) = (draw(pdf), draw(&signed));
    let blue = |x: f64, y: f64| {
        let i = (y / 25.4 * DPI) as usize * is.w + (x / 25.4 * DPI) as usize;
        is.v[i][2] - is.v[i][0] > 0.3 && was.v[i][2] - was.v[i][0] < 0.1
    };
    for (x, y) in [(91.5, 6.5), (91.5, 23.5), (128.5, 23.5)] {
        assert!(blue(x, y), "no ink at {x}, {y}");
    }
    for (x, y) in [(128.5, 6.5), (110.0, 15.0), (88.5, 15.0), (110.0, 26.5)] {
        assert!(!blue(x, y), "ink at {x}, {y}");
    }
    // `LANDING_DIR` keeps the files, to look at them in other PDF readers.
    if let Some(dir) = std::env::var_os("LANDING_DIR") {
        let name = signback_core::sha256_hex(&signed)[..8].to_owned() + ".pdf";
        std::fs::write(std::path::Path::new(&dir).join(name), &signed).unwrap();
    }
    signed
}

fn not_merged(pdf: &[u8]) -> String {
    let e = signback_core::merge(pdf, &[ell(0, 90.0, 5.0)]).expect_err("must be refused");
    e.to_string()
}

#[test]
fn turned_and_scaled_pages() {
    lands(LETTER);
    for turn in [90, 180, 270, -90] {
        lands(&with(LETTER, |doc| page_key(doc, "Rotate", turn)));
    }
    // The page's own coordinates are twice as large, and start elsewhere.
    let pdf = with(LETTER, |doc| {
        page_key(doc, "UserUnit", 2);
        page_key(doc, "Rotate", 270);
        let crop = [30, 40, 600, 780].map(Object::from).to_vec();
        page_key(doc, "CropBox", crop);
    });
    let size = Exported::open(&pdf).unwrap().page_box(0).unwrap();
    assert_eq!((size.width_pt, size.height_pt), (1480.0, 1140.0));
    lands(&pdf);
}

#[test]
fn a_turned_page_goes_all_the_way() {
    // A landscape page kept as a portrait one that readers turn.
    let pdf = with(FORMS, |doc| {
        let id = doc.get_pages()[&1];
        let page = doc.get_object_mut(id).unwrap().as_dict_mut().unwrap();
        page.set("Rotate", 90);
    });
    let mut sheet = paper(&pdf, 0);
    assert!(sheet.w > sheet.h);
    synth::signature(&mut sheet, 30.0, 188.0, synth::BLUE, 0.5);
    let c = signback_core::check(&pdf, &photo(&sheet, 1, 2.0, 0.04, 0.97), None).unwrap();
    assert_eq!((c.page, c.quarter_turns), (0, 1));
    let ink = c.ink.as_ref().unwrap();
    assert!((ink.x_mm - 28.25).abs() < 1.5, "{ink:?}");
    signback_core::merge(&pdf, &[SignedPage::from_check(&c).unwrap()]).unwrap();
}

#[test]
fn content_that_does_not_tidy_up() {
    for (before, after) in [
        // Moved, shrunk and clipped, and left so.
        ("q", "q 0.5 0 0 0.5 200 300 cm q 0 0 10 10 re W n"),
        ("0.24 0 0 0.24 0 0 cm q 4.1666 0 0 4.1666 0 0 cm", ""),
        // An open text object, and open tags.
        ("", "BT /Nothing 12 Tf"),
        ("/Span BMC /Artifact BMC", ""),
        // One restore too many, with nothing after it.
        ("", "Q Q"),
        ("Q", ""),
    ] {
        lands(&content(LETTER, before, after));
    }
}

#[test]
fn a_layer_left_open_does_not_hide_the_ink() {
    let pdf = with(&content(LETTER, "", "/OC /Off BDC"), |doc| {
        let layer = doc.add_object(dictionary! {
            "Type" => "OCG",
            "Name" => Object::string_literal("Draft"),
        });
        let id = doc.get_pages()[&1];
        let resources = doc.get_page_resources(id).unwrap();
        let mut own = resources
            .0
            .cloned()
            .or_else(|| doc.get_dictionary(resources.1[0]).ok().cloned())
            .unwrap();
        own.set("Properties", dictionary! { "Off" => layer });
        page_key(doc, "Resources", own);
        doc.catalog_mut().unwrap().set(
            "OCProperties",
            dictionary! {
                "OCGs" => vec![layer.into()],
                "D" => dictionary! { "OFF" => vec![layer.into()] },
            },
        );
    });
    lands(&pdf);
}

#[test]
fn a_page_that_can_not_be_wrapped_is_refused() {
    // The print is where it is only because readers skip the lone restore.
    let e = not_merged(&content(LETTER, "0.9 0 0 0.9 20 20 cm Q", ""));
    assert!(e.contains("Page 1") && e.contains("a new PDF"), "{e}");
}

#[test]
fn one_page_shown_twice_is_refused() {
    let pdf = with(LETTER, |doc| {
        let (id, root) = (doc.get_pages()[&1], doc.catalog().unwrap());
        let tree = root.get(b"Pages").unwrap().as_reference().unwrap();
        let tree = doc.get_object_mut(tree).unwrap().as_dict_mut().unwrap();
        tree.set("Kids", vec![id.into(), id.into()]);
    });
    let e = not_merged(&pdf);
    assert!(e.contains("pages 1, 2"), "{e}");
}

#[test]
fn encrypted_pdfs_say_so_at_once() {
    let locked = |password: &str| {
        with(LETTER, |doc| {
            doc.trailer.set(
                "ID",
                vec![Object::string_literal("a"), Object::string_literal("a")],
            );
            let how = lopdf::EncryptionVersion::V2 {
                document: doc,
                owner_password: "owner",
                user_password: password,
                key_length: 128,
                permissions: lopdf::Permissions::empty(),
            };
            let state = lopdf::EncryptionState::try_from(how).unwrap();
            doc.encrypt(&state).unwrap();
        })
    };
    // It opens for anyone, but is protected from changes.
    let open = locked("");
    assert!(Exported::open(&open).is_ok());
    let e = signback_core::ready(&open)
        .expect_err("encrypted")
        .to_string();
    assert!(e.contains("protects it from changes"), "{e}");
    assert_eq!(e, not_merged(&open));

    let e = Exported::open(&locked("secret"))
        .expect_err("locked")
        .to_string();
    assert!(e.contains("needs a password"), "{e}");
}

#[test]
fn a_digital_signature_is_warned_about() {
    let none = signback_core::ready(LETTER).unwrap();
    assert_eq!((none.digital_signatures, none.warning()), (0, None));
    let signature = || {
        dictionary! {
            "Type" => "Sig",
            "ByteRange" => vec![0.into(), 10.into(), 20.into(), 30.into()],
            "Contents" => Object::string_literal("not a real one"),
        }
    };
    let pdf = with(LETTER, |doc| {
        let own = doc.add_object(signature());
        // One of its own, one inside its field; and a field not signed yet.
        let fields = [Object::from(own), signature().into(), Object::Null].map(|v| {
            let mut field = dictionary! { "FT" => "Sig" };
            field.set("V", v);
            doc.add_object(field).into()
        });
        let form = dictionary! { "Fields" => fields.to_vec() };
        doc.catalog_mut().unwrap().set("AcroForm", form);
    });
    let ready = signback_core::ready(&pdf).unwrap();
    assert_eq!(ready.digital_signatures, 2);
    let told = ready.warning().unwrap();
    assert!(told.contains("2 digital signatures") && told.contains("changed after"));
    lands(&pdf);
}

#[test]
fn something_in_front_of_the_pdf_is_refused() {
    let pdf = [b"MIME junk\r\n", LETTER].concat();
    let e = signback_core::ready(&pdf).expect_err("junk").to_string();
    assert!(e.contains("in front of the PDF"), "{e}");
}

#[test]
fn compressed_object_streams() {
    let mut doc = Document::load_mem(LETTER).unwrap();
    let mut pdf = Vec::new();
    doc.save_modern(&mut pdf).unwrap();
    assert!(pdf.windows(7).any(|w| w == b"/ObjStm"));
    let signed = lands(&pdf);
    // And in a next round, over the ink that is there.
    signback_core::merge(&signed, &[ell(0, 100.0, 8.0)]).unwrap();
}
