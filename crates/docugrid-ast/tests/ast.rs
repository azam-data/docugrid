#![allow(clippy::unwrap_used)]

use docugrid_ast::{
    Align, AstError, Block, BlockContent, BlockId, Color, Command, Comment, CommentId, Direction,
    Document, History, Inline, Lang, Link, ListItem, Marks, ParagraphBorder, ParagraphFormat,
    SavedText, Section, SectionId, TabStop, Track, Transaction,
};
use proptest::prelude::*;
use serde_json::{Value, json};

fn para(id: &str, text: &str) -> Block {
    Block {
        id: BlockId::new(id).unwrap(),
        dir: Direction::Auto,
        lang: None,
        span: None,
        sidebar: None,
        format: Default::default(),
        track: Default::default(),
        content: BlockContent::Paragraph {
            style: Default::default(),
            align: Default::default(),
            inlines: vec![Inline::text(text)],
        },
    }
}

fn sample() -> Document {
    let mut doc = Document::new("Quarterly ALM Report").unwrap();
    let s = &mut doc.sections[0];
    s.blocks.push(Block {
        id: BlockId::new("h1").unwrap(),
        dir: Direction::Auto,
        lang: Some(Lang::En),
        span: None,
        sidebar: None,
        format: Default::default(),
        track: Default::default(),
        content: BlockContent::Heading {
            align: Align::Start,
            level: 1,
            inlines: vec![Inline::text("Liquidity")],
        },
    });
    s.blocks.push(Block {
        id: BlockId::new("p-bn").unwrap(),
        dir: Direction::Ltr,
        lang: Some(Lang::Bn),
        span: None,
        sidebar: None,
        format: Default::default(),
        track: Default::default(),
        content: BlockContent::Paragraph {
            style: Default::default(),
            align: Default::default(),
            inlines: vec![
                Inline::Text {
                    text: "তারল্য অনুপাত ".into(),
                    marks: Marks {
                        bold: true,
                        color: Some(Color::new("#1F4E79").unwrap()),
                        font: Some("Noto Sans Bengali".into()),
                        size_half_pt: Some(22),
                        ..Marks::default()
                    },
                },
                Inline::DataPill {
                    track: Track::NONE,
                    reference: "Liquidity[LCR]".into(),
                },
                Inline::CrossRef {
                    track: Track::NONE,
                    target: BlockId::new("h1").unwrap(),
                },
                Inline::Footnote {
                    track: Track::NONE,
                    inlines: vec![Inline::text("Source: ALCO pack")],
                    endnote: false,
                },
            ],
        },
    });
    s.blocks.push(Block {
        id: BlockId::new("p-ar").unwrap(),
        dir: Direction::Rtl,
        lang: Some(Lang::Ar),
        span: None,
        sidebar: None,
        format: Default::default(),
        track: Default::default(),
        content: BlockContent::Paragraph {
            style: Default::default(),
            align: Default::default(),
            inlines: vec![Inline::Text {
                text: "نسبة السيولة".into(),
                marks: Marks {
                    link: Some(Link::new("https://www.bb.org.bd/").unwrap()),
                    ..Marks::default()
                },
            }],
        },
    });
    s.blocks.push(Block {
        id: BlockId::new("list").unwrap(),
        dir: Direction::Auto,
        lang: None,
        span: None,
        sidebar: None,
        format: Default::default(),
        track: Default::default(),
        content: BlockContent::List {
            ordered: true,
            look: docugrid_ast::ListLook::default(),
            items: vec![ListItem {
                inlines: vec![Inline::text("one")],
                children: vec![ListItem {
                    inlines: vec![Inline::Math {
                        track: Track::NONE,
                        latex: r"\frac{a}{b}".into(),
                    }],
                    children: vec![],
                    track: Track::NONE,
                }],
                track: Track::NONE,
            }],
        },
    });
    s.blocks.push(Block {
        id: BlockId::new("eq").unwrap(),
        dir: Direction::Auto,
        lang: None,
        span: None,
        sidebar: None,
        format: Default::default(),
        track: Default::default(),
        content: BlockContent::Equation {
            latex: r"\text{CAR} = \frac{T1 + T2}{RWA}".into(),
        },
    });
    s.blocks.push(Block {
        id: BlockId::new("pb").unwrap(),
        dir: Direction::Auto,
        lang: None,
        span: None,
        sidebar: None,
        format: Default::default(),
        track: Default::default(),
        content: BlockContent::PageBreak,
    });
    doc.comments.push(Comment {
        id: CommentId::new("c1").unwrap(),
        block: BlockId::new("p-bn").unwrap(),
        author: "Human".into(),
        text: "Check LCR figure".into(),
        created: "2026-12-12T10:00:00+06:00".into(),
        resolved: false,
        replies: vec![],
    });
    doc
}

fn reparse(value: serde_json::Value) -> Result<Document, AstError> {
    Document::from_json(&serde_json::to_vec(&value).unwrap())
}

#[test]
fn json_round_trip_is_lossless_and_deterministic() {
    let doc = sample();
    doc.validate().unwrap();
    let a = doc.to_json().unwrap();
    let back = Document::from_json(&a).unwrap();
    assert_eq!(back, doc);
    assert_eq!(back.to_json().unwrap(), a);
    // Bangla / Arabic text survives byte-for-byte.
    let text = String::from_utf8(a).unwrap();
    assert!(text.contains("তারল্য অনুপাত") && text.contains("نسبة السيولة"));
}

fn sample_json() -> serde_json::Value {
    serde_json::from_slice(&sample().to_json().unwrap()).unwrap()
}

#[test]
fn unknown_fields_are_rejected_everywhere() {
    let mut v = sample_json();
    v["macro"] = json!("x");
    assert!(matches!(reparse(v), Err(AstError::Schema(_))));
    let mut v = sample_json();
    v["sections"][0]["blocks"][1]["content"]["onclick"] = json!("x");
    assert!(matches!(reparse(v), Err(AstError::Schema(_))));
    let mut v = sample_json();
    v["sections"][0]["blocks"][1]["content"]["inlines"][0]["marks"]["css"] = json!("x");
    assert!(matches!(reparse(v), Err(AstError::Schema(_))));
    let mut v = sample_json();
    v["sections"][0]["blocks"][0]["content"]["type"] = json!("raw_typst");
    assert!(matches!(reparse(v), Err(AstError::Schema(_))));
}

#[test]
fn hostile_links_are_refused() {
    for bad in [
        "javascript:alert(1)",
        "file:///C:/Windows/System32/calc.exe",
        "ms-msdt:/id PCWDiagnostic",
        "http://example.com",
        "HTTPS://example.com",
        "https://bank.example@evil.example/",
        "https://",
        "https://exa mple.com",
        "\\\\server\\share\\x.dgd",
        "https://exаmple.com", // Cyrillic а
        "#",
        "#../etc",
        "mailto:",
        "data:text/html,<script>",
    ] {
        assert!(Link::new(bad).is_err(), "accepted {bad}");
        let mut v = sample_json();
        v["sections"][0]["blocks"][2]["content"]["inlines"][0]["marks"]["link"] = json!(bad);
        assert!(reparse(v).is_err(), "document accepted {bad}");
    }
    for good in [
        "https://www.bb.org.bd/en/index.php/publication",
        "https://example.com:8443/a?b=c#d",
        "https://medium.com/@user/post",
        "mailto:alm@example.com",
        "#h1",
    ] {
        Link::new(good).unwrap();
    }
}

#[test]
fn colours_fonts_and_references_are_strict() {
    for bad in [
        "red",
        "#FFF",
        "#GGGGGG",
        "#1234567",
        "rgb(1,2,3)",
        "url(https://x)",
    ] {
        assert!(Color::new(bad).is_err(), "{bad}");
    }
    let cases = [
        (
            "font",
            json!("Aptos; background:url(https://t.example/p.gif)"),
        ),
        ("font", json!("Aptos\"")),
        ("font", json!("x{}")),
        ("size_half_pt", json!(0)),
        ("size_half_pt", json!(5000)),
        ("letter_spacing_tenths_pt", json!(-51)),
        ("letter_spacing_tenths_pt", json!(201)),
        ("script", json!("superscript")),
    ];
    for (field, value) in cases {
        let mut v = sample_json();
        v["sections"][0]["blocks"][1]["content"]["inlines"][0]["marks"][field] = value.clone();
        assert!(reparse(v).is_err(), "{field}={value}");
    }
    let mut v = sample_json();
    v["sections"][0]["blocks"][1]["content"]["inlines"][1]["reference"] =
        json!("=WEBSERVICE(\"https://x\")");
    assert!(reparse(v).is_err());
}

#[test]
fn structural_rules_are_enforced() {
    // Heading level
    let mut v = sample_json();
    v["sections"][0]["blocks"][0]["content"]["level"] = json!(7);
    assert!(matches!(reparse(v), Err(AstError::Invalid { .. })));
    // Nested footnote
    let mut v = sample_json();
    v["sections"][0]["blocks"][1]["content"]["inlines"][3]["inlines"] =
        json!([{"type": "footnote", "inlines": [{"type": "text", "text": "x"}]}]);
    assert!(matches!(reparse(v), Err(AstError::Invalid { .. })));
    // Control characters (NUL, ESC, CR) in text
    for bad in ["a\u{0}b", "a\u{1b}[31mb", "a\rb"] {
        let mut v = sample_json();
        v["sections"][0]["blocks"][0]["content"]["inlines"][0]["text"] = json!(bad);
        assert!(reparse(v).is_err());
    }
    // Bidi and zero-width joiner characters are legitimate in Bangla/Arabic.
    let mut v = sample_json();
    v["sections"][0]["blocks"][0]["content"]["inlines"][0]["text"] =
        json!("ক্\u{200D}ষ \u{200F}مثال");
    reparse(v).unwrap();
    // Duplicate block id
    let mut v = sample_json();
    v["sections"][0]["blocks"][1]["id"] = json!("h1");
    assert!(matches!(reparse(v), Err(AstError::DuplicateId(_))));
    // Comment on a missing block
    let mut v = sample_json();
    v["comments"][0]["block"] = json!("nope");
    assert!(matches!(reparse(v), Err(AstError::UnknownBlock(_))));
    // Unsupported schema version, no sections
    let mut v = sample_json();
    v["schema_version"] = json!(2);
    assert!(reparse(v).is_err());
    let mut v = sample_json();
    v["sections"] = json!([]);
    assert!(matches!(reparse(v), Err(AstError::LastSection)));
    // Bad ids
    let mut v = sample_json();
    v["sections"][0]["blocks"][0]["id"] = json!("../../x");
    assert!(reparse(v).is_err());
}

#[test]
fn deep_lists_and_deep_json_are_refused() {
    let mut item = json!({"inlines": [{"type": "text", "text": "x"}]});
    for _ in 0..12 {
        item = json!({"inlines": [{"type": "text", "text": "x"}], "children": [item]});
    }
    let mut v = sample_json();
    v["sections"][0]["blocks"][3]["content"]["items"] = json!([item]);
    assert!(matches!(reparse(v), Err(AstError::Limit(_))));
    // serde_json's recursion limit stops stack exhaustion from deep nesting.
    let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    assert!(matches!(
        Document::from_json(deep.as_bytes()),
        Err(AstError::Schema(_))
    ));
}

#[test]
fn broken_cross_references_are_reported() {
    let mut doc = sample();
    assert!(doc.broken_references().is_empty());
    let mut h = History::default();
    h.apply(
        &mut doc,
        Transaction::single(
            "delete heading",
            Command::RemoveBlock {
                block: BlockId::new("h1").unwrap(),
            },
        ),
    )
    .unwrap();
    assert_eq!(doc.broken_references(), vec![BlockId::new("h1").unwrap()]);
    h.undo(&mut doc).unwrap();
    assert!(doc.broken_references().is_empty());
}

#[test]
fn removing_a_block_takes_its_comments_and_undo_restores_them_in_order() {
    let mut doc = sample();
    for (i, block) in ["h1", "p-bn", "p-ar"].iter().enumerate() {
        doc.comments.push(Comment {
            id: CommentId::new(format!("x{i}")).unwrap(),
            block: BlockId::new(*block).unwrap(),
            author: "A".into(),
            text: "t".into(),
            created: "2026-12-12T00:00:00Z".into(),
            resolved: false,
            replies: vec![],
        });
    }
    let before = doc.clone();
    let mut h = History::default();
    h.apply(
        &mut doc,
        Transaction::single(
            "delete",
            Command::RemoveBlock {
                block: BlockId::new("p-bn").unwrap(),
            },
        ),
    )
    .unwrap();
    assert!(doc.comments.iter().all(|c| c.block.as_str() != "p-bn"));
    doc.validate().unwrap();
    h.undo(&mut doc).unwrap();
    assert_eq!(doc, before);
    h.redo(&mut doc).unwrap();
    h.undo(&mut doc).unwrap();
    assert_eq!(doc, before);
}

#[test]
fn transactions_are_atomic() {
    let mut doc = sample();
    let before = doc.clone();
    let mut h = History::default();
    let section = doc.sections[0].id.clone();
    let err = h
        .apply(
            &mut doc,
            Transaction {
                label: "paste".into(),
                commands: vec![
                    Command::InsertBlock {
                        section: section.clone(),
                        index: 0,
                        block: para("new1", "a"),
                    },
                    Command::SetTitle {
                        title: "Changed".into(),
                    },
                    Command::InsertBlock {
                        section,
                        index: 0,
                        block: para("h1", "duplicate id"),
                    },
                ],
                coalesce: None,
            },
        )
        .unwrap_err();
    assert_eq!(err, AstError::DuplicateId("h1".into()));
    assert_eq!(doc, before, "failed transaction must leave no trace");
    assert!(!h.can_undo());
}

#[test]
fn undo_redo_limit_and_coalescing() {
    let mut doc = sample();
    let original = doc.clone();
    let mut h = History::new(3);
    for i in 0..5 {
        h.apply(
            &mut doc,
            Transaction::single(
                format!("title {i}"),
                Command::SetTitle {
                    title: format!("T{i}"),
                },
            ),
        )
        .unwrap();
    }
    assert_eq!(h.undo_depth(), 3);
    assert_eq!((h.position(), h.applied()), (5, 5), "dropped steps count");
    while h.undo(&mut doc).unwrap() {}
    assert_eq!((h.position(), h.applied()), (2, 5));
    assert_eq!(doc.title, "T1", "only the last 3 steps are kept");
    assert_eq!(h.redo_label(), Some("title 2"));
    while h.redo(&mut doc).unwrap() {}
    assert_eq!(doc.title, "T4");
    h.undo(&mut doc).unwrap();
    h.clear_redo();
    assert!(!h.redo(&mut doc).unwrap());

    // Typing coalesces into one step until sealed.
    let mut doc = original.clone();
    let mut h = History::default();
    for text in ["L", "Li", "Liq"] {
        let mut b = doc.block(&BlockId::new("h1").unwrap()).unwrap().clone();
        b.content = BlockContent::Heading {
            align: Align::Start,
            level: 1,
            inlines: vec![Inline::text(text)],
        };
        h.apply(
            &mut doc,
            Transaction {
                label: "typing".into(),
                commands: vec![Command::ReplaceBlock { block: b }],
                coalesce: Some("type:h1".into()),
            },
        )
        .unwrap();
    }
    assert_eq!(h.undo_depth(), 1);
    h.seal_step();
    h.apply(
        &mut doc,
        Transaction::single("rename", Command::SetTitle { title: "X".into() }),
    )
    .unwrap();
    assert_eq!(h.undo_depth(), 2);
    h.undo(&mut doc).unwrap();
    h.undo(&mut doc).unwrap();
    assert_eq!(doc, original);
    // A new edit clears redo.
    h.apply(
        &mut doc,
        Transaction::single("t", Command::SetTitle { title: "Y".into() }),
    )
    .unwrap();
    assert!(!h.can_redo());
}

#[test]
fn last_section_cannot_be_removed() {
    let mut doc = sample();
    let id = doc.sections[0].id.clone();
    assert_eq!(
        Command::RemoveSection { section: id }
            .apply(&mut doc)
            .unwrap_err(),
        AstError::LastSection
    );
}

#[test]
fn commands_are_strict_json_too() {
    let c: Command = serde_json::from_value(json!({"op": "set_title", "title": "x"})).unwrap();
    assert_eq!(c, Command::SetTitle { title: "x".into() });
    assert!(
        serde_json::from_value::<Command>(json!({"op": "set_title", "title": "x", "sql": "DROP"}))
            .is_err()
    );
    assert!(serde_json::from_value::<Command>(json!({"op": "exec", "cmd": "calc.exe"})).is_err());
}

// ---------------------------------------------------------------------------
// Property test: any sequence of edits can be fully undone and redone.

#[derive(Debug, Clone)]
struct Op {
    kind: u8,
    a: u16,
    b: u16,
    text: String,
}

fn op() -> impl Strategy<Value = Op> {
    (0u8..12, any::<u16>(), any::<u16>(), "[a-zA-Z অআক ال]{1,12}")
        .prop_map(|(kind, a, b, text)| Op { kind, a, b, text })
}

fn pick<T>(v: &[T], n: u16) -> Option<&T> {
    if v.is_empty() {
        None
    } else {
        Some(&v[usize::from(n) % v.len()])
    }
}

fn all_blocks(doc: &Document) -> Vec<BlockId> {
    doc.sections
        .iter()
        .flat_map(|s| s.blocks.iter().map(|b| b.id.clone()))
        .collect()
}

/// Turns a random op into a command against the current document. Some are
/// deliberately invalid (duplicate IDs, bad positions) to exercise rollback.
fn to_command(doc: &Document, op: &Op, n: usize) -> Command {
    let sections: Vec<SectionId> = doc.sections.iter().map(|s| s.id.clone()).collect();
    let blocks = all_blocks(doc);
    let sec = pick(&sections, op.a).unwrap().clone();
    let si = doc.section_index(&sec).unwrap();
    let pos = usize::from(op.b) % (doc.sections[si].blocks.len() + 2); // may be out of range
    match op.kind {
        0 | 1 => Command::InsertBlock {
            section: sec,
            index: pos,
            block: para(&format!("n{n}"), &op.text),
        },
        2 => match pick(&blocks, op.b) {
            Some(b) => Command::RemoveBlock { block: b.clone() },
            None => Command::SetTitle {
                title: op.text.clone(),
            },
        },
        3 => match pick(&blocks, op.b) {
            Some(b) => Command::ReplaceBlock {
                block: Block {
                    lang: Some(Lang::Bn),
                    dir: Direction::Ltr,
                    ..para(b.as_str(), &op.text)
                },
            },
            None => Command::SetTitle {
                title: op.text.clone(),
            },
        },
        4 => match pick(&blocks, op.b) {
            Some(b) => Command::MoveBlock {
                block: b.clone(),
                section: sec,
                index: usize::from(op.a) % 4,
            },
            None => Command::SetTitle {
                title: op.text.clone(),
            },
        },
        5 => Command::InsertSection {
            index: usize::from(op.b) % (sections.len() + 1),
            section: Section {
                id: SectionId::new(format!("s{n}")).unwrap(),
                master_page: "Wide Landscape".into(),
                title: Some(op.text.clone()),
                columns: None,
                canvas: None,
                blocks: vec![para(&format!("sb{n}"), "x")],
            },
        },
        6 => Command::RemoveSection { section: sec },
        7 => Command::MoveSection {
            section: sec,
            index: usize::from(op.b) % (sections.len() + 1),
        },
        8 => Command::UpdateSection {
            section: sec,
            master_page: "Cover".into(),
            title: if op.b.is_multiple_of(2) {
                None
            } else {
                Some(op.text.clone())
            },
        },
        9 => match pick(&blocks, op.b) {
            Some(b) => Command::AddComment {
                comment: Comment {
                    id: CommentId::new(format!("c{n}")).unwrap(),
                    block: b.clone(),
                    author: "Human".into(),
                    text: op.text.clone(),
                    created: "2026-12-12T00:00:00Z".into(),
                    resolved: op.a.is_multiple_of(2),
                    replies: vec![],
                },
                index: None,
            },
            None => Command::SetTitle {
                title: op.text.clone(),
            },
        },
        10 => match pick(&doc.comments, op.b) {
            Some(c) => Command::RemoveComment {
                comment: c.id.clone(),
            },
            None => Command::SetTitle {
                title: op.text.clone(),
            },
        },
        _ => Command::InsertBlock {
            section: sec,
            index: 0,
            // Duplicate ID when the doc has blocks: must fail cleanly.
            block: para(pick(&blocks, op.b).map_or("fresh", BlockId::as_str), "dup"),
        },
    }
}

#[test]
fn spacing_is_checked_undone_and_left_out_when_automatic() {
    let mut doc = sample();
    let original = doc.clone();
    let mut h = History::new(10);
    let set = |block: &str, format| {
        let block = BlockId::new(block).unwrap();
        Transaction::single(
            "Paragraph spacing",
            Command::SetBlockFormat { block, format },
        )
    };
    let format = ParagraphFormat {
        space_before_pt: Some(0),
        line_percent: Some(150),
        first_line_tenths_mm: -127,
        ..ParagraphFormat::default()
    };
    h.apply(&mut doc, set("h1", format)).unwrap();
    let json = String::from_utf8(doc.to_json().unwrap()).unwrap();
    assert!(json.contains(
        r#""format":{"space_before_pt":0,"line_percent":150,"first_line_tenths_mm":-127}"#
    ));
    assert_eq!(Document::from_json(json.as_bytes()).unwrap(), doc);
    h.undo(&mut doc).unwrap();
    assert_eq!(doc, original);
    assert!(
        !String::from_utf8(doc.to_json().unwrap())
            .unwrap()
            .contains("format")
    );

    let plain = ParagraphFormat::default();
    for bad in [
        ParagraphFormat {
            space_after_pt: Some(201),
            ..plain.clone()
        },
        ParagraphFormat {
            line_percent: Some(69),
            ..plain.clone()
        },
        ParagraphFormat {
            indent_end_tenths_mm: 1001,
            ..plain.clone()
        },
        ParagraphFormat {
            first_line_tenths_mm: -501,
            ..plain.clone()
        },
        ParagraphFormat {
            border: Some(ParagraphBorder {
                top: false,
                bottom: false,
                start: false,
                end: false,
                ..ParagraphBorder::default()
            }),
            ..plain.clone()
        },
        ParagraphFormat {
            border: Some(ParagraphBorder {
                width_tenths_pt: 61,
                ..ParagraphBorder::default()
            }),
            ..plain.clone()
        },
        ParagraphFormat {
            shading: Some("red".into()),
            ..plain.clone()
        },
        // Tab stops are for paragraphs, h1 is a heading.
        ParagraphFormat {
            tabs: vec![TabStop {
                at_tenths_mm: 100,
                ..TabStop::default()
            }],
            ..plain.clone()
        },
    ] {
        assert!(matches!(
            h.apply(&mut doc, set("h1", bad)),
            Err(AstError::Invalid { .. })
        ));
        assert_eq!(doc, original);
    }
    // Page flow, borders and shading go on headings too; tab stops on
    // paragraphs, in order.
    let flow = ParagraphFormat {
        keep_with_next: true,
        allow_lone_lines: true,
        border: Some(ParagraphBorder::divider()),
        shading: Some("#EEF3F8".into()),
        no_hyphenation: true,
        ..plain.clone()
    };
    // A large first letter is not for headings.
    let drop = ParagraphFormat {
        drop_cap_lines: Some(3),
        ..plain.clone()
    };
    assert!(h.apply(&mut doc, set("h1", drop)).is_err());
    h.apply(&mut doc, set("h1", flow)).unwrap();
    h.undo(&mut doc).unwrap();
    let mut v = serde_json::to_value(&doc).unwrap();
    let tabs = |list: Value| {
        let mut v = v.clone();
        v["sections"][0]["blocks"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id": "pt", "format": {"tabs": list},
            "content": {"type": "paragraph", "inlines": [{"type": "text", "text": "a\tb"}]}}));
        Document::from_json(v.to_string().as_bytes())
    };
    let ok = tabs(
        json!([{"at_tenths_mm": 400}, {"at_tenths_mm": 900, "align": "decimal", "leader": "dots"}]),
    );
    assert!(ok.is_ok(), "{ok:?}");
    assert!(
        tabs(json!([{"at_tenths_mm": 900}, {"at_tenths_mm": 400}])).is_err(),
        "in order"
    );
    assert!(tabs(json!([{"at_tenths_mm": 5001}])).is_err());
    assert!(tabs(json!([{"at_tenths_mm": 400, "align": "left"}])).is_err());
    // Only text takes it.
    v["sections"][0]["blocks"] = json!([
        {"id": "br", "format": {"space_after_pt": 6}, "content": {"type": "page_break"}}]);
    assert!(Document::from_json(v.to_string().as_bytes()).is_err());
}

#[test]
fn a_large_first_letter_is_a_whole_one() {
    let block = |lines: u8, text: &str| {
        let v = json!({"id": "p", "format": {"drop_cap_lines": lines},
            "content": {"type": "paragraph", "inlines": [{"type": "text", "text": text}]}});
        serde_json::from_value::<Block>(v).unwrap()
    };
    let letter = |text: &str| block(3, text).drop_cap().map(|d| text[..d.len].to_owned());
    assert_eq!(letter("The rate").as_deref(), Some("T"));
    assert_eq!(letter("“The rate”").as_deref(), Some("“T"));
    assert_eq!(letter("ক্ষুদ্র ঋণ").as_deref(), Some("ক্ষু"));
    assert_eq!(letter("5 years").as_deref(), Some("5"));
    assert_eq!(letter(" The"), None);
    assert_eq!(letter("(—)"), None);
    let mut doc = sample();
    for (lines, ok) in [(1, false), (2, true), (6, true), (7, false)] {
        doc.sections[0].blocks.push(block(lines, "The rate"));
        assert_eq!(doc.validate().is_ok(), ok, "{lines}");
        doc.sections[0].blocks.pop();
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn any_edit_sequence_undoes_and_redoes_exactly(ops in prop::collection::vec(op(), 1..40)) {
        let mut doc = sample();
        let original = doc.clone();
        let mut h = History::new(1000);
        let mut states = vec![doc.clone()];
        for (n, op) in ops.iter().enumerate() {
            let cmd = to_command(&doc, op, n);
            let before = doc.clone();
            match h.apply(&mut doc, Transaction::single("op", cmd)) {
                Ok(()) => states.push(doc.clone()),
                Err(_) => prop_assert_eq!(&doc, &before, "failed command changed the document"),
            }
            prop_assert!(doc.validate().is_ok(), "edit produced an invalid document");
        }
        let finished = doc.clone();
        for expected in states.iter().rev().skip(1) {
            prop_assert!(h.undo(&mut doc).unwrap());
            prop_assert_eq!(&doc, expected);
        }
        prop_assert!(!h.undo(&mut doc).unwrap());
        prop_assert_eq!(&doc, &original);
        while h.redo(&mut doc).unwrap() {}
        prop_assert_eq!(&doc, &finished);
        // And it still serialises and re-parses identically.
        prop_assert_eq!(Document::from_json(&doc.to_json().unwrap()).unwrap(), doc);
    }
}

#[test]
fn page_columns_are_checked_and_undo_restores_them() {
    use docugrid_ast::SectionColumns;
    let mut doc = sample();
    let section = doc.sections[0].id.clone();
    let set = |columns| Command::SetSectionColumns {
        section: section.clone(),
        columns,
    };
    let mut h = History::default();
    for bad in [(1, 6), (5, 6), (2, 3), (2, 21)] {
        let c = SectionColumns {
            count: bad.0,
            gap_mm: bad.1,
            line: false,
        };
        assert!(
            h.apply(&mut doc, Transaction::single("cols", set(Some(c))))
                .is_err(),
            "{bad:?}"
        );
    }
    assert_eq!(doc.sections[0].columns, None);
    let good = SectionColumns {
        count: 3,
        gap_mm: 8,
        line: false,
    };
    h.apply(&mut doc, Transaction::single("cols", set(Some(good))))
        .unwrap();
    assert_eq!(doc.sections[0].columns, Some(good));
    // Saved and read back the same; a heading 1 spans, a paragraph flows.
    let text = serde_json::to_string(&doc).unwrap();
    assert!(text.contains(r#""columns":{"count":3,"gap_mm":8}"#));
    let back: Document = serde_json::from_str(&text).unwrap();
    assert_eq!(back, doc);
    // The line between columns (page view part 1) is saved only when on.
    let lined = SectionColumns { line: true, ..good };
    h.apply(&mut doc, Transaction::single("cols", set(Some(lined))))
        .unwrap();
    let text = serde_json::to_string(&doc).unwrap();
    assert!(text.contains(r#""columns":{"count":3,"gap_mm":8,"line":true}"#));
    let back: Document = serde_json::from_str(&text).unwrap();
    assert_eq!(back, doc);
    h.undo(&mut doc).unwrap();
    assert_eq!(doc.sections[0].columns, Some(good));
    assert!(doc.sections[0].blocks[0].spans_columns());
    let mut flowing = doc.sections[0].blocks[0].clone();
    flowing.span = Some(false);
    assert!(!flowing.spans_columns());
    // Changing the master page leaves the columns alone.
    let master_page = doc.sections[0].master_page.clone();
    h.apply(
        &mut doc,
        Transaction::single(
            "master",
            Command::UpdateSection {
                section: section.clone(),
                master_page,
                title: Some("Body".into()),
            },
        ),
    )
    .unwrap();
    assert_eq!(doc.sections[0].columns, Some(good));
    h.undo(&mut doc).unwrap();
    h.undo(&mut doc).unwrap();
    assert_eq!(doc.sections[0].columns, None);
}

#[test]
fn saved_texts_are_kept_replaced_dropped_and_undone() {
    // A report from before them opens, and is written as it was.
    let old = sample().to_json().unwrap();
    assert!(!String::from_utf8_lossy(&old).contains("saved_texts"));
    let mut doc = Document::from_json(&old).unwrap();
    let save = |name: &str, block: Block| Command::SaveText {
        text: SavedText {
            name: name.into(),
            blocks: vec![block],
        },
        index: None,
    };
    let names = |doc: &Document| -> Vec<String> {
        doc.saved_texts.iter().map(|t| t.name.clone()).collect()
    };
    let mut h = History::default();
    let mut step = |doc: &mut Document, c| h.apply(doc, Transaction::single("x", c));
    // The ids are its own: the report may use the same one.
    let id = doc.sections[0].blocks[0].id.clone();
    step(&mut doc, save("Disclaimer", para(id.as_str(), "one"))).unwrap();
    step(&mut doc, save("Sign-off", para("p1", "two"))).unwrap();
    step(&mut doc, save("DISCLAIMER", para("p1", "three"))).unwrap();
    assert_eq!(names(&doc), ["DISCLAIMER", "Sign-off"], "replaced in place");
    let remove = Command::RemoveSavedText {
        name: "disclaimer".into(),
    };
    step(&mut doc, remove.clone()).unwrap();
    assert_eq!(
        step(&mut doc, remove),
        Err(AstError::UnknownSavedText("disclaimer".into()))
    );
    for bad in ["", " x", &"n".repeat(81)] {
        assert!(step(&mut doc, save(bad, para("p1", "x"))).is_err(), "{bad}");
    }
    let mut page_break = para("p1", "");
    page_break.content = BlockContent::PageBreak;
    assert!(step(&mut doc, save("Break", page_break)).is_err());

    h.undo(&mut doc).unwrap();
    assert_eq!(names(&doc), ["DISCLAIMER", "Sign-off"], "back in its place");
    assert_eq!(Document::from_json(&doc.to_json().unwrap()).unwrap(), doc);
    h.undo(&mut doc).unwrap();
    assert_eq!(doc.saved_text("disclaimer").unwrap().blocks[0].id, id);
    h.undo(&mut doc).unwrap();
    h.undo(&mut doc).unwrap();
    assert_eq!(doc.to_json().unwrap(), old);

    // Two of one name, as a file made by hand could have.
    let twice = SavedText {
        name: "A".into(),
        blocks: vec![para("p1", "x")],
    };
    doc.saved_texts = vec![
        twice.clone(),
        SavedText {
            name: "a".into(),
            ..twice
        },
    ];
    assert!(doc.validate().is_err());
}

#[test]
fn endnotes_and_contents_lists_are_checked_and_undo() {
    let doc = |block: serde_json::Value| {
        let v = serde_json::json!({"schema_version": 1, "title": "T", "sections": [
            {"id": "s", "master_page": "report-body", "blocks": [{"id": "b", "content": block}]}]});
        Document::from_json(&serde_json::to_vec(&v).unwrap())
    };
    let note = serde_json::json!({"type": "paragraph", "inlines": [
        {"type": "footnote", "endnote": true, "inlines": [{"type": "text", "text": "N"}]}]});
    let mut d = doc(note).unwrap();
    // A report without the new settings is written as before.
    let written = |d: &Document| String::from_utf8(d.to_json().unwrap()).unwrap();
    assert!(!written(&d).contains("endnotes_at"));
    let undo = docugrid_ast::Command::SetEndnotePlace {
        at: docugrid_ast::EndnotePlace::Section,
    }
    .apply(&mut d)
    .unwrap();
    assert!(written(&d).contains("\"endnotes_at\""));
    for c in undo {
        c.apply(&mut d).unwrap();
    }
    assert!(!written(&d).contains("endnotes_at"));
    for (block, ok) in [
        (serde_json::json!({"type": "contents"}), true),
        (
            serde_json::json!({"type": "contents", "list": "tables", "title": ""}),
            true,
        ),
        (serde_json::json!({"type": "contents", "levels": 6}), true),
        (serde_json::json!({"type": "contents", "levels": 7}), false),
        (
            serde_json::json!({"type": "contents", "list": "figures", "levels": 1}),
            false,
        ),
    ] {
        assert_eq!(doc(block.clone()).is_ok(), ok, "{block}");
    }
    let shown: Vec<String> = [1, 4, 9, 14, 40, 1999]
        .map(docugrid_ast::endnote_number)
        .into();
    assert_eq!(shown, ["i", "iv", "ix", "xiv", "xl", "mcmxcix"]);
}

#[test]
fn document_details_are_checked_and_undo() {
    let mut d = Document::new("T").unwrap();
    let written = |d: &Document| String::from_utf8(d.to_json().unwrap()).unwrap();
    assert!(!written(&d).contains("details"));
    let details = |keywords: &[&str]| docugrid_ast::DocumentDetails {
        author: "A. Rahman".into(),
        subject: String::new(),
        keywords: keywords.iter().map(|k| (*k).to_owned()).collect(),
    };
    let set = |k: &[&str]| docugrid_ast::Command::SetDetails {
        details: details(k),
    };
    let undo = set(&["treasury", "liquidity"]).apply(&mut d).unwrap();
    assert_eq!(Document::from_json(&d.to_json().unwrap()).unwrap(), d);
    for bad in [&["a, b"][..], &[" "], &["x"; 51]] {
        assert!(set(bad).apply(&mut d).is_err());
    }
    assert_eq!(d.details, details(&["treasury", "liquidity"]));
    for c in undo {
        c.apply(&mut d).unwrap();
    }
    assert!(!written(&d).contains("details"));
}

#[test]
fn a_comment_stays_with_its_words_when_paragraphs_are_joined() {
    let run = |text: &str, on: &[&str]| {
        let comments = on.iter().map(|c| CommentId::new(*c).unwrap()).collect();
        Inline::Text {
            text: text.into(),
            marks: Marks {
                comments,
                ..Marks::default()
            },
        }
    };
    let paragraph = |id: &str, inlines| Block {
        id: BlockId::new(id).unwrap(),
        dir: Direction::Auto,
        lang: None,
        span: None,
        sidebar: None,
        format: Default::default(),
        track: Default::default(),
        content: BlockContent::Paragraph {
            style: Default::default(),
            align: Default::default(),
            inlines,
        },
    };
    let comment = |id: &str| Comment {
        id: CommentId::new(id).unwrap(),
        block: BlockId::new("two").unwrap(),
        author: "Human".into(),
        text: "Is this right?".into(),
        created: "2026-12-26T21:00:00+06:00".into(),
        resolved: false,
        replies: vec![],
    };
    let mut doc = Document::new("Joined").unwrap();
    doc.sections[0].blocks = vec![
        paragraph("one", vec![Inline::text("Net ")]),
        paragraph("two", vec![run("income", &["c1"]), Inline::text(" fell")]),
    ];
    doc.comments = vec![comment("c1"), comment("whole")];
    doc.validate().unwrap();
    let before = doc.clone();
    let mut h = History::default();
    // As the editor sends it: the second paragraph goes, then the first
    // has the text of both.
    let joined = paragraph(
        "one",
        vec![
            Inline::text("Net "),
            run("income", &["c1"]),
            Inline::text(" fell"),
        ],
    );
    h.apply(
        &mut doc,
        Transaction {
            label: "Join".into(),
            commands: vec![
                Command::RemoveBlock {
                    block: BlockId::new("two").unwrap(),
                },
                Command::ReplaceBlock { block: joined },
            ],
            coalesce: None,
        },
    )
    .unwrap();
    doc.validate().unwrap();
    let on: Vec<_> = doc
        .comments
        .iter()
        .map(|c| (c.id.as_str(), c.block.as_str()))
        .collect();
    assert_eq!(
        on,
        [("c1", "one")],
        "the one on the whole block goes with it"
    );
    let after = doc.clone();
    h.undo(&mut doc).unwrap();
    assert_eq!(doc, before);
    h.redo(&mut doc).unwrap();
    assert_eq!(doc, after);
    // Deleted for good, it is not brought back.
    h.apply(
        &mut doc,
        Transaction::single(
            "Delete comment",
            Command::RemoveComment {
                comment: CommentId::new("c1").unwrap(),
            },
        ),
    )
    .unwrap();
    assert!(doc.comments.is_empty());
    // A copy of the words has no comment, and is one text again.
    let mut copy = doc.sections[0].blocks[0].clone();
    assert_eq!(copy.commented_runs().len(), 1);
    copy.forget_comments();
    assert_eq!(
        copy,
        paragraph("one", vec![Inline::text("Net income fell")])
    );
}
