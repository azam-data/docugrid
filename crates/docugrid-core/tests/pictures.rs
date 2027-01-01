//! Pictures are shrunk when they are added, whichever way they come in, and
//! the report can keep them full (Phase 17).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::Cursor;
use std::path::PathBuf;

use docugrid_core::{FileKind, Host, Session, SessionConfig, template};
use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use serde_json::{Value, json};

/// The picture that the person picks, and where the report is saved.
#[derive(Default)]
struct Picks {
    picture: Option<PathBuf>,
    report: Option<PathBuf>,
}

impl Host for Picks {
    fn pick_open(&mut self, kind: FileKind) -> Option<PathBuf> {
        match kind {
            FileKind::Image => self.picture.clone(),
            _ => self.report.clone(),
        }
    }
    fn pick_save(&mut self, _: FileKind, _: &str) -> Option<PathBuf> {
        self.report.clone()
    }
    fn open_link(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

type App = Session<Picks>;

fn app(picks: Picks) -> App {
    let config = SessionConfig {
        layout_in_app: Some(docugrid_core::layout_in_app()),
        crash_guard: false,
        ..SessionConfig::default()
    };
    Session::new(picks, config).unwrap()
}

fn ok(s: &mut App, req: &Value) -> Value {
    let r: Value = serde_json::from_str(&s.call(&req.to_string())).unwrap();
    assert_ne!(r["kind"], "error", "{req}: {r}");
    r
}

/// What the command says that it would do.
fn tried(s: &mut App, req: Value) -> String {
    let (said, _) = s.dry_run(serde_json::from_value(req).unwrap());
    serde_json::to_string(&said).unwrap()
}

/// A photo as a camera makes it: 3,200 by 2,400 pixels, hardly packed.
fn photo() -> Vec<u8> {
    let img = RgbImage::from_fn(3_200, 2_400, |x, y| {
        let grain = (x.wrapping_mul(7_919) ^ y.wrapping_mul(104_729)) % 23;
        Rgb([(x / 14 + grain) as u8, (y / 11 + grain) as u8, 90])
    });
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 97)
        .encode_image(&DynamicImage::ImageRgb8(img))
        .unwrap();
    out
}

fn base64(bytes: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for three in bytes.chunks(3) {
        let n = (0..3).fold(0, |n, i| n << 8 | u32::from(*three.get(i).unwrap_or(&0)));
        for i in 0..4 {
            let sign = SIGNS[(n >> (18 - 6 * i)) as usize & 63];
            out.push(if i > three.len() { '=' } else { sign as char });
        }
    }
    out
}

fn shrunk(note: &Value) {
    let note = note.as_str().unwrap();
    assert!(note.contains("3,200 × 2,400 pixels"), "{note}");
    assert!(note.contains("2,480 × 1,860 pixels"), "{note}");
}

#[test]
fn a_photo_is_shrunk_whichever_way_it_comes_in() {
    let dir = tempfile::tempdir().unwrap();
    let (came, data) = (photo(), base64(&photo()));
    std::fs::write(dir.path().join("photo.jpg"), &came).unwrap();
    let mut s = app(Picks {
        picture: Some(dir.path().join("photo.jpg")),
        ..Picks::default()
    });

    // A try says it first, and adds nothing.
    let would = tried(&mut s, json!({"cmd": "add_image", "data_base64": data}));
    assert!(would.contains("made smaller"), "{would}");

    // From a file, and as bytes: the same picture, once in the file.
    let picked = ok(&mut s, &json!({"cmd": "insert_image"}));
    assert_eq!(
        (&picked["width"], &picked["height"]),
        (&json!(2_480), &json!(1_860))
    );
    shrunk(&picked["note"]);
    let added = ok(&mut s, &json!({"cmd": "add_image", "data_base64": data}));
    assert_eq!(added["asset"], picked["asset"]);

    let pasted = ok(
        &mut s,
        &json!({"cmd": "paste", "picture_base64": data, "look": "picture"}),
    );
    shrunk(&pasted["notes"][0]);
    assert!(
        pasted["blocks"]
            .to_string()
            .contains(picked["asset"].as_str().unwrap())
    );

    // A landscape page counts once a section is on it.
    let document = ok(&mut s, &json!({"cmd": "document"}))["document"].clone();
    let section = &document["sections"][0];
    ok(
        &mut s,
        &json!({"cmd": "set_page_setup", "master_page": section["master_page"],
            "section": section["id"], "setup": {"orientation": "landscape"}}),
    );
    let wide = ok(&mut s, &json!({"cmd": "add_image", "data_base64": data}));
    assert_eq!(wide["width"], 3_200);

    // A template's, as its pages and its choice say.
    let built = |theme: Value| {
        let template = json!({
            "format": "docugrid-template", "version": 1, "name": "Photo",
            "images": {"branch": "branch.jpg"}, "theme": theme,
            "document": {"sections": [{"master_page": "body", "blocks": [
                {"content": {"type": "image", "asset": "branch", "alt": "Branch"}}]}]}
        });
        let mut read = |_: &str| Ok(came.clone());
        let (report, built) = template::check(template.to_string().as_bytes(), &mut read);
        built
            .unwrap_or_else(|| panic!("{}", report.to_text()))
            .assets[0]
            .width
    };
    // With the picture in its header too, which is a key until it is in.
    let body = |orientation: &str| {
        json!({"body": {"label": "Body", "orientation": orientation,
            "header": {"start": [{"type": "picture", "asset": "branch", "height_mm": 10}]}}})
    };
    assert_eq!(built(json!({"master_pages": body("portrait")})), 2_480);
    assert_eq!(built(json!({"master_pages": body("landscape")})), 3_200);
    assert_eq!(
        built(json!({"master_pages": body("portrait"), "keep_full_pictures": true})),
        3_200
    );
}

#[test]
fn a_report_can_keep_full_pictures() {
    let dir = tempfile::tempdir().unwrap();
    let data = base64(&photo());
    let add = json!({"cmd": "add_image", "data_base64": data});
    let mut s = app(Picks {
        report: Some(dir.path().join("photo.dgd")),
        ..Picks::default()
    });
    let set = |on: bool| json!({"cmd": "set_full_pictures", "on": on});
    let would = tried(&mut s, set(true));
    assert!(would.contains("Keep all the pixels"), "{would}");

    let small = ok(&mut s, &add);
    let r = ok(&mut s, &set(true));
    assert!(
        r["notes"][0].as_str().unwrap().contains("from now on"),
        "{r}"
    );
    let full = ok(&mut s, &add);
    assert_eq!(full["width"], 3_200);
    assert!(
        full.get("note").is_none(),
        "nothing was done to it: {}",
        full["note"]
    );

    let undone = ok(&mut s, &json!({"cmd": "undo"}));
    assert_eq!(undone["undone"]["label"], "Keep full pictures");
    assert_eq!(undone["state"]["keep_full_pictures"], false);
    assert_eq!(ok(&mut s, &add)["asset"], small["asset"]);

    // The choice is kept with the report, and saving changes no picture.
    ok(&mut s, &json!({"cmd": "redo"}));
    let show = json!({"cmd": "paste", "picture_base64": data, "look": "picture"});
    ok(&mut s, &show);
    ok(&mut s, &set(false));
    ok(&mut s, &json!({"cmd": "save"}));
    let mut t = app(Picks {
        report: Some(dir.path().join("photo.dgd")),
        ..Picks::default()
    });
    let opened = ok(&mut t, &json!({"cmd": "open_document"}));
    assert_eq!(opened["state"]["keep_full_pictures"], false);
    ok(&mut t, &set(true));
    ok(&mut t, &json!({"cmd": "save"}));
    let kept = ok(&mut t, &json!({"cmd": "asset", "name": full["asset"]}));
    assert_eq!(kept["data_base64"], full["data_base64"]);
}

#[test]
fn a_logo_is_redrawn_as_shapes_only_when_asked() {
    let logo = RgbImage::from_fn(200, 100, |x, _| {
        Rgb(if x < 90 { [200, 20, 30] } else { [255; 3] })
    });
    let mut png = Vec::new();
    DynamicImage::ImageRgb8(logo)
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .unwrap();
    let mut s = app(Picks::default());
    let logo = base64(&png);
    let plain = ok(&mut s, &json!({"cmd": "add_image", "data_base64": logo}));
    assert_eq!(plain["mime"], "image/png");
    let shapes = ok(
        &mut s,
        &json!({"cmd": "add_image", "data_base64": logo, "as_shapes": true}),
    );
    assert_eq!(shapes["mime"], "image/svg+xml");
    assert!(shapes["note"].as_str().unwrap().contains("as shapes"));

    // A photo is refused, and nothing comes in.
    let photo = json!({"cmd": "add_image", "data_base64": base64(&photo()), "as_shapes": true});
    let refused: Value = serde_json::from_str(&s.call(&photo.to_string())).unwrap();
    assert_eq!(refused["kind"], "error", "{refused}");
    assert!(
        refused["message"]
            .as_str()
            .unwrap()
            .contains("insert it as a picture")
    );
}
