//! Phase WP session 2: headers and footers of the first page and of even
//! pages, margins that mirror on facing pages, the date and a logo. A page
//! comes out the same laid out whole, in pieces (long reports) and live (a
//! section at a time).
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "support/report.rs"]
mod report;

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use docugrid_typeset::figcache::FigureCache;
use docugrid_typeset::live::LiveLayout;
use docugrid_typeset::theme::{
    Band, Binding, BindingSide, DateStyle, Day, Edge, Margins, MasterPage, PageBorder, Running,
    RunningPair, RunningPart,
};
use docugrid_typeset::{
    DocumentData, ExportPreset, Input, Job, JobOutput, LocalRunner, Runner, TableData, Theme,
    chunks, pcfonts::DocFonts, prepare,
};
use serde_json::json;
use typst::layout::{Frame, FrameItem};

/// Data with a day of its own, so that the pages are always the same.
struct Dated;

impl DocumentData for Dated {
    fn pill(&self, _: &str) -> Option<String> {
        None
    }
    fn table(&self, _: &str) -> Option<TableData> {
        None
    }
    fn today(&self) -> Option<Day> {
        Some(Day {
            year: 2026,
            month: 12,
            day: 4,
        })
    }
}

fn words(text: &str) -> Vec<RunningPart> {
    vec![RunningPart::Text { text: text.into() }]
}

const BAND_MM: f64 = 4.0;

/// Report Body with everything different, bound at `side`.
fn theme(logo: &str, side: BindingSide) -> Theme {
    let mut theme = Theme::default();
    let page = theme.master_pages.get_mut("report-body").unwrap();
    page.margins = Margins {
        top: 25.0,
        bottom: 20.0,
        left: 20.0,
        right: 15.0,
    };
    page.binding = Binding {
        width_mm: 10.0,
        side,
    };
    page.mirror_margins = true;
    // Along the outer edge, and round the page with the binding left free.
    page.background.band = Some(Band {
        edge: Edge::Right,
        width_mm: BAND_MM,
        color: "#0B3D6B".into(),
    });
    page.border = Some(PageBorder {
        distance_mm: 6.0,
        ..PageBorder::default()
    });
    page.header.start = words("ODD");
    page.header.end = vec![RunningPart::Date {
        style: DateStyle::Long,
    }];
    page.first_page = Some(RunningPair {
        header: Running {
            start: vec![RunningPart::Picture {
                asset: serde_json::from_value(json!(logo)).unwrap(),
                height_mm: 12,
            }],
            ..Running::default()
        },
        footer: Running::default(),
    });
    page.even_pages = Some(RunningPair {
        header: Running {
            end: words("EVEN"),
            ..Running::default()
        },
        footer: page.footer.clone(),
    });
    theme.validate().unwrap();
    let json = theme.to_json().unwrap();
    assert_eq!(Theme::from_json(&json).unwrap(), theme);
    theme
}

/// A cover of one page, then two sections of about three pages, the second
/// in columns with a line between them.
fn document() -> docugrid_ast::Document {
    let text = "Deposits rose in the quarter while the loan book held steady. ".repeat(9);
    let blocks = |s: &str| {
        (0..14)
            .map(|n| {
                json!({"id": format!("{s}-p{n}"), "content": {"type": "paragraph",
                    "inlines": [{"type": "text", "text": format!("Start {text}")}]}})
            })
            .collect::<Vec<_>>()
    };
    // A long report can be cut into pieces here without moving a line.
    let mut a = blocks("a");
    a.insert(7, json!({"id": "a-br", "content": {"type": "page_break"}}));
    let v = json!({"schema_version": 1, "title": "Facing", "comments": [], "sections": [
        {"id": "cover", "master_page": "cover", "blocks": [
            {"id": "c", "content": {"type": "paragraph", "inlines": [{"type": "text", "text": "Cover"}]}}]},
        {"id": "a", "master_page": "report-body", "blocks": a},
        {"id": "b", "master_page": "report-body",
            "columns": {"count": 2, "gap_mm": 8, "line": true}, "blocks": blocks("b")}
    ]});
    docugrid_ast::Document::from_json(&serde_json::to_vec(&v).unwrap()).unwrap()
}

static BUDGET: Mutex<()> = Mutex::new(());

/// The pages as SVG and how many pieces they were laid out in.
fn pages(input: Input<'_>, budget: usize) -> (Vec<String>, usize) {
    let _alone = BUDGET.lock().unwrap_or_else(PoisonError::into_inner);
    chunks::set_piece_bytes(budget);
    let (prepared, _) = prepare(input, None, false).unwrap();
    chunks::set_piece_bytes(0);
    let pieces = prepared.chunks.as_ref().map_or(1, |c| c.pieces.len());
    let job = Job::Preview { max_pages: 50 };
    let out = LocalRunner
        .run(prepared, &job, Duration::from_secs(120))
        .unwrap();
    let JobOutput::Preview { pages, .. } = out else {
        panic!("not a preview")
    };
    (pages, pieces)
}

/// The left edges in mm of the rectangles `width` mm wide on a page.
fn rectangles(frame: &Frame, x: f64, width: f64, out: &mut Vec<f64>) {
    for (pos, item) in frame.items() {
        let at = x + pos.x.to_mm();
        match item {
            FrameItem::Group(g) => {
                rectangles(&g.frame, at + g.transform.tx.to_mm(), width, out);
            }
            FrameItem::Shape(s, _) => {
                let r = s.geometry.bbox(None);
                if ((r.max.x - r.min.x).to_mm() - width).abs() < 0.5 {
                    out.push(at + r.min.x.to_mm());
                }
            }
            _ => {}
        }
    }
}

/// The text of a page, each piece with its left edge in mm, and the left
/// edge and size of each picture.
fn read(frame: &Frame, x: f64, out: &mut Vec<(String, f64)>, pictures: &mut Vec<[f64; 3]>) {
    for (pos, item) in frame.items() {
        let at = x + pos.x.to_mm();
        match item {
            FrameItem::Group(g) => read(&g.frame, at + g.transform.tx.to_mm(), out, pictures),
            FrameItem::Text(t) => out.push((t.text.to_string(), at)),
            FrameItem::Image(_, size, _) => pictures.push([at, size.x.to_mm(), size.y.to_mm()]),
            _ => {}
        }
    }
}

#[test]
fn facing_pages_are_the_same_whole_in_pieces_and_live() {
    std::thread::Builder::new()
        .stack_size(docugrid_typeset::job::STACK_SIZE)
        .spawn(|| {
            for side in [BindingSide::Left, BindingSide::Right] {
                check(side);
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

fn check(side: BindingSide) {
    let (assets, names) = report::assets();
    let theme = theme(&names[0], side);
    let document = document();
    let charts = docugrid_charts::ChartSet::default();
    let input = Input {
        document: &document,
        theme: &theme,
        data: &Dated,
        charts: &charts,
        assets: &assets,
        preset: ExportPreset::Digital,
        fonts: DocFonts::none(),
    };
    let (whole, one) = pages(input, 0);
    assert_eq!(one, 1);
    // Small enough that a piece starts on an even page and inside a section.
    let (pieced, many) = pages(input, 6 * 1024);
    assert!(many >= 3, "{many} pieces");
    assert_eq!(pieced.len(), whole.len());

    let first = docugrid_typeset::prepare_live(input, &mut FigureCache::new()).unwrap();
    let mut live = LiveLayout::new(first.prepared.clone());
    live.update(&first.prepared.markup, first.text.clone())
        .unwrap();
    // The next key starts from that layout and settles at once.
    let again = live.update(&first.prepared.markup, first.text).unwrap();
    assert_eq!((again.passes, again.pieces_laid_out), (1, 0));
    for (n, page) in whole.iter().enumerate() {
        assert!(
            live.page_svg(n).as_ref() == Some(page),
            "live page {} differs ({side:?})",
            n + 1
        );
        assert!(pieced[n] == *page, "page {} in pieces ({side:?})", n + 1);
    }

    // What the pages show.
    let laid_out = live.document().unwrap().pages();
    assert_eq!(laid_out.len(), whole.len());
    let map: Vec<_> = laid_out
        .iter()
        .map(|p| {
            let (mut text, mut pictures) = (Vec::new(), Vec::new());
            read(&p.frame, 0.0, &mut text, &mut pictures);
            (text, pictures)
        })
        .collect();
    let mut firsts = 0;
    for (n, (text, pictures)) in map.iter().enumerate().skip(1) {
        let has = |t: &str| text.iter().any(|(s, _)| s.trim() == t);
        let even = n % 2 == 1;
        if let [[x, w, h]] = pictures[..] {
            firsts += 1;
            assert!(!has("ODD") && !has("EVEN"), "page {}", n + 1);
            assert!((h - 12.0).abs() < 0.1 && w > 5.0, "{w} x {h}");
            assert!((x - left_mm(side, even)).abs() < 0.1, "{x}");
        } else {
            assert_eq!(has("EVEN"), even, "page {}", n + 1);
            assert_eq!(has("ODD"), !even, "page {}", n + 1);
            assert_eq!(has("4 December 2026"), !even, "{text:?}");
        }
        let edge = text.iter().map(|(_, x)| *x).fold(f64::MAX, f64::min);
        assert!(
            (edge - left_mm(side, even)).abs() < 0.6,
            "page {}: {edge}",
            n + 1
        );
    }
    assert_eq!(firsts, 2, "one first page in each section");

    // The band is at the outer edge, and the border stands 6 mm from the
    // paper's edge, 16 mm where it is bound.
    for (n, page) in laid_out.iter().enumerate().skip(1) {
        let bound_left = left_mm(side, n % 2 == 1) > 20.0;
        let found = |width: f64| {
            let mut out = Vec::new();
            rectangles(&page.frame, 0.0, width, &mut out);
            out
        };
        let near = |x: &f64, want: f64| (x - want).abs() < 0.5;
        let band = if bound_left { 210.0 - BAND_MM } else { 0.0 };
        let border = if bound_left { 16.0 } else { 6.0 };
        assert!(
            found(BAND_MM).iter().any(|x| near(x, band)),
            "page {}",
            n + 1
        );
        let frames = found(210.0 - 22.0);
        assert!(
            frames.iter().any(|x| near(x, border)),
            "page {}: {frames:?}",
            n + 1
        );
    }
}

/// The left margin of an odd or even page: 30 mm at the bound edge, 15 mm
/// at the other.
fn left_mm(side: BindingSide, even: bool) -> f64 {
    if (side == BindingSide::Left) == even {
        15.0
    } else {
        30.0
    }
}

#[test]
fn dates_are_written_in_their_style() {
    let day = Dated.today().unwrap();
    let written = |s: DateStyle| s.write(day);
    assert_eq!(written(DateStyle::Long), "4 December 2026");
    assert_eq!(written(DateStyle::Short), "4 Dec 2026");
    assert_eq!(written(DateStyle::Numeric), "04/12/2026");
    assert_eq!(written(DateStyle::Iso), "2026-12-04");
    assert_eq!(written(DateStyle::Month), "December 2026");
    assert_eq!(written(DateStyle::Bangla), "৪ ডিসেম্বর ২০২৬");
}

#[test]
fn a_picture_keeps_to_its_margin_and_the_text_width() {
    let mut page: MasterPage = Theme::default().master_pages["report-body"].clone();
    page.margins.top = 20.0;
    // 14 of the 20 mm are the header's.
    assert!((page.running_picture_width_mm(40, false, (200, 100)) - 28.0).abs() < 1e-9);
    assert!((page.running_picture_width_mm(10, false, (200, 100)) - 20.0).abs() < 1e-9);
    let wide = page.running_picture_width_mm(10, false, (9000, 100));
    assert!((wide - page.text_width_mm()).abs() < 1e-9);
    page.header.start = vec![RunningPart::Picture {
        asset: serde_json::from_value(json!(format!("{}.png", "a".repeat(64)))).unwrap(),
        height_mm: 2,
    }];
    let mut theme = Theme::default();
    theme.master_pages.insert("report-body".into(), page);
    assert!(theme.validate().is_err(), "too small");
}
