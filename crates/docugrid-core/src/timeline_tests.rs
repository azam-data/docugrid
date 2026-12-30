//! Undo at command level, without the screen: every change is one step, and
//! undoing one never takes another's work away.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use std::sync::atomic::Ordering;

use serde_json::{Value as Json, json};

use super::super::settings_ops::tests::Bench;
use super::{Copies, SqlNote};

/// All that a file holds, to compare it with itself later. Which document
/// is open is not part of it.
fn file(b: &mut Bench) -> Json {
    b.ok(json!({"cmd":"state"}));
    let overview = b.ok(json!({"cmd":"calc_overview"}));
    let sheets = overview["sheets"].as_array().unwrap().clone();
    let cells: Vec<Json> = sheets
        .iter()
        .map(|s| {
            b.ok(json!({"cmd":"calc_cells","sheet":s["name"],"top":1,"left":1,"rows":12,"cols":6}))
        })
        .collect();
    let doc = &b.s.doc;
    let documents: Vec<Json> = doc
        .package
        .documents()
        .map(|(id, d)| (id.to_string(), json!(d)))
        .collect::<std::collections::BTreeMap<_, _>>()
        .into_values()
        .collect();
    let mut queries = doc.queries.clone();
    queries.change_log.clear();
    json!({
        "documents": documents,
        "groups": doc.package.list().groups,
        "calc": overview,
        "cells": cells,
        "charts": doc.charts,
        "theme": String::from_utf8(doc.theme.to_json().unwrap()).unwrap(),
        "queries": queries,
        "pasted": doc.pasted.iter().map(|(k, v)| json!([k, v.to_string()])).collect::<Vec<_>>(),
    })
}

fn same(now: &Json, then: &Json, when: &str) {
    for (part, value) in then.as_object().unwrap() {
        assert_eq!(&now[part], value, "{part} {when}");
    }
}

fn text(id: &str, words: &str) -> Json {
    json!({"id":id,"content":{"type":"paragraph","inlines":[{"type":"text","text":words}]}})
}

fn insert(b: &mut Bench, block: &Json) -> Json {
    let section = b.s.doc.document().sections[0].id.to_string();
    b.ok(json!({"cmd":"edit","label":"Insert","commands":[
        {"op":"insert_block","section":section,"index":0,"block":block}]}))
}

fn label(b: &mut Bench) -> String {
    let state = b.ok(json!({"cmd":"state"}));
    state["undo_label"].as_str().unwrap_or("").to_owned()
}

fn bars(values: &[f64]) -> Json {
    json!({"kind":"bar","title":"Own","name":"Own","categories":["a","b"],
        "series":[{"name":"Amount","values":values}]})
}

/// Commands of every kind that changes the file, each with the label of its
/// step. All of them are one step, and undoing them one by one goes back
/// through each state of the file, as redoing them goes forward.
#[test]
fn every_change_is_one_step_and_redo_matches() {
    let mut b = Bench::new();
    let (source, view) = (b.source(), b.view());
    let first = b.s.doc.package.open_id().to_string();
    let chart = b.s.doc.charts.charts.keys().next().unwrap().clone();
    let block = json!({"id":"t1","content":{"type":"table","table":"Plan"}});
    let pill = json!({"id":"p2","content":{"type":"paragraph","inlines":[
        {"type":"data_pill","reference":"Sheet1!A4"}]}});
    let put = |b: &mut Bench, block: &Json| {
        let section = b.s.doc.document().sections[0].id.to_string();
        json!({"cmd":"edit","label":"Insert","commands":[
            {"op":"insert_block","section":section,"index":0,"block":block}]})
    };
    let filter = json!([{"op":"filter","condition":{"kind":"compare",
        "left":{"kind":"column","name":"Period"},"op":"eq",
        "right":{"kind":"literal","value":"Q4"}}}]);
    let edits = [
        put(&mut b, &text("p1", "Deposits grew")),
        put(&mut b, &block),
        put(&mut b, &pill),
    ];
    let steps = [
        (edits[0].clone(), "Insert"),
        (
            json!({"cmd":"calc_set_cells","sheet":"Sheet1","top":3,"left":1,
            "rows":[["Item","Plan"],["Loans","5"],["Deposits","7"]]}),
            "Paste in Calc",
        ),
        (
            json!({"cmd":"calc_create_table","sheet":"Sheet1","name":"Plan","header":true,
            "range":{"top":3,"left":1,"bottom":5,"right":2}}),
            "New table Plan",
        ),
        (edits[1].clone(), "Insert"),
        (edits[2].clone(), "Insert"),
        (
            json!({"cmd":"chart_save","spec":bars(&[1.0, 2.0])}),
            "New chart Own",
        ),
        (
            json!({"cmd":"calc_insert_rows","sheet":"Sheet1","at":2,"count":1}),
            "Insert rows",
        ),
        (
            json!({"cmd":"data_paste","name":"Rates","text":"Tenor\tRate\n1M\t7"}),
            "Paste data Rates",
        ),
        (
            json!({"cmd":"data_rename_source","source":"src1","name":"Sales list"}),
            "Rename All",
        ),
        (
            json!({"cmd":"data_set_steps","pipeline":view,"steps":filter}),
            "Change the steps of Now",
        ),
        (
            json!({"cmd":"data_send_to_calc","pipeline":view,"table":"Sales"}),
            "Send Now to Calc",
        ),
        (
            json!({"cmd":"data_add_view","input":source,"name":"Second","steps":[]}),
            "New view Second",
        ),
        (
            json!({"cmd":"set_report_look","look":{"body_size_pt":12}}),
            "Report look",
        ),
        (
            json!({"cmd":"set_document_font","font":"Noto Sans Bengali"}),
            "Document font",
        ),
        (
            json!({"cmd":"calc_rename_table","table":"Plan","name":"Budget"}),
            "Rename table Plan to Budget",
        ),
        (
            json!({"cmd":"chart_rename","id":chart,"name":"Branches"}),
            "Rename chart chart1",
        ),
        (
            json!({"cmd":"set_document_setting","name":"Period","value":{"type":"text","value":"Q4"}}),
            "Set Period",
        ),
        (json!({"cmd":"refresh_all"}), "Refresh linked data"),
        (
            json!({"cmd":"rename_document","id":first,"name":"Main"}),
            "Rename document",
        ),
        (json!({"cmd":"add_group","name":"Memos"}), "Add group Memos"),
        (
            json!({"cmd":"add_document","title":"Memo","group":"Memos"}),
            "Add document Memo",
        ),
        (
            json!({"cmd":"calc_delete_rows","sheet":"Sheet1","at":5,"count":1}),
            "Delete rows",
        ),
        (
            json!({"cmd":"duplicate_document","id":first}),
            "Copy document Main",
        ),
        (json!({"cmd":"delete_group","name":"Memos"}), "Delete Memos"),
        (json!({"cmd":"restore_deleted"}), "Bring back Memos"),
        (json!({"cmd":"delete_document","id":first}), "Delete Main"),
        (
            json!({"cmd":"data_remove_source","source":source}),
            "Remove All",
        ),
    ];
    let mut states = vec![file(&mut b)];
    let mut labels = Vec::new();
    for (request, name) in steps {
        let request = match request["cmd"].as_str() {
            Some("data_rename_source") => {
                let id = b.s.doc.queries.sources[0].id.to_string();
                json!({"cmd":"data_rename_source","source":id,"name":"Sales list"})
            }
            Some("data_remove_source") => {
                let id = b.s.doc.queries.sources[0].id.to_string();
                json!({"cmd":"data_remove_source","source":id})
            }
            _ => request,
        };
        b.ok(request.clone());
        let name = if name == "Remove All" {
            "Remove Sales list"
        } else {
            name
        };
        assert_eq!(label(&mut b), name, "{request}");
        labels.push(name);
        states.push(file(&mut b));
    }
    for round in 0..2 {
        for (n, name) in labels.iter().enumerate().rev() {
            let r = b.ok(json!({"cmd":"undo"}));
            assert_eq!(r["undone"]["label"], *name);
            same(
                &file(&mut b),
                &states[n],
                &format!("before {name}, round {round}"),
            );
        }
        for (n, name) in labels.iter().enumerate() {
            let r = b.ok(json!({"cmd":"redo"}));
            assert_eq!(r["undone"]["label"], *name);
            same(
                &file(&mut b),
                &states[n + 1],
                &format!("after {name}, round {round}"),
            );
        }
        assert_eq!(b.ok(json!({"cmd":"state"}))["can_redo"], false);
    }
}

#[test]
fn undoing_a_table_step_keeps_a_chart_saved_after_it() {
    let mut b = Bench::new();
    let cell = json!({"cmd":"calc_set_cell","sheet":"Sheet1","row":9,"col":1,"input":"9"});
    b.ok(cell);
    let saved = b.ok(json!({"cmd":"chart_save","spec":bars(&[1.0, 2.0])}));
    let id = saved["id"].as_str().unwrap().to_owned();
    let has = |b: &Bench| b.s.doc.charts.charts.contains_key(&id);
    // One undo takes the chart, the next the cell; so does Calc's own.
    for cmd in ["undo", "calc_undo"] {
        b.ok(json!({"cmd":cmd}));
        assert!(!has(&b), "{cmd}");
        assert_eq!(label(&mut b), "Typing in Calc");
        b.ok(json!({"cmd":"redo"}));
        assert!(has(&b), "{cmd}");
    }
    // A chart changed twice: one step each.
    b.ok(json!({"cmd":"chart_save","id":id,"spec":bars(&[3.0, 4.0])}));
    b.ok(json!({"cmd":"undo"}));
    assert_eq!(b.s.doc.charts.charts[&id].series[0].values[0], Some(1.0));
}

#[test]
fn a_step_out_of_order_never_takes_other_work_along() {
    let mut b = Bench::new();
    let view = b.view();
    let table = |b: &mut Bench| {
        let r = b.ok(json!({"cmd":"calc_overview"}));
        r["tables"][0]["name"].as_str().unwrap().to_owned()
    };
    // Calc's step is taken back from under later ones that changed other
    // things: text, data and the look stay.
    b.ok(json!({"cmd":"calc_rename_table","table":"Sales","name":"Income"}));
    insert(&mut b, &text("p1", "Later"));
    b.ok(json!({"cmd":"data_rename_source","source":b.s.doc.queries.sources[0].id.to_string(),"name":"Later"}));
    b.ok(json!({"cmd":"set_report_look","look":{"body_size_pt":12}}));
    b.ok(json!({"cmd":"calc_undo"}));
    assert_eq!(table(&mut b), "Sales");
    let now = file(&mut b);
    assert!(now["documents"].to_string().contains("Later"));
    assert_eq!(b.s.doc.queries.sources[0].display_name, "Later");
    assert!(now["theme"].as_str().unwrap().contains("12"));
    // It can be made again, and the rest is undone in order.
    b.ok(json!({"cmd":"redo"}));
    assert_eq!(table(&mut b), "Income");
    for name in [
        "Report look",
        "Rename All",
        "Insert",
        "Rename table Sales to Income",
    ] {
        let r = b.ok(json!({"cmd":"undo"}));
        assert_eq!(r["undone"]["label"], name);
    }

    // One that changed the text too, which was edited since: refused, with
    // the reason, and nothing changes.
    b.ok(json!({"cmd":"data_send_to_calc","pipeline":view,"table":"Again"}));
    insert(
        &mut b,
        &json!({"id":"t9","content":{"type":"table","table":"Again"}}),
    );
    b.ok(json!({"cmd":"calc_rename_table","table":"Again","name":"More"}));
    insert(&mut b, &text("p2", "After"));
    let before = file(&mut b);
    let r = b.call(json!({"cmd":"calc_undo"}));
    assert!(
        r["message"].as_str().unwrap().contains("undo those edits"),
        "{r}"
    );
    same(&file(&mut b), &before, "after a refusal");
    b.ok(json!({"cmd":"undo"}));
    b.ok(json!({"cmd":"calc_undo"}));
}

#[test]
fn a_new_change_of_any_kind_ends_redo() {
    let changes = [
        json!({"cmd":"calc_set_cell","sheet":"Sheet1","row":9,"col":1,"input":"9"}),
        json!({"cmd":"data_paste","name":"Rates","text":"Tenor\tRate\n1M\t7"}),
        json!({"cmd":"set_report_look","look":{"body_size_pt":12}}),
        json!({"cmd":"set_document_setting","name":"Year","value":{"type":"number","value":2026}}),
    ];
    for undone in &changes {
        for change in &changes {
            let mut b = Bench::new();
            b.ok(undone.clone());
            b.ok(json!({"cmd":"undo"}));
            assert_eq!(b.ok(json!({"cmd":"state"}))["can_redo"], true);
            b.ok(change.clone());
            let now = file(&mut b);
            let r = b.ok(json!({"cmd":"redo"}));
            assert_eq!(r["undone"], Json::Null);
            assert_eq!(r["state"]["can_redo"], false);
            same(&file(&mut b), &now, "after a redo of nothing");
        }
    }
}

#[test]
fn a_change_that_fails_leaves_the_file_and_its_steps() {
    let mut b = Bench::new();
    insert(&mut b, &text("p1", "Kept"));
    let before = file(&mut b);
    for bad in [
        json!({"cmd":"calc_create_table","sheet":"Sheet1","name":"Sales","header":true,
            "range":{"top":3,"left":1,"bottom":5,"right":2}}),
        json!({"cmd":"calc_rename_table","table":"Sales","name":"1 2"}),
        json!({"cmd":"data_set_steps","pipeline":"nope","steps":[]}),
        json!({"cmd":"chart_save","id":"nope","spec":bars(&[1.0, 2.0])}),
        json!({"cmd":"delete_document","id":b.s.doc.package.open_id().to_string()}),
        json!({"cmd":"set_report_look","look":{"body_size_pt":400}}),
    ] {
        let r = b.call(bad.clone());
        assert_eq!(r["kind"], "error", "{bad}");
        same(&file(&mut b), &before, "after a refusal");
        assert_eq!(label(&mut b), "Insert", "{bad}");
    }
    // The data engine stops half way: what was refreshed is one step.
    b.engine.broken.store(true, Ordering::SeqCst);
    let r = b.call(json!({"cmd":"refresh_all"}));
    assert_eq!(r["kind"], "error");
    same(&file(&mut b), &before, "after a refresh that failed");
    b.ok(json!({"cmd":"undo"}));
    assert!(!file(&mut b)["documents"].to_string().contains("Kept"));
}

/// A change to a SQL table, made here as the data engine's answer makes it:
/// its undo is in the change log, and takes no later data step along.
#[test]
fn a_sql_change_is_undone_and_logged() {
    let mut b = Bench::new();
    let source = b.s.doc.queries.sources[0].id.clone();
    let put = |b: &mut Bench, bytes: &[u8]| {
        let bytes = Arc::new(bytes.to_vec());
        let id = source.clone();
        b.s.file_step("Added 1 row to All", Copies::NoCalc, |s| {
            s.doc.snapshots.insert(id, bytes);
            Ok(())
        })
        .unwrap();
        b.s.doc.timeline.note_sql(SqlNote {
            source: source.clone(),
            what: "Added 1 row to All.".into(),
        });
    };
    let bytes = |b: &Bench| b.s.doc.snapshots.get(&source).map(|x| x.to_vec());
    let log = |b: &mut Bench| -> Vec<Json> {
        let r = b.ok(json!({"cmd":"data_sql_log"}));
        let entries = r["entries"].as_array().unwrap().clone();
        entries
            .iter()
            .map(|e| {
                json!([
                    e["statement"],
                    e["table"],
                    e["before"].is_null(),
                    e["after"].is_null()
                ])
            })
            .collect()
    };
    put(&mut b, b"one");
    put(&mut b, b"two");
    let r = b.ok(json!({"cmd":"data_sql_undo"}));
    assert_eq!(r["message"], "Undone: Added 1 row to All.");
    assert_eq!(bytes(&b).unwrap(), b"one");
    b.ok(json!({"cmd":"undo"}));
    assert_eq!(bytes(&b), None);
    b.ok(json!({"cmd":"redo"}));
    assert_eq!(bytes(&b).unwrap(), b"one");
    assert_eq!(
        log(&mut b),
        [
            json!(["REDO", "All", true, false]),
            json!(["UNDO", "All", false, true]),
            json!(["UNDO", "All", false, false]),
        ]
    );
    b.ok(json!({"cmd":"data_rename_source","source":source.to_string(),"name":"Sales"}));
    let r = b.call(json!({"cmd":"data_sql_undo"}));
    assert!(
        r["message"].as_str().unwrap().contains("undo that first"),
        "{r}"
    );
    assert_eq!(b.s.doc.queries.sources[0].display_name, "Sales");
    b.ok(json!({"cmd":"undo"}));
    b.ok(json!({"cmd":"data_sql_undo"}));
    assert_eq!(bytes(&b), None);
}

/// A live value of deleted rows comes back in every document, also in one
/// that was not open (the known limit of session A).
#[test]
fn deleted_rows_come_back_in_every_document() {
    let mut b = Bench::new();
    b.ok(json!({"cmd":"calc_set_cell","sheet":"Sheet1","row":6,"col":1,"input":"6"}));
    let pill = json!({"id":"p2","content":{"type":"paragraph","inlines":[
        {"type":"data_pill","reference":"Sheet1!A6"}]}});
    insert(&mut b, &pill);
    b.ok(json!({"cmd":"add_document","title":"Memo"}));
    insert(&mut b, &pill);
    let before = file(&mut b);
    b.ok(json!({"cmd":"calc_delete_rows","sheet":"Sheet1","at":6,"count":1}));
    let gone = file(&mut b);
    assert_eq!(gone["documents"].to_string().matches("#REF!").count(), 2);
    for _ in 0..2 {
        b.ok(json!({"cmd":"undo"}));
        same(&file(&mut b), &before, "after undo");
        b.ok(json!({"cmd":"redo"}));
        same(&file(&mut b), &gone, "after redo");
    }
}

/// Text typed in a document is undone with that one open; what the file
/// shares is undone from any.
#[test]
fn each_document_keeps_the_steps_of_its_text() {
    let mut b = Bench::new();
    let first = b.s.doc.package.open_id().to_string();
    insert(&mut b, &text("p1", "First"));
    b.ok(json!({"cmd":"add_document","title":"Memo"}));
    let memo = b.s.doc.package.open_id().to_string();
    insert(&mut b, &text("p1", "Second"));
    b.ok(json!({"cmd":"calc_set_cell","sheet":"Sheet1","row":9,"col":1,"input":"9"}));
    b.ok(json!({"cmd":"switch_document","id":first}));
    // The cell; then not the other document, which has text of its own.
    assert_eq!(label(&mut b), "Typing in Calc");
    b.ok(json!({"cmd":"undo"}));
    // Its document isn't taken away with that text: this one's own is next,
    // and then there is a reason.
    let r = b.ok(json!({"cmd":"undo"}));
    assert_eq!(r["undone"]["changed"], json!(["text"]));
    let words = file(&mut b)["documents"].to_string();
    assert!(!words.contains("First") && words.contains("Second"));
    b.ok(json!({"cmd":"undo"})); // the setting that the bench made
    let r = b.call(json!({"cmd":"undo"}));
    let why = r["message"].as_str().unwrap();
    assert!(
        why.contains("The document Memo has been edited since"),
        "{why}"
    );
    b.ok(json!({"cmd":"switch_document","id":memo}));
    for name in ["Insert", "Add document Memo"] {
        assert_eq!(b.ok(json!({"cmd":"undo"}))["undone"]["label"], name);
    }
    assert_eq!(b.s.doc.package.list().entries().count(), 1);
}

/// A step that waits for another document's text doesn't hold up the rest.
#[test]
fn a_step_that_waits_for_another_document_says_so() {
    let mut b = Bench::new();
    let first = b.s.doc.package.open_id().to_string();
    let table = json!({"id":"t1","content":{"type":"table","table":"Sales"}});
    b.ok(json!({"cmd":"add_document","title":"Memo"}));
    let memo = b.s.doc.package.open_id().to_string();
    insert(&mut b, &table);
    b.ok(json!({"cmd":"switch_document","id":first}));
    insert(&mut b, &text("p1", "First"));
    b.ok(json!({"cmd":"switch_document","id":memo}));
    b.ok(json!({"cmd":"calc_rename_table","table":"Sales","name":"Income"}));
    insert(&mut b, &text("p1", "Second"));
    b.ok(json!({"cmd":"switch_document","id":first}));
    let r = b.ok(json!({"cmd":"undo"}));
    assert_eq!(r["undone"]["label"], "Insert");
    b.ok(json!({"cmd":"undo"})); // the setting that the bench made
    let r = b.call(json!({"cmd":"undo"}));
    assert!(r["message"].as_str().unwrap().contains("Memo"), "{r}");
    b.ok(json!({"cmd":"switch_document","id":memo}));
    for name in ["Insert", "Rename table Sales to Income"] {
        assert_eq!(b.ok(json!({"cmd":"undo"}))["undone"]["label"], name);
    }
}

/// A linked file that was allowed is allowed again when its source comes
/// back, and one that wasn't still waits.
#[test]
fn a_source_comes_back_as_trusted_as_it_was() {
    for allowed in [true, false] {
        let mut b = Bench::new();
        b.s.host_mut().0.set_extension("csv");
        b.ok(json!({"cmd":"data_add_file","format":"csv"}));
        let id = b.s.doc.queries.sources.last().unwrap().id.clone();
        if !allowed {
            b.s.doc.trust.revoke(&id);
        }
        b.ok(json!({"cmd":"data_remove_source","source":id.to_string()}));
        b.ok(json!({"cmd":"undo"}));
        assert_eq!(b.s.doc.trust.is_allowed(&id), allowed);
        b.ok(json!({"cmd":"undo"}));
        assert!(b.s.doc.queries.source(&id).is_none());
        b.ok(json!({"cmd":"redo"}));
        assert_eq!(b.s.doc.trust.is_allowed(&id), allowed);
    }
}

#[test]
fn unsaved_work_is_only_dropped_when_told_to() {
    let mut b = Bench::new();
    b.ok(json!({"cmd":"save"}));
    // Nothing is lost: no word is needed.
    b.ok(json!({"cmd":"new_document"}));
    b.ok(json!({"cmd":"open_document"}));
    insert(&mut b, &text("p1", "Not saved"));
    let before = file(&mut b);
    for cmd in ["new_document", "open_document"] {
        let r = b.call(json!({"cmd":cmd}));
        let why = r["message"].as_str().unwrap();
        assert!(why.contains("Save it first") && why.contains("discard_unsaved: true"));
        same(&file(&mut b), &before, "after a refusal");
    }
    b.ok(json!({"cmd":"new_document","discard_unsaved":true}));
    assert!(!file(&mut b)["documents"].to_string().contains("Not saved"));
}

/// Going back to a version is a step too, in a file with one document and
/// in one with several.
#[test]
fn going_back_to_a_version_is_undone() {
    for several in [false, true] {
        let mut b = Bench::new();
        if several {
            b.ok(json!({"cmd":"add_document","title":"Memo"}));
        }
        insert(&mut b, &text("p1", "Old words"));
        let kept = b.ok(json!({"cmd":"keep_version","name":"Sent"}));
        insert(&mut b, &text("p2", "New words"));
        b.ok(json!({"cmd":"set_report_look","look":{"body_size_pt":12}}));
        let before = file(&mut b);
        b.ok(json!({"cmd":"restore_version","id":kept["versions"][0]["id"]}));
        let back = file(&mut b);
        assert!(!back["documents"].to_string().contains("New words"));
        assert_eq!(label(&mut b), "Go back to a version");
        // What is typed after it is undone first.
        insert(&mut b, &text("p3", "Third words"));
        b.ok(json!({"cmd":"undo"}));
        same(&file(&mut b), &back, "after the version");
        b.ok(json!({"cmd":"undo"}));
        same(&file(&mut b), &before, "before the version");
        b.ok(json!({"cmd":"redo"}));
        same(&file(&mut b), &back, "again after the version");
        for _ in 0..3 {
            b.ok(json!({"cmd":"undo"}));
        }
        assert!(!file(&mut b)["documents"].to_string().contains("New words"));
    }
}

/// The steps stay within their limits, and a step whose other half was
/// forgotten is not half undone.
#[test]
fn old_steps_are_forgotten_whole() {
    let mut b = Bench::new();
    insert(
        &mut b,
        &json!({"id":"t1","content":{"type":"table","table":"Sales"}}),
    );
    b.ok(json!({"cmd":"calc_rename_table","table":"Sales","name":"Income"}));
    for n in 0..super::MAX_STEPS {
        b.ok(json!({"cmd":"chart_save","spec":bars(&[1.0, n as f64])}));
    }
    assert_eq!(b.s.doc.timeline.undo.len(), super::MAX_STEPS);
    for _ in 0..super::MAX_STEPS {
        b.ok(json!({"cmd":"undo"}));
    }
    let r = b.ok(json!({"cmd":"undo"}));
    assert_eq!(r["undone"], Json::Null);
    assert_eq!(r["state"]["broken"], json!([]));
    assert!(r["document"].to_string().contains("Income"));
}
