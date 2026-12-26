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
fn saved_texts_go_into_the_report_with_their_fields_filled_in() {
    let paragraph =
        |inline: Value| json!({ "content": { "type": "paragraph", "inlines": [inline] } });
    let mut t = letter();
    t["document"]["saved_texts"] = json!([{
        "name": "Disclaimer",
        "blocks": [paragraph(json!({ "type": "text", "text": "For {{recipient}} only." }))]
    }]);
    let (report, built) = check(&t);
    assert!(report.ok(), "{}", messages(&report));
    let mut built = built.expect("built");
    let values = BTreeMap::from([("recipient".to_owned(), "Ms Rahman".to_owned())]);
    template::fill(&mut built, &values).expect("filled");
    let text = serde_json::to_string(&built.document.saved_texts).expect("json");
    assert!(text.contains("For Ms Rahman only."), "{text}");

    // Mistakes in one are named with their place.
    t["document"]["saved_texts"] = json!([
        { "name": "Total", "blocks": [paragraph(json!({ "type": "data_pill", "reference": "T[A]" }))] },
        { "name": "Bad", "blocks": [{ "content": { "type": "paragraf" } }], "note": 1 }
    ]);
    let (report, _) = check(&t);
    let text = messages(&report);
    assert!(text.contains("document.saved_texts[1].blocks[0]"), "{text}");
    assert!(
        text.contains("document.saved_texts[1]: has a field"),
        "{text}"
    );
    t["document"]["saved_texts"][1] =
        json!({ "name": "Break", "blocks": [{ "content": { "type": "page_break" } }] });
    let (report, _) = check(&t);
    let text = messages(&report);
    assert!(
        text.contains("document.saved_texts[0].blocks[0]: a template can't hold a live value"),
        "{text}"
    );
    assert!(
        text.contains("paragraphs, headings, lists and equations only"),
        "{text}"
    );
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
        text.contains("warning: images.seal: no image block or master page uses this picture"),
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
        if !dir.is_dir() {
            continue;
        }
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
    assert!(seen >= 4, "letterhead, letter, memo and report");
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

/// Every key and value the format allows is in the guide, so the guide
/// can't fall behind the format.
#[cfg(feature = "schema")]
#[test]
fn the_guide_covers_every_key_and_value() {
    fn walk(v: &Value, out: &mut std::collections::BTreeSet<String>) {
        match v {
            Value::Object(o) => {
                if let Some(Value::Object(props)) = o.get("properties") {
                    out.extend(props.keys().cloned());
                }
                for key in ["enum", "const"] {
                    match o.get(key) {
                        Some(Value::Array(a)) => {
                            out.extend(a.iter().filter_map(Value::as_str).map(str::to_owned))
                        }
                        Some(Value::String(s)) => {
                            out.insert(s.clone());
                        }
                        _ => {}
                    }
                }
                for x in o.values() {
                    walk(x, out);
                }
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let guide = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates/TEMPLATE-GUIDE.md"),
    )
    .expect("guide");
    let mut words = std::collections::BTreeSet::new();
    walk(&template::schema(), &mut words);
    assert!(words.len() > 60, "{words:?}");
    // Review comments and tracked changes, and the parts of tables, charts and sparklines, which
    // templates can't hold yet.
    let skip = [
        "comments",
        "replies",
        "block",
        "author",
        "created",
        "resolved",
        "track",
        "track_changes",
        "inserted",
        "deleted",
        "formatted",
        "was",
        "as",
        "at",
        "layout",
        "lines",
        "all",
        "rows",
        "width",
        "reference",
        "bars",
        "fit_margin",
        "auto_landscape",
        "repeat_header",
        "full_margin",
        "half",
        "replies",
        "body",
    ];
    let missing: Vec<&String> = words
        .iter()
        .filter(|w| !skip.contains(&w.as_str()))
        .filter(|w| !guide.contains(&format!("`{w}`")) && !guide.contains(&format!("\"{w}\"")))
        .collect();
    assert!(missing.is_empty(), "the guide doesn't mention: {missing:?}");
}

struct Picks(Vec<std::path::PathBuf>);

impl docugrid_core::Host for Picks {
    fn pick_open(&mut self, kind: docugrid_core::FileKind) -> Option<std::path::PathBuf> {
        assert_eq!(kind, docugrid_core::FileKind::Template);
        self.0.pop()
    }
    fn pick_save(&mut self, _: docugrid_core::FileKind, _: &str) -> Option<std::path::PathBuf> {
        None
    }
    fn open_link(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn the_app_asks_for_fields_then_opens_the_new_report() {
    let dir = tempfile::tempdir().expect("dir");
    std::fs::write(dir.path().join("logo.svg"), LOGO).expect("logo");
    let file = dir.path().join("letter.json");
    std::fs::write(&file, letter().to_string()).expect("template");
    let mut s =
        docugrid_core::Session::new(Picks(vec![file]), docugrid_core::SessionConfig::default())
            .expect("session");
    let r: Value = serde_json::from_str(&s.call(r#"{"cmd":"template_open"}"#)).expect("json");
    assert_eq!(r["kind"], "template_fields", "{r}");
    assert_eq!(r["fields"][0]["name"], "recipient");
    assert_eq!(r["fields"][0]["required"], true);
    let r: Value =
        serde_json::from_str(&s.call(r#"{"cmd":"template_create","values":{}}"#)).expect("json");
    assert_eq!(r["kind"], "template_problems", "{r}");
    let r: Value = serde_json::from_str(
        &s.call(r#"{"cmd":"template_create","values":{"recipient":"Ms Rahman"}}"#),
    )
    .expect("json");
    assert_eq!(r["kind"], "document", "{r}");
    assert!(r.to_string().contains("Dear Ms Rahman,"));
    assert_eq!(r["state"]["dirty"], true, "{}", r["state"]);
    // Nothing waits any more.
    let r: Value =
        serde_json::from_str(&s.call(r#"{"cmd":"template_create","values":{}}"#)).expect("json");
    assert_eq!(r["kind"], "error");
}

#[test]
fn a_header_can_show_a_picture_of_the_template() {
    // Phase WP session 2.
    let mut t = letter();
    t["images"]["seal"] = json!("logo.svg");
    t["theme"] = json!({ "master_pages": { "report-body": {
        "label": "Letter", "mirror_margins": true,
        "header": { "end": [ { "type": "date" } ] },
        "first_page": { "header": { "start": [
            { "type": "picture", "asset": "seal", "height_mm": 15 },
            { "type": "text", "text": "{{subject}}" }
        ] } }
    } } });
    let (report, built) = check(&t);
    assert!(report.ok(), "{}", messages(&report));
    assert!(report.warnings.is_empty(), "{}", messages(&report));
    let page = &built.expect("built").theme.master_pages["report-body"];
    let shown = serde_json::to_value(&page.first_page).expect("json");
    let asset = shown["header"]["start"][0]["asset"]
        .as_str()
        .expect("a picture");
    assert!(asset.ends_with(".svg") && asset.len() > 60, "{asset}");

    t["theme"]["master_pages"]["report-body"]["first_page"]["header"]["start"][0]["asset"] =
        json!("stamp");
    let (report, _) = check(&t);
    assert!(
        messages(&report).contains("names the picture \"stamp\""),
        "{}",
        messages(&report)
    );
}
