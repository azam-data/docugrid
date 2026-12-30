//! What a copy holds, as the report's own blocks. Whatever is pasted is
//! made anew from the short list of elements and checked values below, never
//! copied: scripts, frames, forms, drawings, event handlers and unsafe links
//! have no way in, and nothing is fetched.

use docugrid_ast::{
    Align, Block, BlockContent, BlockId, Citation, Color, Direction, IndexTerm, Inline, Link,
    ListItem, ListLook, Marker, Marks, ParagraphFormat, ParagraphStyle, SourceId, Sparkline,
    SparklineStyle, Track,
};
use docugrid_calc::{CellBorders, CellLook, CellRange, edit::MAX_PASTE_CELLS};
use serde_json::Value;

use super::html::{Child, Element, ROOT, Tree};
use super::look::{Look, Sheet, TextAlign, css_color, is_font};
use crate::ipc::PastedCell;
use crate::util::base64_decode;

/// Most columns of one table; a bigger one comes in as text.
const MAX_TABLE_COLUMNS: usize = 200;
const MAX_PICTURES: usize = 50;
const MAX_ALT: usize = 200;

/// Dropped together with everything inside them.
const DROP: [&str; 39] = [
    "script", "style", "link", "meta", "base", "title", "head", "template", "noscript", "iframe",
    "frame", "frameset", "object", "embed", "applet", "param", "source", "video", "audio", "track",
    "canvas", "map", "area", "svg", "math", "form", "input", "button", "select", "option",
    "textarea", "dialog", "portal", "xml", "slot", "hr", "colgroup", "col", "noframes",
];

/// Each makes a paragraph of its own, unless it holds other blocks.
const PARAGRAPHS: [&str; 21] = [
    "p",
    "pre",
    "blockquote",
    "div",
    "section",
    "article",
    "header",
    "footer",
    "aside",
    "main",
    "nav",
    "figure",
    "figcaption",
    "dt",
    "dd",
    "caption",
    "address",
    "li",
    "tr",
    "td",
    "th",
];

fn heading_level(tag: &str) -> Option<u8> {
    let level = tag.strip_prefix('h')?.parse().ok()?;
    (1..=6).contains(&level).then_some(level)
}

fn is_paragraph(tag: &str) -> bool {
    PARAGRAPHS.contains(&tag)
}

fn is_block(e: &Element) -> bool {
    let tag = e.tag.as_str();
    heading_level(tag).is_some() || is_paragraph(tag) || matches!(tag, "ul" | "ol" | "table")
}

/// How a copy is to be read.
pub(crate) struct How<'a> {
    /// With the fonts, sizes, colours and alignment it had; otherwise in the
    /// report's style, with bold, italic and the like.
    pub keep: bool,
    /// Whether the report can use a font.
    pub font: &'a dyn Fn(&str) -> bool,
}

/// What was read, in its order.
#[derive(Debug, Default)]
pub(crate) struct Copied {
    pub parts: Vec<Part>,
    pub tables: Vec<CopiedTable>,
    pub pictures: Vec<CopiedPicture>,
    pub left: LeftOut,
}

#[derive(Debug)]
pub(crate) enum Part {
    /// Text outside any paragraph.
    Inline(Inline),
    Block(Block),
    /// One of `tables`, and of `pictures`.
    Table(usize),
    Picture(usize),
}

#[derive(Debug)]
pub(crate) struct CopiedTable {
    /// The first row holds column names.
    pub header: bool,
    pub cells: Vec<Vec<PastedCell>>,
    /// Merged cells, counted from 1.
    pub merges: Vec<CellRange>,
}

#[derive(Debug)]
pub(crate) struct CopiedPicture {
    /// `None` when only the copy's RTF has it.
    pub bytes: Option<Vec<u8>>,
    pub alt: String,
    /// In screen pixels.
    pub width: Option<f64>,
}

/// How many pictures (on the web, never fetched, and others) and tables too
/// big for a table did not come in as such.
#[derive(Debug, Default)]
pub(crate) struct LeftOut {
    pub web: usize,
    pub other: usize,
    pub tables: usize,
}

impl Copied {
    /// Its words, a line for each block.
    pub fn words(&self) -> String {
        fn line(inlines: &[Inline], out: &mut Vec<String>) {
            let words = inlines.iter().map(|i| match i {
                Inline::Text { text, .. } => text.as_str(),
                Inline::LineBreak { .. } => "\n",
                _ => "",
            });
            out.push(words.collect());
        }
        fn items(list: &[ListItem], out: &mut Vec<String>) {
            for item in list {
                line(&item.inlines, out);
                items(&item.children, out);
            }
        }
        let mut out = Vec::new();
        for part in &self.parts {
            match part {
                Part::Block(block) => match &block.content {
                    BlockContent::Paragraph { inlines, .. }
                    | BlockContent::Heading { inlines, .. } => line(inlines, &mut out),
                    BlockContent::List { items: list, .. } => items(list, &mut out),
                    _ => {}
                },
                Part::Table(i) => {
                    for row in &self.tables[*i].cells {
                        let cells: Vec<&str> = row.iter().map(|c| c.text.as_str()).collect();
                        out.push(cells.join("\t"));
                    }
                }
                Part::Inline(_) | Part::Picture(_) => {}
            }
        }
        out.join("\n")
    }
}

/// Reads pasted HTML.
pub(crate) fn read_html(html: &str, how: &How) -> Copied {
    let mut tree = Tree::parse(html);
    super::wordlists::make_lists(&mut tree);
    let styles = tree.elements.iter().enumerate();
    let styles = styles.filter(|(_, e)| e.tag == "style");
    let css: Vec<String> = styles.map(|(i, _)| tree.text(i)).collect();
    let sheet = Sheet::read(&css.join("\n"));
    let mut look = Look::default();
    let body = Element {
        tag: "body".into(),
        attrs: tree.elements[ROOT].attrs.clone(),
        children: Vec::new(),
    };
    look.apply_element(&body, &sheet);
    look.highlight = None;
    let mut reader = Reader {
        tree: &tree,
        sheet,
        how,
        out: Copied::default(),
        after: Vec::new(),
        lists: Vec::new(),
        cells: 0,
    };
    let at = At {
        rtl: is_rtl(&body).unwrap_or(false),
        ..At::default()
    };
    let mut parts = Vec::new();
    reader.walk(ROOT, &mut parts, &look, &at);
    let mut out = reader.out;
    out.parts = loose_as_paragraphs(parts);
    out
}

/// Plain text: a paragraph for each line, in the look of `marks`. Empty
/// lines between them go; one at the start or end is there with `ends`, so
/// that a text that ends its line does so in the report too.
pub(crate) fn read_text(text: &str, marks: &Marks, ends: bool) -> Vec<Part> {
    let text: String = text.chars().filter(|c| !is_control(*c)).collect();
    let lines: Vec<&str> = text.split(['\r', '\n']).collect();
    let last = lines.len() - 1;
    let shown = lines.into_iter().enumerate();
    let mut shown: Vec<&str> = shown
        .filter(|(i, l)| !l.is_empty() || (ends && (*i == 0 || *i == last)))
        .map(|(_, l)| l)
        .collect();
    if shown.iter().all(|l| l.is_empty()) {
        shown.clear();
    }
    let blocks = shown.into_iter().filter_map(|line| {
        let mut inlines = Vec::new();
        if !line.is_empty() {
            inlines.push(Inline::Text {
                text: line.to_owned(),
                marks: marks.clone(),
            });
        }
        paragraph(inlines).map(Part::Block)
    });
    blocks.collect()
}

/// A block with an ID of its own.
pub(crate) fn block(content: BlockContent) -> Option<Block> {
    Some(Block {
        id: BlockId::generate().ok()?,
        dir: Direction::Auto,
        lang: None,
        span: None,
        format: ParagraphFormat::default(),
        sidebar: None,
        track: docugrid_ast::BlockTrack::NONE,
        content,
    })
}

fn paragraph(inlines: Vec<Inline>) -> Option<Block> {
    block(BlockContent::Paragraph {
        style: ParagraphStyle::Normal,
        align: Align::Start,
        inlines,
    })
}

/// Text outside paragraphs, made paragraphs of their own.
fn loose_as_paragraphs(parts: Vec<Part>) -> Vec<Part> {
    let mut out = Vec::new();
    let mut loose = Vec::new();
    let end = |loose: &mut Vec<Inline>, out: &mut Vec<Part>| {
        let inlines = tidy(std::mem::take(loose));
        if !inlines.is_empty() {
            out.extend(paragraph(inlines).map(Part::Block));
        }
    };
    for part in parts {
        if let Part::Inline(i) = part {
            loose.push(i);
        } else {
            end(&mut loose, &mut out);
            out.push(part);
        }
    }
    end(&mut loose, &mut out);
    out
}

// ----- text -------------------------------------------------------------

/// Characters that the document refuses in text.
fn is_control(c: char) -> bool {
    c.is_control() && !matches!(c, '\t' | '\n' | '\r')
}

/// On one line, with one space between words.
fn squeeze(text: &str) -> String {
    let shown: String = text.chars().filter(|c| !is_control(*c)).collect();
    shown.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether HTML shows `c` as a space that joins those next to it.
fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}')
}

/// Text as a page shows it: spaces and line ends in the source are one
/// space, and none at the start or end of a line.
fn tidy(inlines: Vec<Inline>) -> Vec<Inline> {
    let mut out: Vec<Inline> = Vec::new();
    for inline in inlines {
        let Inline::Text { text, marks } = inline else {
            out.push(inline);
            continue;
        };
        let mut room = match out.last() {
            None | Some(Inline::LineBreak { .. }) => false,
            Some(Inline::Text { text, .. }) => !text.ends_with(is_space),
            Some(_) => true,
        };
        let mut shown = String::with_capacity(text.len());
        for c in text.chars() {
            if !is_space(c) {
                shown.push(c);
                room = true;
            } else if room {
                shown.push(' ');
                room = false;
            }
        }
        match out.last_mut() {
            _ if shown.is_empty() => {}
            Some(Inline::Text {
                text: before,
                marks: m,
            }) if *m == marks => before.push_str(&shown),
            _ => out.push(Inline::Text { text: shown, marks }),
        }
    }
    if let Some(Inline::Text { text, .. }) = out.last_mut() {
        text.truncate(text.trim_end_matches(is_space).len());
        if text.is_empty() {
            out.pop();
        }
    }
    out
}

/// Text with its spaces as they are (`pre`); a line end is a space.
fn as_typed(mut inlines: Vec<Inline>) -> Vec<Inline> {
    for inline in &mut inlines {
        if let Inline::Text { text, .. } = inline {
            *text = text.replace("\r\n", " ").replace(['\r', '\n'], " ");
        }
    }
    inlines
}

fn color(hex: &str) -> Option<Color> {
    Color::new(hex).ok()
}

// ----- the walk ---------------------------------------------------------

/// Where in the copy the reader is.
#[derive(Debug, Clone, Default)]
#[allow(clippy::struct_excessive_bools)] // each is a place of its own
struct At {
    /// In a list item or a table's row as text: blocks become lines.
    inline: bool,
    heading: bool,
    quote: bool,
    rtl: bool,
    /// Pictures wait until the paragraph ends (`Reader::after`).
    after: bool,
    /// Sublists are kept for the item (`Reader::lists`).
    lists: bool,
    link: Option<Link>,
    index: Option<IndexTerm>,
}

struct Reader<'a> {
    tree: &'a Tree,
    sheet: Sheet,
    how: &'a How<'a>,
    out: Copied,
    after: Vec<Vec<Part>>,
    lists: Vec<Vec<(usize, Look)>>,
    /// Cells read into tables so far.
    cells: usize,
}

fn is_rtl(e: &Element) -> Option<bool> {
    e.attr("dir").map(|d| d.eq_ignore_ascii_case("rtl"))
}

impl<'a> Reader<'a> {
    fn element(&self, i: usize) -> &'a Element {
        &self.tree.elements[i]
    }

    /// The look of an element's content: what it inherits, its name's, then
    /// its styles'.
    fn look_of(&self, i: usize, outer: &Look) -> Look {
        let e = self.element(i);
        let tag = e.tag.as_str();
        let mut look = outer.clone();
        match tag {
            "b" | "strong" => look.bold = true,
            "i" | "em" => look.italic = true,
            "u" | "ins" => look.underline = true,
            "s" | "strike" | "del" => look.strike = true,
            "sup" => look.script = Some(docugrid_ast::Script::Super),
            "sub" => look.script = Some(docugrid_ast::Script::Sub),
            "font" => {
                if let Some(c) = e.attr("color") {
                    look.color = css_color(c);
                }
                if let Some(face) = e.attr("face").filter(|f| is_font(f)) {
                    look.font = Some(face.to_owned());
                }
            }
            _ => {}
        }
        let aligned = e.attr("align").map(str::to_ascii_lowercase);
        let aligned = aligned.filter(|a| a != "start" && a != "end");
        if let Some(align) = aligned.as_deref().and_then(TextAlign::read) {
            look.align = Some(align);
        }
        look.apply_element(e, &self.sheet);
        // A paragraph's or page's shading is not a highlight on its text.
        if is_paragraph(tag) || heading_level(tag).is_some() || tag == "table" {
            look.highlight.clone_from(&outer.highlight);
        }
        look
    }

    fn walk(&mut self, src: usize, out: &mut Vec<Part>, look: &Look, at: &At) {
        for child in &self.element(src).children {
            match child {
                Child::Text(t) => self.text(t, out, look, at),
                Child::Element(e) => self.read(*e, out, look, at),
            }
        }
    }

    /// Puts what stands by itself where it goes.
    fn put(&mut self, part: Part, out: &mut Vec<Part>, at: &At) {
        match self.after.last_mut() {
            Some(after) if at.after => after.push(part),
            _ => out.push(part),
        }
    }

    fn read(&mut self, i: usize, out: &mut Vec<Part>, outer: &Look, at: &At) {
        let e = self.element(i);
        let tag = e.tag.as_str();
        if DROP.contains(&tag) {
            return;
        }
        if self.own(i, out, at) {
            return;
        }
        let look = self.look_of(i, outer);
        if look.hidden {
            return;
        }
        let mut at = at.clone();
        at.rtl = is_rtl(e).unwrap_or(at.rtl);
        match tag {
            "img" => self.picture(e, out, &at),
            "br" => {
                // Not a page break, nor a gap between paragraphs.
                let in_line = at.inline || at.after || at.link.is_some();
                let gap = !in_line && !matches!(out.last(), Some(Part::Inline(_)));
                let style = e.attr("style").unwrap_or("").to_ascii_lowercase();
                let breaks = ["page-break", "section-break"]
                    .iter()
                    .any(|b| style.contains(b));
                if !gap && !breaks {
                    out.push(Part::Inline(Inline::LineBreak { track: Track::NONE }));
                }
            }
            "table" => self.table(i, out, &look, &at),
            "ul" | "ol" => match self.lists.last_mut() {
                Some(lists) if at.lists => lists.push((i, look)),
                _ if at.inline => self.walk(i, out, &look, &at), // its items as lines
                _ => self.list(i, out, look, &at),
            },
            _ if heading_level(tag).is_some() => {
                at.heading = !at.inline;
                self.block(i, out, &look, &at);
            }
            _ if is_paragraph(tag) => {
                at.quote |= tag == "blockquote";
                if !at.inline && self.tree.any(i, &is_block) {
                    self.walk(i, out, &look, &at);
                } else {
                    self.block(i, out, &look, &at);
                }
            }
            _ if tag == "a" || e.has_class("safe-link") => {
                let href = e.attr(if tag == "a" { "href" } else { "data-href" });
                let link = href.filter(|h| !h.starts_with('#'));
                // An unsafe link's text stays.
                if at.link.is_none() {
                    at.link = link.and_then(|h| Link::new(h).ok());
                }
                self.walk(i, out, &look, &at);
            }
            _ if e.has_class("index-mark") && at.index.is_none() => {
                let term = |name| e.attr(name).map(squeeze).filter(|t| !t.is_empty());
                at.index = term("data-index").map(|t| IndexTerm {
                    term: t,
                    sub: term("data-index-sub"),
                });
                self.walk(i, out, &look, &at);
            }
            "o:p" if squeeze(&self.tree.text(i)).is_empty() => {}
            _ => self.walk(i, out, &look, &at), // span, font, …: keep the text
        }
    }

    /// A paragraph or heading; in a list item, a line of its own. Its
    /// pictures come after it, and a paragraph that held only pictures goes.
    fn block(&mut self, i: usize, out: &mut Vec<Part>, look: &Look, at: &At) {
        if at.inline {
            if !matches!(
                out.last(),
                None | Some(Part::Inline(Inline::LineBreak { .. }))
            ) {
                out.push(Part::Inline(Inline::LineBreak { track: Track::NONE }));
            }
            self.walk(i, out, look, at);
            return;
        }
        let e = self.element(i);
        let mut inner = Vec::new();
        self.after.push(Vec::new());
        let inside = At {
            after: true,
            ..at.clone()
        };
        self.walk(i, &mut inner, look, &inside);
        let after = self.after.pop().unwrap_or_default();
        let inlines = inlines_of(inner);
        let inlines = if e.tag == "pre" {
            as_typed(inlines)
        } else {
            tidy(inlines)
        };
        let blank = |i: &Inline| matches!(i, Inline::Text { text, .. } if squeeze(text).is_empty());
        let empty = inlines
            .iter()
            .all(|i| blank(i) || matches!(i, Inline::LineBreak { .. }));
        if after.is_empty() || !empty {
            out.extend(self.text_block(e, inlines, look, at).map(Part::Block));
        }
        out.extend(after);
    }

    fn text_block(&self, e: &Element, inlines: Vec<Inline>, look: &Look, at: &At) -> Option<Block> {
        if e.tag == "pre" {
            return paragraph(inlines);
        }
        // A copy from DocuGrid says it in its classes.
        let mine = e.has_class("doc-p") || e.has_class("doc-heading");
        let own = |names: [(&str, Align); 3]| {
            let mut all = names.into_iter();
            all.find(|(class, _)| mine && e.has_class(class))
                .map(|(_, a)| a)
        };
        let align = own([
            ("align-center", Align::Center),
            ("align-end", Align::End),
            ("align-justify", Align::Justify),
        ])
        .or_else(|| self.how.keep.then(|| align_of(look.align, at.rtl))?)
        .unwrap_or_default();
        let content = if let Some(level) = heading_level(&e.tag) {
            BlockContent::Heading {
                level,
                align,
                inlines,
            }
        } else {
            let style = if mine && e.has_class("style-callout") {
                ParagraphStyle::Callout
            } else if at.quote || (mine && e.has_class("style-quote")) {
                ParagraphStyle::Quote
            } else {
                ParagraphStyle::Normal
            };
            BlockContent::Paragraph {
                style,
                align,
                inlines,
            }
        };
        let mut block = block(content)?;
        if at.rtl {
            block.dir = Direction::Rtl;
        }
        give_format(&mut block, e);
        Some(block)
    }

    fn text(&mut self, value: &str, out: &mut Vec<Part>, look: &Look, at: &At) {
        let text: String = value.chars().filter(|c| !is_control(*c)).collect();
        if text.is_empty() || (!at.inline && !at.after && text.chars().all(is_space)) {
            // Between blocks, or only a space between loose words.
            if !text.is_empty() && matches!(out.last(), Some(Part::Inline(_))) {
                out.push(Part::Inline(Inline::text(" ")));
            }
            return;
        }
        let blank = squeeze(&text).is_empty();
        let mut marks = Marks {
            link: at.link.clone(),
            index: at.index.clone(),
            ..Marks::default()
        };
        if !blank || text.contains('\u{a0}') || look.underline || look.highlight.is_some() {
            if self.how.keep {
                // Black on white is the report's own look, and a link has
                // its own.
                let text_color = look.color.as_deref().filter(|c| *c != "#000000");
                let behind = look.highlight.as_deref().filter(|c| *c != "#ffffff");
                marks.color = text_color.filter(|_| at.link.is_none()).and_then(color);
                marks.highlight = behind.and_then(color);
                marks.font = look.font.clone().filter(|f| (self.how.font)(f));
                marks.size_half_pt = look.half_pt;
                marks.letter_spacing_tenths_pt = look.spacing_tenths_pt;
                marks.small_caps = look.small_caps;
            }
            marks.script = look.script;
            marks.strike = look.strike;
            marks.underline = look.underline && at.link.is_none();
            marks.italic = look.italic;
            marks.bold = look.bold && !at.heading;
        }
        out.push(Part::Inline(Inline::Text { text, marks }));
    }

    // ----- DocuGrid's own ------------------------------------------------

    /// DocuGrid's own embeds and live values, copied in a report: they come
    /// in as what they are when what they say of themselves is right.
    fn own(&mut self, i: usize, out: &mut Vec<Part>, at: &At) -> bool {
        let e = self.element(i);
        if e.tag == "div" {
            let Some(kind) = e.attr("data-kind") else {
                return false;
            };
            if let Some(block) = own_block(kind, e.attr("data-json").unwrap_or("null")) {
                self.put(Part::Block(block), out, at);
            }
            return true;
        }
        if e.tag != "span" && e.tag != "sup" {
            return false;
        }
        let Some(inline) = own_inline(e) else {
            return false;
        };
        out.push(Part::Inline(inline));
        true
    }

    // ----- lists ----------------------------------------------------------

    fn list(&mut self, i: usize, out: &mut Vec<Part>, look: Look, at: &At) {
        let e = self.element(i);
        let ordered = e.tag == "ol";
        self.after.push(Vec::new());
        let inside = At {
            after: true,
            ..at.clone()
        };
        let mut items = Vec::new();
        self.items(i, &mut items, &look, &inside);
        let after = self.after.pop().unwrap_or_default();
        let says = match e.attr("data-look") {
            Some(json) => serde_json::from_str(json).ok(),
            None => self.list_look(i),
        };
        let content = BlockContent::List {
            ordered,
            look: says.unwrap_or_else(ListLook::default).clean(ordered),
            items,
        };
        let full = matches!(&content, BlockContent::List { items, .. } if !items.is_empty());
        if let Some(mut block) = block(content).filter(|_| full) {
            give_format(&mut block, e);
            out.push(Part::Block(block));
        }
        out.extend(after);
    }

    /// The first number of a list from elsewhere, and how each level counts,
    /// by its first list; `None` for one that says nothing.
    fn list_look(&self, i: usize) -> Option<ListLook> {
        let first = self.element(i);
        let mut markers = Vec::new();
        let mut says = false;
        let mut next = Some(i);
        while let Some(at) = next {
            let e = self.element(at);
            // A list of DocuGrid's own says it in `data-look`.
            if e.has_class("sublist") {
                return None;
            }
            let numbered = e.tag == "ol";
            let kinds = ["1", "a", "A", "i", "I"];
            let kind = e.attr("type").filter(|t| numbered && kinds.contains(t));
            says |= kind.is_some() || e.tag != first.tag;
            markers.push(if numbered {
                Marker::parse(&format!("{}.", kind.unwrap_or("1")))?
            } else {
                Marker::usual(false, markers.len())
            });
            next = self.first_list(at);
        }
        let start = first.attr("start").filter(|_| first.tag == "ol");
        let start = start.and_then(|s| s.trim().parse::<u16>().ok());
        let start = start.filter(|n| *n != 1);
        if !says {
            markers.clear();
        }
        markers.truncate(ListLook::MAX_LEVELS);
        Some(ListLook {
            markers,
            start,
            continues: false,
        })
    }

    fn first_list(&self, i: usize) -> Option<usize> {
        self.tree.inside(i).into_iter().find_map(|e| {
            let is_list = matches!(self.element(e).tag.as_str(), "ul" | "ol");
            is_list.then_some(e).or_else(|| self.first_list(e))
        })
    }

    fn items(&mut self, list: usize, out: &mut Vec<ListItem>, look: &Look, at: &At) {
        for child in self.tree.inside(list) {
            let e = self.element(child);
            if DROP.contains(&e.tag.as_str()) {
                continue;
            }
            let own = self.look_of(child, look);
            if own.hidden {
                continue;
            }
            let at = At {
                rtl: is_rtl(e).unwrap_or(at.rtl),
                ..at.clone()
            };
            if matches!(e.tag.as_str(), "ul" | "ol") {
                // A sublist written beside the items belongs to the one
                // before it.
                if out.is_empty() {
                    out.push(item(Vec::new()));
                }
                if let Some(last) = out.last_mut() {
                    self.items(child, &mut last.children, &own, &at);
                }
                continue;
            }
            self.lists.push(Vec::new());
            let mut line = Vec::new();
            let inside = At {
                inline: true,
                lists: true,
                ..at.clone()
            };
            self.walk(child, &mut line, &own, &inside);
            let mut new = item(tidy(inlines_of(line)));
            for (sub, look) in self.lists.pop().unwrap_or_default() {
                self.items(sub, &mut new.children, &look, &at);
            }
            out.push(new);
        }
    }

    // ----- tables ---------------------------------------------------------

    /// The table's rows in the order they show.
    fn rows(&self, table: usize) -> Vec<usize> {
        let mut parts: [Vec<usize>; 3] = Default::default();
        for e in self.tree.inside(table) {
            match self.element(e).tag.as_str() {
                "thead" => parts[0].extend(self.tree.inside(e)),
                "tbody" => parts[1].extend(self.tree.inside(e)),
                "tfoot" => parts[2].extend(self.tree.inside(e)),
                "tr" => parts[1].push(e),
                _ => {}
            }
        }
        parts
            .concat()
            .into_iter()
            .filter(|r| self.element(*r).tag == "tr")
            .collect()
    }

    fn row_cells(&self, row: usize) -> Vec<usize> {
        let cells = self.tree.inside(row).into_iter();
        cells
            .filter(|c| matches!(self.element(*c).tag.as_str(), "td" | "th"))
            .collect()
    }

    fn cell_look(&self, row: usize, cell: usize, look: &Look) -> Look {
        self.look_of(cell, &self.look_of(row, look))
    }

    fn table(&mut self, i: usize, out: &mut Vec<Part>, look: &Look, at: &At) {
        let mut rows = self.rows(i);
        rows.retain(|r| !self.look_of(*r, look).hidden);
        let count: usize = rows.iter().map(|r| self.row_cells(*r).len()).sum();
        // A table that lays out a page (one cell, or tables in its cells) is
        // not data: its cells' content comes in as it stands.
        let layout = self.element(i).attr("role") == Some("presentation");
        if layout || count <= 1 || self.tree.any(i, &|e| e.tag == "table") {
            for row in rows {
                for cell in self.row_cells(row) {
                    let look = self.cell_look(row, cell, look);
                    self.walk(cell, out, &look, at);
                }
            }
            return;
        }
        if !at.inline {
            let Some((cells, merges)) = self.grid(&rows, look) else {
                return; // an empty table
            };
            let size = cells.len() * cells[0].len();
            if cells[0].len() <= MAX_TABLE_COLUMNS && self.cells + size <= MAX_PASTE_CELLS {
                self.cells += size;
                let new = self.out.tables.len();
                self.out.tables.push(CopiedTable {
                    header: self.holds_names(rows[0], &cells),
                    cells,
                    merges,
                });
                out.push(Part::Table(new));
                return;
            }
            self.out.left.tables += 1;
        }
        for row in rows {
            let mut line = Vec::new();
            if at.inline && !out.is_empty() {
                out.push(Part::Inline(Inline::LineBreak { track: Track::NONE }));
            }
            for cell in self.row_cells(row) {
                let look = self.cell_look(row, cell, look);
                let inside = At {
                    inline: true,
                    after: false,
                    ..at.clone()
                };
                self.walk(cell, &mut line, &look, &inside);
                line.push(Part::Inline(Inline::text(" ")));
            }
            if at.inline {
                out.extend(line);
            } else {
                out.extend(paragraph(tidy(inlines_of(line))).map(Part::Block));
            }
        }
    }

    /// The table's cells as shown, merged cells spread out (the text in the
    /// first), without empty rows and columns at the end; `None` when empty.
    fn grid(&self, rows: &[usize], look: &Look) -> Option<(Vec<Vec<PastedCell>>, Vec<CellRange>)> {
        // For each column, how many rows a cell above still covers, and its
        // look.
        let mut above: Vec<(usize, CellLook)> = Vec::new();
        let mut grid: Vec<Vec<PastedCell>> = Vec::new();
        let mut merges = Vec::new();
        for &row in rows {
            let mut line: Vec<PastedCell> = Vec::new();
            let skip = |line: &mut Vec<PastedCell>, above: &mut Vec<(usize, CellLook)>| {
                while let Some((left, look)) = above.get_mut(line.len()).filter(|a| a.0 > 0) {
                    *left -= 1;
                    line.push(empty_cell(look));
                }
            };
            for cell in self.row_cells(row) {
                skip(&mut line, &mut above);
                if line.len() > MAX_TABLE_COLUMNS {
                    break;
                }
                let span = |name, most: usize| {
                    let n = self.element(cell).attr(name);
                    let n = n.and_then(|n| n.trim().parse::<usize>().ok());
                    n.unwrap_or(1).clamp(1, most)
                };
                let across = span("colspan", MAX_TABLE_COLUMNS + 1);
                let down = span("rowspan", MAX_PASTE_CELLS);
                let value = self.cell(row, cell, look);
                if across > 1 || down > 1 {
                    merges.push((grid.len(), line.len(), down, across));
                }
                for n in 0..across {
                    let col = line.len();
                    if above.len() <= col {
                        above.resize(col + 1, (0, CellLook::default()));
                    }
                    above[col] = (down - 1, value.look.clone());
                    line.push(if n == 0 {
                        value.clone()
                    } else {
                        empty_cell(&value.look)
                    });
                }
            }
            skip(&mut line, &mut above);
            grid.push(line);
            if grid.len() > MAX_PASTE_CELLS {
                break;
            }
        }
        let filled = |c: &PastedCell| !c.text.is_empty();
        while grid.last().is_some_and(|row| !row.iter().any(filled)) {
            grid.pop();
        }
        let width = grid.iter().filter_map(|row| row.iter().rposition(filled));
        let width = width.max()? + 1;
        for row in &mut grid {
            row.resize(width, PastedCell::default());
        }
        let height = grid.len();
        let place = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
        let merges = merges.into_iter().filter_map(|(top, left, down, across)| {
            let (bottom, right) = ((top + down).min(height), (left + across).min(width));
            let some = top < bottom && left < right && (bottom - top) * (right - left) > 1;
            some.then(|| CellRange {
                top: place(top + 1),
                left: place(left + 1),
                bottom: place(bottom),
                right: place(right),
            })
        });
        let merges = merges.collect();
        Some((grid, merges))
    }

    /// A cell's text on one line, and the look Calc can keep: bold and
    /// italic when all of it is, one text colour, the fill, the alignment
    /// and the lines.
    fn cell(&self, row: usize, cell: usize, look: &Look) -> PastedCell {
        let base = self.cell_look(row, cell, look);
        let mut runs: Vec<(String, Look)> = Vec::new();
        self.runs(cell, &base, &mut runs);
        let text: String = runs.iter().map(|r| r.0.as_str()).collect();
        let mut value = PastedCell {
            text: squeeze(&text),
            look: CellLook::default(),
        };
        if !self.how.keep {
            return value;
        }
        runs.retain(|r| !squeeze(&r.0).is_empty());
        let all =
            |test: &dyn Fn(&Look) -> bool| !runs.is_empty() && runs.iter().all(|r| test(&r.1));
        let out = &mut value.look;
        out.bold = all(&|l| l.bold);
        out.italic = all(&|l| l.italic);
        let first = runs.first().map_or(&base, |r| &r.1);
        if first.color.as_deref() != Some("#000000") && all(&|l| l.color == first.color) {
            out.color.clone_from(&first.color);
        }
        out.align = match first.align {
            Some(TextAlign::Left) => Some("left".into()),
            Some(TextAlign::Center) => Some("center".into()),
            Some(TextAlign::Right) => Some("right".into()),
            _ => None,
        };
        let mut own = Look::default();
        own.apply_element(self.element(row), &self.sheet);
        own.edges = CellBorders::default();
        own.apply_element(self.element(cell), &self.sheet);
        let fill = own
            .highlight
            .or_else(|| css_color(self.element(cell).attr("bgcolor")?));
        out.fill = fill.filter(|c| c != "#ffffff");
        // Excel writes its default, the bottom, on every cell.
        out.valign = own.valign.filter(|v| *v != "bottom").map(str::to_owned);
        let lines = own.edges != CellBorders::default();
        out.borders = lines.then_some(own.edges);
        value
    }

    fn runs(&self, i: usize, look: &Look, out: &mut Vec<(String, Look)>) {
        for child in &self.element(i).children {
            let e = match child {
                Child::Text(t) => {
                    out.push((t.clone(), look.clone()));
                    continue;
                }
                Child::Element(e) => *e,
            };
            let tag = self.element(e).tag.as_str();
            let own = self.look_of(e, look);
            if DROP.contains(&tag) || own.hidden {
                continue;
            }
            if tag == "br" || is_paragraph(tag) {
                out.push((" ".into(), own.clone()));
            }
            self.runs(e, &own, out);
        }
    }

    /// Whether the first row holds column names: marked so, or no plain
    /// number in it but years (2024, 2025 …). A table of one row holds only
    /// data.
    fn holds_names(&self, row: usize, grid: &[Vec<PastedCell>]) -> bool {
        if grid.len() < 2 {
            return false;
        }
        let cells = self.row_cells(row);
        if cells.iter().all(|c| self.element(*c).tag == "th") {
            return true;
        }
        let mut texts = grid[0].iter().map(|c| c.text.as_str());
        texts.clone().any(|t| !t.is_empty()) && !texts.any(is_number_not_year)
    }

    // ----- pictures ---------------------------------------------------------

    fn picture(&mut self, e: &Element, out: &mut Vec<Part>, at: &At) {
        let (width, height) = (size(e, "width"), size(e, "height"));
        if [width, height].iter().any(|n| n.is_some_and(|n| n <= 2.0)) {
            return; // a tracking pixel
        }
        let src = e.attr("src").unwrap_or("").trim();
        let start: String = src
            .chars()
            .take(32)
            .collect::<String>()
            .to_ascii_lowercase();
        if ["http://", "https://", "//"]
            .iter()
            .any(|s| start.starts_with(s))
        {
            self.out.left.web += 1;
            return;
        }
        let kinds = [
            "data:image/png;base64,",
            "data:image/jpeg;base64,",
            "data:image/jpg;base64,",
        ];
        let data = kinds.iter().find(|k| start.starts_with(*k));
        let bytes = data.and_then(|k| {
            let plain: String = src[k.len()..].split_ascii_whitespace().collect();
            base64_decode(&plain)
        });
        let named = start.starts_with("file:") || start.starts_with("cid:");
        if (bytes.is_none() && !named) || self.out.pictures.len() >= MAX_PICTURES {
            self.out.left.other += 1;
            return;
        }
        let new = self.out.pictures.len();
        self.out.pictures.push(CopiedPicture {
            bytes,
            alt: alt_text(e),
            width,
        });
        self.put(Part::Picture(new), out, at);
    }
}

fn item(inlines: Vec<Inline>) -> ListItem {
    ListItem {
        inlines,
        children: Vec::new(),
        track: Track::NONE,
    }
}

fn empty_cell(look: &CellLook) -> PastedCell {
    PastedCell {
        text: String::new(),
        look: look.clone(),
    }
}

/// The inlines of a line; blocks have gone elsewhere.
fn inlines_of(parts: Vec<Part>) -> Vec<Inline> {
    let inlines = parts.into_iter().filter_map(|p| match p {
        Part::Inline(i) => Some(i),
        _ => None,
    });
    inlines.collect()
}

fn align_of(align: Option<TextAlign>, rtl: bool) -> Option<Align> {
    Some(match (align?, rtl) {
        (TextAlign::Center, _) => Align::Center,
        (TextAlign::Justify, _) => Align::Justify,
        (TextAlign::End, _) | (TextAlign::Left, true) | (TextAlign::Right, false) => Align::End,
        _ => return None,
    })
}

/// The spacing of a block copied in DocuGrid, if it is right.
fn give_format(block: &mut Block, e: &Element) {
    let format = e.attr("data-format");
    if let Some(format) = format.and_then(|f| serde_json::from_str(f).ok()) {
        block.format = format;
        if !matches!(block.content, BlockContent::Paragraph { .. }) {
            block.format = std::mem::take(&mut block.format).for_others();
        }
        if !block.is_fine() {
            block.format = ParagraphFormat::default();
        }
    }
}

fn own_block(kind: &str, json: &str) -> Option<Block> {
    let mut value: Value = serde_json::from_str(json).ok()?;
    value.as_object_mut()?.insert("type".into(), kind.into());
    let content: BlockContent = serde_json::from_value(value).ok()?;
    block(content).filter(|b| !b.content.is_text() && b.is_fine())
}

fn own_inline(e: &Element) -> Option<Inline> {
    let track = Track::NONE;
    let attr = |class: &str, name: &str| e.attr(name).filter(|_| e.has_class(class));
    if e.tag == "sup" {
        let mut note: Value = serde_json::from_str(e.attr("data-note")?).ok()?;
        note.as_object_mut()?
            .insert("type".into(), "footnote".into());
        return serde_json::from_value(note)
            .ok()
            .filter(|n| matches!(n, Inline::Footnote { inlines, .. } if !inlines.is_empty()));
    }
    if let Some(reference) = attr("data-pill", "data-ref") {
        let reference = reference.to_owned();
        return Some(Inline::DataPill { reference, track });
    }
    if let Some(latex) = attr("math-inline", "data-latex") {
        let latex = latex.to_owned();
        return Some(Inline::Math { latex, track });
    }
    if let Some(target) = attr("cross-ref", "data-target") {
        let target = BlockId::new(target).ok()?;
        return Some(Inline::CrossRef { target, track });
    }
    if let Some(source) = attr("citation", "data-cite") {
        let pages = e.attr("data-cite-pages");
        return Some(Inline::Citation(Citation {
            source: SourceId::new(source).ok()?,
            pages: pages
                .filter(|p| !p.is_empty() && p.len() <= 40)
                .map(str::to_owned),
            track,
        }));
    }
    let reference = attr("inline-sparkline", "data-spark")?.to_owned();
    Some(Inline::Sparkline(Sparkline {
        reference,
        style: match e.attr("data-spark-style") {
            Some("bars") => SparklineStyle::Bars,
            _ => SparklineStyle::Line,
        },
        color: e.attr("data-spark-color").and_then(color),
        track,
    }))
}

/// `-1,200.5`, `(300)`, `12%`, but not a year.
fn is_number_not_year(text: &str) -> bool {
    let year = text.len() == 4 && (text.starts_with("19") || text.starts_with("20"));
    if year && text.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let body = text.strip_prefix(['-', '(']).unwrap_or(text);
    let body = body.strip_suffix(')').unwrap_or(body);
    let body = body.strip_suffix('%').unwrap_or(body);
    let (whole, decimals) = body.rsplit_once('.').unwrap_or(("", body));
    let digits = |s: &str, comma: bool| {
        s.bytes()
            .all(|b| b.is_ascii_digit() || (comma && b == b','))
    };
    body.ends_with(|c: char| c.is_ascii_digit())
        && digits(whole, true)
        && digits(decimals, !body.contains('.'))
}

/// A picture's width or height in pixels.
fn size(e: &Element, name: &str) -> Option<f64> {
    let number = |s: &str| {
        let s = s.trim();
        let end = s.find(|c: char| !(c.is_ascii_digit() || c == '.'));
        s[..end.unwrap_or(s.len())].parse::<f64>().ok()
    };
    if let Some(n) = e.attr(name) {
        return number(n);
    }
    let mut set = e
        .attr("style")?
        .split(';')
        .filter_map(|d| d.split_once(':'));
    let (_, value) = set.find(|(n, _)| n.trim().eq_ignore_ascii_case(name))?;
    number(value).filter(|_| value.trim().to_ascii_lowercase().ends_with("px"))
}

/// A picture's description, without the note Word adds to its own.
fn alt_text(e: &Element) -> String {
    let alt = squeeze(e.attr("alt").unwrap_or(""));
    let notes = [
        "Description automatically generated",
        "AI-generated content may be incorrect.",
        "AI-generated content may be incorrect",
    ];
    let mut alt = notes
        .iter()
        .find_map(|n| alt.strip_suffix(n))
        .unwrap_or(&alt)
        .trim_end();
    if let Some((end, _)) = alt.char_indices().nth(MAX_ALT) {
        alt = &alt[..end];
    }
    alt.to_owned()
}
