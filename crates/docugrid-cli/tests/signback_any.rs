//! Phase 16: sign-back commands on PDFs that DocuGrid did not make.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation
)]

#[path = "../../signback-core/tests/support/foreign.rs"]
mod foreign;
#[path = "../../signback-core/tests/support/synth.rs"]
mod synth;

use docugrid_cli::{Agent, Grants, Level};
use docugrid_core::SessionConfig;
use serde_json::{Value, json};

fn ask(a: &mut Agent, req: &Value) -> Value {
    serde_json::from_str(&a.run_line(&req.to_string())).unwrap()
}

/// An agent that may work in `dir`.
fn agent(dir: &std::path::Path) -> Agent {
    let mut grants = Grants::default();
    grants.add(dir, Level::Edit).unwrap();
    grants.add(dir, Level::Export).unwrap();
    let config = SessionConfig {
        crash_guard: false,
        ..SessionConfig::default()
    };
    Agent::new(grants, config).unwrap()
}

#[test]
fn a_letter_and_a_form_of_other_programs() {
    let dir = tempfile::tempdir().unwrap();
    let file = |name: &str| dir.path().join(name);
    let sign = |pdf: &[u8], page: usize, x: f64, y: f64| {
        let mut p = foreign::paper(pdf, page);
        synth::signature(&mut p, x, y, synth::BLUE, 0.5);
        synth::shoot(&p, &synth::FLATBED)
    };
    std::fs::write(file("letter.pdf"), foreign::LETTER).unwrap();
    std::fs::write(file("forms.pdf"), foreign::FORMS).unwrap();
    std::fs::write(file("letter.png"), sign(foreign::LETTER, 0, 45.0, 176.0)).unwrap();
    std::fs::write(file("form.png"), sign(foreign::FORMS, 3, 125.0, 246.0)).unwrap();
    let mut a = agent(dir.path());

    let r = ask(
        &mut a,
        &json!({"cmd": "signback_open_pdf", "file": file("letter.pdf")}),
    );
    assert_eq!((&r["pages"], &r["round"]), (&json!(2), &json!(1)), "{r}");

    // It has no corner marks to go by.
    let mut add =
        json!({"cmd": "signback_add_scan", "file": file("letter.png"), "line_up": "marks"});
    let r = ask(&mut a, &add);
    assert!(
        r["message"]
            .as_str()
            .unwrap()
            .contains("has no corner marks"),
        "{r}"
    );

    // A preview says that the check is weaker, and so do the answers.
    add = json!({"cmd": "signback_add_scan", "file": file("letter.png"), "dry_run": true});
    let r = ask(&mut a, &add);
    assert!(
        r["would"]
            .to_string()
            .contains("a weaker check than corner marks"),
        "{r}"
    );
    assert_eq!(
        ask(&mut a, &json!({"cmd": "signback_state"}))["scans"],
        json!([])
    );
    add["dry_run"] = json!(false);
    let r = ask(&mut a, &add);
    assert_eq!(
        (&r["page"], &r["lined_up_by"]),
        (&json!(1), &json!("content")),
        "{r}"
    );
    assert_eq!(
        (&r["marks_found"], &r["tamper"]),
        (&json!(0), &json!(false))
    );
    assert!(r["notes"][0].as_str().unwrap().contains("weaker"));

    // Somebody has to say that they compared it.
    let mut save = json!({"cmd": "signback_save", "file": file("letter-signed.pdf")});
    let r = ask(&mut a, &save);
    let told = r["message"].as_str().unwrap();
    assert!(
        told.contains("Page 1 was lined up by the print") && told.contains("accept_weaker_check"),
        "{r}"
    );
    assert!(!file("letter-signed.pdf").exists());
    save["accept_weaker_check"] = json!(true);
    let r = ask(&mut a, &save);
    assert_eq!(r["record"]["ok"], true, "{r}");
    assert_eq!(r["record"]["pages"][0]["lined_up_by"], "content");
    let r = ask(
        &mut a,
        &json!({"cmd": "signback_verify", "file": file("letter-signed.pdf")}),
    );
    assert_eq!(r["record"]["pages"][0]["lined_up_by"], "content", "{r}");

    // Two empty forms look the same: it asks, and changes nothing.
    ask(
        &mut a,
        &json!({"cmd": "signback_open_pdf", "file": file("forms.pdf")}),
    );
    let add = json!({"cmd": "signback_add_scan", "file": file("form.png")});
    let r = ask(&mut a, &add);
    assert!(r["message"].as_str().unwrap().contains("pages 3, 4"), "{r}");
    assert_eq!(
        (&r["kind"], &r["alike_pages"]),
        (&json!("error"), &json!([3, 4]))
    );
    assert_eq!(
        ask(&mut a, &json!({"cmd": "signback_state"}))["scans"],
        json!([])
    );
    // The answer needs no file: it is the same scan.
    let again = json!({"cmd": "signback_add_scan", "again": true, "page": 4});
    let r = ask(&mut a, &again);
    assert_eq!(
        (&r["page"], &r["file_name"]),
        (&json!(4), &json!("form.png"))
    );
    let r = ask(&mut a, &again);
    assert!(
        r["message"]
            .as_str()
            .unwrap()
            .contains("No scan was refused"),
        "{r}"
    );
}

/// A PDF with a digital signature, and an encrypted one.
#[test]
fn what_a_pdf_carries_is_told_when_it_is_opened() {
    use lopdf::{Object, dictionary};
    let dir = tempfile::tempdir().unwrap();
    let file = |name: &str| dir.path().join(name);
    let write = |name: &str, change: &dyn Fn(&mut lopdf::Document)| {
        let mut doc = lopdf::Document::load_mem(foreign::LETTER).unwrap();
        change(&mut doc);
        doc.save(file(name)).unwrap();
    };
    write("sealed.pdf", &|doc| {
        doc.add_object(dictionary! {
            "Type" => "Sig",
            "ByteRange" => vec![0.into(), 1.into(), 2.into(), 3.into()],
            "Contents" => Object::string_literal("not a real one"),
        });
    });
    write("locked.pdf", &|doc| {
        let id = Object::string_literal("a");
        doc.trailer.set("ID", vec![id.clone(), id]);
        let how = lopdf::EncryptionVersion::V2 {
            document: doc,
            owner_password: "owner",
            user_password: "",
            key_length: 128,
            permissions: lopdf::Permissions::empty(),
        };
        let state = lopdf::EncryptionState::try_from(how).unwrap();
        doc.encrypt(&state).unwrap();
    });
    let mut p = foreign::paper(foreign::LETTER, 0);
    synth::signature(&mut p, 45.0, 176.0, synth::BLUE, 0.5);
    std::fs::write(file("scan.png"), synth::shoot(&p, &synth::FLATBED)).unwrap();
    let mut a = agent(dir.path());

    let r = ask(
        &mut a,
        &json!({"cmd": "signback_open_pdf", "file": file("locked.pdf")}),
    );
    assert!(r["message"].as_str().unwrap().contains("encrypted"), "{r}");

    let r = ask(
        &mut a,
        &json!({"cmd": "signback_open_pdf", "file": file("sealed.pdf")}),
    );
    assert_eq!(r["digital_signatures"], 1, "{r}");
    assert!(r["warning"].as_str().unwrap().contains("changed after"));
    ask(
        &mut a,
        &json!({"cmd": "signback_add_scan", "file": file("scan.png")}),
    );
    let mut save = json!({
        "cmd": "signback_save", "file": file("signed.pdf"), "accept_weaker_check": true
    });
    let r = ask(&mut a, &save);
    assert!(
        r["message"]
            .as_str()
            .unwrap()
            .contains("accept_signature_break"),
        "{r}"
    );
    save["accept_signature_break"] = json!(true);
    assert_eq!(ask(&mut a, &save)["record"]["ok"], true);
}
