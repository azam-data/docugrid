//! Tracked changes (Phase TC): in the file, and left out of what the text
//! says.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use docugrid_ast::{
    AstError, Block, BlockContent, Change, Document, FindOptions, Finder, Inline, JoinedText,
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
    let mut plain: Block = clean.sections[0].blocks[0].clone();
    plain.accept_changes();
    assert_eq!(plain, clean.sections[0].blocks[0]);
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
