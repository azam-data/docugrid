//! Text around a picture or chart (Phase 14): the lines beside it are
//! narrower, down to its foot, and what isn't text starts below it.
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "support/report.rs"]
mod report;

use std::time::Duration;

use docugrid_ast::{BlockId, Document};
use docugrid_typeset::{
    ExportPreset, FigureCache, Input, LiveLayout, NoData, Theme, extract_tagged_text, prepare_live,
};
use serde_json::{Value, json};

const GAP: f64 = docugrid_ast::WRAP_GAP_MM;
const WORDS: &str = "Deposits grew in every division this quarter and the bank kept its liquidity well above the limit. ";

/// A page 170 mm wide between its margins, from 20 to 190 mm.
fn theme() -> Theme {
    let mut theme = Theme::default();
    let page = theme.master_pages.get_mut("report-body").unwrap();
    page.margins.left = 20.0;
    page.margins.right = 20.0;
    theme
}

fn block(id: &str, content: Value) -> Value {
    json!({"id": id, "content": content})
}

fn para(id: &str, text: &str) -> Value {
    block(
        id,
        json!({"type": "paragraph", "inlines": [{"type": "text", "text": text}]}),
    )
}

/// A picture half as wide as the text (85 mm) and half as high as that.
fn picture(id: &str, asset: &str, place: &str) -> Value {
    block(
        id,
        json!({"type": "image", "asset": asset, "alt": "Logo", "width": 50, "place": place, "wrap": true,
            "caption": [{"type": "text", "text": "The logo"}]}),
    )
}

/// Where things are on the pages, in mm.
struct Laid(LiveLayout);

#[derive(Debug, Clone, Copy)]
struct At {
    page: usize,
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Laid {
    /// The picture or chart `id`, down to the foot of its caption.
    fn placed(&self, id: &str) -> At {
        let caption = self.lines(id).pop().unwrap();
        At {
            bottom: caption.bottom,
            ..self.figure(id)
        }
    }

    /// The picture, chart or equation `id`.
    fn figure(&self, id: &str) -> At {
        let pages = 0..self.0.page_sizes().len();
        let f = pages
            .flat_map(|p| self.0.figures(p))
            .find(|f| f.block == id)
            .unwrap_or_else(|| panic!("no {id}"));
        let mm = |pt: f64| pt * 25.4 / 72.0;
        At {
            page: f.page,
            left: mm(f.left),
            top: mm(f.top),
            right: mm(f.right),
            bottom: mm(f.bottom),
        }
    }

    /// All the text of `id` on the first page it is on.
    fn text(&self, id: &str) -> At {
        let b = self.0.block_boxes(&[BlockId::new(id).unwrap()]).remove(0);
        let mm = |pt: f64| pt * 25.4 / 72.0;
        At {
            page: b.page,
            left: mm(b.left),
            top: mm(b.top),
            right: mm(b.right),
            bottom: mm(b.bottom),
        }
    }

    /// The lines of `id`, from the top.
    fn lines(&self, id: &str) -> Vec<At> {
        let map = self.0.text_map();
        let run = (0..)
            .take_while(|r| map.block(*r).is_some())
            .find(|r| map.block(*r).unwrap().as_str() == id)
            .unwrap_or_else(|| panic!("no {id}"));
        let end = map.run_len(run).unwrap();
        let pos = |offset| docugrid_typeset::TextPos { run, offset };
        let mm = |pt: f64| pt * 25.4 / 72.0;
        self.0
            .selection(pos(0), pos(end))
            .iter()
            .map(|b| At {
                page: b.page,
                left: mm(b.left),
                top: mm(b.top),
                right: mm(b.right),
                bottom: mm(b.bottom),
            })
            .collect()
    }
}

/// Lays out one section of `blocks`, made with a picture's name.
fn lay(
    blocks: impl FnOnce(&str) -> Value + Send + 'static,
    check: impl FnOnce(Laid) + Send + 'static,
) {
    let section =
        |asset: &str| json!({"id": "s", "master_page": "report-body", "blocks": blocks(asset)});
    lay_section(section, check);
}

/// Lays out one `section`, made with a picture's name.
fn lay_section(
    section: impl FnOnce(&str) -> Value + Send + 'static,
    check: impl FnOnce(Laid) + Send + 'static,
) {
    std::thread::Builder::new()
        .stack_size(docugrid_typeset::job::STACK_SIZE)
        .spawn(move || {
            let (store, names) = report::assets();
            let v = json!({"schema_version": 1, "title": "Test", "sections": [section(&names[0])]});
            let document = Document::from_json(&serde_json::to_vec(&v).unwrap()).unwrap();
            let theme = theme();
            let charts = report::charts();
            let input = Input {
                document: &document,
                theme: &theme,
                data: &NoData,
                charts: &charts,
                assets: &store,
                preset: ExportPreset::Digital,
                fonts: docugrid_typeset::pcfonts::DocFonts::none(),
            };
            let live = prepare_live(input, &mut FigureCache::new()).unwrap();
            let markup = live.prepared.markup.clone();
            let mut layout = LiveLayout::new(live.prepared);
            layout.update(&markup, live.text).unwrap();
            check(Laid(layout));
        })
        .unwrap()
        .join()
        .unwrap();
}

fn near(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} is not {b}");
}

/// The lines of `id` beside the picture and those below it, checked to be on
/// the right side of its foot.
fn split(laid: &Laid, id: &str, pic: At) -> (Vec<At>, Vec<At>) {
    let (beside, below): (Vec<At>, Vec<At>) =
        laid.lines(id).into_iter().partition(|l| l.top < pic.bottom);
    for l in &beside {
        assert!(l.left > pic.right || l.right < pic.left, "{l:?} on {pic:?}");
    }
    (beside, below)
}

#[test]
fn text_goes_around_a_picture_at_the_right() {
    lay(
        |asset| {
            json!([
                para("before", "Before it."),
                picture("pic", asset, "right"),
                para("p1", &WORDS.repeat(2)),
                para("p2", &WORDS.repeat(10)),
                para("p3", &WORDS.repeat(2)),
            ])
        },
        |laid| {
            let pic = laid.placed("pic");
            near(pic.left, 105.0, 0.1);
            near(pic.right, 190.0, 0.1);
            // The first line stands level with its top, as far below the
            // text above as any paragraph.
            let first = laid.lines("p1")[0];
            assert!(first.top < pic.top && first.bottom > pic.top);
            assert!(pic.top - laid.text("before").bottom < 6.0);
            let (beside, below) = split(&laid, "p1", pic);
            assert!(beside.len() > 2 && below.is_empty());
            for l in &beside {
                assert!(l.right <= pic.left - GAP + 0.1, "{l:?}");
            }
            let (beside, below) = split(&laid, "p2", pic);
            assert!(beside.len() > 2 && below.len() > 2, "{beside:?} {below:?}");
            // Below it the lines are as wide as the page's text again.
            assert!(
                below[..below.len() - 1].iter().all(|l| l.right > 170.0),
                "{below:?}"
            );
            assert!(below[0].top > pic.bottom + 1.0, "room below it");
            assert!(below.iter().all(|l| (l.left - 20.0).abs() < 0.5));
            assert!(laid.lines("p3")[0].right > 170.0);
        },
    );
}

#[test]
fn text_goes_around_a_picture_at_the_left() {
    let arabic = "نمت الودائع في كل قسم هذا الربع وحافظ البنك على سيولته فوق الحد بكثير. ";
    lay(
        move |asset| {
            json!([
                picture("pic", asset, "left"),
                block("h", json!({"type": "heading", "level": 2, "inlines": [{"type": "text", "text": "Funding"}]})),
                {"id": "ar", "lang": "ar", "dir": "rtl", "content": {"type": "paragraph",
                    "inlines": [{"type": "text", "text": arabic.repeat(2)}]}},
                {"id": "in", "format": {"indent_start_tenths_mm": 100}, "content": {"type": "paragraph", "align": "justify",
                    "inlines": [{"type": "text", "text": WORDS.repeat(8)}]}},
            ])
        },
        |laid| {
            let pic = laid.placed("pic");
            near(pic.left, 20.0, 0.1);
            near(laid.text("h").left, pic.right + GAP, 0.5);
            let (beside, _) = split(&laid, "ar", pic);
            assert!(beside.iter().all(|l| l.left > pic.right + GAP - 0.5));
            near(beside[0].right, 190.0, 0.5);
            // An indent counts from the page's margin, as in Word: beside the
            // picture there is none left over.
            let (beside, below) = split(&laid, "in", pic);
            assert!(!beside.is_empty() && below.len() > 1);
            near(beside[0].left, pic.right + GAP, 0.5);
            near(beside[0].right, 190.0, 0.6);
            near(below[0].left, 30.0, 0.5);
        },
    );
}

#[test]
fn a_list_goes_on_below_with_its_numbers() {
    lay(
        |asset| {
            let items: Vec<Value> = (0..14)
                .map(|n| json!({"inlines": [{"type": "text", "text": format!("Item {n}. {WORDS}")}]}))
                .collect();
            json!([
                picture("pic", asset, "right"),
                block(
                    "list",
                    json!({"type": "list", "ordered": true, "items": items})
                ),
                para("after", "After it."),
            ])
        },
        |laid| {
            let pic = laid.placed("pic");
            let map = laid.0.text_map();
            let runs: Vec<usize> = (0..)
                .take_while(|r| map.block(*r).is_some())
                .filter(|r| map.block(*r).unwrap().as_str() == "list")
                .collect();
            assert_eq!(runs.len(), 14);
            let mm = |pt: f64| pt * 25.4 / 72.0;
            let mut last = 0.0;
            let mut wide = 0;
            for run in runs {
                let pos = |offset| docugrid_typeset::TextPos { run, offset };
                let boxes = laid.0.selection(pos(0), pos(map.run_len(run).unwrap()));
                assert!(boxes[0].top > last, "in order");
                last = boxes[boxes.len() - 1].top;
                let right = boxes.iter().map(|b| mm(b.right)).fold(0.0, f64::max);
                if mm(boxes[0].top) < pic.bottom {
                    assert!(right < pic.left - GAP + 0.1);
                } else {
                    wide += usize::from(right > 150.0);
                }
            }
            assert!(wide > 5, "{wide} items as wide as the page");
            assert!(laid.text("after").top > mm(last));
        },
    );
}

#[test]
fn what_is_not_text_starts_below_it() {
    lay(
        |asset| {
            json!([
                picture("one", asset, "right"),
                para("p1", "Short."),
                picture("two", asset, "left"),
                para("p2", "Short too."),
                block("eq", json!({"type": "equation", "latex": "a = b"})),
                block("ch", json!({"type": "chart", "chart": "arabic", "width": "half", "place": "right", "wrap": true})),
                para("p3", "Beside the chart."),
                {"id": "shaded", "format": {"shading": "#EEEEEE"}, "content": {"type": "paragraph",
                    "inlines": [{"type": "text", "text": "A shaded line."}]}},
                block("pb", json!({"type": "page_break"})),
                para("p4", "On the next page."),
            ])
        },
        |laid| {
            let (one, two) = (laid.placed("one"), laid.placed("two"));
            assert!(laid.text("p1").bottom < one.bottom);
            assert!(
                two.top > one.bottom + 2.0 && two.top < one.bottom + 8.0,
                "{one:?} {two:?}"
            );
            assert!(laid.text("p2").left > two.right);
            let eq = laid.figure("eq");
            assert!(
                eq.top > two.bottom && eq.top < two.bottom + 10.0,
                "{eq:?} {two:?}"
            );
            let chart = laid.figure("ch");
            near(chart.right - chart.left, 85.0, 0.1);
            assert!(laid.text("p3").right < chart.left - GAP);
            assert!(laid.text("shaded").bottom < chart.bottom);
            assert_eq!(laid.text("p4").page, 1);
        },
    );
}

/// A picture that doesn't fit goes to the next page with the heading above it
/// and the text beside it.
#[test]
fn it_keeps_to_one_page() {
    lay(
        |asset| {
            json!([
                para("fill", &WORDS.repeat(44)),
                block(
                    "h",
                    json!({"type": "heading", "level": 2, "inlines": [{"type": "text", "text": "Next"}]})
                ),
                picture("pic", asset, "right"),
                para("p", &WORDS.repeat(5)),
                picture("wide", asset, "center"),
            ])
        },
        |laid| {
            assert_eq!(laid.text("fill").page, 0);
            assert_eq!(laid.text("h").page, 1);
            let pic = laid.placed("pic");
            assert_eq!(pic.page, 1);
            assert!(laid.lines("p").iter().all(|l| l.page == 1));
            split(&laid, "p", pic);
            // In the middle nothing goes around it.
            near(laid.figure("wide").left, 62.5, 0.1);
        },
    );
}

/// Writes the PDF to the folder `DOCUGRID_PDF_OUT`, if it is set: CI has
/// veraPDF check it.
fn keep(name: &str, pdf: &[u8]) {
    if let Ok(dir) = std::env::var("DOCUGRID_PDF_OUT") {
        std::fs::write(std::path::Path::new(&dir).join(format!("{name}.pdf")), pdf).unwrap();
    }
}

/// The texts of the PDF/UA of one section of `blocks`, in the order they are
/// read in.
fn read_aloud(name: &str, blocks: impl FnOnce(&str) -> Value) -> Vec<String> {
    let (store, names) = report::assets();
    let v = json!({"schema_version": 1, "title": "Test", "sections": [
        {"id": "s", "master_page": "report-body", "blocks": blocks(&names[0])}]});
    let document = Document::from_json(&serde_json::to_vec(&v).unwrap()).unwrap();
    let (theme, charts) = (theme(), report::charts());
    let pdf = docugrid_typeset::render_document(
        Input {
            document: &document,
            theme: &theme,
            data: &NoData,
            charts: &charts,
            assets: &store,
            preset: ExportPreset::Digital,
            fonts: docugrid_typeset::pcfonts::DocFonts::none(),
        },
        &docugrid_typeset::DocumentOptions {
            pdf: docugrid_typeset::RenderOptions {
                conformance: docugrid_typeset::Conformance::PdfA2aAndUa1,
                created: docugrid_typeset::PdfDate {
                    year: 2026,
                    month: 12,
                    day: 29,
                    hour: 0,
                    minute: 0,
                    second: 0,
                },
            },
            timeout: Duration::from_secs(600),
            layers: docugrid_typeset::LayerOptions::default(),
        },
    )
    .expect("renders as PDF/UA");
    keep(name, &pdf.pdf);
    extract_tagged_text(&pdf.pdf)
        .expect("read back")
        .iter()
        .map(|b| b.text.trim().to_owned())
        .collect()
}

/// Checks that `text` has `needles` one after the other.
fn in_order(text: &[String], needles: &[&str]) {
    let at = |needle: &&str| {
        text.iter()
            .position(|t| t.contains(*needle))
            .unwrap_or_else(|| panic!("{needle:?} not tagged: {text:?}"))
    };
    let places: Vec<usize> = needles.iter().map(at).collect();
    assert!(places.is_sorted(), "{needles:?}: {places:?} in {text:?}");
}

#[test]
fn the_tagged_pdf_reads_the_picture_then_the_text() {
    let items: Vec<Value> = (0..9)
        .map(|n| json!({"inlines": [{"type": "text", "text": format!("Item {n} {WORDS}")}]}))
        .collect();
    let text = read_aloud("wrap-picture", |asset| {
        json!([
            para("before", "Before it."),
            picture("pic", asset, "right"),
            block(
                "list",
                json!({"type": "list", "ordered": false, "items": items})
            ),
            para("after", "After it."),
        ])
    });
    in_order(
        &text,
        &["Before it.", "The logo", "Item 0", "Item 8", "After it."],
    );
}

/// A paragraph in a box 60 mm wide with room inside of 4 mm; `more` is added
/// to its look.
fn boxed(id: &str, text: &str, more: Value) -> Value {
    let mut v = para(id, text);
    v["sidebar"] = json!({"width": 600, "inset": 40});
    for (key, value) in more.as_object().unwrap() {
        v["sidebar"][key] = value.clone();
    }
    v
}

#[test]
fn a_sidebar_stands_beside_the_paragraph_above_it() {
    lay(
        |_| {
            json!([
                para("before", "Before it."),
                para("p1", &WORDS.repeat(2)),
                boxed("s1", "In the box.", json!({"fill": "#EEF3F8"})),
                boxed("s2", &WORDS.repeat(2), json!({"fill": "#EEF3F8"})),
                para("p2", &WORDS.repeat(10)),
                block("pb", json!({"type": "page_break"})),
                {"id": "top", "format": {"space_before_pt": 30}, "content": {"type": "paragraph",
                    "inlines": [{"type": "text", "text": WORDS}]}},
                boxed("s3", "At the left.", json!({"side": "left"})),
                block("h", json!({"type": "heading", "level": 1, "inlines": [{"type": "text", "text": "Funding"}]})),
            ])
        },
        |laid| {
            let (first, second) = (laid.lines("s1"), laid.lines("s2"));
            near(first[0].left, 134.0, 0.5);
            assert!(second.len() > 3 && second.iter().all(|l| l.right <= 186.5));
            assert!(second[0].top > first[0].bottom);
            // Level with the paragraph above it, whose lines stop beside it.
            let p1 = laid.lines("p1");
            near(first[0].top - p1[0].top, 4.0, 0.5);
            assert!(p1.iter().all(|l| l.right < 130.0 - GAP + 0.1), "{p1:?}");
            assert!(p1[0].top - laid.text("before").bottom < 6.0);
            let foot = second.last().unwrap().bottom + 4.0;
            let (beside, below): (Vec<At>, Vec<At>) =
                laid.lines("p2").into_iter().partition(|l| l.top < foot);
            assert!(beside.iter().all(|l| l.right < 130.0) && below[1].right > 170.0);
            // Its space above holds at the top of the page, for both.
            let (top, s3) = (laid.lines("top"), laid.lines("s3"));
            assert_eq!((top[0].page, s3[0].page), (1, 1));
            near(s3[0].top - top[0].top, 4.0, 0.5);
            near(s3[0].left, 24.0, 0.5);
            near(top[0].left, 85.0, 0.5);
        },
    );
}

#[test]
fn a_box_without_room_or_text_beside_it_stands_in_the_text() {
    lay(
        |asset| {
            json!([
                para("p1", "Above it."),
                boxed("wide", "In a wide box.", json!({"width": 1400})),
                para("p2", "Below it."),
                picture("pic", asset, "center"),
                // Below a picture it stands beside the text below it.
                boxed(
                    "q",
                    "Quoted words.",
                    json!({"text": "quote", "line": {"color": "#123456", "width": 5}})
                ),
                para("p3", &WORDS.repeat(2)),
                para("p4", "Tall."),
                boxed("tall", &WORDS.repeat(60), json!({})),
                para("p5", "Last."),
            ])
        },
        |laid| {
            let wide = laid.text("wide");
            assert!(wide.top > laid.text("p1").bottom && wide.bottom < laid.text("p2").top);
            near(wide.left, 54.0, 0.5);
            let q = laid.lines("q")[0];
            assert!(q.top > laid.placed("pic").bottom);
            assert!(q.bottom - q.top > 1.2 * (wide.bottom - wide.top), "larger");
            assert!(laid.lines("p3")[0].right < 130.0 && laid.lines("p3")[0].top < q.bottom);
            // One taller than a page goes on over the next ones.
            let tall = laid.lines("tall");
            assert!(tall[0].top > laid.text("p4").bottom || tall[0].page > laid.text("p4").page);
            assert!(tall.last().unwrap().page > tall[0].page);
            assert!(tall.iter().all(|l| l.bottom < 297.0));
            let last = laid.text("p5");
            assert_eq!(last.page, tall.last().unwrap().page);
            assert!(last.top > tall.last().unwrap().bottom);
        },
    );
}

#[test]
fn a_box_is_read_after_the_paragraph_it_stands_beside() {
    let heading = |id: &str, level: u8, text: &str| {
        block(
            id,
            json!({"type": "heading", "level": level, "inlines": [{"type": "text", "text": text}]}),
        )
    };
    let text = read_aloud("wrap-sidebar", |_| {
        json!([
            heading("h1", 1, "Chapter"),
            // Goes on on the next page.
            para("fill", &WORDS.repeat(38)),
            para(
                "p1",
                &format!("Beside starts. {} Beside ends.", WORDS.repeat(9))
            ),
            boxed("s1", "The box starts.", json!({})),
            boxed("s2", "The box ends.", json!({})),
            para("p2", "After the box."),
            boxed("k1", "42%", json!({"text": "key_figure"})),
            boxed("k2", "of deposits", json!({"text": "key_figure"})),
            heading("h2", 2, "Next"),
            boxed("n", "Beside a heading.", json!({"side": "left"})),
            para("p3", &WORDS.repeat(3)),
        ])
    });
    in_order(
        &text,
        &[
            "Chapter",
            "Beside starts.",
            "The box starts.",
            "The box ends.",
            "After the box.",
            "42%",
            "of deposits",
            "Next",
            "Beside a heading.",
        ],
    );
    assert!(
        text.iter()
            .any(|t| t.contains("Beside starts.") && t.contains("Beside ends.")),
        "one paragraph: {text:?}"
    );
}

/// Phase 14: a picture cropped, with a border and turned takes the room it
/// needs once turned, and its box on the pages comes with its own size.
#[test]
fn text_goes_around_a_turned_picture() {
    lay(
        |asset| {
            // 85 mm wide and 42.5 mm high; its right half is cut away.
            let mut pic = picture("pic", asset, "right");
            pic["content"]["crop"] = json!({"left": 0, "top": 0, "right": 500, "bottom": 0});
            pic["content"]["width"] = json!(25);
            pic["content"]["border"] = json!({"color": "#112233", "width": 10});
            let mut askew = pic.clone();
            askew["id"] = json!("askew");
            askew["content"]["rotate"] = json!(30);
            let mut upright = picture("upright", asset, "right");
            upright["content"]["rotate"] = json!(90);
            json!([
                pic,
                para("p1", &WORDS.repeat(14)),
                askew,
                para("p2", &WORDS.repeat(14)),
                upright,
                para("p3", &WORDS.repeat(16)),
            ])
        },
        |laid| {
            let size = |f: At| (f.right - f.left, f.bottom - f.top);
            let pic = laid.figure("pic");
            near(pic.right, 189.5, 0.1);
            near(size(pic).0, 41.5, 0.1);
            near(size(pic).1, 41.5, 0.1);
            let askew = laid.figure("askew");
            near(size(askew).0, 41.5 * (0.866 + 0.5), 0.1);
            let upright = laid.figure("upright");
            near(size(upright).0, 42.5, 0.1);
            near(size(upright).1, 85.0, 0.1);
            near(upright.right, 190.0, 0.1);
            for (id, text, room) in [
                ("pic", "p1", 42.5),
                ("askew", "p2", 58.0),
                ("upright", "p3", 42.5),
            ] {
                let (beside, below) = split(&laid, text, laid.placed(id));
                assert!(beside.len() > 2 && below.len() > 2, "{id}");
                near(beside[1].left, 20.0, 0.5);
                assert!(
                    beside.iter().all(|l| l.right < 190.0 - room - GAP + 0.1),
                    "{id}"
                );
            }
            let own = |id: &str| {
                let block = BlockId::new(id).unwrap();
                laid.0.block_boxes(&[block]).remove(0).own
            };
            assert_eq!(own("pic"), None);
            let [w, h] = own("upright").unwrap();
            near(w * 25.4 / 72.0, 85.0, 0.1);
            near(h * 25.4 / 72.0, 42.5, 0.1);
        },
    );
}

/// In a free-layout frame a turned picture is as wide as the frame, also when
/// it is wider than that before it is turned.
#[test]
fn a_turned_picture_fills_its_frame() {
    lay_section(
        |asset| {
            let mut pic = picture("pic", asset, "center");
            pic["content"]["width"] = json!(100);
            pic["content"]["rotate"] = json!(270);
            json!({"id": "s", "master_page": "report-body", "blocks": [pic],
                "canvas": {"pages": [{"frames": [{"id": "f", "rect": {"x": 500, "y": 300, "w": 400, "h": 900},
                    "content": {"type": "blocks", "blocks": ["pic"]}}]}]}})
        },
        |laid| {
            let pic = laid.figure("pic");
            near(pic.left, 50.0, 0.1);
            near(pic.right, 90.0, 0.1);
            near(pic.top, 30.0, 0.1);
            near(pic.bottom, 110.0, 0.1);
        },
    );
}
