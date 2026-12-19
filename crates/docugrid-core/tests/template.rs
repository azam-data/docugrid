//! Templates (part 6-6): every problem is found and named in plain words,
//! and a good template becomes a report.

use std::collections::BTreeMap;

use docugrid_core::template::{self, Report};
use serde_json::{Value, json};

const LOGO: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20" width="40" height="20"><rect width="40" height="20" fill="#0B3D6B"/></svg>"##;

fn images(name: &str) -> Result<Vec<u8>, String> {
    if name == "logo.svg" {
        Ok(LOGO.to_vec())
    } else {
        Err("there is no such file".into())
    }
}

fn check(t: &Value) -> (Report, Option<template::Built>) {
    template::check(t.to_string().as_bytes(), &mut images)
}

fn letter() -> Value {
    json!({
        "format": "docugrid-template",
        "version": 1,
        "name": "Letter",
        "fields": [
            { "name": "recipient", "label": "Recipient", "required": true },
            { "name": "subject", "label": "Subject" }
        ],
        "images": { "logo": "logo.svg" },
        "document": { "sections": [ { "master_page": "report-body", "blocks": [
            { "content": { "type": "image", "asset": "logo", "alt": "Logo" } },
            { "content": { "type": "heading", "level": 1, "inlines": [ { "type": "text", "text": "Re: {{subject}}" } ] } },
            { "content": { "type": "paragraph", "inlines": [ { "type": "text", "text": "Dear {{recipient}}," } ] } }
        ] } ] }
    })
}

fn messages(r: &Report) -> String {
    r.to_text()
}

#[test]
fn a_good_template_passes_with_ids_title_and_version_filled_in() {
    let (report, built) = check(&letter());
    assert!(report.ok(), "{}", messages(&report));
    assert!(report.warnings.is_empty(), "{}", messages(&report));
    let built = built.expect("built");
    assert_eq!(built.document.title, "Letter");
    assert_eq!(built.document.sections[0].id.as_str(), "s1");
    assert_eq!(built.assets.len(), 1);
}

#[test]
fn fields_are_filled_and_unset_ones_show_their_label() {
    let (_, built) = check(&letter());
    let mut built = built.expect("built");
    let mut values = BTreeMap::new();
    values.insert("recipient".to_owned(), "Ms Rahman".to_owned());
    template::fill(&mut built, &values).expect("filled");
    let text = serde_json::to_string(&built.document).expect("json");
    assert!(text.contains("Dear Ms Rahman,"), "{text}");
    assert!(text.contains("Re: [Subject]"), "{text}");
    assert!(!text.contains("{{"), "{text}");
}

#[test]
fn a_required_field_unknown_value_and_long_value_are_refused() {
    let (_, built) = check(&letter());
    let mut built = built.expect("built");
    let mut values = BTreeMap::new();
    values.insert("sender".to_owned(), "x".to_owned());
    values.insert(
        "subject".to_owned(),
        "y".repeat(template::MAX_VALUE_CHARS + 1),
    );
    let problems = template::fill(&mut built, &values).expect_err("refused");
    let all: Vec<String> = problems
        .iter()
        .map(|p| format!("{}: {}", p.at, p.message))
        .collect();
    let all = all.join("\n");
    assert!(
        all.contains("the template has no field \"sender\""),
        "{all}"
    );
    assert!(all.contains("\"Recipient\" is needed"), "{all}");
    assert!(all.contains("longer than"), "{all}");
}

#[test]
fn every_problem_is_found_in_one_go_and_says_where() {
    let mut t = letter();
    t["fields"] = json!([
        { "name": "Recipient", "label": "Recipient" },
        { "name": "unused", "label": "Never used" }
    ]);
    t["images"] = json!({ "logo": "logo.svg", "seal": "../seal.png" });
    t["document"]["sections"][0]["master_page"] = json!("letter");
    t["document"]["sections"][0]["blocks"] = json!([
        { "content": { "type": "image", "asset": "stamp", "alt": "Stamp" } },
        { "content": { "type": "heading", "level": 2, "inlines": [ { "type": "text", "text": "Dear {{recipient}}" } ] } },
        { "content": { "type": "paragraf", "inlines": [] } },
        { "content": { "type": "table", "table": "Deposits" } }
    ]);
    let (report, built) = check(&t);
    assert!(built.is_none());
    let text = messages(&report);
    for want in [
        "fields[0]: \"Recipient\" can't be a field name",
        "images.seal: \"../seal.png\" must be just a file name",
        "document.sections[0].blocks[0] (image): names the picture \"stamp\", which isn't in \"images\"",
        "document.sections[0].blocks[2] (paragraf): uses a value DocuGrid doesn't know: \"paragraf\"",
    ] {
        assert!(text.contains(want), "missing {want:?} in\n{text}");
    }
}

#[test]
fn document_rules_are_checked_once_the_blocks_read() {
    let mut t = letter();
    t["document"]["sections"][0]["master_page"] = json!("letter");
    t["document"]["sections"][0]["blocks"] = json!([
        { "content": { "type": "image", "asset": "logo", "alt": " " } },
        { "content": { "type": "heading", "level": 2, "inlines": [ { "type": "text", "text": "Dear {{recipient}} {{sender}}" } ] } },
        { "content": { "type": "paragraph", "inlines": [ { "type": "text", "text": "Oops {{subject" } ] } },
        { "content": { "type": "chart", "chart": "c1" } },
        { "content": { "type": "paragraph", "inlines": [ { "type": "data_pill", "reference": "Totals[All]" } ] } }
    ]);
    let (report, _) = check(&t);
    let text = messages(&report);
    for want in [
        "names the Master Page \"letter\", which the theme doesn't have. Use one of: cover, front-matter, report-body, wide-landscape",
        "is Heading 2. Make it Heading 1",
        "a picture needs \"alt\"",
        "uses {{sender}}, but \"fields\" has no field named \"sender\"",
        "has \"{{\" with no \"}}\" after it",
        "a template can't hold a chart yet",
        "a template can't hold a live value",
    ] {
        assert!(text.contains(want), "missing {want:?} in\n{text}");
    }
}

#[test]
fn theme_mistakes_name_their_master_page() {
    let mut t = letter();
    t["theme"] = json!({
        "typography": { "body_size_pt": 40 },
        "master_pages": { "report-body": { "label": "Body", "paper": "a5" } }
    });
    let (report, _) = check(&t);
    let text = messages(&report);
    assert!(
        text.contains("theme.master_pages.report-body: uses a value DocuGrid doesn't know: \"a5\""),
        "{text}"
    );

    t["theme"] = json!({ "typography": { "body_size_pt": 40 } });
    let (report, _) = check(&t);
    let text = messages(&report);
    assert!(
        text.contains("theme.typography.body_size_pt: must be 6 to 24"),
        "{text}"
    );
}

#[test]
fn bad_json_and_wrong_format_are_explained() {
    let (report, _) = template::check(b"{ \"format\": ", &mut images);
    assert!(
        messages(&report).contains("this isn't valid JSON"),
        "{}",
        messages(&report)
    );

    let mut t = letter();
    t["format"] = json!("docx");
    t["version"] = json!(2);
    t["extra"] = json!(1);
    let (report, _) = check(&t);
    assert!(
        messages(&report).contains("has a field DocuGrid doesn't know: \"extra\""),
        "{}",
        messages(&report)
    );
    t.as_object_mut().expect("object").remove("extra");
    let (report, _) = check(&t);
    let text = messages(&report);
    assert!(
        text.contains("format: must be \"docugrid-template\""),
        "{text}"
    );
    assert!(text.contains("version: must be 1"), "{text}");
}

#[test]
fn unused_fields_pictures_and_fonts_are_warnings_only() {
    let mut t = letter();
    t["fields"]
        .as_array_mut()
        .expect("fields")
        .push(json!({ "name": "spare", "label": "Spare" }));
    t["images"]["seal"] = json!("logo.svg");
    t["theme"] = json!({ "typography": { "font": "Comic Sans MS" } });
    let (report, built) = check(&t);
    assert!(report.ok(), "{}", messages(&report));
    assert!(built.is_some());
    let text = messages(&report);
    assert!(
        text.contains("warning: fields[2]: \"spare\" is never used"),
        "{text}"
    );
    assert!(
        text.contains("warning: images.seal: no image block uses this picture"),
        "{text}"
    );
    assert!(
        text.contains("\"Comic Sans MS\" isn't one of the fonts DocuGrid ships"),
        "{text}"
    );
}

#[test]
fn the_shipped_examples_pass() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates");
    let mut seen = 0;
    for dir in std::fs::read_dir(&root).expect("templates folder") {
        let dir = dir.expect("entry").path();
        let name = dir
            .file_name()
            .expect("name")
            .to_string_lossy()
            .into_owned();
        let file = dir.join(format!("{name}.json"));
        let bytes = std::fs::read(&file).expect("template file");
        let folder = dir.clone();
        let mut read = move |n: &str| std::fs::read(folder.join(n)).map_err(|e| e.to_string());
        let (report, built) = template::check(&bytes, &mut read);
        assert!(
            report.ok() && report.warnings.is_empty(),
            "{}:\n{}",
            file.display(),
            report.to_text()
        );
        assert!(built.is_some());
        seen += 1;
    }
    assert!(seen >= 1);
}

#[cfg(feature = "schema")]
#[test]
fn the_schema_names_every_part() {
    let s = template::schema().to_string();
    for want in [
        "docugrid-template",
        "master_pages",
        "fields",
        "images",
        "heading",
        "key of a picture",
    ] {
        assert!(s.contains(want), "{want}");
    }
}
