//! A synthetic multilingual corporate report used by the Phase 3 tests and
//! the exit-gate example: cover, front matter with generated lists, body
//! sections in English, Bangla and Arabic, data pills, tables (some wide),
//! charts, images, equations, footnotes and cross-references.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::io::Cursor;

use docugrid_ast::Document;
use docugrid_charts::ChartSet;
use docugrid_media::{AssetStore, ImportOptions};
use docugrid_typeset::{
    CellAlign, CellEdge, CellEdges, CellLine, CellSpan, CellStyle, CellVAlign, ColumnAlign,
    DocumentData, Merges, TableColumn, TableData,
};
use serde_json::{Value, json};

/// Fixed data standing in for the calculation workbook.
#[derive(Debug, Default)]
pub struct Fixture {
    pub pills: BTreeMap<String, String>,
    pub tables: BTreeMap<String, TableData>,
    pub series: BTreeMap<String, Vec<f64>>,
}

impl DocumentData for Fixture {
    fn pill(&self, reference: &str) -> Option<String> {
        self.pills.get(reference).cloned()
    }
    fn table(&self, name: &str) -> Option<TableData> {
        self.tables.get(name).cloned()
    }
    fn series(&self, reference: &str) -> Option<Vec<f64>> {
        self.series.get(reference).cloned()
    }
}

/// A table with borders, text colours and vertical alignment set in Calc:
/// a line under the names, dots between columns, and a total between a thin
/// line and a double one.
fn looks() -> TableData {
    let edge = |line, color: Option<&str>| {
        Some(CellEdge {
            line,
            color: color.map(Into::into),
        })
    };
    let row = |edges: CellEdges, valign, color: Option<&str>| {
        vec![
            CellStyle {
                edges,
                valign,
                color: color.map(Into::into),
                ..CellStyle::default()
            };
            3
        ]
    };
    let mut plain = row(CellEdges::default(), Some(CellVAlign::Middle), None);
    plain[0].edges.right = edge(CellLine::Dotted, None);
    plain[2].edges.left = edge(CellLine::Double, Some("#C00000"));
    let names = CellEdges {
        bottom: edge(CellLine::Medium, Some("#0B3D6B")),
        ..CellEdges::default()
    };
    let total = CellEdges {
        top: edge(CellLine::Thin, None),
        bottom: edge(CellLine::Double, None),
        ..CellEdges::default()
    };
    let bottom = row(
        CellEdges::default(),
        Some(CellVAlign::Bottom),
        Some("#C00000"),
    );
    let cells = |c: [&str; 3]| c.map(str::to_owned).to_vec();
    TableData {
        columns: vec![
            TableColumn {
                header: "Item".into(),
                align: ColumnAlign::Start,
            },
            TableColumn {
                header: "2025".into(),
                align: ColumnAlign::End,
            },
            TableColumn {
                header: "2026".into(),
                align: ColumnAlign::End,
            },
        ],
        rows: vec![
            cells([
                "Loans and advances to customers, net of provisions held against them",
                "1,000.0",
                "1,100.0",
            ]),
            cells([
                "Placements with other banks and financial institutions at home and abroad",
                "(50.0)",
                "(75.0)",
            ]),
            cells(["Total", "950.0", "1,025.0"]),
        ],
        styles: vec![plain, bottom, row(total, None, None)],
        header_styles: row(names, None, Some("#0B3D6B")),
        merges: Merges::default(),
        places: None,
    }
}

/// `Looks` with merged cells: the two years' names, a title over the whole
/// first row, the first column of the two rows after it, and two numbers of
/// a fourth row.
fn merged() -> TableData {
    let mut t = looks();
    let cells = |c: [&str; 3]| c.map(str::to_owned).to_vec();
    t.rows = vec![
        cells([
            "Assets of the bank and of all its subsidiaries together",
            "",
            "",
        ]),
        cells(["Loans and advances", "1,000.0", "1,100.0"]),
        cells(["", "(50.0)", "(75.0)"]),
        cells(["Total", "1,975.0", ""]),
    ];
    t.columns[1].header = "Two years".into();
    let mut plain = vec![CellStyle::default(); 3];
    // A line over one of the two cells below the title.
    plain[2].edges.top = Some(CellEdge {
        line: CellLine::Thick,
        color: None,
    });
    let total = t.styles[2].clone();
    t.styles = vec![vec![CellStyle::default(); 3], plain, vec![], total];
    let span = |row, col, rows, cols| CellSpan {
        row,
        col,
        rows,
        cols,
    };
    t.merges = Merges::new([
        span(0, 1, 1, 2),
        span(1, 0, 1, 3),
        span(2, 0, 2, 1),
        span(4, 1, 1, 2),
    ]);
    t
}

pub fn fixture() -> Fixture {
    let mut f = Fixture::default();
    for (k, v) in [
        ("Capital[TierTotal]", "1,250.50"),
        ("Capital[RWA]", "8,450.00"),
        ("Summary!C2", "14.8%"),
        ("Liquidity[LCR]", "148.2%"),
        ("Deposits[Total]", "৳ 52,310 crore"),
    ] {
        f.pills.insert(k.into(), v.into());
    }
    f.series.insert(
        "Capital[Quarters]".into(),
        vec![11.2, 11.9, 12.4, 12.1, 13.3, 14.8],
    );
    let col = |h: &str, a: ColumnAlign| TableColumn {
        header: h.into(),
        align: a,
    };
    f.tables.insert(
        "Balances".into(),
        TableData {
            columns: vec![
                col("Item", ColumnAlign::Start),
                col("2025", ColumnAlign::End),
                col("2026", ColumnAlign::End),
                col("Change", ColumnAlign::End),
            ],
            rows: (0..14)
                .map(|i| {
                    vec![
                        ["Cash", "Loans", "Deposits", "Bonds", "Equity", "Other"][i % 6]
                            .to_string()
                            + &format!(" {}", i + 1),
                        format!("{:.1}", 1000.0 + i as f64 * 37.5),
                        format!("{:.1}", 1100.0 + i as f64 * 41.25),
                        format!("{:+.1}%", (i as f64 - 6.0) * 1.3),
                    ]
                })
                .collect(),
            // The first row bold on a fill, the second italic and centred.
            styles: vec![
                vec![
                    CellStyle {
                        bold: true,
                        fill: Some("#DDEBF7".into()),
                        ..CellStyle::default()
                    };
                    4
                ],
                vec![
                    CellStyle {
                        italic: true,
                        align: Some(CellAlign::Center),
                        ..CellStyle::default()
                    };
                    4
                ],
            ],
            // A filled header, as Calc's header formatting gives.
            header_styles: vec![
                CellStyle {
                    fill: Some("#FCE7F3".into()),
                    ..CellStyle::default()
                };
                4
            ],
            merges: Merges::default(),
            places: None,
        },
    );
    f.tables.insert("Looks".into(), looks());
    f.tables.insert("Merged".into(), merged());
    let months = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mut columns = vec![col("Branch / ব্যাংক শাখা", ColumnAlign::Start)];
    columns.extend(months.iter().map(|m| col(m, ColumnAlign::End)));
    columns.push(col("Total", ColumnAlign::End));
    f.tables.insert(
        "Monthly".into(),
        TableData {
            columns,
            rows: (0..30)
                .map(|r| {
                    let mut row = vec![format!("Branch {:02} শাখা", r + 1)];
                    let mut total = 0.0;
                    for m in 0..12 {
                        let v = 100.0 + ((r * 7 + m * 13) % 50) as f64 * 3.25;
                        total += v;
                        row.push(format!("{v:.2}"));
                    }
                    row.push(format!("{total:.2}"));
                    row
                })
                .collect(),
            styles: Vec::new(),
            header_styles: Vec::new(),
            merges: Merges::default(),
            places: None,
        },
    );
    f
}

pub fn charts() -> ChartSet {
    let cats = json!(["Q1", "Q2", "Q3", "Q4"]);
    let v = json!({
        "charts": {
            "deposits": {"kind": "bar", "title": "Deposits by quarter", "categories": cats,
                "series": [{"name": "2025", "values": [10, 12, 14, 15]}, {"name": "2026", "values": [11, 13, 16, 18]}]},
            "nim": {"kind": "line", "title": "Net interest margin", "categories": cats,
                "series": [{"name": "NIM %", "values": [3.1, 3.3, 3.2, 3.5]}]},
            "mix": {"kind": "donut", "title": "Loan mix / ঋণের মিশ্রণ", "categories": ["Corporate", "SME", "Retail"],
                "series": [{"name": "Share", "values": [55, 25, 20]}]},
            "combo": {"kind": "dual_axis_combo", "title": "Volume and margin", "categories": cats,
                "series": [{"name": "Volume", "values": [100, 120, 130, 150]},
                           {"name": "Margin", "values": [3.1, 3.0, 3.4, 3.6], "axis": "right"}]},
            "bridge": {"kind": "waterfall", "title": "Profit bridge", "categories": ["Start", "Income", "Costs", "End"],
                "series": [{"name": "Profit", "values": [100, 40, -25, 115]}], "totals": [0, 3]},
            "arabic": {"kind": "horizontal_bar", "title": "الودائع حسب المنطقة", "categories": ["الشمال", "الجنوب", "الشرق"],
                "series": [{"name": "2026", "values": [40, 35, 25]}]}
        }
    });
    ChartSet::from_json(&serde_json::to_vec(&v).unwrap()).expect("charts")
}

/// A logo (vector track), a photo (JPEG track) and a screenshot (PNG track).
pub fn assets() -> (AssetStore, [String; 3]) {
    use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
    let enc = |img: &DynamicImage, f: ImageFormat| {
        let mut out = Vec::new();
        DynamicImage::ImageRgb8(img.to_rgb8())
            .write_to(&mut Cursor::new(&mut out), f)
            .unwrap();
        out
    };
    let mut logo = RgbImage::from_pixel(240, 120, Rgb([255, 255, 255]));
    for (x, y, p) in logo.enumerate_pixels_mut() {
        let (dx, dy) = (x as i32 - 60, y as i32 - 60);
        if dx * dx + dy * dy < 45 * 45 {
            *p = Rgb([11, 61, 107]);
        } else if (120..230).contains(&x) && (40..80).contains(&y) {
            *p = Rgb([200, 30, 40]);
        }
    }
    let mut seed = 7u32;
    let photo = RgbImage::from_fn(1800, 1200, |x, y| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let n = (seed >> 16) as u8 % 30;
        Rgb([
            ((x * 200 / 1800) as u8).saturating_add(n),
            ((y * 180 / 1200) as u8).saturating_add(n),
            (120u8).saturating_add(n),
        ])
    });
    let shot = RgbImage::from_fn(900, 560, |x, y| {
        let panel = (x / 60 + y / 40 * 15) as u8;
        if y % 40 == 20 && x % 60 < 45 {
            Rgb([30, 30, 30])
        } else {
            Rgb([
                panel.wrapping_mul(11),
                panel.wrapping_mul(17),
                panel.wrapping_mul(23),
            ])
        }
    });
    let mut store = AssetStore::new();
    let opts = ImportOptions::default();
    let a = docugrid_media::import(
        &enc(&DynamicImage::ImageRgb8(logo), ImageFormat::Png),
        &ImportOptions {
            track: Some(docugrid_media::Track::Vector),
            ..ImportOptions::default()
        },
    )
    .unwrap();
    let b = docugrid_media::import(
        &enc(&DynamicImage::ImageRgb8(photo), ImageFormat::Jpeg),
        &opts,
    )
    .unwrap();
    let c = docugrid_media::import(
        &enc(&DynamicImage::ImageRgb8(shot), ImageFormat::Png),
        &opts,
    )
    .unwrap();
    let names = [store.insert(a), store.insert(b), store.insert(c)];
    (store, names)
}

fn t(s: &str) -> Value {
    json!({"type": "text", "text": s})
}

fn para(id: String, lang: Option<&str>, inlines: Vec<Value>) -> Value {
    let mut b = json!({"id": id, "content": {"type": "paragraph", "inlines": inlines}});
    if let Some(l) = lang {
        b["lang"] = json!(l);
        if l == "ar" {
            b["dir"] = json!("rtl");
        }
    }
    b
}

const EN: &str = "The bank's liquidity position remained strong throughout the quarter, supported by stable retail deposits and disciplined growth in corporate lending. Management continues to monitor concentration risk, interest-rate sensitivity and the maturity profile of wholesale funding against the limits approved by the Board.";
const BN: &str = "ত্রৈমাসিক জুড়ে ব্যাংকের তারল্য অবস্থান শক্তিশালী ছিল, যা স্থিতিশীল খুচরা আমানত এবং কর্পোরেট ঋণে শৃঙ্খলাবদ্ধ প্রবৃদ্ধি দ্বারা সমর্থিত। ব্যবস্থাপনা পর্ষদ অনুমোদিত সীমার বিপরীতে ঝুঁকি পর্যবেক্ষণ অব্যাহত রেখেছে।";
const AR: &str = "ظل وضع السيولة لدى البنك قوياً طوال الربع، مدعوماً بودائع التجزئة المستقرة والنمو المنضبط في الإقراض للشركات. وتواصل الإدارة مراقبة مخاطر التركز وحساسية أسعار الفائدة.";

/// A report of about `chapters` × 6 pages.
pub fn report(chapters: usize, images: &[String; 3]) -> Document {
    let mut sections = Vec::new();
    sections.push(json!({"id": "cover", "master_page": "cover", "blocks": [
        {"id": "cover-logo", "content": {"type": "image", "asset": images[0], "alt": "DocuGrid Bank logo"}},
        para("cover-sub".into(), None, vec![t("Annual Treasury and Liquidity Report 2026")]),
        para("cover-bn".into(), Some("bn"), vec![t("বার্ষিক ট্রেজারি ও তারল্য প্রতিবেদন ২০২৬")]),
        para("cover-ar".into(), Some("ar"), vec![t("التقرير السنوي للخزينة والسيولة ٢٠٢٦")])
    ]}));
    sections.push(
        json!({"id": "front", "master_page": "front-matter", "title": "Contents", "blocks": []}),
    );
    for c in 0..chapters {
        let id = |s: &str| format!("c{c}-{s}");
        let wide_chart = ["mix", "combo", "bridge", "arabic"][c % 4];
        let photo = images[1 + c % 2].clone();
        let mut blocks = vec![
            json!({"id": id("h"), "content": {"type": "heading", "level": 1, "inlines": [t(&format!("Chapter {}: Liquidity and funding", c + 1))]}}),
            para(
                id("p1"),
                None,
                vec![
                    t(EN),
                    t(" The liquidity coverage ratio was "),
                    json!({"type": "data_pill", "reference": "Liquidity[LCR]"}),
                    t(" at year end"),
                    json!({"type": "footnote", "inlines": [t("Measured under Bangladesh Bank guidelines.")]}),
                    t(". See "),
                    json!({"type": "cross_ref", "target": id("tab")}),
                    t(" and "),
                    json!({"type": "cross_ref", "target": id("eq")}),
                    t("."),
                ],
            ),
            para(
                id("p2"),
                Some("bn"),
                vec![
                    t(BN),
                    t(" মোট আমানত "),
                    json!({"type": "data_pill", "reference": "Deposits[Total]"}),
                    t("।"),
                ],
            ),
            para(id("p3"), Some("ar"), vec![t(AR)]),
            json!({"id": id("h2"), "content": {"type": "heading", "level": 2, "inlines": [t("Capital adequacy")]}}),
            json!({"id": id("eq"), "content": {"type": "equation", "latex": r"\text{CAR} = \frac{\text{Tier 1} + \text{Tier 2}}{\text{RWA}} = \frac{ {{Capital[TierTotal]}} }{ {{Capital[RWA]}} } = {{Summary!C2}}"}}),
            para(
                id("p4"),
                None,
                vec![
                    t("The ratio "),
                    json!({"type": "math", "latex": r"\alpha = \sum_{i=1}^{n} w_i r_i"}),
                    t(" stays within appetite. "),
                    t(EN),
                ],
            ),
            json!({"id": id("tab"), "content": {"type": "table", "table": "Balances", "layout": "repeat_header", "caption": [t("Balance sheet summary")]}}),
            para(id("p5"), None, vec![t(EN), t(" "), t(EN)]),
            json!({"id": id("ch1"), "content": {"type": "chart", "chart": "deposits", "width": "half", "caption": [t("Deposits")]}}),
            json!({"id": id("ch2"), "content": {"type": "chart", "chart": "nim", "width": "half", "caption": [t("Net interest margin")]}}),
            json!({"id": id("h3"), "content": {"type": "heading", "level": 2, "inlines": [t("Funding mix / তহবিল মিশ্রণ")]}}),
            json!({"id": id("ch3"), "content": {"type": "chart", "chart": wide_chart, "caption": [t("Funding and profitability")]}}),
            para(id("p6"), Some("bn"), vec![t(BN), t(" "), t(BN)]),
            json!({"id": id("img"), "content": {"type": "image", "asset": photo, "alt": "Branch network illustration", "caption": [t("Branch network")]}}),
            para(id("p7"), Some("ar"), vec![t(AR), t(" "), t(AR)]),
            para(id("p8"), None, vec![t(EN)]),
        ];
        if c % 5 == 0 {
            blocks.push(json!({"id": id("wide"), "content": {"type": "table", "table": "Monthly", "layout": "auto_landscape", "caption": [t("Monthly deposits by branch")]}}));
        }
        blocks.push(para(id("p9"), None, vec![t(EN), t(" "), t(EN)]));
        blocks.push(json!({"id": id("q"), "content": {"type": "paragraph", "style": "callout", "inlines": [t("Key message: funding remains diversified and stable.")]}}));
        sections.push(json!({"id": format!("s{c}"), "master_page": "report-body", "title": format!("Chapter {}", c + 1), "blocks": blocks}));
    }
    let doc = json!({"schema_version": 1, "title": "Annual Treasury Report 2026", "sections": sections, "comments": []});
    let bytes = serde_json::to_vec(&doc).unwrap();
    // The app reads a report from its file's bytes: this tree of a long one
    // (several times its size) must not count as memory that the app needs.
    drop(doc);
    Document::from_json(&bytes).expect("valid fixture document")
}
