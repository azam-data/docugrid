//! A group of documents as one PDF (Phase MD): each document's pages as it
//! has them by itself, with numbers that start again or run on, the group's
//! own pages, and one set of names, bookmarks, layers and marks.
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "support/report.rs"]
mod report;

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use docugrid_ast::Document;
use docugrid_media::AssetStore;
use docugrid_typeset::{
    Conformance, DocumentOptions, ExportPreset, Group, Input, LayerOptions, LocalRunner, Member,
    NoData, PdfDate, RenderOptions, RenderedDocument, Theme, extract_tagged_text,
    pcfonts::DocFonts, render_group_with,
};
use lopdf::Object;
use serde_json::{Value, json};

fn options() -> DocumentOptions {
    DocumentOptions {
        pdf: RenderOptions {
            conformance: Conformance::PdfA2aAndUa1,
            created: PdfDate {
                year: 2026,
                month: 1,
                day: 1,
                hour: 0,
                minute: 0,
                second: 0,
            },
        },
        timeout: Duration::from_secs(300),
        layers: LayerOptions {
            enabled: true,
            hidden: BTreeSet::new(),
            signback_marks: true,
        },
    }
}

fn document(title: &str, blocks: Vec<Value>) -> Document {
    let doc = json!({"schema_version": 1, "title": title, "sections": [
        {"id": "s1", "master_page": "report-body", "blocks": blocks}]});
    Document::from_json(&serde_json::to_vec(&doc).unwrap()).unwrap()
}

fn text(words: &str) -> Value {
    json!({"type": "text", "text": words})
}

fn heading(id: &str, words: &str) -> Value {
    json!({"id": id, "content": {"type": "heading", "level": 1, "inlines": [text(words)]}})
}

/// Two pages: its contents, a heading and a break; then a heading, a link
/// back to the first and a footnote. The ids are the same in each.
fn branch(name: &str) -> Document {
    document(
        name,
        vec![
            json!({"id": "list", "content": {"type": "contents"}}),
            heading("h1", &format!("{name} deposits")),
            json!({"id": "brk", "content": {"type": "page_break"}}),
            heading("h2", &format!("{name} advances")),
            json!({"id": "p", "content": {"type": "paragraph", "inlines": [
                text("As in "),
                {"type": "text", "text": "the first part", "marks": {"link": "#h1"}},
                {"type": "footnote", "inlines": [text(&format!("{name} ledger"))]}
            ]}}),
        ],
    )
}

fn front(blocks: Vec<Value>) -> Document {
    document("Branch pack", blocks)
}

fn contents() -> Vec<Value> {
    vec![json!({"id": "all", "content": {"type": "contents"}})]
}

/// The report-body pages show their number, and `of` how many there are.
fn theme(of: bool) -> Theme {
    let mut theme = serde_json::to_value(Theme::default()).unwrap();
    theme["typography"]["number_headings"] = json!(true);
    if of {
        theme["master_pages"]["report-body"]["footer"]["center"] = json!([{"type": "page_number"}, {"type": "text", "text": "of"}, {"type": "page_count"}]);
    }
    serde_json::from_value(theme).unwrap()
}

fn make(
    front: Option<&Document>,
    documents: &[&Document],
    theme: &Theme,
    run_on: bool,
) -> RenderedDocument {
    let (assets, charts) = (AssetStore::new(), Default::default());
    let input = |document| Input {
        document,
        theme,
        data: &NoData,
        charts: &charts,
        assets: &assets,
        preset: ExportPreset::Digital,
        fonts: DocFonts::none(),
    };
    let members: Vec<Member<'_>> = documents
        .iter()
        .map(|d| Member {
            title: &d.title,
            input: input(d),
        })
        .collect();
    let group = Group {
        title: "Branch pack: শাখা & co",
        front: front.map(input),
        members: &members,
        run_on,
    };
    let made = render_group_with(&LocalRunner, &group, &options()).unwrap();
    let own = if front.is_some() { "-contents" } else { "" };
    keep(if run_on { "run-on" } else { "restart" }, own, &made);
    made
}

/// Writes the PDF to the folder `DOCUGRID_PDF_OUT`, if it is set: CI has
/// veraPDF check them.
fn keep(name: &str, more: &str, made: &RenderedDocument) {
    if let Ok(dir) = std::env::var("DOCUGRID_PDF_OUT") {
        let file = std::path::Path::new(&dir).join(format!("group-{name}{more}.pdf"));
        std::fs::write(file, &made.pdf).unwrap();
    }
}

struct Pdf(lopdf::Document);

impl Pdf {
    fn of(made: &RenderedDocument) -> Self {
        Self(lopdf::Document::load_mem(&made.pdf).unwrap())
    }

    fn dict<'a>(&'a self, o: &'a Object) -> &'a lopdf::Dictionary {
        self.0.dereference(o).unwrap().1.as_dict().unwrap()
    }

    /// The bookmarks, with how deep they are.
    fn bookmarks(&self) -> Vec<(usize, String)> {
        let mut out = Vec::new();
        let mut open = vec![(
            0,
            self.dict(self.0.catalog().unwrap().get(b"Outlines").unwrap()),
        )];
        while let Some((depth, item)) = open.pop() {
            if let Ok(title) = item.get(b"Title") {
                out.push((depth, lopdf::decode_text_string(title).unwrap()));
            }
            if let Ok(next) = item.get(b"Next") {
                open.push((depth, self.dict(next)));
            }
            if let Ok(first) = item.get(b"First") {
                open.push((depth + 1, self.dict(first)));
            }
        }
        out
    }

    fn page_of(&self, dest: &Object) -> usize {
        let dest = match self.0.dereference(dest).unwrap().1 {
            Object::Dictionary(d) => d.get(b"D").unwrap(),
            other => other,
        };
        let page = dest.as_array().unwrap()[0].as_reference().unwrap();
        let pages = self.0.get_pages();
        let found = pages.iter().find(|(_, id)| **id == page);
        *found.expect("a page of the file").0 as usize
    }

    /// The named destinations.
    fn names(&self) -> BTreeMap<Vec<u8>, usize> {
        let names = self.dict(self.0.catalog().unwrap().get(b"Names").unwrap());
        let dests = self.dict(names.get(b"Dests").unwrap());
        let list = self.0.dereference(dests.get(b"Names").unwrap()).unwrap().1;
        let pairs = list.as_array().unwrap().chunks(2);
        pairs
            .map(|p| (p[0].as_str().unwrap().to_vec(), self.page_of(&p[1])))
            .collect()
    }

    /// Where the links on each page go.
    fn links(&self) -> Vec<(usize, usize)> {
        let names = self.names();
        let mut out = Vec::new();
        for (n, page) in self.0.get_pages() {
            let page = self.0.get_dictionary(page).unwrap();
            let Ok(list) = page.get(b"Annots") else {
                continue;
            };
            let list = self.0.dereference(list).unwrap().1.as_array().unwrap();
            for link in list.iter().map(|l| self.dict(l)) {
                let dest = link
                    .get(b"Dest")
                    .unwrap_or_else(|_| self.dict(link.get(b"A").unwrap()).get(b"D").unwrap());
                let to = match dest {
                    Object::String(name, _) => names[name],
                    dest => self.page_of(dest),
                };
                out.push((n as usize, to));
            }
        }
        out.dedup();
        out
    }
}

fn lines(made: &RenderedDocument) -> Vec<String> {
    let blocks = extract_tagged_text(&made.pdf).unwrap();
    blocks
        .into_iter()
        .map(|b| {
            b.text
                .replace('\u{a0}', " ")
                .replace(" .", "")
                .trim()
                .to_owned()
        })
        .collect()
}

/// The words on page `n`, without the dots of a contents list.
fn page_words(pdf: &Pdf, n: u32) -> String {
    let text = pdf.0.extract_text(&[n]).unwrap();
    let words = text.split_whitespace().filter(|w| *w != ".");
    words.collect::<Vec<_>>().join(" ")
}

/// The words at the foot of each page, which are no tagged text.
fn footers(pdf: &Pdf) -> Vec<String> {
    let pages: Vec<u32> = pdf.0.get_pages().into_keys().collect();
    pages
        .iter()
        .map(|n| {
            let text = page_words(pdf, *n);
            let words: Vec<&str> = text.split(' ').collect();
            let of = words.iter().rposition(|w| *w == "of").expect("a footer");
            words[of - 1..=of + 1].join(" ")
        })
        .collect()
}

#[test]
fn numbers_start_again_in_each_document() {
    let (a, b) = (branch("Dhaka"), branch("Khulna"));
    let front = front(contents());
    let made = make(Some(&front), &[&a, &b], &theme(true), false);
    assert_eq!(made.pages, 5);
    let pdf = Pdf::of(&made);
    assert_eq!(
        footers(&pdf),
        ["1 of 1", "1 of 2", "2 of 2", "1 of 2", "2 of 2"]
    );
    // The group's list gives the pages of the file, a document's its own.
    assert_eq!(
        page_words(&pdf, 1),
        "Branch pack Contents Dhaka 2 Khulna 4 1 of 1"
    );
    assert_eq!(
        page_words(&pdf, 4),
        "Khulna Contents 1 Khulna deposits 1 2 Khulna advances 2 1 Khulna deposits 1 of 2"
    );
    let want = [
        (0, "Dhaka"),
        (1, "1 Dhaka deposits"),
        (1, "2 Dhaka advances"),
        (0, "Khulna"),
        (1, "1 Khulna deposits"),
        (1, "2 Khulna advances"),
    ];
    let marks = pdf.bookmarks();
    let marks: Vec<(usize, &str)> = marks.iter().map(|(d, t)| (*d - 1, t.as_str())).collect();
    assert_eq!(marks, want);
    // Each document's links stay in it, though the ids are the same.
    let links = pdf.links();
    for link in [(1, 2), (1, 4), (3, 2), (5, 4), (4, 5)] {
        assert!(links.contains(&link), "{link:?}: {links:?}");
    }
    assert!(!links.contains(&(5, 2)));
}

#[test]
fn numbers_run_on_through_the_group() {
    let (a, b) = (branch("Dhaka"), branch("Khulna"));
    let front = front(contents());
    let made = make(Some(&front), &[&a, &b], &theme(true), true);
    let pdf = Pdf::of(&made);
    assert_eq!(
        footers(&pdf),
        ["1 of 5", "2 of 5", "3 of 5", "4 of 5", "5 of 5"]
    );
    assert_eq!(
        page_words(&pdf, 1),
        "Branch pack Contents Dhaka 2 1 Dhaka deposits 2 2 Dhaka advances 3 \
         Khulna 4 3 Khulna deposits 4 4 Khulna advances 5 1 of 5"
    );
    let links = pdf.links();
    for link in [(1, 2), (1, 3), (1, 4), (1, 5), (5, 4)] {
        assert!(links.contains(&link), "{link:?}: {links:?}");
    }
}

#[test]
fn the_file_has_the_groups_title_and_one_set_of_marks() {
    let (a, b) = (branch("Dhaka"), branch("Khulna"));
    let made = make(None, &[&a, &b], &theme(false), false);
    let pdf = Pdf::of(&made);
    assert_eq!(made.pages, 4);
    let title = "Branch pack: শাখা & co";
    let info = pdf.dict(pdf.0.trailer.get(b"Info").unwrap());
    let said = lopdf::decode_text_string(info.get(b"Title").unwrap()).unwrap();
    assert_eq!(said, title);
    let xmp = pdf.0.catalog().unwrap().get(b"Metadata").unwrap();
    let xmp = pdf.0.get_object(xmp.as_reference().unwrap()).unwrap();
    let xmp = xmp.as_stream().unwrap().get_plain_content().unwrap();
    let xmp = String::from_utf8(xmp).unwrap();
    assert!(xmp.contains("Branch pack: শাখা &amp; co</rdf:li>"), "{xmp}");
    // The sign-back marks are on each page once, and the group is one file
    // to sign.
    for id in pdf.0.get_pages().into_values() {
        let content = pdf.0.get_page_content(id);
        let content = String::from_utf8_lossy(&content).into_owned();
        assert_eq!(content.matches(" 2.835 2.835 re").count(), 4);
    }
    // The footnotes start again.
    let text = lines(&made).join("\n");
    assert!(text.contains("Dhaka ledger") && text.contains("Khulna ledger"));
}

/// Charts, pictures and tables of the whole test report, twice: each lands
/// in its layer, and the second document's tables go on from the first's.
#[test]
fn layers_and_figures_of_every_document() {
    let (assets, names) = report::assets();
    let data = report::fixture();
    let charts = report::charts();
    let theme = Theme::default();
    let document = report::report(1, &names);
    let input = Input {
        document: &document,
        theme: &theme,
        data: &data,
        charts: &charts,
        assets: &assets,
        preset: ExportPreset::Digital,
        fonts: DocFonts::none(),
    };
    let render = |members: &[Member<'_>]| {
        let group = Group {
            title: "Twice",
            front: None,
            members,
            run_on: true,
        };
        render_group_with(&LocalRunner, &group, &options()).unwrap()
    };
    let member = Member {
        title: "Report",
        input,
    };
    let (one, two) = (render(&[member]), render(&[member, member]));
    keep("report", "", &two);
    assert_eq!(two.pages, one.pages * 2);
    let figures = |made: &RenderedDocument| -> Vec<usize> {
        let layers = docugrid_typeset::read_layers(&made.pdf).unwrap();
        let roles = layers.tagged.values();
        roles
            .map(|r| r.get("Figure").copied().unwrap_or(0))
            .collect()
    };
    // Pictures and fonts that are alike are in the file once.
    let shared = |made: &RenderedDocument| {
        let pdf = lopdf::Document::load_mem(&made.pdf).unwrap();
        let font = |o: &Object| {
            o.as_dict()
                .ok()?
                .get(b"FontFile2")
                .ok()?
                .as_reference()
                .ok()
        };
        let fonts: BTreeSet<_> = pdf.objects.values().filter_map(font).collect();
        let is_picture = |o: &&Object| {
            let dict = o.as_stream().map(|s| &s.dict);
            dict.and_then(|d| d.get(b"Subtype")?.as_name())
                .is_ok_and(|kind| kind == b"Image")
        };
        let pictures = pdf.objects.values().filter(is_picture).count();
        [pictures, fonts.len()]
    };
    assert!(shared(&one).iter().all(|n| *n > 0));
    let alike = render_group_with(
        &LocalRunner,
        &Group {
            title: "Alike",
            front: None,
            members: &[member, member],
            run_on: false,
        },
        &options(),
    )
    .unwrap();
    assert_eq!(shared(&alike), shared(&one));
    let twice: Vec<usize> = figures(&one).iter().map(|n| n * 2).collect();
    assert_eq!(figures(&two), twice);
    let last = |made: &RenderedDocument| {
        let tables = lines(made).into_iter().filter_map(|l| {
            let number = l
                .strip_prefix("Table ")?
                .split(':')
                .next()?
                .trim()
                .parse::<u32>();
            number.ok()
        });
        tables.max().unwrap()
    };
    assert_eq!(last(&two), last(&one) * 2);
}
