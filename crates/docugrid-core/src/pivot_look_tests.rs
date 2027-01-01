//! A pivot table's look in the report, on a report made from a template, so
//! that no data engine is needed.
#![allow(clippy::unwrap_used)]

use docugrid_typeset::DocumentData as _;
use serde_json::{Value as Json, json};

use super::*;
use crate::session::SessionConfig;
use crate::session::settings_ops::tests::OneFile;
use crate::template;

/// A report with a pivot table of regions and months, laid out as `look`.
fn report(look: &Json) -> Session<OneFile> {
    let mut pivot = json!({ "from": "Deposits", "rows": ["Region", "Month"],
        "values": [{ "column": "Balance", "function": "sum", "format": "#,##0.0" }],
        "totals": "subtotals" });
    let all = pivot.as_object_mut().unwrap();
    all.extend(look.as_object().unwrap().clone());
    let t = json!({
        "format": "docugrid-template", "version": 1, "name": "Pivot",
        "tables": { "Deposits": {
            "columns": [{ "name": "Region" }, { "name": "Month" }, { "name": "Balance" }],
            "rows": [["North", "Feb", 110], ["North", "Jan", 105.25], ["South", "Jan", -0.25]],
            "sample": false
        } },
        "pivots": { "ByRegion": pivot },
        "document": { "sections": [{ "master_page": "report-body", "blocks": [
            { "content": { "type": "table", "table": "ByRegion" } }
        ] }] }
    });
    let (said, built) = template::check(t.to_string().as_bytes(), &mut |_| {
        Err("there is no such file".to_owned())
    });
    let Some(built) = built else {
        panic!("{:?}", said.errors)
    };
    let config = SessionConfig {
        crash_guard: false,
        layout_in_app: Some(crate::layout_in_app()),
        ..SessionConfig::default()
    };
    let mut s = Session::new(OneFile("none".into()), config).unwrap();
    s.start_from_template(built).unwrap();
    s
}

/// The table as the page, the PDF and the Word copy get it.
fn shown(s: &mut Session<OneFile>) -> Vec<String> {
    let data = s.doc.resolved().table("ByRegion").unwrap();
    data.rows.iter().map(|r| r.join("|")).collect()
}

/// The table in Calc.
fn calc(s: &Session<OneFile>) -> Vec<String> {
    let t = s.doc.calc.table("ByRegion").unwrap();
    let text = |r, c| s.doc.calc.formatted(&t.sheet, r, c).unwrap();
    (2..2 + t.rows)
        .map(|r| (1..=3).map(|c| text(r, c)).collect::<Vec<_>>().join("|"))
        .collect()
}

fn call(s: &mut Session<OneFile>, req: &Json) -> Json {
    serde_json::from_str(&s.call(&req.to_string())).unwrap()
}

const CALC: [&str; 6] = [
    "North|Feb|110.0",
    "North|Jan|105.3",
    "North|Total|215.3",
    "South|Jan|-0.3",
    "South|Total|-0.3",
    "Total|Total|215.0",
];

#[test]
fn the_report_has_the_look_and_calc_keeps_every_row() {
    let mut s = report(&json!({}));
    assert_eq!(calc(&s), CALC);
    assert_eq!(shown(&mut s), CALC, "as before, when no look is asked for");

    let change = json!({"cmd": "change_pivot", "pivot": "ByRegion", "form": "compact",
        "blank_lines": true, "closed": ["south"]});
    let (said, _) = s.dry_run(serde_json::from_value(change.clone()).unwrap());
    let said = serde_json::to_value(said).unwrap();
    assert_eq!(
        said["would"],
        json!([
            "In the report, ByRegion: the compact form, a blank line after each group, \
             close group South."
        ]),
        "{said}"
    );
    assert_eq!(shown(&mut s), CALC);

    let r = call(&mut s, &change);
    assert_eq!(
        r["columns"],
        json!(["Region", "Month", "Sum of Balance"]),
        "{r}"
    );
    let compact = [
        "North|",
        "Feb|110.0",
        "Jan|105.3",
        "North Total|215.3",
        "|",
        "South|-0.3",
        "|",
        "Total|215.0",
    ];
    assert_eq!(shown(&mut s), compact);
    assert_eq!(calc(&s), CALC);
    let laid = call(&mut s, &json!({"cmd": "live_layout"}));
    assert_eq!(laid["sizes"].as_array().map(Vec::len), Some(1), "{laid}");

    // One step back, and again.
    call(&mut s, &json!({"cmd": "undo"}));
    assert_eq!(shown(&mut s), CALC);
    call(&mut s, &json!({"cmd": "redo"}));
    assert_eq!(shown(&mut s), compact);

    let open = json!({"cmd": "change_pivot", "pivot": "ByRegion", "closed": [],
        "form": "tabular", "repeat_labels": false, "blank_lines": false});
    call(&mut s, &open);
    assert_eq!(
        shown(&mut s),
        [
            "North|Feb|110.0",
            "|Jan|105.3",
            "|Total|215.3",
            "South|Jan|-0.3",
            "|Total|-0.3",
            "Total||215.0"
        ]
    );
}

#[test]
fn a_cell_on_the_page_finds_its_groups() {
    let mut s = report(&json!({"form": "outline", "repeat_labels": false}));
    assert_eq!(shown(&mut s)[..2], ["North||", "|Feb|110.0"]);
    let data = s.doc.resolved().table("ByRegion").unwrap();
    assert_eq!(
        data.place(2, 2),
        Some((1, 2)),
        "the second row shows the first"
    );
    let id = s.doc.document().sections[0].blocks[0].id.to_string();
    let r = call(
        &mut s,
        &json!({"cmd": "live_cell", "block": id, "row": 5, "col": 2}),
    );
    assert_eq!(r["pivot"]["groups"], json!(["South"]), "{r}");
    assert_eq!(r["pivot"]["outer"], json!(["North", "South"]), "{r}");
    let r = call(
        &mut s,
        &json!({"cmd": "live_cell", "block": id, "row": 6, "col": 2}),
    );
    assert_eq!(r["pivot"]["groups"], json!([]), "the grand total: {r}");
}

#[test]
fn what_has_no_look_is_refused() {
    let mut s = report(&json!({}));
    for (more, why) in [
        (
            json!({"closed": ["East"]}),
            "No group called East. Groups here: North, South.",
        ),
        (
            json!({"form": "compact", "repeat_labels": true}),
            "Forms with repeated labels: outline, tabular.",
        ),
        (json!({"form": "round"}), "compact"),
    ] {
        let mut req = json!({"cmd": "change_pivot", "pivot": "ByRegion"});
        req.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        let r = call(&mut s, &req);
        assert_eq!(r["kind"], "error", "{r}");
        assert!(r["message"].as_str().unwrap().contains(why), "{r}");
        assert_eq!(shown(&mut s), CALC);
    }
    let mut s = report(&json!({"totals": "grand"}));
    let close = json!({"cmd": "change_pivot", "pivot": "ByRegion", "closed": ["North"]});
    let r = call(&mut s, &close);
    let said = r["message"].as_str().unwrap();
    assert!(said.contains("Give totals: subtotals"), "{r}");
}
