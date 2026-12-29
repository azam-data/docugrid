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
    std::thread::Builder::new()
        .stack_size(docugrid_typeset::job::STACK_SIZE)
        .spawn(move || {
            let (store, names) = report::assets();
            let v = json!({"schema_version": 1, "title": "Test", "sections": [
                {"id": "s", "master_page": "report-body", "blocks": blocks(&names[0])}]});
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

#[test]
fn the_tagged_pdf_reads_the_picture_then_the_text() {
    let (store, names) = report::assets();
    let items: Vec<Value> = (0..9)
        .map(|n| json!({"inlines": [{"type": "text", "text": format!("Item {n} {WORDS}")}]}))
        .collect();
    let v = json!({"schema_version": 1, "title": "Test", "sections": [
    {"id": "s", "master_page": "report-body", "blocks": [
        para("before", "Before it."),
        picture("pic", &names[0], "right"),
        block("list", json!({"type": "list", "ordered": false, "items": items})),
        para("after", "After it."),
    ]}]});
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
    let text: Vec<String> = extract_tagged_text(&pdf.pdf)
        .expect("read back")
        .iter()
        .map(|b| b.text.trim().to_owned())
        .collect();
    let at = |needle: &str| {
        text.iter()
            .position(|t| t.contains(needle))
            .unwrap_or_else(|| panic!("{needle:?} not tagged: {text:?}"))
    };
    assert!(at("Before it.") < at("The logo") && at("The logo") < at("Item 0"));
    assert!(at("Item 0") < at("Item 8") && at("Item 8") < at("After it."));
}
