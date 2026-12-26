//! Tracked changes (Phase TC): in the file, and left out of what the text
//! says.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use docugrid_ast::{
    AstError, BlockContent, Change, Document, FindOptions, Finder, Inline, JoinedText, ListItem,
    accept_blocks,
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
