//! Free-layout pages (Phases 14 and 15) in the Word copy: every frame stands
//! where it is on the page, in reading order.
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../../docugrid-typeset/tests/support/report.rs"]
mod report;

use std::io::{Cursor, Read};

use docugrid_docx::{DocxOutput, export};
use docugrid_typeset::{ExportPreset, Input, Theme};
use report::{assets, charts, fixture};
use serde_json::{Value, json};

const EMU_PER_TENTH: i64 = 3_600;

/// The Word copy of `sections`, also in the folder `DOCUGRID_DOCX_OUT`, if it
/// is set.
fn word(name: &str, theme: &Theme, sections: &Value, more: &Value) -> DocxOutput {
    let mut v = json!({"schema_version": 1, "title": "Test", "sections": sections});
    for (key, value) in more.as_object().unwrap() {
        v[key] = value.clone();
    }
    let document = docugrid_ast::Document::from_json(v.to_string().as_bytes()).expect("valid");
    let out = export(Input {
        document: &document,
        theme,
        data: &fixture(),
        charts: &charts(),
        assets: &assets().0,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    })
    .expect("exports");
    if let Ok(dir) = std::env::var("DOCUGRID_DOCX_OUT") {
        std::fs::write(format!("{dir}/{name}.docx"), &out.bytes).unwrap();
    }
    out
}

/// A part of the file, once it is well-formed.
fn part(out: &DocxOutput, name: &str) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(&out.bytes)).unwrap();
    let mut xml = String::new();
    zip.by_name(name).unwrap().read_to_string(&mut xml).unwrap();
    roxmltree::Document::parse(&xml).unwrap_or_else(|e| panic!("{name}: {e}"));
    xml
}

fn body(out: &DocxOutput) -> String {
    part(out, "word/document.xml")
}

/// The drawings placed on the pages, in the file's order.
fn placed(xml: &str) -> Vec<&str> {
    xml.split("<wp:anchor ")
        .skip(1)
        .map(|b| &b[..b.find("</wp:anchor>").unwrap()])
        .collect()
}

/// Where a drawing stands and how large it is, in tenths of a mm.
fn rect(drawing: &str) -> [i64; 4] {
    assert_eq!(drawing.matches("relativeFrom=\"page\"").count(), 2);
    let offsets: Vec<i64> = drawing
        .split("<wp:posOffset>")
        .skip(1)
        .map(|o| o[..o.find('<').unwrap()].parse().unwrap())
        .collect();
    let size = |key: &str| -> i64 {
        let rest = &drawing[drawing.find("<wp:extent ").unwrap()..];
        let rest = &rest[rest.find(key).unwrap() + key.len()..];
        rest[..rest.find('"').unwrap()].parse().unwrap()
    };
    [offsets[0], offsets[1], size("cx=\""), size("cy=\"")]
        .map(|v| (v + EMU_PER_TENTH / 2).div_euclid(EMU_PER_TENTH))
}

fn text(t: &str) -> Value {
    json!([{"type": "text", "text": t}])
}

fn para(id: &str, t: &str) -> Value {
    json!({"id": id, "content": {"type": "paragraph", "inlines": text(t)}})
}

fn heading(id: &str, t: &str) -> Value {
    json!({"id": id, "content": {"type": "heading", "level": 1, "inlines": text(t)}})
}

fn frame(id: &str, [x, y, w, h]: [i32; 4], blocks: &[&str]) -> Value {
    json!({"id": id, "rect": {"x": x, "y": y, "w": w, "h": h},
        "content": {"type": "blocks", "blocks": blocks}})
}

fn shape(id: &str, [x, y, w, h]: [i32; 4], shape: &str) -> Value {
    json!({"id": id, "rect": {"x": x, "y": y, "w": w, "h": h},
        "content": {"type": "shape", "shape": shape}})
}

fn with(mut v: Value, key: &str, value: Value) -> Value {
    v[key] = value;
    v
}

fn section(pages: &[Vec<Value>], blocks: &[Value]) -> Value {
    let pages: Vec<Value> = pages.iter().map(|f| json!({"frames": f})).collect();
    json!({"id": "cover", "master_page": "report-body", "canvas": {"pages": pages}, "blocks": blocks})
}

#[test]
fn frames_stand_where_they_are_in_reading_order() {
    let red = json!({"color": "#C00000", "width": 5});
    let cover = section(
        &[
            vec![
                // First in the layers, read last.
                frame("blurb", [200, 1800, 1700, 400], &["b3"]),
                with(
                    shape("band", [0, 0, 2100, 900], "rectangle"),
                    "fill",
                    json!("#1F4E79"),
                ),
                with(
                    with(
                        frame("title", [200, 300, 1700, 500], &["b1", "b2"]),
                        "inset",
                        json!(30),
                    ),
                    "line",
                    red.clone(),
                ),
                with(
                    shape("off", [-100, 2500, 400, 200], "rounded_rectangle"),
                    "line",
                    red,
                ),
            ],
            vec![],
            vec![
                frame("back", [200, 200, 1700, 300], &["b4"]),
                shape("rule", [200, 600, 1700, 0], "line"),
                shape("dot", [900, 700, 300, 300], "ellipse"),
            ],
        ],
        &[
            heading("b1", "Annual Report"),
            para("b2", "Treasury"),
            para("b3", "For the Board."),
            para("b4", "Back cover."),
        ],
    );
    let after = json!({"id": "body", "master_page": "report-body",
        "blocks": [para("p1", "The report begins.")]});
    let theme = Theme::default();
    let out = word("canvas", &theme, &json!([cover, after]), &json!({}));
    let xml = body(&out);
    let drawings = placed(&xml);
    assert_eq!(drawings.len(), 7);
    let find = |t: &str| *drawings.iter().find(|d| d.contains(t)).unwrap();

    assert_eq!(rect(find("Rectangle ")), [0, 0, 2100, 900]);
    assert_eq!(rect(find("Annual Report")), [200, 300, 1700, 500]);
    assert_eq!(rect(find("For the Board.")), [200, 1800, 1700, 400]);
    assert_eq!(rect(find("roundRect")), [-100, 2500, 400, 200]);
    assert_eq!(rect(find("prst=\"line\"")), [200, 600, 1700, 0]);
    assert_eq!(rect(find("prst=\"ellipse\"")), [900, 700, 300, 300]);

    // The band is under the title, and the title is read before the blurb.
    let at = |t: &str| drawings.iter().position(|d| d.contains(t)).unwrap();
    assert!(at("1F4E79") < at("Annual Report") && at("Annual Report") < at("For the Board."));
    let layer = |d: &str| -> u32 {
        let rest = &d[d.find("relativeHeight=\"").unwrap() + 16..];
        rest[..rest.find('"').unwrap()].parse().unwrap()
    };
    assert!(drawings.is_sorted_by_key(|d| layer(d)));
    // Each text once, both blocks of a frame in one box.
    assert_eq!(xml.matches("Annual Report").count(), 1);
    let title = find("Annual Report");
    assert!(title.contains("Treasury") && title.contains("w:val=\"Heading1\""));
    // Its outline and inset; it keeps its size, the box no one sees may grow.
    assert!(title.contains("<a:ln w=\"18000\">") && title.contains("lIns=\"108000\""));
    assert!(title.contains("<a:noAutofit/>"));
    assert!(find("For the Board.").contains("<a:spAutoFit/>"));
    // Shapes are decoration.
    assert_eq!(xml.matches("<adec:decorative ").count(), 4);

    // Three pages, the empty one too, then the report's own.
    assert_eq!(xml.matches("<w:pageBreakBefore/>").count(), 2);
    let begins = xml.find("The report begins.").unwrap();
    assert_eq!(xml[..begins].matches("<w:sectPr>").count(), 1);
    // The cover has no header or footer; the page after it does.
    let cover = &xml[..begins];
    let refs = |s: &str| s.matches("<w:footerReference").count();
    assert_eq!(refs(cover), 0);
    assert_eq!(refs(&xml[begins..]), 1);
}

#[test]
fn a_page_of_frames_after_others_hides_their_headers() {
    let first = json!({"id": "body", "master_page": "report-body", "blocks": [para("p1", "One.")]});
    let back = section(
        &[vec![frame("f", [200, 200, 900, 300], &["b"])]],
        &[para("b", "Back.")],
    );
    let out = word("back", &Theme::default(), &json!([first, back]), &json!({}));
    let xml = body(&out);
    let last = &xml[xml.find("Back.").unwrap()..];
    let id = &last[last
        .find("<w:footerReference w:type=\"default\" r:id=\"")
        .unwrap()
        + 42..];
    let id = &id[..id.find('"').unwrap()];
    let rels = part(&out, "word/_rels/document.xml.rels");
    let rel = &rels[rels.find(&format!("Id=\"{id}\"")).unwrap()..];
    let target = &rel[rel.find("Target=\"").unwrap() + 8..];
    let footer = part(
        &out,
        &format!("word/{}", &target[..target.find('"').unwrap()]),
    );
    assert!(
        !footer.contains("<w:t ") && !footer.contains("PAGE"),
        "{footer}"
    );
}

#[test]
fn linked_frames_are_words_linked_text_boxes() {
    let linked = |id: &str, r: [i32; 4], from: &str| {
        with(
            frame(id, r, &[]),
            "content",
            json!({"type": "linked", "from": from}),
        )
    };
    let long = "Liquidity stayed well above the limits all year. ".repeat(30);
    let pages = section(
        &[
            vec![
                frame("a1", [200, 200, 800, 1000], &["h", "p1", "p2"]),
                linked("a2", [1100, 200, 800, 1000], "a1"),
                frame("other", [200, 1400, 800, 300], &["o1"]),
                frame("c1", [200, 1800, 800, 300], &["o2"]),
                linked("c2", [1100, 1800, 800, 300], "c1"),
            ],
            vec![linked("a3", [200, 200, 800, 1000], "a2")],
        ],
        &[
            heading("h", "The year"),
            para("p1", &long),
            para("p2", "The end of it."),
            para("o1", "By itself."),
            para("o2", "Another chain."),
        ],
    );
    let out = word("linked", &Theme::default(), &json!([pages]), &json!({}));
    let xml = body(&out);
    let drawings = placed(&xml);
    assert_eq!(drawings.len(), 6);
    // All the text is in the first box, and the others go on with it.
    assert!(drawings[0].contains("<wps:txbx id=\"1\">"));
    assert!(drawings[0].contains("The year") && drawings[0].contains("The end of it."));
    assert!(drawings[1].contains("<wps:linkedTxbx id=\"1\" seq=\"1\"/>"));
    assert_eq!(rect(drawings[1]), [1100, 200, 800, 1000]);
    assert!(drawings[2].contains("<wps:txbx>") && drawings[2].contains("By itself."));
    assert!(drawings[3].contains("<wps:txbx id=\"2\">"));
    assert!(drawings[4].contains("<wps:linkedTxbx id=\"2\" seq=\"1\"/>"));
    // On the next page.
    assert!(drawings[5].contains("<wps:linkedTxbx id=\"1\" seq=\"2\"/>"));
    assert!(xml.find("<w:pageBreakBefore/>").unwrap() < xml.find(drawings[5]).unwrap());
    // Linked boxes can't grow with their text.
    for d in [0, 1, 3, 4, 5].map(|n| drawings[n]) {
        assert!(d.contains("<a:noAutofit/>"));
    }
    assert!(!out.warnings.iter().any(|w| w.contains("linked")));

    // More text than the frames hold is said.
    let small = section(
        &[vec![
            frame("a1", [200, 200, 800, 200], &["p1"]),
            linked("a2", [1100, 200, 800, 200], "a1"),
        ]],
        &[para("p1", &long)],
    );
    let out = word("full", &Theme::default(), &json!([small]), &json!({}));
    assert!(out.warnings.iter().any(|w| w.contains("linked frames")));
}

#[test]
fn pictures_and_charts_stand_on_the_page_or_in_a_box() {
    let (_, names) = assets();
    let picture = |id: &str, caption: Value| {
        json!({"id": id, "content": {"type": "image", "asset": names[0], "alt": "Our logo",
            "width": 100, "caption": caption}})
    };
    let chart = |id: &str| json!({"id": id, "content": {"type": "chart", "chart": "mix", "width": "full_margin"}});
    let see = json!({"id": "see", "content": {"type": "paragraph", "inlines": [
        {"type": "text", "text": "See "}, {"type": "cross_ref", "target": "i1"}]}});
    let pages = section(
        &[vec![
            with(
                with(
                    frame("f1", [200, 200, 800, 800], &["i1"]),
                    "fill",
                    json!("#EEF3F8"),
                ),
                "inset",
                json!(50),
            ),
            frame("f2", [1100, 200, 800, 800], &["i2"]),
            frame("f3", [200, 1100, 800, 100], &["i3"]),
            frame("f4", [200, 1300, 1700, 300], &["c1"]),
            frame("f5", [200, 1700, 1700, 900], &["see", "c2"]),
        ]],
        &[
            picture("i1", json!([])),
            picture("i2", text("The head office")),
            picture("i3", json!([])),
            chart("c1"),
            see,
            chart("c2"),
        ],
    );
    let out = word("pictures", &Theme::default(), &json!([pages]), &json!({}));
    let xml = body(&out);
    let d = placed(&xml);
    assert_eq!(d.len(), 6);
    // A colour behind the first, and the picture inside its inset.
    assert!(d[0].contains("EEF3F8") && d[0].contains("decorative"));
    assert_eq!(rect(d[0]), [200, 200, 800, 800]);
    assert!(d[1].contains("<pic:pic>") && d[1].contains("descr=\"Our logo\""));
    let [x, y, w, h] = rect(d[1]);
    assert_eq!([x, y, w], [250, 250, 700]);
    assert!((h - 350).abs() <= 2, "{h}");
    // It can still be referred to.
    let anchor = &xml[xml.find("w:anchor=\"").unwrap() + 10..];
    let anchor = &anchor[..anchor.find('"').unwrap()];
    assert!(xml.contains(&format!("w:name=\"{anchor}\"/><w:r><w:drawing><wp:anchor ")));
    // With its caption, in a text box.
    assert!(d[2].contains("<w:txbxContent>") && d[2].contains("<wp:inline "));
    assert!(d[2].contains("The head office") && d[2].contains("descr=\"Our logo\""));
    assert!(!d[2].contains("<w:framePr"));
    // Too high for its frame: its foot is cut off.
    assert_eq!(rect(d[3]), [200, 1100, 800, 100]);
    assert!(d[3].contains("<a:srcRect b=\"75"), "{}", d[3]);
    // A chart gets smaller instead, in the middle of its frame.
    let [x, y, w, h] = rect(d[4]);
    assert_eq!((y, h), (1300, 300));
    assert!(w < 1700 && (x + w / 2 - 1050).abs() <= 1, "{x} {w}");
    assert!(!d[4].contains("srcRect") && d[4].contains("asvg:svgBlip"));
    assert!(d[5].contains("<wp:inline ") && d[5].contains("See "));
}

/// What Word can't have in a text box is still there to read.
#[test]
fn what_a_text_box_cannot_hold_can_still_be_read() {
    let note = json!({"id": "n", "format": {"drop_cap_lines": 3}, "content": {"type": "paragraph", "inlines": [
        {"type": "text", "text": "Opening"},
        {"type": "footnote", "inlines": [{"type": "text", "text": "as noted"}]}]}});
    let table = json!({"id": "t", "content": {"type": "table", "table": "Monthly", "layout": "auto_landscape"}});
    let equation = json!({"id": "e", "content": {"type": "equation", "latex": "x^2"}});
    let long = "Liquidity stayed well above the limits all year. ".repeat(20);
    let by = json!({"author": "Azam", "at": "2026-12-26T21:05:09+06:00"});
    let gone = json!({"id": "g", "track": {"deleted": by}, "content":
        {"type": "image", "asset": assets().1[0], "alt": "Old logo", "width": 100}});
    let pages = section(
        &[vec![
            frame("f1", [200, 200, 800, 400], &["n"]),
            frame("f2", [200, 700, 1700, 600], &["t"]),
            frame("f3", [200, 1400, 800, 200], &["e"]),
            with(
                frame("f4", [200, 1700, 800, 100], &["l"]),
                "fill",
                json!("#EEF3F8"),
            ),
            frame("f5", [1100, 1700, 800, 400], &["g"]),
        ]],
        &[note, table, equation, para("l", &long), gone],
    );
    let more = json!({"comments": [{"id": "a", "block": "l", "author": "Azam", "text": "Too long?",
        "created": "2026-12-26T21:05:09+06:00"}]});
    let out = word("fallbacks", &Theme::default(), &json!([pages]), &more);
    let xml = body(&out);
    let d = placed(&xml);
    assert_eq!(d.len(), 5);
    assert!(d[0].contains("Opening") && d[0].contains("as noted"));
    assert!(!d[0].contains("footnoteReference") && !d[0].contains("w:dropCap"));
    let warned = |t: &str| out.warnings.iter().any(|w| w.contains(t));
    assert!(warned("a note in a frame") && warned("first letter in a frame"));
    // The table stays in its frame, and the box ends in a paragraph.
    assert!(d[1].contains("<w:tbl>") && !d[1].contains("<w:sectPr"));
    assert!(!xml.contains("w:orient=\"landscape\"") && !xml.contains("</w:tbl></w:txbxContent>"));
    assert!(d[2].contains("<m:oMath>"));
    // Too much text for its frame: the box is made higher.
    assert!(d[3].contains("<a:spAutoFit/>") && rect(d[3])[3] > 400);
    assert!(warned("made higher in the Word copy"));
    assert!(d[3].contains("<w:commentRangeStart ") && d[3].contains("<w:commentReference "));
    assert!(d[4].contains("<w:del ") && d[4].contains("Old logo"));
}

/// Endnotes come after the last page's frames, not over them.
#[test]
fn endnotes_after_a_back_cover_have_a_page() {
    let noted = json!({"id": "p1", "content": {"type": "paragraph", "inlines": [
        {"type": "footnote", "endnote": true, "inlines": [{"type": "text", "text": "Source"}]}]}});
    let first = |b: Value| json!({"id": "body", "master_page": "report-body", "blocks": [b]});
    let back = section(
        &[vec![frame("f", [200, 200, 900, 300], &["b"])]],
        &[para("b", "Back.")],
    );
    let pages = |b: Value| {
        let out = word(
            "notes",
            &Theme::default(),
            &json!([first(b), back]),
            &json!({}),
        );
        body(&out).matches("<w:pageBreakBefore/>").count()
    };
    assert_eq!(pages(noted), 1);
    assert_eq!(pages(para("p1", "None.")), 0);
}
