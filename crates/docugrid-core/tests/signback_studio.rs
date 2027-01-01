//! Phase 5 part 2b: the Smart Sign-Back Review Studio through the JSON
//! contract, as the Publish workspace uses it.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation
)]

#[path = "../../signback-core/tests/support/synth.rs"]
mod synth;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::Duration;

use dgd_vault::crypto::KdfParams;
use docugrid_core::{FileKind, Host, Session, SessionConfig};
use serde_json::{Value, json};

#[derive(Debug, Default)]
struct FakeHost {
    open: VecDeque<PathBuf>,
    save: VecDeque<PathBuf>,
    asked: Vec<FileKind>,
}

impl Host for FakeHost {
    fn pick_open(&mut self, kind: FileKind) -> Option<PathBuf> {
        self.asked.push(kind);
        self.open.pop_front()
    }
    fn pick_save(&mut self, kind: FileKind, _suggested: &str) -> Option<PathBuf> {
        self.asked.push(kind);
        self.save.pop_front()
    }
    fn open_link(&mut self, _url: &str) -> Result<(), String> {
        Ok(())
    }
}

fn session() -> Session<FakeHost> {
    session_keeping(None)
}

/// A session that keeps its reviews in `dir`, as the app does.
fn session_keeping(dir: Option<&Path>) -> Session<FakeHost> {
    let config = SessionConfig {
        worker_exe: None,
        render_worker_exe: None,
        layout_in_app: Some(docugrid_core::layout_in_app()),
        preview_timeout: Duration::from_secs(120),
        export_timeout: Duration::from_secs(300),
        kdf: KdfParams {
            m_cost_kib: 64 * 1024,
            t_cost: 3,
            p_cost: 1,
        },
        app_version: "test".into(),
        crash_guard: false,
        view_key: Some([7; 32]),
        font_dirs: Vec::new(),
        recent_list: None,
        recovery_dir: None,
        reviews_dir: dir.map(Path::to_owned),
        dictionaries: None,
        writing_file: None,
        templates: None,
    };
    Session::new(FakeHost::default(), config).unwrap()
}

fn call(s: &mut Session<FakeHost>, req: &Value) -> Value {
    serde_json::from_str(&s.call(&req.to_string())).unwrap()
}

fn kind(v: &Value) -> &str {
    v["kind"].as_str().unwrap_or("")
}

fn message(v: &Value) -> &str {
    v["message"].as_str().unwrap_or("")
}

fn no_path(v: &Value, dir: &Path) {
    let text = v.to_string();
    let d = dir.to_string_lossy();
    assert!(!text.contains(d.as_ref()), "answer leaks a path");
    assert!(
        !text.contains(&d.replace('\\', "\\\\")),
        "answer leaks a path"
    );
}

struct Files {
    dir: tempfile::TempDir,
    pdf: PathBuf,
    signed_scan: PathBuf,
    upside_down: PathBuf,
    tampered: PathBuf,
}

fn files() -> Files {
    let dir = tempfile::tempdir().unwrap();
    let pdf = dir.path().join("board-pack.pdf");
    std::fs::write(&pdf, synth::exported()).unwrap();
    let [(_, a), (_, b), (_, c)] = synth::sample_scans();
    let mut paths = Vec::new();
    for (name, png) in [("p1.png", a), ("p2.png", b), ("p1-tampered.png", c)] {
        let p = dir.path().join(name);
        std::fs::write(&p, png).unwrap();
        paths.push(p);
    }
    let tampered = paths.pop().unwrap();
    let upside_down = paths.pop().unwrap();
    let signed_scan = paths.pop().unwrap();
    Files {
        dir,
        pdf,
        signed_scan,
        upside_down,
        tampered,
    }
}

fn add_scan(s: &mut Session<FakeHost>, path: &Path) -> Value {
    s.host_mut().open.push_back(path.to_owned());
    call(s, &json!({"cmd": "signback_add_scan"}))
}

#[test]
fn studio_lines_up_cleans_saves_and_verifies() {
    let f = files();
    let mut s = session();

    // Nothing to add scans to yet.
    let r = call(&mut s, &json!({"cmd": "signback_add_scan"}));
    assert_eq!(kind(&r), "error");
    assert!(message(&r).contains("Open the exported PDF first"));

    // Step 1: the PDF, then two scans.
    s.host_mut().open.push_back(f.pdf.clone());
    let r = call(&mut s, &json!({"cmd": "signback_open_pdf"}));
    assert_eq!(kind(&r), "signback_pdf", "{r}");
    assert_eq!(r["file_name"], "board-pack.pdf");
    assert_eq!(r["pages"], 2);
    assert_eq!(r["sha256"].as_str().unwrap().len(), 64);
    no_path(&r, f.dir.path());

    // Cancelled dialog.
    let r = call(&mut s, &json!({"cmd": "signback_add_scan"}));
    assert_eq!(kind(&r), "cancelled");
    assert_eq!(s.host_mut().asked.last(), Some(&FileKind::Scan));

    let one = add_scan(&mut s, &f.signed_scan);
    assert_eq!(kind(&one), "signback_scan", "{one}");
    no_path(&one, f.dir.path());
    assert_eq!(one["page"], 1);
    assert_eq!(one["file_name"], "p1.png");
    assert_eq!(one["tamper"], false);
    assert!(one["match_score"].as_f64().unwrap() > 0.9);
    assert!(!one["ink"].is_null());
    assert!(!one["aligned_png"].as_str().unwrap().is_empty());
    assert!(!one["page_png"].as_str().unwrap().is_empty());
    let id1 = one["scan"].as_u64().unwrap();

    let two = add_scan(&mut s, &f.upside_down);
    assert_eq!(kind(&two), "signback_scan", "{two}");
    assert_eq!(two["page"], 2);
    assert_eq!(two["quarter_turns"], 2);
    let id2 = two["scan"].as_u64().unwrap();

    // A second scan of page 1 is refused until the first is removed.
    let r = add_scan(&mut s, &f.tampered);
    assert_eq!(kind(&r), "error");
    assert!(message(&r).contains("Page 1 already has a scan"), "{r}");

    // A page that does not exist.
    let r = call(&mut s, &json!({"cmd": "signback_add_scan", "page": 3}));
    assert_eq!(kind(&r), "error");

    // What the commands would do, without doing it (rule 6): all below is as
    // it would be without these.
    let mut would = |req: Value| {
        let (said, _) = s.dry_run(serde_json::from_value(req).unwrap());
        serde_json::to_value(said).unwrap()["would"][0].clone()
    };
    let brush = json!({"points": [[50.0, 50.0], [90.0, 90.0]], "radius_mm": 3.0});
    assert_eq!(
        would(json!({"cmd": "signback_erase", "scan": id2, "strokes": [brush]})),
        format!("Clear ink from scan {id2}, of page 2, with 1 stroke of the brush.")
    );
    assert_eq!(
        would(json!({"cmd": "signback_remove_scan", "scan": id2})),
        format!("Take scan {id2}, of page 2, out of the sign-back studio.")
    );

    // Step 2: brush over the middle of page 2's ink, then take it back.
    let ink = &two["ink"];
    let cx = ink["x_mm"].as_f64().unwrap() + ink["w_mm"].as_f64().unwrap() / 2.0;
    let cy = ink["y_mm"].as_f64().unwrap() + ink["h_mm"].as_f64().unwrap() / 2.0;
    let stroke = json!({"points": [[cx - 5.0, cy], [cx + 5.0, cy]], "radius_mm": 3.0});
    let r = call(
        &mut s,
        &json!({"cmd": "signback_erase", "scan": id2, "strokes": [stroke]}),
    );
    assert_eq!(kind(&r), "signback_ink", "{r}");
    assert_eq!(r["edits"], 1);
    assert_ne!(r["ink"]["png"], ink["png"], "the stroke changed nothing");
    let r = call(&mut s, &json!({"cmd": "signback_undo_erase", "scan": id2}));
    assert_eq!(r["edits"], 0);
    assert_eq!(r["ink"]["png"], ink["png"], "undo did not restore the ink");
    let r = call(&mut s, &json!({"cmd": "signback_undo_erase", "scan": id2}));
    assert_eq!(kind(&r), "error");
    // Out-of-range brush.
    let bad = json!({"points": [[cx, cy]], "radius_mm": 100.0});
    let r = call(
        &mut s,
        &json!({"cmd": "signback_erase", "scan": id2, "strokes": [bad]}),
    );
    assert_eq!(kind(&r), "error");
    // Keep one stroke for the record.
    let r = call(
        &mut s,
        &json!({"cmd": "signback_erase", "scan": id2, "strokes": [stroke]}),
    );
    assert_eq!(r["edits"], 1);

    // Step 3: not over the exported PDF itself.
    s.host_mut().save.push_back(f.pdf.clone());
    let r = call(&mut s, &json!({"cmd": "signback_save"}));
    assert_eq!(kind(&r), "error");
    assert!(message(&r).contains("new name"), "{r}");
    assert_eq!(std::fs::read(&f.pdf).unwrap(), synth::exported());

    let signed = f.dir.path().join("board-pack-signed.pdf");
    s.host_mut().save.push_back(signed.clone());
    let r = call(&mut s, &json!({"cmd": "signback_save"}));
    assert_eq!(kind(&r), "signback_saved", "{r}");
    no_path(&r, f.dir.path());
    assert_eq!(r["file_name"], "board-pack-signed.pdf");
    let rec = &r["record"];
    assert_eq!(rec["ok"], true, "{rec}");
    assert_eq!(rec["pages"].as_array().unwrap().len(), 2);
    assert_eq!(rec["pages"][1]["ink_edits"], 1);
    assert_eq!(
        r["original_bytes"].as_u64().unwrap(),
        synth::exported().len() as u64
    );
    assert!(r["signed_bytes"].as_u64() > r["original_bytes"].as_u64());
    let bytes = std::fs::read(&signed).unwrap();
    assert!(bytes.starts_with(synth::exported()));

    // Check the signed copy from the studio.
    s.host_mut().open.push_back(signed.clone());
    let r = call(&mut s, &json!({"cmd": "signback_verify"}));
    assert_eq!(kind(&r), "signback_verified", "{r}");
    assert_eq!(r["record"]["ok"], true);
    assert_eq!(r["record"]["signed_sha256"], rec["signed_sha256"]);
    // A plain export has no record.
    s.host_mut().open.push_back(f.pdf.clone());
    let r = call(&mut s, &json!({"cmd": "signback_verify"}));
    assert_eq!(kind(&r), "error");

    // Swap page 1 for the tampered scan: saving needs the warnings ticked.
    let r = call(&mut s, &json!({"cmd": "signback_remove_scan", "scan": id1}));
    assert_eq!(kind(&r), "ok", "{r}");
    let t = add_scan(&mut s, &f.tampered);
    assert_eq!(kind(&t), "signback_scan", "{t}");
    assert_eq!(t["page"], 1);
    assert_eq!(t["tamper"], true);
    let kinds: Vec<&str> = t["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["kind"].as_str())
        .collect();
    assert!(kinds.contains(&"marks_over_print"), "{kinds:?}");
    assert!(kinds.contains(&"print_missing"), "{kinds:?}");
    let r = call(&mut s, &json!({"cmd": "signback_save"}));
    assert_eq!(kind(&r), "error");
    assert!(message(&r).contains("warnings"));
    let second = f.dir.path().join("second.pdf");
    s.host_mut().save.push_back(second.clone());
    let r = call(
        &mut s,
        &json!({"cmd": "signback_save", "accept_findings": true}),
    );
    assert_eq!(kind(&r), "signback_saved", "{r}");
    assert!(r["record"]["pages"][0]["findings"].as_u64().unwrap() >= 2);
    assert!(second.exists());
}

fn open_pdf(s: &mut Session<FakeHost>, path: &Path) -> Value {
    s.host_mut().open.push_back(path.to_owned());
    call(s, &json!({"cmd": "signback_open_pdf"}))
}

fn reviews(s: &mut Session<FakeHost>) -> Vec<Value> {
    let r = call(s, &json!({"cmd": "signback_reviews"}));
    r["reviews"].as_array().unwrap().clone()
}

#[test]
fn a_review_is_kept_between_runs() {
    let f = files();
    let kept = f.dir.path().join("kept");
    let mut s = session_keeping(Some(&kept));
    let r = open_pdf(&mut s, &f.pdf);
    assert_eq!(r["scans"], json!([]));
    assert!(reviews(&mut s).is_empty(), "nothing to keep yet");
    let two = add_scan(&mut s, &f.upside_down);
    assert_eq!(two["kept"], true, "{two}");
    let one = add_scan(&mut s, &f.tampered);
    let ink = &one["ink"];
    let x = ink["x_mm"].as_f64().unwrap() + ink["w_mm"].as_f64().unwrap() / 2.0;
    let y = ink["y_mm"].as_f64().unwrap() + ink["h_mm"].as_f64().unwrap() / 2.0;
    let brushed = call(
        &mut s,
        &json!({"cmd": "signback_erase", "scan": one["scan"],
                "strokes": [{"points": [[x - 4.0, y], [x + 4.0, y]], "radius_mm": 3.0}]}),
    );
    assert_eq!(brushed["edits"], 1, "{brushed}");
    drop(s);

    // The next run lists it, without a path, and brings all of it back.
    let mut s = session_keeping(Some(&kept));
    let r = call(&mut s, &json!({"cmd": "signback_state"}));
    assert!(message(&r).contains("Open the exported PDF first"), "{r}");
    let list = reviews(&mut s);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["file_name"], "board-pack.pdf");
    assert_eq!(
        (&list[0]["scans"], &list[0]["saved"]),
        (&json!(2), &json!(false))
    );
    no_path(&json!(list), f.dir.path());
    let id = list[0]["id"].clone();
    let r = call(&mut s, &json!({"cmd": "signback_open_review", "id": id}));
    assert_eq!(kind(&r), "signback_pdf", "{r}");
    no_path(&r, f.dir.path());
    let scans = r["scans"].as_array().unwrap();
    assert_eq!(scans.len(), 2);
    assert_eq!(
        (&scans[0]["page"], &scans[1]["page"]),
        (&json!(1), &json!(2))
    );
    assert_eq!(scans[0]["findings"], one["findings"]);
    assert_eq!(scans[0]["edits"], 1);
    assert!(scans[0]["ink"].is_null() && scans[0]["page_png"].is_null());
    let shown = call(
        &mut s,
        &json!({"cmd": "signback_show_scan", "scan": scans[0]["scan"]}),
    );
    for part in [
        "aligned_png",
        "page_png",
        "tamper",
        "match_score",
        "page_width_mm",
    ] {
        assert_eq!(shown[part], one[part], "{part}");
    }
    assert_eq!(shown["ink"], brushed["ink"]);
    let undone = call(
        &mut s,
        &json!({"cmd": "signback_undo_erase", "scan": scans[0]["scan"]}),
    );
    assert_eq!(undone["ink"], one["ink"], "undo works on after a restart");
    let r = call(&mut s, &json!({"cmd": "signback_drop_review", "id": id}));
    assert!(message(&r).contains("is open"), "{r}");

    // Saving marks it; the warnings have to be ticked again.
    let r = call(&mut s, &json!({"cmd": "signback_save"}));
    assert!(message(&r).contains("warnings"), "{r}");
    s.host_mut().save.push_back(f.dir.path().join("signed.pdf"));
    let r = call(
        &mut s,
        &json!({"cmd": "signback_save", "accept_findings": true}),
    );
    assert_eq!(r["record"]["ok"], true, "{r}");
    assert_eq!(reviews(&mut s)[0]["saved"], true);

    // Another PDF doesn't lose it; picking a moved PDF brings it back.
    let other = f.dir.path().join("other.pdf");
    let mut bytes = synth::exported().to_vec();
    bytes.extend_from_slice(b"\n% another\n");
    std::fs::write(&other, bytes).unwrap();
    let r = open_pdf(&mut s, &other);
    assert_eq!((kind(&r), &r["scans"]), ("signback_pdf", &json!([])), "{r}");
    let moved = f.dir.path().join("moved.pdf");
    std::fs::rename(&f.pdf, &moved).unwrap();
    let r = call(&mut s, &json!({"cmd": "signback_open_review", "id": id}));
    assert!(message(&r).contains("moved, renamed or changed"), "{r}");
    let r = open_pdf(&mut s, &moved);
    assert_eq!(r["scans"].as_array().unwrap().len(), 2);
    assert_eq!(r["saved"], true);
    let list = reviews(&mut s);
    assert_eq!(list[0]["file_name"], "moved.pdf");

    // A change after the save shows, and a deleted review is gone.
    let r = call(
        &mut s,
        &json!({"cmd": "signback_remove_scan", "scan": r["scans"][0]["scan"]}),
    );
    assert_eq!(kind(&r), "ok");
    assert_eq!(reviews(&mut s)[0]["saved"], false);
    open_pdf(&mut s, &other);
    let r = call(&mut s, &json!({"cmd": "signback_drop_review", "id": id}));
    assert_eq!(r["reviews"], json!([]), "{r}");
    assert_eq!(std::fs::read_dir(&kept).unwrap().count(), 0);
    let r = call(&mut s, &json!({"cmd": "signback_open_review", "id": id}));
    assert!(message(&r).contains("not there any more"), "{r}");
}

#[test]
fn a_signed_pdf_goes_round_again() {
    let f = files();
    let kept = f.dir.path().join("kept");
    let mut s = session_keeping(Some(&kept));
    let r = open_pdf(&mut s, &f.pdf);
    assert_eq!((&r["round"], &r["signed_pages"]), (&json!(1), &json!([])));
    let r = call(&mut s, &json!({"cmd": "signback_next_round"}));
    assert!(message(&r).contains("Save the signed PDF first"), "{r}");
    add_scan(&mut s, &f.signed_scan);
    let first = f.dir.path().join("board-pack-signed.pdf");
    s.host_mut().save.push_back(first.clone());
    let r = call(&mut s, &json!({"cmd": "signback_save"}));
    assert_eq!(r["record"]["rounds"], 1, "{r}");

    // The next round starts from the signed PDF, with no scans.
    let r = call(&mut s, &json!({"cmd": "signback_next_round"}));
    assert_eq!(kind(&r), "signback_pdf", "{r}");
    no_path(&r, f.dir.path());
    assert_eq!(r["file_name"], "board-pack-signed.pdf");
    assert_eq!((&r["round"], &r["signed_pages"]), (&json!(2), &json!([1])));
    assert_eq!(r["scans"], json!([]));
    let two = add_scan(&mut s, &f.upside_down);
    assert_eq!(
        (&two["page"], &two["tamper"]),
        (&json!(2), &json!(false)),
        "{two}"
    );

    // It is a review of its own, and goes on after a restart.
    assert_eq!(reviews(&mut s).len(), 2);
    drop(s);
    let mut s = session_keeping(Some(&kept));
    let r = open_pdf(&mut s, &first);
    assert_eq!(
        (&r["round"], &r["scans"][0]["page"]),
        (&json!(2), &json!(2)),
        "{r}"
    );
    let second = f.dir.path().join("board-pack-signed-2.pdf");
    s.host_mut().save.push_back(second.clone());
    let r = call(&mut s, &json!({"cmd": "signback_save"}));
    let rec = &r["record"];
    assert_eq!(
        (&rec["ok"], &rec["rounds"]),
        (&json!(true), &json!(2)),
        "{r}"
    );
    let signed = rec["pages"].as_array().unwrap().iter();
    let signed: Vec<_> = signed.map(|p| (&p["round"], &p["page"])).collect();
    assert_eq!(signed, [(&json!(1), &json!(1)), (&json!(2), &json!(2))]);

    // A signed PDF that was changed since can't go round again.
    let mut bytes = std::fs::read(&second).unwrap();
    let at = std::fs::metadata(&first).unwrap().len() as usize - 40;
    bytes[at] ^= 1;
    let changed = f.dir.path().join("changed.pdf");
    std::fs::write(&changed, bytes).unwrap();
    let r = open_pdf(&mut s, &changed);
    assert!(message(&r).contains("signed before"), "{r}");
}

#[test]
fn studio_refuses_bad_requests() {
    let mut s = session();
    for req in [
        json!({"cmd": "signback_erase", "scan": 1, "strokes": []}),
        json!({"cmd": "signback_undo_erase", "scan": 9}),
        json!({"cmd": "signback_remove_scan", "scan": 9}),
        json!({"cmd": "signback_save"}),
        json!({"cmd": "signback_state"}),
        json!({"cmd": "signback_next_round"}),
        json!({"cmd": "signback_show_scan", "scan": 9}),
        json!({"cmd": "signback_open_review", "id": "../.."}),
    ] {
        let r = call(&mut s, &req);
        assert_eq!(kind(&r), "error", "{req} → {r}");
    }
    let r = call(
        &mut s,
        &json!({"cmd": "signback_add_scan", "page": 1, "extra": true}),
    );
    assert_eq!(kind(&r), "error");
}

#[test]
fn a_scan_without_its_corners_is_tried_another_way() {
    let f = files();
    let mut s = session();
    open_pdf(&mut s, &f.pdf);
    let again = json!({"cmd": "signback_add_scan", "again": true, "line_up": "content"});
    assert!(message(&call(&mut s, &again)).contains("No scan was refused"));

    // The scanner cut 26 mm of the picture off the left side, and two marks with it.
    let whole = signback_core::scan::load(&std::fs::read(&f.signed_scan).unwrap()).unwrap();
    let cut = whole.w * 26 / 210;
    let mut rest = signback_core::raster::Rgb::new(whole.w - cut, whole.h);
    for (to, from) in rest
        .v
        .chunks_mut(whole.w - cut)
        .zip(whole.v.chunks(whole.w))
    {
        to.copy_from_slice(&from[cut..]);
    }
    let cropped = f.dir.path().join("cropped.png");
    std::fs::write(&cropped, signback_core::scan::png(&rest)).unwrap();
    let r = add_scan(&mut s, &cropped);
    assert!(message(&r).contains("by content"), "{r}");
    assert_eq!((kind(&r), &r["line_up"]), ("error", &json!("content")));
    assert!(r.get("alike_pages").is_none(), "{r}");

    // No dialog this time; and saving asks for the weaker check.
    let asked = s.host_mut().asked.len();
    let r = call(&mut s, &again);
    assert_eq!(kind(&r), "signback_scan", "{r}");
    assert_eq!(
        (&r["lined_up_by"], &r["file_name"]),
        (&json!("content"), &json!("cropped.png"))
    );
    let r = call(&mut s, &json!({"cmd": "signback_save"}));
    assert!(message(&r).contains("accept_weaker_check"), "{r}");
    assert_eq!(s.host_mut().asked.len(), asked);
    let signed = f.dir.path().join("signed.pdf");
    s.host_mut().save.push_back(signed);
    let r = call(
        &mut s,
        &json!({"cmd": "signback_save", "accept_weaker_check": true}),
    );
    assert_eq!(kind(&r), "signback_saved", "{r}");
}

/// Where a page point (mm) lands on a picture made by `synth::shoot`.
fn on_scan(
    page: &signback_core::raster::Rgb,
    cam: &synth::Camera,
    x_mm: f64,
    y_mm: f64,
) -> (f64, f64) {
    let (pw, ph) = (page.w as f64, page.h as f64);
    let (cw, ch) = (
        (pw * cam.scale * 1.12) as usize,
        (ph * cam.scale * 1.1) as usize,
    );
    let (cx, cy) = (cw as f64 / 2.0 + 9.0, ch as f64 / 2.0 - 6.0);
    let (s, c) = cam.angle_deg.to_radians().sin_cos();
    let k = synth::SCAN_DPI / 25.4;
    let (u, v) = (x_mm * k - pw / 2.0, y_mm * k - ph / 2.0);
    (
        cx + (c * u - s * v) * cam.scale,
        cy + (s * u + c * v) * cam.scale,
    )
}

#[test]
fn a_refused_scan_is_lined_up_by_hand() {
    let f = files();
    let mut s = session();
    open_pdf(&mut s, &f.pdf);
    let pictures = json!({"cmd": "signback_refused_scan", "page": 1});
    assert!(message(&call(&mut s, &pictures)).contains("No scan was refused"));

    // Cut 30 mm off the left of the picture, and two corner marks with it.
    let whole = signback_core::scan::load(&std::fs::read(&f.signed_scan).unwrap()).unwrap();
    let cut = whole.w * 30 / 210;
    let mut rest = signback_core::raster::Rgb::new(whole.w - cut, whole.h);
    for (to, from) in rest
        .v
        .chunks_mut(whole.w - cut)
        .zip(whole.v.chunks(whole.w))
    {
        to.copy_from_slice(&from[cut..]);
    }
    let cropped = f.dir.path().join("cropped.png");
    std::fs::write(&cropped, signback_core::scan::png(&rest)).unwrap();
    let r = add_scan(&mut s, &cropped);
    assert_eq!((kind(&r), &r["by_hand"]), ("error", &json!(true)), "{r}");

    let r = call(&mut s, &json!({"cmd": "signback_refused_scan"}));
    assert!(message(&r).contains("Say which page"), "{r}");
    let r = call(&mut s, &pictures);
    assert_eq!(kind(&r), "signback_refused", "{r}");
    assert_eq!(
        (&r["file_name"], &r["page"]),
        (&json!("cropped.png"), &json!(1))
    );
    assert_eq!(r["scan_width_px"], json!(rest.w));

    let page = synth::page(0);
    let spot = |x: f64, y: f64| {
        let (sx, sy) = on_scan(&page, &synth::FLATBED, x, y);
        json!({"page_x_mm": x, "page_y_mm": y, "scan_x": sx - cut as f64 + 4.0, "scan_y": sy - 3.0})
    };
    let spots = json!([spot(60.0, 40.0), spot(180.0, 45.0), spot(70.0, 250.0)]);
    let both = json!({"cmd": "signback_add_scan", "again": true, "page": 1, "spots": spots, "line_up": "content"});
    assert!(message(&call(&mut s, &both)).contains("not both"));
    let wrong = json!({"cmd": "signback_add_scan", "again": true, "page": 1, "spots": [spot(60.0, 40.0), spot(62.0, 41.0), spot(70.0, 250.0)]});
    let r = call(&mut s, &wrong);
    assert!(message(&r).contains("less than 15 mm apart"), "{r}");
    assert_eq!(
        r["by_hand"],
        json!(true),
        "the scan can still be tried: {r}"
    );

    let r = call(
        &mut s,
        &json!({"cmd": "signback_add_scan", "again": true, "page": 1, "spots": spots}),
    );
    assert_eq!(kind(&r), "signback_scan", "{r}");
    assert_eq!(
        (&r["lined_up_by"], &r["spots_by_hand"]),
        (&json!("content"), &json!(3))
    );
    let r = call(&mut s, &json!({"cmd": "signback_save"}));
    assert!(message(&r).contains("accept_weaker_check"), "{r}");
    let signed = f.dir.path().join("signed.pdf");
    s.host_mut().save.push_back(signed);
    let r = call(
        &mut s,
        &json!({"cmd": "signback_save", "accept_weaker_check": true}),
    );
    assert_eq!(kind(&r), "signback_saved", "{r}");
    assert_eq!(r["record"]["pages"][0]["spots_by_hand"], json!(3));
}
