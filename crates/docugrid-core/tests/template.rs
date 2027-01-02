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
        text.contains("document.saved_texts[0].blocks[0]: the live value \"T[A]\""),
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
        "shows the chart \"c1\", which isn't in \"charts\"",
        "the live value \"Totals[All]\" doesn't give one value",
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
fn own_styles_come_with_the_template_and_must_be_there() {
    // Phase 12 session 3.
    let mut t = letter();
    t["theme"]["styles"] = json!({
        "key": {"name": "Key", "text": {"bold": true, "font": "Georgia"}},
        "term": {"name": "Term", "kind": "character", "text": {"italic": true}},
    });
    let block = |style: &str, words: &str| {
        json!({"format": {"style": style}, "content": {"type": "paragraph", "inlines": [
            {"type": "text", "text": "Hello", "marks": {"style": words}}]}})
    };
    t["document"]["sections"][0]["blocks"] = json!([block("key", "term")]);
    let (r, built) = check(&t);
    let built = built.unwrap_or_else(|| panic!("{}", messages(&r)));
    assert_eq!(built.theme.styles.len(), 2);
    let warned = r
        .warnings
        .iter()
        .any(|w| w.at == "theme.styles.key.text.font");
    assert!(warned, "Georgia isn't on every PC");

    t["document"]["sections"][0]["blocks"] = json!([block("term", "gone")]);
    let (r, _) = check(&t);
    let all = messages(&r);
    assert!(all.contains("paragraph style \"term\""), "{all}");
    assert!(all.contains("character style \"gone\""), "{all}");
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
    assert!(seen >= 8, "letterhead, letter, memo, reports and flyers");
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
    // Review comments and tracked changes, which a template has no use for,
    // and what DocuGrid writes itself.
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
        // What the steps of a pivot table are written with.
        "as",
        "at",
        "body",
        "sample_data",
        // Only in a document's own `look`, which a template leaves out.
        "letter_spacing",
        "not_from_file",
        "size",
    ];
    let missing: Vec<&String> = words
        .iter()
        .filter(|w| !skip.contains(&w.as_str()))
        .filter(|w| !guide.contains(&format!("`{w}`")) && !guide.contains(&format!("\"{w}\"")))
        .collect();
    assert!(missing.is_empty(), "the guide doesn't mention: {missing:?}");
}

/// A template with every data part: two tables, key figures, a pivot table
/// and charts, all shown.
fn figures() -> Value {
    let text = |t: &str| json!({ "type": "text", "text": t });
    json!({
        "format": "docugrid-template",
        "version": 1,
        "name": "Figures",
        "fields": [
            { "name": "period", "label": "Period", "example": "Q4" },
            { "name": "target", "label": "Target", "example": "1,000" }
        ],
        "tables": {
            "Deposits": {
                "columns": [
                    { "name": "Region" },
                    { "name": "Month" },
                    { "name": "Balance", "format": "#,##0.0", "align": "right" }
                ],
                "rows": [
                    ["North", "Jan", 100.5],
                    ["South", "Jan", 200],
                    ["North", "Feb", 110],
                    ["South", "Feb", null],
                    ["South", "Feb", 50]
                ],
                "looks": [{ "range": "A1:C1", "look": { "bold": true, "fill": "#EEF3F8" } }]
            },
            "Limits": {
                "columns": [{ "name": "What" }, { "name": "Value" }],
                "rows": [["Target for {{period}}", "{{target}}"], ["Reached", "=SUM(Deposits[Balance])/B2"]],
                "sample": false
            }
        },
        "figures": {
            "total": { "formula": "=SUM(Deposits[Balance])", "format": "#,##0.0" }
        },
        "pivots": {
            "ByMonth": { "from": "Deposits", "rows": ["Region"], "columns": ["Month"],
                         "values": [{ "column": "Balance", "function": "sum" }] },
            "ByRegion": { "from": "Deposits", "rows": ["Region"], "totals": "grand",
                          "values": [{ "column": "Balance", "function": "average" }, { "function": "count" }] }
        },
        "charts": {
            "months": { "kind": "bar", "table": "ByMonth", "category": "Region",
                        "title": "Balances, {{period}}",
                        "series": [{ "column": "Jan" }, { "column": "Feb" }] }
        },
        "document": { "sections": [ { "master_page": "report-body", "blocks": [
            { "content": { "type": "paragraph", "inlines": [
                text("Total "), { "type": "data_pill", "reference": "total" },
                { "type": "sparkline", "reference": "Deposits[Balance]" },
                text(", reached "), { "type": "data_pill", "reference": "Limits!B3" } ] } },
            { "content": { "type": "equation", "latex": "x = {{total}}" } },
            { "content": { "type": "table", "table": "deposits" } },
            { "content": { "type": "table", "table": "ByRegion" } },
            { "content": { "type": "chart", "chart": "months" } }
        ] } ] }
    })
}

/// The rows of a Calc table on a sheet of its own, as shown.
fn cells(s: &mut docugrid_core::Session<Picks>, sheet: &str) -> Vec<Vec<String>> {
    let ask =
        json!({ "cmd": "calc_cells", "sheet": sheet, "top": 1, "left": 1, "rows": 9, "cols": 7 });
    let r: Value = serde_json::from_str(&s.call(&ask.to_string())).expect("json");
    let rows = r["cells"].as_array().unwrap_or_else(|| panic!("{r}"));
    let shown = |c: &Value| c["text"].as_str().unwrap_or_default().to_owned();
    let mut rows: Vec<Vec<String>> = rows
        .iter()
        .map(|row| row.as_array().expect("a row").iter().map(shown).collect())
        .collect();
    for row in &mut rows {
        while row.last().is_some_and(String::is_empty) {
            row.pop();
        }
    }
    while rows.last().is_some_and(Vec::is_empty) {
        rows.pop();
    }
    rows
}

fn session(picks: Vec<std::path::PathBuf>) -> docugrid_core::Session<Picks> {
    // A failure then says where.
    let config = docugrid_core::SessionConfig {
        crash_guard: false,
        ..Default::default()
    };
    docugrid_core::Session::new(Picks(picks), config).expect("session")
}

/// A report made from [`figures`], with the target filled in.
fn report_of_figures(target: &str) -> docugrid_core::Session<Picks> {
    let (report, built) = check(&figures());
    assert!(
        report.ok() && report.warnings.is_empty(),
        "{}",
        messages(&report)
    );
    let mut built = built.expect("built");
    let values = BTreeMap::from([("target".to_owned(), target.to_owned())]);
    template::fill(&mut built, &values).expect("filled");
    let mut s = session(Vec::new());
    s.start_from_template(built).expect("a report");
    s
}

fn call(s: &mut docugrid_core::Session<Picks>, ask: &Value) -> Value {
    serde_json::from_str(&s.call(&ask.to_string())).expect("json")
}

#[test]
fn tables_figures_pivots_and_charts_are_made_with_the_report() {
    let mut s = report_of_figures("921");
    assert_eq!(
        cells(&mut s, "Limits"),
        [
            vec!["What", "Value"],
            vec!["Target for [Period]", "921"],
            vec!["Reached", "0.5"]
        ]
    );
    assert_eq!(
        cells(&mut s, "ByMonth"),
        [
            vec!["Region", "Jan", "Feb"],
            vec!["North", "100.5", "110"],
            vec!["South", "200", "50"]
        ]
    );
    let by_region = cells(&mut s, "ByRegion");
    assert_eq!(by_region[0], ["Region", "Average of Balance", "Count"]);
    assert_eq!(by_region[2], ["South", "125", "3"]);
    assert_eq!(by_region[3], ["Total", "115.125", "5"]);
    let charts = call(&mut s, &json!({ "cmd": "chart_list" }));
    assert_eq!(
        charts["charts"][0]["title"], "Balances, [Period]",
        "{charts}"
    );
    assert_eq!(charts["charts"][0]["live"], true);
    // Edit pivot finds its layout, on a view of the table it reads.
    let data = call(&mut s, &json!({ "cmd": "data_state" }));
    let text = data.to_string();
    assert!(
        text.contains("Calc: Deposits") && text.contains("\"pivot\":{"),
        "{text}"
    );
    let state = call(&mut s, &json!({ "cmd": "state" }));
    assert_eq!(state["broken"], json!([]), "{state}");
    assert_eq!(state["trust_pending"], json!([]), "{state}");
}

#[test]
fn sample_figures_are_named_until_they_are_replaced_or_kept() {
    let mut s = report_of_figures("1000");
    let named = |s: &mut docugrid_core::Session<Picks>| {
        call(s, &json!({ "cmd": "state" }))["sample_tables"].clone()
    };
    assert_eq!(named(&mut s), json!(["Deposits"]));
    let r = call(
        &mut s,
        &json!({ "cmd": "calc_set_cell", "sheet": "Deposits", "row": 2, "col": 3, "input": "99" }),
    );
    assert_ne!(r["kind"], "error", "{r}");
    assert_eq!(named(&mut s), json!([]));
    // The pivot tables wait for a refresh.
    let state = call(&mut s, &json!({ "cmd": "state" }));
    assert_eq!(state["sample_pivots"], json!(["ByMonth", "ByRegion"]));
    // The live value follows.
    let doc = call(
        &mut s,
        &json!({ "cmd": "resolve_pills", "references": ["total"] }),
    );
    assert!(doc.to_string().contains("459.0"), "{doc}");
    call(&mut s, &json!({ "cmd": "calc_undo" }));
    assert_eq!(named(&mut s), json!(["Deposits"]));
    call(
        &mut s,
        &json!({ "cmd": "keep_sample_figures", "tables": ["Deposits"] }),
    );
    assert_eq!(named(&mut s), json!([]));
    call(&mut s, &json!({ "cmd": "undo" }));
    assert_eq!(named(&mut s), json!(["Deposits"]));
    call(&mut s, &json!({ "cmd": "redo" }));
    assert_eq!(named(&mut s), json!([]));
}

#[test]
fn a_pivot_table_and_a_figure_read_a_setting_filled_in_by_a_field() {
    let mut t = figures();
    t["fields"].as_array_mut().expect("fields").push(json!(
        { "name": "month", "label": "Month", "example": "Jan" }));
    t["document"]["settings"] =
        json!([{ "name": "Month", "value": { "type": "text", "value": "{{month}}" } }]);
    t["pivots"]["ByRegion"]["filters"] = json!([{ "column": "Month", "setting": "month" }]);
    t["figures"]["total"]["formula"] =
        json!("=SUMIFS(Deposits[Balance], Deposits[Month], Settings[Month])");
    let (report, built) = check(&t);
    assert!(report.ok(), "{}", messages(&report));
    let mut built = built.expect("built");
    let values = [("target", "1000"), ("month", "Feb")];
    let values = values.map(|(k, v)| (k.to_owned(), v.to_owned()));
    template::fill(&mut built, &BTreeMap::from(values)).expect("filled");
    let mut s = session(Vec::new());
    s.start_from_template(built).expect("a report");
    let ask = json!({"cmd":"resolve_pills","references":["total", "Settings[Month]"]});
    assert_eq!(call(&mut s, &ask)["values"], json!(["160.0", "Feb"]));
    let rows = cells(&mut s, "ByRegion");
    assert_eq!(rows[1], ["North", "110", "1"]);

    t["document"]["settings"] = json!([]);
    let (report, _) = check(&t);
    assert!(
        messages(&report).contains("document.settings"),
        "{}",
        messages(&report)
    );
}

#[test]
fn a_pivot_table_has_totals_and_number_formats() {
    let mut t = figures();
    t["tables"]["Deposits"]["rows"] = json!([
        ["North", "Jan", 100],
        ["South", "Jan", 2000],
        ["North", "Feb", 110],
        ["South", "Feb", 50],
        ["South", "Feb", 40]
    ]);
    t["pivots"]["ByMonth"] = json!({ "from": "Deposits", "rows": ["Region"], "columns": ["Month"],
        "values": [{ "column": "Balance", "function": "average", "format": "#,##0.0" }],
        "totals": "grand", "total_column": true });
    t["pivots"]["ByRegion"] = json!({ "from": "Deposits", "rows": ["Region", "Month"],
        "values": [{ "column": "Balance", "function": "sum", "format": "thousands" }],
        "totals": "subtotals", "subtotals_on_top": true });
    let (report, built) = check(&t);
    assert!(report.ok(), "{}", messages(&report));
    let mut s = session(Vec::new());
    s.start_from_template(built.expect("built"))
        .expect("a report");
    assert_eq!(
        cells(&mut s, "ByMonth"),
        [
            vec!["Region", "Jan", "Feb", "Total"],
            vec!["North", "100.0", "110.0", "105.0"],
            vec!["South", "2,000.0", "45.0", "696.7"],
            vec!["Total", "1,050.0", "66.7", "460.0"]
        ]
    );
    assert_eq!(
        cells(&mut s, "ByRegion"),
        [
            vec!["Region", "Month", "Sum of Balance"],
            vec!["North", "Total", "210"],
            vec!["North", "Jan", "100"],
            vec!["North", "Feb", "110"],
            vec!["South", "Total", "2,090"],
            vec!["South", "Jan", "2,000"],
            vec!["South", "Feb", "90"],
            vec!["Total", "Total", "2,300"]
        ]
    );
    // Edit pivot opens it with its totals.
    let data = call(&mut s, &json!({ "cmd": "data_state" })).to_string();
    assert!(data.contains("\"total_names\":[\"Total\"]"), "{data}");
    assert!(data.contains("\"format\":\"thousands\""), "{data}");

    t["pivots"]["ByMonth"]["values"][0]["format"] = json!("pretty");
    let text = messages(&check(&t).0);
    assert!(
        text.contains("pivots.ByMonth: pretty is no number format"),
        "{text}"
    );
}

#[test]
fn a_value_filled_in_is_never_a_formula() {
    let mut s = report_of_figures("=1+1");
    assert_eq!(cells(&mut s, "Limits")[1][1], "=1+1");
}

#[test]
fn mistakes_in_the_data_parts_say_where_they_are() {
    let mut t = figures();
    t["tables"]["Deposits"]["rows"][1] = json!(["South", 200]);
    let (report, built) = check(&t);
    assert!(built.is_none());
    assert!(
        messages(&report).contains("tables.Deposits.rows[1]: has 2 values, but the table has 3"),
        "{}",
        messages(&report)
    );

    let mut t = figures();
    t["tables"]["Deposits"]["looks"][0]["range"] = json!("A1:D1");
    t["tables"]["Deposits"]["columns"][0]["name"] = json!("Area");
    let text = messages(&check(&t).0);
    assert!(
        text.contains("isn't a range inside the table, which is A1:C6"),
        "{text}"
    );

    let mut t = figures();
    t["figures"]["total"]["formula"] = json!("SUM(Deposits[Balance])");
    t["pivots"]["ByRegion"]["values"][0]["column"] = json!("Month");
    t["charts"]["months"]["series"][1]["column"] = json!("Mar");
    t["document"]["sections"][0]["blocks"][3]["content"]["table"] = json!("Loans");
    let text = messages(&check(&t).0);
    for want in [
        "figures.total: \"formula\" must start with =",
        "pivots.ByRegion: can't work out the average of \"Month\"",
        "charts.months: ",
        "shows the table \"Loans\"",
    ] {
        assert!(text.contains(want), "{want}\n{text}");
    }

    let mut t = figures();
    t["document"]["sections"][0]["blocks"][0]["content"]["inlines"][1]["reference"] =
        json!("Deposits[Balance]");
    let text = messages(&check(&t).0);
    assert!(
        text.contains("the live value \"Deposits[Balance]\" doesn't give one value"),
        "{text}"
    );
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

#[test]
fn a_field_of_several_lines_breaks_the_text_and_stays_on_one_line_elsewhere() {
    let mut t = letter();
    t["fields"].as_array_mut().expect("fields").push(json!({
        "name": "address", "label": "Address", "example": "Road 5\nDhaka", "multiline": true
    }));
    t["document"]["title"] = json!("To {{address}}");
    let blocks = t["document"]["sections"][0]["blocks"].as_array_mut();
    blocks
        .expect("blocks")
        .push(json!({ "content": { "type": "paragraph", "inlines": [
        { "type": "text", "text": "At {{address}}.", "marks": { "bold": true } },
        { "type": "footnote", "inlines": [{ "type": "text", "text": "{{address}}" }] }
    ] } }));
    let (report, built) = check(&t);
    assert!(report.ok(), "{}", messages(&report));
    let built = built.expect("built");
    let filled = |address: &str| {
        let mut built = built.clone();
        let values = BTreeMap::from([
            ("recipient".to_owned(), "Ms Rahman".to_owned()),
            ("address".to_owned(), address.to_owned()),
        ]);
        template::fill(&mut built, &values).map(|()| built)
    };
    let made = filled("House 12\r\n\tRoad 5\n\n{{subject}}\n").expect("filled");
    assert_eq!(made.document.title, "To House 12 Road 5 {{subject}}");
    made.document.validate().expect("a valid report");
    let last = made.document.sections[0].blocks.last().expect("block");
    let bold = |text: &str| json!({ "type": "text", "text": text, "marks": { "bold": true } });
    let line = json!({ "type": "line_break" });
    assert_eq!(
        serde_json::to_value(&last.content).expect("json")["inlines"],
        json!([
            bold("At House 12"), line, bold(" Road 5"), line, line, bold("{{subject}}."),
            { "type": "footnote", "inlines": [
                { "type": "text", "text": "House 12" }, line,
                { "type": "text", "text": " Road 5" }, line, line,
                { "type": "text", "text": "{{subject}}" }
            ] }
        ])
    );
    // Longer than a field of one line may be.
    filled(&"y".repeat(template::MAX_VALUE_CHARS + 1)).expect("fits");
    let long = filled(&"y".repeat(template::MAX_LINES_CHARS + 1)).expect_err("too long");
    assert!(long[0].message.contains("longer than 2000"), "{long:?}");
    // A field of one line still refuses a second one.
    let mut one = built.clone();
    let values = BTreeMap::from([("recipient".to_owned(), "Ms\nRahman".to_owned())]);
    let refused = template::fill(&mut one, &values).expect_err("refused");
    assert!(refused[0].message.contains("takes one line"), "{refused:?}");
}

/// A session with the templates of `dir` to pick from.
fn session_with(dir: &std::path::Path) -> docugrid_core::Session<Picks> {
    let config = docugrid_core::SessionConfig {
        crash_guard: false,
        layout_in_app: Some(docugrid_core::layout_in_app()),
        templates: Some(dir.to_owned()),
        ..Default::default()
    };
    docugrid_core::Session::new(Picks(Vec::new()), config).expect("session")
}

#[test]
fn templates_are_listed_with_a_picture_of_each_and_opened_by_id() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates");
    let mut s = session_with(&root);
    let r = call(&mut s, &json!({ "cmd": "templates" }));
    let listed = r["templates"].as_array().expect("templates").clone();
    let names: Vec<_> = listed.iter().map(|t| t["name"].as_str()).collect();
    assert_eq!(
        names,
        [
            "Flyer for a product or service",
            "Flyer for an event",
            "Formal letter",
            "Internal memo",
            "Letterhead",
            "Quarterly report",
            "Report with a bold cover",
            "Report with a picture cover",
        ]
        .map(Some)
    );
    assert_eq!(listed[3]["id"], "internal-memo/internal-memo.json");
    let before = call(&mut s, &json!({ "cmd": "document" }));
    for t in &listed {
        let r = call(&mut s, &json!({ "cmd": "template_preview", "id": t["id"] }));
        assert_eq!(r["kind"], "preview", "{r}");
        let pages = r["pages"].as_array().expect("pages");
        assert_eq!(pages.len(), 1);
        assert!(pages[0].as_str().expect("svg").starts_with("<svg"));
    }
    // The open report is as it was.
    let after = call(&mut s, &json!({ "cmd": "document" }));
    assert_eq!(before, after);

    let r = call(
        &mut s,
        &json!({ "cmd": "template_open", "id": listed[2]["id"] }),
    );
    let fields = r["fields"].as_array().expect("fields");
    let address = fields.iter().find(|f| f["name"] == "recipient_address");
    let address = address.expect("address");
    assert_eq!(address["multiline"], true);
    assert_eq!(address["max_chars"], template::MAX_LINES_CHARS);
    assert_eq!(fields[0]["multiline"], false);
}

#[test]
fn the_list_has_loose_and_broken_templates_but_no_other_files() {
    let dir = tempfile::tempdir().expect("dir");
    let at = |name: &str| dir.path().join(name);
    std::fs::create_dir(at("mine")).expect("folder");
    std::fs::write(at("mine/logo.svg"), LOGO).expect("logo");
    std::fs::write(at("mine/letter.json"), letter().to_string()).expect("letter");
    std::fs::write(at("broken.json"), "{ \"format\": ").expect("broken");
    std::fs::write(at("settings.json"), "{ \"format\": \"other\" }").expect("other");
    std::fs::write(at("GUIDE.md"), "words").expect("guide");
    let mut s = session_with(dir.path());
    let r = call(&mut s, &json!({ "cmd": "templates" }));
    let listed = r["templates"].as_array().expect("templates").iter();
    let ids: Vec<_> = listed.map(|t| t["id"].as_str().expect("id")).collect();
    assert_eq!(ids, ["broken.json", "mine/letter.json"]);
    let r = call(
        &mut s,
        &json!({ "cmd": "template_preview", "id": "broken.json" }),
    );
    assert_eq!(r["kind"], "template_problems", "{r}");
    // Only what is listed can be named.
    for id in ["settings.json", "../secret.json", "mine/../broken.json"] {
        let r = call(&mut s, &json!({ "cmd": "template_open", "id": id }));
        assert_eq!(r["kind"], "error", "{id}: {r}");
    }
    let r = call(&mut session(Vec::new()), &json!({ "cmd": "templates" }));
    assert_eq!(r["templates"], json!([]));
}

/// Templates as documents of one file (Phase MD): the second from the same
/// template shares the first one's data, and what clashes gets a new name.
#[test]
fn a_template_joins_the_open_file() {
    let dir = tempfile::tempdir().expect("folder");
    std::fs::write(dir.path().join("a.json"), figures().to_string()).expect("written");
    // The same names for other things.
    let mut other = figures();
    other["name"] = json!("Other");
    other["tables"]["Deposits"]["columns"][0]["name"] = json!("Branch");
    other["pivots"]["ByMonth"]["rows"] = json!(["Branch"]);
    other["pivots"]["ByRegion"]["rows"] = json!(["Branch"]);
    other["charts"]["months"]["category"] = json!("Branch");
    other["figures"]["total"]["formula"] = json!("=SUM(Deposits[Balance])*2");
    other["theme"] = json!({ "master_pages": { "report-body": {
        "label": "Report Body", "header": { "start": [{ "type": "text", "text": "Other" }] } } } });
    std::fs::write(dir.path().join("b.json"), other.to_string()).expect("written");
    let mut s = session_with(dir.path());
    let add = |s: &mut docugrid_core::Session<Picks>, id: &str, group: &str| {
        let r = call(s, &json!({ "cmd": "template_open", "id": id }));
        assert_eq!(r["kind"], "template_fields", "{r}");
        let make =
            json!({ "cmd": "template_create", "values": { "target": "921" }, "add_to": group });
        let r = call(s, &make);
        assert_eq!(r["kind"], "document", "{r}");
        assert_eq!(r["state"]["broken"], json!([]), "{r}");
        r
    };
    let tables = |s: &mut docugrid_core::Session<Picks>| -> Vec<String> {
        let r = call(s, &json!({ "cmd": "calc_overview" }));
        let tables = r["tables"].as_array().expect("tables").iter();
        let mut names: Vec<String> = tables
            .map(|t| t["name"].as_str().expect("name").to_owned())
            .collect();
        names.sort();
        names
    };
    let r = add(&mut s, "a.json", "Reports");
    assert_eq!(r["state"]["documents"], 2);
    let first = r["state"]["document"].clone();
    let data = ["ByMonth", "ByRegion", "Deposits", "Limits"];
    assert_eq!(tables(&mut s), data);
    let sheets = call(&mut s, &json!({ "cmd": "calc_overview" }))["sheets"].to_string();
    assert!(sheets.contains("Sheet1"), "the file's own sheet: {sheets}");
    let state = call(&mut s, &json!({ "cmd": "state" }));
    assert_eq!(state["sample_tables"], json!(["Deposits"]));

    // Again: only the chart, which is the document's to change, is new.
    let r = add(&mut s, "a.json", "reports");
    assert_eq!(tables(&mut s), data);
    let text = r["document"].to_string();
    assert!(
        text.contains("\"months_2\"") && !text.contains("total_2"),
        "{text}"
    );

    let r = add(&mut s, "b.json", "Memos");
    let all = [
        "ByMonth",
        "ByMonth_2",
        "ByRegion",
        "ByRegion_2",
        "Deposits",
        "Deposits_2",
        "Limits",
    ];
    assert_eq!(tables(&mut s), all);
    let text = r["document"].to_string();
    for name in [
        "Deposits_2[Balance]",
        "ByRegion_2",
        "months_3",
        "total_2",
        "{{total_2}}",
    ] {
        assert!(text.contains(name), "{name}: {text}");
    }
    assert_eq!(cells(&mut s, "ByRegion_2")[1][0], "North");
    // Its page has a design of its own; the one before shows none of it.
    let page = &r["document"]["sections"][0]["master_page"];
    let pages = r["state"]["master_pages"].as_array().expect("pages");
    assert!(
        pages.contains(&json!([page, "Report Body (Other)"])),
        "{pages:?}"
    );
    let back = call(&mut s, &json!({ "cmd": "switch_document", "id": first }));
    assert_eq!(
        back["document"]["sections"][0]["master_page"],
        "report-body"
    );
    assert_eq!(back["state"]["broken"], json!([]), "{back}");

    // A step of Calc's undo, and one that comes to nothing changes nothing.
    call(&mut s, &json!({ "cmd": "calc_undo" }));
    assert_eq!(tables(&mut s), data);
    call(&mut s, &json!({ "cmd": "calc_redo" }));
    assert_eq!(tables(&mut s), all);
    call(&mut s, &json!({ "cmd": "template_open", "id": "b.json" }));
    let r = call(
        &mut s,
        &json!({ "cmd": "template_create", "add_to": "two\nlines" }),
    );
    assert_eq!(r["kind"], "error", "{r}");
    assert_eq!(tables(&mut s), all);
    let r = call(&mut s, &json!({ "cmd": "state" }));
    assert_eq!(r["documents"], 4);
}

/// Saves every export in a folder, as the name in `.1`.
struct Exports(std::path::PathBuf, std::sync::Arc<std::sync::Mutex<String>>);

impl docugrid_core::Host for Exports {
    fn pick_open(&mut self, _: docugrid_core::FileKind) -> Option<std::path::PathBuf> {
        None
    }
    fn pick_save(&mut self, _: docugrid_core::FileKind, _: &str) -> Option<std::path::PathBuf> {
        Some(self.0.join(self.1.lock().expect("name").as_str()))
    }
    fn open_link(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

/// The shipped covers and flyers, with their examples filled in: what stands
/// in a frame has room there, and each exports as PDF and as a Word copy with
/// nothing to say about it. The files go to the folder `DOCUGRID_PDF_OUT`, if
/// it is set: CI has veraPDF check the PDFs.
#[test]
fn the_covers_and_flyers_fit_their_frames_and_export() {
    const MM: f64 = 25.4 / 72.0;
    let scratch = tempfile::tempdir().expect("folder");
    let out = std::env::var("DOCUGRID_PDF_OUT")
        .map_or_else(|_| scratch.path().to_owned(), std::path::PathBuf::from);
    let name = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let config = docugrid_core::SessionConfig {
        crash_guard: false,
        layout_in_app: Some(docugrid_core::layout_in_app()),
        templates: Some(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates")),
        ..Default::default()
    };
    let mut s = docugrid_core::Session::new(Exports(out, name.clone()), config).expect("session");
    let mut ask = |request: &Value| -> Value {
        let r: Value = serde_json::from_str(&s.call(&request.to_string())).expect("json");
        assert_ne!(r["kind"], "error", "{request}: {r}");
        r
    };
    for (id, pages) in [
        ("cover-bold", 3),
        ("cover-picture", 3),
        ("flyer-event", 1),
        ("flyer-service", 1),
    ] {
        let r = ask(&json!({ "cmd": "template_open", "id": format!("{id}/{id}.json") }));
        let values: serde_json::Map<String, Value> = r["fields"]
            .as_array()
            .expect("fields")
            .iter()
            .map(|f| {
                (
                    f["name"].as_str().expect("name").into(),
                    f["example"].clone(),
                )
            })
            .collect();
        let make = json!({ "cmd": "template_create", "values": values, "discard_unsaved": true });
        let r = ask(&make);
        assert_eq!(r["state"]["broken"], json!([]), "{r}");
        let laid = ask(&json!({ "cmd": "live_layout" }));
        assert_eq!(
            laid["sizes"].as_array().map(Vec::len),
            Some(pages),
            "{id}: {laid}"
        );

        let frames = r["document"]["sections"][0]["canvas"]["pages"][0]["frames"].clone();
        let frames = frames.as_array().expect("frames");
        let side = |f: &Value, key: &str| f["rect"][key].as_f64().expect("number") / 10.0;
        for frame in frames.iter().filter(|f| f["content"]["type"] == "blocks") {
            // Of a linked text, what is in its last frame.
            let next = |f: &Value| {
                let after = frames.iter().find(|n| n["content"]["from"] == f["id"]);
                after.cloned()
            };
            let mut last = frame.clone();
            while let Some(f) = next(&last) {
                last = f;
            }
            let (x, y) = (side(&last, "x"), side(&last, "y"));
            let (w, h) = (side(&last, "w"), side(&last, "h"));
            let area = json!({ "page": 0, "left": x / MM, "right": (x + w) / MM, "top": y / MM });
            let blocks = &frame["content"]["blocks"];
            let r = ask(&json!({ "cmd": "live_blocks", "blocks": blocks, "area": area }));
            let shown = r["figures"].as_array().expect("figures");
            assert!(!shown.is_empty(), "{id}: nothing in {}", last["id"]);
            for b in shown {
                let foot = b["bottom"].as_f64().expect("bottom") * MM;
                assert!(
                    foot <= y + h + 0.05,
                    "{id}: {} ends at {foot} mm in {}",
                    b["block"],
                    last["id"]
                );
            }
        }

        *name.lock().expect("name") = format!("template-{id}.pdf");
        let r = ask(&json!({ "cmd": "export_pdf", "preset": "digital" }));
        assert_eq!(r["warnings"], json!([]), "{id}: {r}");
        *name.lock().expect("name") = format!("template-{id}.docx");
        let r = ask(&json!({ "cmd": "export_docx" }));
        // The contents page of a report is Word's to fill in.
        let mut said = r["warnings"].as_array().expect("warnings").iter();
        assert!(
            said.all(|w| w.as_str().is_some_and(|w| w.starts_with("contents lists"))),
            "{id}: {r}"
        );
    }
}

#[test]
fn a_pivot_table_shows_shares_differences_and_ranks() {
    let mut t = figures();
    t["tables"]["Deposits"]["rows"] = json!([
        ["North", "Jan", 100],
        ["South", "Jan", 2000],
        ["North", "Feb", 110],
        ["South", "Feb", 50],
        ["South", "Feb", 40]
    ]);
    let sum = |show: Value| json!({ "column": "Balance", "function": "sum", "show": show });
    let plain = json!({ "column": "Balance", "function": "sum" });
    t["pivots"]["Shares"] = json!({ "from": "Deposits", "rows": ["Region"], "columns": ["Month"],
        "values": [sum(json!({ "kind": "share_of_grand_total" }))],
        "totals": "grand", "total_column": true });
    t["pivots"]["Changes"] = json!({ "from": "Deposits", "rows": ["Region"], "columns": ["Month"],
        "values": [sum(json!({ "kind": "difference_from", "field": "Month", "item": "Jan" }))],
        "totals": "grand", "total_column": true });
    t["pivots"]["Parents"] = json!({ "from": "Deposits", "rows": ["Region", "Month"],
        "values": [plain, sum(json!({ "kind": "share_of_parent_total" }))], "totals": "subtotals" });
    t["pivots"]["Ranks"] = json!({ "from": "Deposits", "rows": ["Region", "Month"],
        "values": [plain, sum(json!({ "kind": "rank" }))], "totals": "subtotals" });
    let (report, built) = check(&t);
    assert!(report.ok(), "{}", messages(&report));
    let mut s = session(Vec::new());
    s.start_from_template(built.expect("built"))
        .expect("a report");
    // Shares are shown as percentages, worked out from the rows.
    assert_eq!(
        cells(&mut s, "Shares"),
        [
            vec!["Region", "Jan", "Feb", "Total"],
            vec!["North", "4.35%", "4.78%", "9.13%"],
            vec!["South", "86.96%", "3.91%", "90.87%"],
            vec!["Total", "91.30%", "8.70%", "100.00%"]
        ]
    );
    // Jan itself, and the Total column, have nothing to compare.
    assert_eq!(
        cells(&mut s, "Changes"),
        [
            vec!["Region", "Jan", "Feb", "Total"],
            vec!["North", "", "10"],
            vec!["South", "", "-1910"],
            vec!["Total", "", "-1900"]
        ]
    );
    assert_eq!(
        cells(&mut s, "Parents"),
        [
            vec![
                "Region",
                "Month",
                "Sum of Balance",
                "Sum of Balance as share of parent total"
            ],
            vec!["North", "Jan", "100", "47.62%"],
            vec!["North", "Feb", "110", "52.38%"],
            vec!["North", "Total", "210", "9.13%"],
            vec!["South", "Jan", "2000", "95.69%"],
            vec!["South", "Feb", "90", "4.31%"],
            vec!["South", "Total", "2090", "90.87%"],
            vec!["Total", "Total", "2300", "100.00%"]
        ]
    );
    // Each among the rows of its group; the grand total has no place.
    assert_eq!(
        cells(&mut s, "Ranks"),
        [
            vec![
                "Region",
                "Month",
                "Sum of Balance",
                "Sum of Balance as rank"
            ],
            vec!["North", "Jan", "100", "2"],
            vec!["North", "Feb", "110", "1"],
            vec!["North", "Total", "210", "2"],
            vec!["South", "Jan", "2000", "1"],
            vec!["South", "Feb", "90", "2"],
            vec!["South", "Total", "2090", "1"],
            vec!["Total", "Total", "2300"]
        ]
    );
    t["pivots"]["Changes"]["values"][0]["show"]["item"] = json!("Mar");
    let text = messages(&check(&t).0);
    assert!(text.contains("isn't a value of \"Month\""), "{text}");
}

#[test]
fn a_pivot_table_has_running_totals_and_the_new_summaries() {
    let mut t = figures();
    t["tables"]["Deposits"]["rows"] = json!([
        ["North", "Jan", 100],
        ["South", "Jan", 2000],
        ["North", "Feb", 110],
        ["South", "Feb", 50],
        ["South", "Mar", 40]
    ]);
    let running = |field: &str| {
        json!({ "column": "Balance", "function": "sum",
            "show": { "kind": "running_total", "field": field } })
    };
    let of = |f: &str| json!({ "column": "Balance", "function": f });
    t["pivots"]["Across"] = json!({ "from": "Deposits", "rows": ["Region"], "columns": ["Month"],
        "values": [running("Month")], "totals": "grand", "total_column": true });
    t["pivots"]["Down"] = json!({ "from": "Deposits", "rows": ["Region", "Month"],
        "values": [running("Month"), running("Region")], "totals": "subtotals" });
    t["pivots"]["Spread"] = json!({ "from": "Deposits", "rows": ["Region"],
        "values": [of("first"), of("last"), of("product"), of("variance"),
            of("standard_deviation"), { "column": "Month", "function": "last" }],
        "totals": "grand" });
    let (report, built) = check(&t);
    assert!(report.ok(), "{}", messages(&report));
    let mut s = session(Vec::new());
    s.start_from_template(built.expect("built"))
        .expect("a report");
    // North has no March: its total so far stays. The Total column has none.
    assert_eq!(
        cells(&mut s, "Across"),
        [
            vec!["Region", "Jan", "Feb", "Mar", "Total"],
            vec!["North", "100", "210", "210"],
            vec!["South", "2000", "2050", "2090"],
            vec!["Total", "2100", "2260", "2300"]
        ]
    );
    // Within each region; and the same month of the regions before.
    let down = cells(&mut s, "Down");
    assert_eq!(
        down[1..],
        [
            vec!["North", "Jan", "100", "100"],
            vec!["North", "Feb", "210", "110"],
            vec!["North", "Total", "", "210"],
            vec!["South", "Jan", "2000", "2100"],
            vec!["South", "Feb", "2050", "160"],
            vec!["South", "Mar", "2090", "40"],
            vec!["South", "Total", "", "2300"],
            vec!["Total", "Total"]
        ]
    );
    let spread = cells(&mut s, "Spread");
    assert_eq!(spread[1][..5], ["North", "100", "110", "11000", "50"]);
    assert_eq!(spread[2][..4], ["South", "2000", "40", "4000000"]);
    assert_eq!(spread[3][1..3], ["100", "40"]);
    assert_eq!(spread[1][6], "Feb");
    assert_eq!(spread[2][6], "Mar");
    t["pivots"]["Down"]["values"][0]["function"] = json!("average");
    let text = messages(&check(&t).0);
    assert!(text.contains("doesn't add up"), "{text}");
}

/// The cells of the pivot table `p` on a table of deposits with dates.
fn arranged(p: Value) -> Result<Vec<Vec<String>>, String> {
    let mut t = figures();
    t["tables"]["Daily"] = json!({
        "columns": [{ "name": "Region" }, { "name": "Branch" }, { "name": "Date" }, { "name": "Taka" }],
        "rows": [
            ["East", "Gulshan", "2026-02-10", 400],
            ["East", "Banani", "2025-12-31", 50],
            ["East", "Uttara", "2026-01-04", 300],
            ["West", "Mirpur", "2026-01-20", 20],
            ["West", "Savar", "2026-02-01", 30],
            ["East", "Gulshan", "2026-01-03", 200]
        ]
    });
    let mut p = p;
    p["from"] = json!("Daily");
    t["pivots"]["P"] = p;
    let (report, built) = check(&t);
    let Some(built) = built.filter(|_| report.ok()) else {
        return Err(messages(&report));
    };
    let mut s = session(Vec::new());
    s.start_from_template(built).expect("a report");
    Ok(cells(&mut s, "P").split_off(1))
}

#[test]
fn a_pivot_table_groups_dates_and_numbers() {
    let sum = json!([{ "column": "Taka", "function": "sum" }]);
    let by = |rows: &str| {
        arranged(json!({ "rows": [rows], "values": sum, "totals": "grand" })).expect("there")
    };
    assert_eq!(
        by("Date by month"),
        [
            ["Dec 2025", "50"],
            ["Jan 2026", "520"],
            ["Feb 2026", "430"],
            ["Total", "1000"]
        ]
    );
    assert_eq!(
        by("Date by quarter")[..2],
        [["2025 Q4", "50"], ["2026 Q1", "950"]]
    );
    assert_eq!(
        by("Date by month name")[..3],
        [["Jan", "520"], ["Feb", "430"], ["Dec", "50"]]
    );
    assert_eq!(
        by("Taka by 100")[..4],
        [
            ["0 to 100", "100"],
            ["200 to 300", "200"],
            ["300 to 400", "300"],
            ["400 to 500", "400"]
        ]
    );
    assert_eq!(
        by("Taka by 50, 300"),
        [
            ["Below 50", "50"],
            ["50 to 300", "250"],
            ["300 and above", "700"],
            ["Total", "1000"]
        ]
    );
    // Across, with a running total along them.
    let running = json!([{ "column": "Taka", "function": "sum",
        "show": { "kind": "running_total", "field": "Date by month" } }]);
    let across = json!({ "rows": ["Region"], "columns": ["Date by month"], "values": running });
    assert_eq!(
        arranged(across).expect("there"),
        [
            vec!["East", "50", "550", "950"],
            vec!["West", "", "20", "50"]
        ]
    );
    for (p, said) in [
        (json!({ "rows": ["Date by decade"] }), "Ways: year, quarter"),
        (
            json!({ "rows": ["date by month"] }),
            "write it as \"Date by month\"",
        ),
        (
            json!({ "rows": ["Branch by month"] }),
            "not all of it is dates",
        ),
    ] {
        let e = arranged(p).expect_err("refused");
        assert!(e.contains(said), "{e}");
    }
}

#[test]
fn a_pivot_table_is_put_in_order_and_keeps_some_labels() {
    let make = |more: Value| {
        let mut p = json!({ "rows": ["Region", "Branch"], "totals": "subtotals",
            "values": [{ "column": "Taka", "function": "sum" },
                { "column": "Taka", "function": "sum", "show": { "kind": "share_of_grand_total" } },
                { "column": "Taka", "function": "sum",
                  "show": { "kind": "running_total", "field": "Branch" } }] });
        for (k, v) in more.as_object().expect("there") {
            p[k] = v.clone();
        }
        arranged(p)
    };
    // The smaller region first, its largest branch first; each subtotal and
    // the grand total stay last, and the running total follows.
    assert_eq!(
        make(json!({ "sort": ["Region by Sum of Taka, smallest first", "Branch by Sum of Taka"] }))
            .expect("there"),
        [
            vec!["West", "Savar", "30", "3.00%", "30"],
            vec!["West", "Mirpur", "20", "2.00%", "50"],
            vec!["West", "Total", "50", "5.00%"],
            vec!["East", "Gulshan", "600", "60.00%", "600"],
            vec!["East", "Uttara", "300", "30.00%", "900"],
            vec!["East", "Banani", "50", "5.00%", "950"],
            vec!["East", "Total", "950", "95.00%"],
            vec!["Total", "Total", "1000", "100.00%"]
        ]
    );
    // Totals and shares still count what is left out.
    assert_eq!(
        make(json!({ "conditions": ["Branch top 1 by Sum of Taka"] })).expect("there"),
        [
            vec!["East", "Gulshan", "600", "60.00%", "650"],
            vec!["East", "Total", "950", "95.00%"],
            vec!["West", "Savar", "30", "3.00%", "50"],
            vec!["West", "Total", "50", "5.00%"],
            vec!["Total", "Total", "1000", "100.00%"]
        ]
    );
    // A region with no branch left goes too, where its subtotal is on top as well.
    assert_eq!(
        make(
            json!({ "subtotals_on_top": true, "conditions": ["Branch where Sum of Taka >= 300"] })
        )
        .expect("there"),
        [
            vec!["East", "Total", "950", "95.00%"],
            vec!["East", "Gulshan", "600", "60.00%", "650"],
            vec!["East", "Uttara", "300", "30.00%", "950"],
            vec!["Total", "Total", "1000", "100.00%"]
        ]
    );
    // A condition on a column leaves its rows out before anything is added up.
    let only =
        make(json!({ "conditions": ["Date by year >= 2026", "Branch does not contain sh"] }));
    let only = only.expect("there");
    assert_eq!(only.last().expect("there")[2], "350");
    assert_eq!(only.len(), 6, "{only:?}");
    for (more, said) in [
        (
            json!({ "sort": ["Branch by Count"] }),
            "No value called Count. Values here: Sum of Taka.",
        ),
        (
            json!({ "conditions": ["Town contains a"] }),
            "Columns here: Region, Branch, Date, Taka",
        ),
    ] {
        let e = make(more).expect_err("refused");
        assert!(e.contains(said), "{e}");
    }
}

/// The rows of a pivot table `p` of a few sales with what they cost.
fn of_sales(p: &Value) -> Result<Vec<Vec<String>>, String> {
    let mut t = figures();
    t["tables"]["Sold"] = json!({
        "columns": [{ "name": "Region" }, { "name": "Month" }, { "name": "Net sales" }, { "name": "Cost" }],
        "rows": [
            ["East", "Jan", 100, 50],
            ["East", "Feb", 300, 90],
            ["West", "Jan", 400, 300],
            ["West", "Feb", 0, null]
        ]
    });
    let mut p = p.clone();
    p["from"] = json!("Sold");
    t["pivots"]["P"] = p;
    let (report, built) = check(&t);
    let Some(built) = built.filter(|_| report.ok()) else {
        return Err(messages(&report));
    };
    let mut s = session(Vec::new());
    s.start_from_template(built).expect("a report");
    Ok(cells(&mut s, "P").split_off(1))
}

#[test]
fn a_pivot_table_has_calculated_fields_worked_out_from_the_sums() {
    let fields = json!(["Margin = Profit / Net sales", "Profit = Net sales - Cost"]);
    let margin = json!({ "column": "Margin", "function": "formula", "format": "0.00" });
    let profit = json!({ "column": "Profit", "function": "formula" });
    let made = of_sales(
        &json!({ "rows": ["Region"], "totals": "grand", "calculated_fields": fields,
        "sort": ["Region by Margin"],
        "values": [profit, margin,
            { "column": "Profit", "function": "formula", "show": { "kind": "share_of_grand_total" } },
            { "column": "Profit", "function": "formula", "show": { "kind": "running_total", "field": "Region" } }] }),
    );
    // The margin of the total is 360 of 800, not a sum or an average.
    assert_eq!(
        made.expect("there"),
        [
            vec!["East", "260", "0.65", "72.22%", "260"],
            vec!["West", "100", "0.25", "27.78%", "360"],
            vec!["Total", "360", "0.45", "100.00%"]
        ]
    );
    // West sold nothing in Feb: no margin there, and no error.
    let across = of_sales(
        &json!({ "rows": ["Region"], "columns": ["Month"], "totals": "grand",
        "total_column": true, "calculated_fields": fields, "values": [margin],
        "conditions": ["Region where Margin > 0.1"] }),
    );
    assert_eq!(
        across.expect("there"),
        [
            vec!["East", "0.50", "0.70", "0.65"],
            vec!["West", "0.25", "", "0.25"],
            vec!["Total", "0.30", "0.70", "0.45"]
        ]
    );
    for (fields, value, said) in [
        (
            json!(["Profit = Net sales - Costs"]),
            &profit,
            "no column called Costs. Columns with numbers: Net sales, Cost.",
        ),
        (
            json!(["Gain = Net sales - Cost"]),
            &profit,
            "those there: Gain",
        ),
        (
            json!(["Margin = Cost / Net sales"]),
            &json!({ "column": "Margin", "function": "formula", "show": { "kind": "running_total", "field": "Region" } }),
            "doesn't add up",
        ),
    ] {
        let e = of_sales(
            &json!({ "rows": ["Region"], "calculated_fields": fields, "values": [value] }),
        )
        .expect_err("refused");
        assert!(e.contains(said), "{e}");
    }
}
