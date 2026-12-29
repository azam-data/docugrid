//! Tracked changes (Phase TC): in the file, and left out of what the text
//! says.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use docugrid_ast::{
    AstError, BlockContent, Change, Document, FindOptions, Finder, History, Inline, JoinedText,
    ListItem, Transaction, accept_blocks,
};
use serde_json::{Value, json};

fn document(inlines: Value) -> Result<Document, AstError> {
    let doc = json!({
        "schema_version": 1, "title": "T",
        "sections": [{ "id": "s", "master_page": "report-body", "blocks": [
            { "id": "p", "content": { "type": "paragraph", "inlines": inlines } }
        ] }]
    });
    Document::from_json(doc.to_string().as_bytes())
}

fn change(author: &str) -> Value {
    json!({ "author": author, "at": "2026-12-26T21:30:00+06:00" })
}

fn deleted(text: &str) -> Value {
    json!({ "type": "text", "text": text, "marks": { "track": { "deleted": change("Rana") } } })
}

fn inserted(text: &str, by: &str) -> Value {
    json!({ "type": "text", "text": text, "marks": { "track": { "inserted": change(by) } } })
}

fn inlines(doc: &Document) -> &[Inline] {
    let BlockContent::Paragraph { inlines, .. } = &doc.sections[0].blocks[0].content else {
        panic!("a paragraph")
    };
    inlines
}

/// The text's pieces, as `+put in+`, `-taken out-` or plain.
fn pieces(inlines: &[Inline]) -> String {
    let piece = |i: &Inline| {
        let text = match i {
            Inline::Text { text, .. } => text.clone(),
            _ => "*".into(),
        };
        let sign = if i.is_deleted() {
            "-"
        } else if i.track().inserted.is_some() {
            "+"
        } else {
            ""
        };
        format!("{sign}{text}{sign}")
    };
    inlines.iter().map(piece).collect::<Vec<_>>().join("|")
}

#[test]
fn every_inline_keeps_its_changes_in_the_file() {
    let track = json!({ "inserted": change("Rana"), "deleted": change("Mina") });
    let doc = document(json!([
        { "type": "text", "text": "a", "marks": { "bold": true, "track": track } },
        { "type": "data_pill", "reference": "S!A1", "track": track },
        { "type": "sparkline", "reference": "S!A1:A4", "track": track },
        { "type": "math", "latex": "x", "track": track },
        { "type": "cross_ref", "target": "p", "track": track },
        { "type": "footnote", "inlines": [{ "type": "text", "text": "n" }], "track": track },
        { "type": "line_break", "track": track },
        { "type": "line_break" },
    ]))
    .unwrap();
    let again = Document::from_json(&doc.to_json().unwrap()).unwrap();
    assert_eq!(doc, again);
    assert!(inlines(&doc)[..7].iter().all(Inline::is_deleted));
    // What is not used is not in the file.
    let last = serde_json::to_value(&inlines(&doc)[7]).unwrap();
    assert_eq!(last, json!({ "type": "line_break" }));
    let file = String::from_utf8(doc.to_json().unwrap()).unwrap();
    assert!(!file.contains("track_changes"));
    let nobody =
        json!({ "type": "line_break", "track": { "deleted": { "author": "", "at": "x" } } });
    assert!(document(json!([nobody])).is_err());
}

#[test]
fn accepting_all_leaves_the_text_as_it_reads() {
    let doc = document(json!([
        { "type": "text", "text": "Net " },
        deleted("loss"),
        inserted("profit", "Rana"),
        { "type": "data_pill", "reference": "S!A1", "track": { "deleted": change("Rana") } },
        { "type": "text", "text": " rose" },
        { "type": "footnote", "inlines": [deleted("old"), { "type": "text", "text": "note" }] },
    ]))
    .unwrap();
    assert!(doc.has_changes());
    let clean = doc.accepted();
    assert!(!clean.has_changes());
    assert_eq!(pieces(inlines(&clean)), "Net profit rose|*");
    let Inline::Footnote { inlines: note, .. } = &inlines(&clean)[1] else {
        panic!("the note")
    };
    assert_eq!(note, &[Inline::text("note")]);
    let mut plain = clean.sections[0].blocks.clone();
    accept_blocks(&mut plain);
    assert_eq!(plain, clean.sections[0].blocks);
}

#[test]
fn text_reads_over_what_is_deleted() {
    let doc = document(json!([
        { "type": "text", "text": "rec" },
        deleted("ie"),
        inserted("ei", "Rana"),
        { "type": "text", "text": "ve " },
        deleted("😀"),
        { "type": "text", "text": "it" },
    ]))
    .unwrap();
    let joined = JoinedText::new(inlines(&doc), |_| ' ');
    assert_eq!(joined.text, "receive it");
    // "it" starts after the deleted letter before it; "receive " ends
    // before that.
    assert_eq!(
        (joined.left_out_before(8), joined.left_out_until(8)),
        (4, 2)
    );

    let finder = Finder::new("receive", FindOptions::default()).unwrap();
    let mut found = Vec::new();
    doc.find(&finder, |m, _, _| found.push((m.start, m.end)));
    assert_eq!(found, [(0, 9)]);
    let gone = Finder::new("ie", FindOptions::default()).unwrap();
    doc.find(&gone, |_, _, _| panic!("found what is deleted"));
}

#[test]
fn replacing_is_tracked() {
    let mut doc = document(json!([
        { "type": "text", "text": "Net " },
        { "type": "text", "text": "lo", "marks": { "bold": true } },
        deleted("x"),
        { "type": "text", "text": "ss, " },
        inserted("loss", "Rana"),
        inserted(" loss", "Mina"),
    ]))
    .unwrap();
    let finder = Finder::new("loss", FindOptions::default()).unwrap();
    let rana = Change {
        author: "Rana".into(),
        at: "2026-12-26T22:00:00+06:00".into(),
    };
    let (commands, count) = doc.replace(&finder, "gain", None, Some(&rana)).unwrap();
    assert_eq!(count, 3);
    for c in commands {
        c.apply(&mut doc).unwrap();
    }
    // Rana's own new word just goes; Mina's stays, deleted by Rana.
    assert_eq!(
        pieces(inlines(&doc)),
        "Net |-lo-|-x-|-ss-|+gain+|, |+gain+|+ +|-loss-|+gain+"
    );
    let Inline::Text { marks, .. } = &inlines(&doc)[4] else {
        panic!("the new word")
    };
    assert!(marks.bold, "it looks as the first letter replaced did");
    // Without tracking, what is deleted stays as it is.
    let finder = Finder::new("gain", FindOptions::default()).unwrap();
    let (commands, _) = doc.replace(&finder, "", None, None).unwrap();
    for c in commands {
        c.apply(&mut doc).unwrap();
    }
    assert_eq!(pieces(inlines(&doc)), "Net |-lo-|-x-|-ss-|, |+ +|-loss-");
}

/// A report of `blocks`, and its id and texts for each block when all is
/// accepted.
fn accepted(blocks: Value) -> Vec<String> {
    let doc = json!({
        "schema_version": 1, "title": "T",
        "sections": [{ "id": "s", "master_page": "report-body", "blocks": blocks }],
        "comments": [
            { "id": "c", "block": "b", "author": "Mina", "text": "?", "created": "2026-12-26" },
            { "id": "d", "block": "b", "author": "Mina", "text": "?", "created": "2026-12-26" },
        ],
    });
    let doc = Document::from_json(doc.to_string().as_bytes()).unwrap();
    assert_eq!(
        doc,
        Document::from_json(&doc.to_json().unwrap()).unwrap(),
        "it is the same from the file"
    );
    assert!(doc.has_changes());
    let clean = doc.accepted();
    assert!(!clean.has_changes());
    clean.validate().unwrap();
    let mut out: Vec<String> = clean.sections[0]
        .blocks
        .iter()
        .map(|b| match &b.content {
            BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } => {
                format!("{}: {}", b.id.as_str(), pieces(inlines))
            }
            BlockContent::List { items, .. } => {
                format!("{}: {}", b.id.as_str(), list(items))
            }
            _ => format!("{}: whole", b.id.as_str()),
        })
        .collect();
    out.extend(
        clean
            .comments
            .iter()
            .map(|c| format!("{} on {}", c.id.as_str(), c.block.as_str())),
    );
    out
}

fn list(items: &[ListItem]) -> String {
    let item = |i: &ListItem| match i.children.as_slice() {
        [] => pieces(&i.inlines),
        children => format!("{}({})", pieces(&i.inlines), list(children)),
    };
    items.iter().map(item).collect::<Vec<_>>().join(" ")
}

fn paragraph(id: &str, inlines: Value, track: Value) -> Value {
    json!({ "id": id, "track": track, "content": { "type": "paragraph", "inlines": inlines } })
}

fn text(text: &str) -> Value {
    json!({ "type": "text", "text": text })
}

#[test]
fn a_paragraph_whose_end_is_taken_out_goes_on_into_the_next() {
    let gone = json!({ "deleted": change("Rana") });
    let commented = json!({ "type": "text", "text": "two", "marks": { "comments": ["c"] } });
    let blocks = json!([
        paragraph("a", json!([text("one ")]), gone.clone()),
        { "id": "t", "track": gone, "content": { "type": "table", "table": "Capital" } },
        paragraph("b", json!([commented]), json!({ "inserted": change("Rana") })),
        paragraph("e", json!([deleted("all")]), gone.clone()),
        paragraph("f", json!([text("last")]), gone.clone()),
        { "id": "u", "track": { "inserted": change("Rana") }, "content": { "type": "page_break" } },
        paragraph("g", json!([]), gone),
    ]);
    // "last" can't go on into a page break; the comment follows its words,
    // the one on the whole block goes with it.
    assert_eq!(
        accepted(blocks),
        ["a: one |two", "f: last", "u: whole", "c on a"]
    );
}

#[test]
fn items_are_joined_and_taken_out() {
    let gone = json!({ "deleted": change("Rana") });
    let item = |t: Value, track: &Value, children: Value| json!({ "inlines": [t], "track": track, "children": children });
    let none = json!({});
    let blocks = json!([{ "id": "b", "content": { "type": "list", "ordered": false, "items": [
        item(text("one "), &gone, json!([item(text("under"), &none, json!([]))])),
        item(deleted("two"), &gone, json!([
            item(text("three"), &none, json!([])),
            item(text("four "), &gone, json!([])),
        ])),
    ] } }, paragraph("p", json!([text("after")]), none.clone())]);
    assert_eq!(
        accepted(blocks),
        ["b: one under(three four after)", "c on b", "d on b"]
    );
}

#[test]
fn a_changed_look_is_kept_and_checked() {
    let words = |was: Value| {
        json!([{ "type": "text", "text": "a", "marks": { "bold": true,
            "formatted": { "author": "Rana", "at": "x", "was": was } } }])
    };
    let doc = document(words(json!({ "italic": true }))).unwrap();
    assert!(doc.has_changes());
    let file = serde_json::to_value(&inlines(&doc.accepted())[0]).unwrap();
    assert_eq!(
        file,
        json!({ "type": "text", "text": "a", "marks": { "bold": true } })
    );
    for wrong in [
        json!({ "comments": ["c"] }),
        json!({ "size_half_pt": 1 }),
        json!({ "formatted": { "author": "Rana", "at": "x" } }),
    ] {
        assert!(document(words(wrong)).is_err());
    }

    let looks = |was: Value| {
        json!([{ "id": "b", "track": { "formatted": { "author": "Rana", "at": "x", "was": was } },
            "content": { "type": "heading", "level": 1, "inlines": [text("H")] } }])
    };
    let was = json!({ "as": { "type": "paragraph", "align": "center" }, "format": { "space_after_pt": 6 } });
    assert_eq!(accepted(looks(was)), ["b: H", "c on b", "d on b"]);
    for wrong in [
        json!({ "as": { "type": "heading", "level": 9 } }),
        json!({ "as": { "type": "list", "ordered": true } }),
        json!({ "as": { "type": "paragraph" }, "format": { "space_after_pt": 999 } }),
    ] {
        let doc = json!({ "schema_version": 1, "title": "T",
            "sections": [{ "id": "s", "master_page": "report-body", "blocks": looks(wrong) }] });
        assert!(Document::from_json(doc.to_string().as_bytes()).is_err());
    }
}

#[test]
fn authors_come_in_the_order_they_joined_in() {
    let mut late = inserted("a", "Asha");
    late["marks"]["track"]["inserted"]["at"] = json!("2026-12-27T08:00:00+06:00");
    let mut look = json!({ "type": "text", "text": "c", "marks": { "formatted": change("Zia") } });
    look["marks"]["formatted"]["at"] = json!("2026-12-28T08:00:00+06:00");
    look["marks"]["bold"] = json!(true);
    let doc = document(json!([late, deleted("b"), look, inserted("d", "Asha")])).unwrap();
    // Asha's "d" is as old as Rana's change: then by name.
    assert_eq!(doc.change_authors(), ["Asha", "Rana", "Zia"]);
    assert!(document(json!([])).unwrap().change_authors().is_empty());
}

#[test]
fn a_paragraph_is_gone_with_all_of_its_text_and_its_end() {
    let mut doc = document(json!([deleted("b")])).unwrap();
    let block = &mut doc.sections[0].blocks[0];
    assert!(!block.is_gone(), "its end stays");
    block.track.deleted = Some(Change {
        author: "Rana".into(),
        at: "2026-12-26T21:30:00+06:00".into(),
    });
    assert!(block.is_gone());
    let BlockContent::Paragraph { inlines, .. } = &mut block.content else {
        panic!("a paragraph")
    };
    inlines.push(Inline::text("kept"));
    assert!(!block.is_gone());
}

/// A report of `blocks` as [`accepted`] has it, with some of its changes
/// settled through the history: its blocks, and that undo brings it back.
fn settled(blocks: &Value, accept: bool, ids: Option<&[&str]>) -> (Document, usize) {
    let doc = json!({
        "schema_version": 1, "title": "T",
        "sections": [{ "id": "s", "master_page": "report-body", "blocks": blocks }],
        "comments": [{ "id": "c", "block": "b", "author": "Mina", "text": "?", "created": "2026-12-26" }],
    });
    let before = Document::from_json(doc.to_string().as_bytes()).unwrap();
    let mut doc = before.clone();
    let ids: Option<Vec<String>> = ids.map(|ids| ids.iter().map(ToString::to_string).collect());
    let (commands, count) = doc.settle_changes(accept, ids.as_deref());
    let mut history = History::default();
    let label = "Accept".into();
    history
        .apply(
            &mut doc,
            Transaction {
                label,
                commands,
                coalesce: None,
            },
        )
        .unwrap();
    doc.validate().unwrap();
    let after = doc.clone();
    history.undo(&mut doc).unwrap();
    assert_eq!(doc, before);
    (after, count)
}

fn said(doc: &Document) -> Vec<String> {
    let blocks = &doc.sections[0].blocks;
    let texts = blocks.iter().map(|b| match &b.content {
        BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } => {
            format!("{}: {}", b.id.as_str(), pieces(inlines))
        }
        BlockContent::List { items, .. } => format!("{}: {}", b.id.as_str(), list(items)),
        _ => b.id.as_str().to_owned(),
    });
    texts.collect()
}

/// Id, author and text of each change.
fn listed(doc: &Document) -> Vec<String> {
    let changes = doc.review_changes().into_iter();
    changes
        .map(|c| format!("{} {} {}{}", c.id, c.author, c.text, c.looks.join(", ")))
        .collect()
}

#[test]
fn changes_are_accepted_and_rejected_one_by_one() {
    let by = |who: &str, kind: &str| json!({ kind: change(who) });
    let new = |t: &str, who: &str| json!({ "type": "text", "text": t, "marks": { "track": by(who, "inserted") } });
    let both = json!({ "type": "text", "text": "not ", "marks": { "track":
        { "inserted": change("Rana"), "deleted": change("Mina") }, "comments": ["c"] } });
    // Rana split "one two", put "very not new" in; Mina took "not" out, and
    // the paragraph after it with a table.
    let blocks = json!([
        paragraph("a", json!([text("one ")]), by("Rana", "inserted")),
        paragraph("b", json!([new("very ", "Rana"), both, new("new ", "Rana"), text("two")]), json!({})),
        paragraph("d", json!([deleted("all")]), by("Rana", "deleted")),
        { "id": "t", "track": by("Rana", "deleted"), "content": { "type": "table", "table": "Capital" } },
        paragraph("e", json!([text("end")]), json!({})),
    ]);
    let (doc, count) = settled(&blocks, true, Some(&["no such one"]));
    assert_eq!(count, 0);
    assert_eq!(
        listed(&doc),
        [
            "in:a:body:4 Rana ¶very not new ",
            "out:b:body:5 Mina not ",
            "out:d:body:0 Rana all¶[table]",
        ]
    );
    let after = |accept, id: &str| {
        let (doc, count) = settled(&blocks, accept, Some(&[id]));
        assert_eq!(count, 1);
        assert_eq!(
            doc.review_changes().iter().filter(|c| c.id == id).count(),
            0
        );
        (said(&doc), doc)
    };
    let (texts, doc) = after(false, "in:a:body:4");
    assert_eq!(texts, ["a: one two", "d: -all-", "t", "e: end"]);
    assert!(doc.comments.is_empty());
    let (texts, doc) = after(true, "in:a:body:4");
    assert_eq!(texts[..2], ["a: one ", "b: very |-not -|new two"]);
    assert_eq!(doc.comments.len(), 1);
    assert_eq!(after(true, "out:b:body:5").0[1], "b: +very new +|two");
    assert_eq!(after(false, "out:b:body:5").0[1].matches('+').count(), 6);
    assert_eq!(after(true, "out:d:body:0").0.len(), 3);
    let (texts, doc) = after(false, "out:d:body:0");
    assert_eq!(texts[2..], ["d: all", "t", "e: end"]);
    assert!(doc.sections[0].blocks[3].track.is_none());

    let (doc, count) = settled(&blocks, false, None);
    assert_eq!(
        (said(&doc), count),
        (
            vec![
                "a: one two".into(),
                "d: all".into(),
                "t".into(),
                "e: end".into()
            ],
            3
        )
    );
    let (doc, _) = settled(&blocks, true, None);
    let mut accepted = doc.clone();
    accept_blocks(&mut accepted.sections[0].blocks);
    assert_eq!(accepted, doc);
}

#[test]
fn a_rejected_look_is_as_it_was() {
    let look = |was: Value| json!({ "formatted": { "author": "Rana", "at": "x", "was": was } });
    let bold = json!({ "bold": true, "comments": ["c"], "formatted": { "author": "Rana", "at": "x", "was": { "italic": true } } });
    let words = json!([text("a "), { "type": "text", "text": "b", "marks": bold }]);
    let blocks = json!([
        { "id": "b", "track": look(json!({ "as": { "type": "paragraph", "align": "center" }, "format": { "space_after_pt": 6 } })),
          "content": { "type": "heading", "level": 2, "inlines": words } },
        paragraph("d", json!([{ "type": "text", "text": "c", "marks": bold }]), look(json!({ "as": { "type": "paragraph", "align": "end" } }))),
        { "id": "l", "track": look(json!({ "as": { "type": "list", "ordered": true } })),
          "content": { "type": "list", "ordered": false, "items": [{ "inlines": [text("i")] }] } },
    ]);
    let (doc, _) = settled(&blocks, true, Some(&[]));
    assert_eq!(
        listed(&doc),
        [
            "look:b:body:2 Rana bcbold, not italic",
            "block:b:body:0 Rana a bheading 2, aligned to its start, space above or below",
            "block:d:body:0 Rana caligned to its start",
            "block:l:0:0 Rana ibullets",
        ]
    );
    let (doc, count) = settled(&blocks, false, None);
    assert_eq!(count, 4);
    let file = serde_json::to_value(&doc.sections[0].blocks).unwrap();
    assert_eq!(
        file[0],
        json!({ "id": "b", "format": { "space_after_pt": 6 }, "content": { "type": "paragraph", "align": "center",
            "style": "normal", "inlines": [text("a "), { "type": "text", "text": "b", "marks": { "italic": true, "comments": ["c"] } }] } })
    );
    assert_eq!(file[1]["content"]["align"], "end");
    assert_eq!(file[2]["content"]["ordered"], true);
    let (doc, _) = settled(&blocks, true, None);
    assert!(!doc.has_changes());
    assert!(matches!(
        &doc.sections[0].blocks[0].content,
        BlockContent::Heading { level: 2, .. }
    ));
}

#[test]
fn list_items_are_put_back() {
    let new = json!({ "inserted": change("Rana") });
    let gone = json!({ "deleted": change("Rana") });
    let item = |t: Value, track: &Value, children: Value| json!({ "inlines": [t], "track": track, "children": children });
    let none = json!({});
    let blocks = json!([{ "id": "b", "content": { "type": "list", "ordered": false, "items": [
        item(text("one"), &new, json!([])),
        item(deleted("two"), &gone, json!([item(text("three"), &none, json!([]))])),
        item(text("four"), &none, json!([])),
    ] } }]);
    let (doc, count) = settled(&blocks, false, None);
    assert_eq!(
        (said(&doc), count),
        (vec!["b: onetwo(three) four".into()], 2)
    );
    // The end that is left keeps its change.
    let (doc, _) = settled(&blocks, false, Some(&["in:b:0:3"]));
    assert_eq!(said(&doc), ["b: one|-two-(three) four"]);
    assert_eq!(listed(&doc), ["out:b:0:3 Rana two¶"]);
}

/// A deleted block of a free-layout page leaves its frame when the change is
/// accepted, and an emptied frame goes (Phase 14).
#[test]
fn settled_blocks_leave_their_frames() {
    let gone = json!({"deleted": {"author": "Rana", "at": "2026-12-29T10:00:00+06:00"}});
    let para = |id: &str, track: Option<&Value>| {
        let mut b = json!({"id": id, "content": {"type": "paragraph", "inlines": [{"type": "text", "text": id}]}});
        if let Some(t) = track {
            b["track"] = t.clone();
            b["content"]["inlines"][0]["marks"] = json!({"track": t});
        }
        b
    };
    let frame = |id: &str, blocks: Value| json!({"id": id, "rect": {"x": 0, "y": 0, "w": 500, "h": 500}, "content": {"type": "blocks", "blocks": blocks}});
    let v = json!({"schema_version": 1, "title": "T", "sections": [
        {"id": "c", "master_page": "report-body",
         "canvas": {"pages": [{"frames": [frame("f", json!(["a"])), frame("g", json!(["b", "c"]))]}]},
         "blocks": [para("a", Some(&gone)), para("b", None), para("c", Some(&gone))]}
    ]});
    let doc = Document::from_json(&serde_json::to_vec(&v).unwrap()).unwrap();
    let frames = |d: &Document| -> Vec<String> {
        let canvas = d.sections[0].canvas.as_ref().unwrap();
        canvas
            .frames()
            .map(|(_, f)| format!("{}:{}", f.id, f.blocks().len()))
            .collect()
    };
    assert_eq!(frames(&doc.accepted()), ["g:1"]);
    let (commands, count) = doc.settle_changes(true, None);
    assert!(count > 0);
    let mut done = doc.clone();
    let tx = Transaction {
        label: "Accept".into(),
        commands,
        coalesce: None,
    };
    History::default().apply(&mut done, tx).expect("accepted");
    assert_eq!(frames(&done), ["g:1"]);
}
