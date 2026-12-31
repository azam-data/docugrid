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
    let mut grants = Grants::default();
    grants.add(dir.path(), Level::Edit).unwrap();
    grants.add(dir.path(), Level::Export).unwrap();
    let config = SessionConfig {
        crash_guard: false,
        ..SessionConfig::default()
    };
    let mut a = Agent::new(grants, config).unwrap();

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

    let r = ask(
        &mut a,
        &json!({"cmd": "signback_save", "file": file("letter-signed.pdf")}),
    );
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
        ask(&mut a, &json!({"cmd": "signback_state"}))["scans"],
        json!([])
    );
    let mut add = add;
    add["page"] = json!(4);
    assert_eq!(ask(&mut a, &add)["page"], 4);
}
