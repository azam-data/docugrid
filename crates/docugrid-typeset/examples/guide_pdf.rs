//! The user guide as a PDF (Phase 6 part 5c), made by DocuGrid's own
//! engine from the same pages the Help panel shows, so the two never
//! differ. The portable zip ships it as "DocuGrid User Guide.pdf", and CI
//! checks it with veraPDF (PDF/A-2a and PDF/UA-1) like any export.
//!
//! `cargo run --release -p docugrid-typeset --example guide_pdf -- out.pdf`
//!
//! Reads apps/desktop/frontend/src/guidepages.js (built from docs/guide by
//! scripts/build-guide.mjs) and the pictures in docs/guide/img.
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../tests/support/report.rs"]
mod report;

use std::path::{Path, PathBuf};
use std::time::Duration;

use docugrid_ast::Document;
use docugrid_charts::ChartSet;
use docugrid_media::{AssetStore, ImportOptions};
use docugrid_typeset::{
    Conformance, DocumentOptions, ExportPreset, Input, LayerOptions, PdfDate, RenderOptions,
    render_document,
};
use serde_json::{Value, json};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The guide data from the generated module (`export const GUIDE = {...};`).
fn guide() -> Value {
    let path = repo().join("apps/desktop/frontend/src/guidepages.js");
    let js = std::fs::read_to_string(&path).expect("guidepages.js (run npm run build first)");
    let start = js.find("= ").expect("export const GUIDE = ") + 2;
    let body = js[start..].trim_end().trim_end_matches(';');
    serde_json::from_str(body).expect("guide data is JSON")
}

/// The app's button symbols that the PDF's bundled fonts lack, in words, so
/// the PDF stays PDF/A (every glyph embedded) and reads aloud sensibly.
fn pdf_text(s: &str) -> String {
    const SWAPS: [(&str, &str); 11] = [
        ("▮▾", "highlight button"),
        ("A▾", "A (text colour)"),
        ("⇄", "direction button"),
        ("⧉", "copy button"),
        ("✓", "tick"),
        ("✕", "×"),
        ("●", "•"),
        ("←", "<-"),
        ("→", "->"),
        ("↑", "up arrow"),
        ("↓", "down arrow"),
    ];
    let mut out = s.to_owned();
    for (from, to) in SWAPS {
        out = out.replace(from, to);
    }
    out
}

/// Inline pieces of a guide line as AST inlines: bold and keys in bold,
/// italic as italic, links as their words.
fn inlines(pieces: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    for p in pieces.as_array().unwrap() {
        let text = pdf_text(p["v"].as_str().unwrap());
        out.push(match p["t"].as_str().unwrap() {
            "bold" | "code" => json!({"type": "text", "text": text, "marks": {"bold": true}}),
            "italic" => json!({"type": "text", "text": text, "marks": {"italic": true}}),
            _ => json!({"type": "text", "text": text}),
        });
    }
    out
}

struct Builder {
    next: usize,
    assets: AssetStore,
    names: std::collections::HashMap<String, String>,
}

impl Builder {
    fn id(&mut self) -> String {
        self.next += 1;
        format!("g{:05}", self.next)
    }

    fn block(&mut self, content: Value) -> Value {
        json!({"id": self.id(), "content": content})
    }

    fn picture(&mut self, src: &str) -> String {
        if let Some(name) = self.names.get(src) {
            return name.clone();
        }
        let bytes = std::fs::read(repo().join("docs/guide").join(src)).expect("guide picture");
        let asset =
            docugrid_media::import(&bytes, &ImportOptions::default()).expect("picture imports");
        let name = self.assets.insert(asset);
        self.names.insert(src.to_owned(), name.clone());
        name
    }

    /// One guide page: its title as Heading 2, its headings as Heading 3.
    fn page(&mut self, page: &Value) -> Vec<Value> {
        let mut out = vec![self.block(json!({"type": "heading", "level": 2,
            "inlines": [{"type": "text", "text": pdf_text(page["title"].as_str().unwrap())}]}))];
        for b in page["blocks"].as_array().unwrap() {
            let content = match b["t"].as_str().unwrap() {
                "h2" | "h3" => json!({"type": "heading", "level": 3, "inlines": inlines(&b["c"])}),
                "tip" => {
                    json!({"type": "paragraph", "style": "callout", "inlines": inlines(&b["c"])})
                }
                "ul" | "ol" => json!({
                    "type": "list",
                    "ordered": b["t"] == "ol",
                    "items": b["items"].as_array().unwrap().iter()
                        .map(|it| json!({"inlines": inlines(it), "children": []}))
                        .collect::<Vec<_>>(),
                }),
                "img" => {
                    let asset = self.picture(b["src"].as_str().unwrap());
                    json!({"type": "image", "asset": asset, "alt": pdf_text(b["alt"].as_str().unwrap())})
                }
                "pre" => {
                    let mut parts = Vec::new();
                    for (i, line) in b["v"].as_str().unwrap().lines().enumerate() {
                        if i > 0 {
                            parts.push(json!({"type": "line_break"}));
                        }
                        parts.push(json!({"type": "text", "text": pdf_text(line)}));
                    }
                    json!({"type": "paragraph", "style": "quote", "inlines": parts})
                }
                _ => json!({"type": "paragraph", "inlines": inlines(&b["c"])}),
            };
            out.push(self.block(content));
        }
        out
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "DocuGrid User Guide.pdf".into());
    let g = guide();
    let mut b = Builder {
        next: 0,
        assets: AssetStore::new(),
        names: std::collections::HashMap::new(),
    };
    // The cover shows the document's title; its one line says where else
    // the guide lives.
    let mut sections = vec![
        json!({"id": "cover", "master_page": "cover", "title": "Cover", "blocks": [
            b.block(json!({"type": "paragraph", "inlines": [{"type": "text",
                "text": "Everything in this guide is also in the app: press F1 at any time."}]})),
        ]}),
        // The chapters and their pages, with page numbers that are links.
        json!({"id": "contents", "master_page": "front-matter", "title": "Contents", "blocks": [
            b.block(json!({"type": "contents", "title": "Contents", "levels": 2})),
        ]}),
    ];
    for (n, chapter) in g["chapters"].as_array().unwrap().iter().enumerate() {
        let mut blocks = vec![b.block(json!({"type": "heading", "level": 1,
            "inlines": [{"type": "text", "text": chapter["title"]}]}))];
        for id in chapter["pages"].as_array().unwrap() {
            let page = &g["pages"][id.as_str().unwrap()];
            blocks.extend(b.page(page));
        }
        sections.push(json!({"id": format!("ch{n}"), "master_page": "report-body",
            "title": chapter["title"], "blocks": blocks}));
    }
    let doc = json!({"schema_version": 1, "title": "DocuGrid user guide", "sections": sections, "comments": []});
    let document = Document::from_json(&serde_json::to_vec(&doc)?)?;
    let problems = document.heading_order_problems();
    assert!(problems.is_empty(), "{problems:?}");

    let data = report::Fixture::default();
    let charts = ChartSet::default();
    // Unnumbered headings: the pages' own steps are numbered already.
    let mut theme = docugrid_typeset::Theme::default();
    theme.typography.number_headings = false;
    // The guide places its own contents list, and has no lists of tables or
    // figures, which this Master Page would add.
    if let Some(front) = theme.master_pages.get_mut("front-matter") {
        front.generated.clear();
    }
    let input = Input {
        document: &document,
        theme: &theme,
        data: &data,
        charts: &charts,
        assets: &b.assets,
        preset: ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    };
    let options = DocumentOptions {
        pdf: RenderOptions {
            conformance: Conformance::PdfA2aAndUa1,
            created: PdfDate {
                year: 2026,
                month: 12,
                day: 19,
                hour: 0,
                minute: 0,
                second: 0,
            },
        },
        timeout: Duration::from_secs(600),
        // A guide is not signed and scanned back: no corner marks.
        layers: LayerOptions {
            signback_marks: false,
            ..LayerOptions::default()
        },
    };
    let rendered = render_document(input, &options)?;
    std::fs::write(&out, &rendered.pdf)?;
    println!(
        "guide PDF: {} pages, {} KB, {} pictures -> {out}",
        rendered.pages,
        rendered.pdf.len() / 1024,
        b.names.len()
    );
    for w in &rendered.warnings {
        println!("warning: {w}");
    }
    Ok(())
}
