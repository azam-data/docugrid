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
    // The signed copy cannot be signed again.
    s.host_mut().open.push_back(signed);
    let r = call(&mut s, &json!({"cmd": "signback_open_pdf"}));
    assert_eq!(kind(&r), "error");
    assert!(message(&r).contains("already carries a sign-back record"));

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

#[test]
fn studio_refuses_bad_requests() {
    let mut s = session();
    for req in [
        json!({"cmd": "signback_erase", "scan": 1, "strokes": []}),
        json!({"cmd": "signback_undo_erase", "scan": 9}),
        json!({"cmd": "signback_remove_scan", "scan": 9}),
        json!({"cmd": "signback_save"}),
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
