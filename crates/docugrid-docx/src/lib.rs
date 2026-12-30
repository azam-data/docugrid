//! An editable Word (`.docx`) copy of a DocuGrid report (blueprint S47–S48).
//!
//! The PDF stays the record; the Word copy is for people who need to edit
//! or reuse the text. It is written as plain Office Open XML from the same
//! document, theme and data the PDF uses:
//!
//! * prose with bold, italic, underline, strike, colour, highlight, size
//!   and links; headings as Word's Heading 1–3 (so the navigation pane and
//!   a table of contents work); bulleted and numbered lists, nested;
//! * calculation tables as Word tables with a repeating header row;
//! * charts as SVG pictures with a PNG fallback for older Word versions;
//! * pictures (crop applied);
//! * equations as Office Math, so they stay editable;
//! * footnotes, endnotes, cross-references (as links to bookmarks), captions with
//!   Word's own `SEQ` numbering, and contents lists as Word fields;
//! * one Word section per DocuGrid section, with paper size, orientation,
//!   margins, columns, headers, footers, page numbers, page borders and
//!   what stands behind the text.
//!
//! What does not carry over is reported as warnings (for example LaTeX the
//! equation converter does not know).
//! Nothing here reads or writes files: the caller gets bytes.

mod canvas;
mod changes;
mod comments;
mod group;
mod lists;
mod looks;
mod omml;
mod own_styles;
mod page_look;
mod sidebars;
mod tables;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::{Cursor, Write as _};

use docugrid_ast::{
    Align, Block, BlockContent, BlockId, BlockTrack, BorderStyle, Change, ChartWidth, Citations,
    Comment, ContentsList, DocumentDetails, FormatChange, FrameLine, Indents, IndexTerm, Inline,
    Lang, Marks, ParagraphBorder, ParagraphFormat, ParagraphStyle, Placement, Script, Section,
    Sparkline, TabAlign, TabLeader, TabStop, TableLayout, TableLines, Track, index_mark_at,
};
use docugrid_media::Format;
use docugrid_typeset::compile::Input;
use docugrid_typeset::compile::needs_landscape;
use docugrid_typeset::theme::{
    BindingSide, LineRestart, MasterPage, Numbering, Orientation, Running, RunningPair,
    RunningPart, Typography,
};
use docugrid_typeset::{PictureBox, Room, SPARKLINE_WIDTH_EM, draw_sparkline, theme::Generated};

use changes::Changes;
use comments::Comments;
pub use group::export_group;
use group::{Place, Whole};
pub use omml::{Converted, to_omml};
use page_look::Behind;

/// A finished Word file.
#[derive(Debug, Clone)]
pub struct DocxOutput {
    pub bytes: Vec<u8>,
    /// What did not carry over exactly.
    pub warnings: Vec<String>,
}

/// Why no Word file was written.
#[derive(Debug, thiserror::Error)]
pub enum DocxError {
    /// References that do not resolve (the same check the PDF export makes).
    #[error("broken references: {}", .0.join(", "))]
    Broken(Vec<String>),
    #[error("chart {chart}: {error}")]
    Chart { chart: String, error: String },
    #[error("image {asset}: {error}")]
    Image { asset: String, error: String },
    #[error("writing the Word file: {0}")]
    Zip(String),
}

/// XML text: escapes markup characters and drops characters XML 1.0 cannot
/// hold (control characters other than tab and line breaks).
#[must_use]
pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' | '\r' => out.push(c),
            c if c.is_control() || matches!(c, '\u{FFFE}' | '\u{FFFF}') => {}
            c => out.push(c),
        }
    }
    out
}

const NS: &str = concat!(
    r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" "#,
    r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" "#,
    r#"xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" "#,
    r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" "#,
    r#"xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture" "#,
    r#"xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math" "#,
    r#"xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" "#,
    r#"xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" "#,
    r#"xmlns:v="urn:schemas-microsoft-com:vml" "#,
    r#"xmlns:o="urn:schemas-microsoft-com:office:office""#
);

const REL_IMAGE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
const REL_LINK: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";
const REL_HEADER: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/header";
const REL_FOOTER: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer";

const EMU_PER_MM: f64 = 36_000.0;

/// How far in the paragraph styles stand on both sides, in twips.
const QUOTE_INSET: i64 = 567;
const CALLOUT_INSET: i64 = 170;
/// About how high a caption of one line is with the space round it.
const CAPTION_MM: f64 = 8.0;
/// The height of Noto Sans's capitals and the depth below its lines, by its
/// size.
const CAP_HEIGHT_EM: f64 = 0.714;
const LETTER_DESCENT_EM: f64 = 0.293;

/// What a paragraph's style or list level gives it already: its own indents
/// need adding to these, as Word's take their place.
#[derive(Clone, Copy)]
struct Own {
    /// Whether it begins its block, and ends it (a list has a paragraph an
    /// item): only there does the space around the block go.
    first: bool,
    last: bool,
    left: i64,
    right: i64,
    hanging: i64,
}

impl Own {
    /// A block of one paragraph, `sides` in from both sides.
    fn inset(sides: i64) -> Self {
        Self {
            first: true,
            last: true,
            left: sides,
            right: sides,
            hanging: 0,
        }
    }
}

/// How a paragraph of a block flows from page to page (Phase WP): `own`
/// says whether it begins and ends its block, so that a list is kept
/// together as a whole.
fn flow_props(f: &ParagraphFormat, own: Own) -> String {
    let mut s = String::new();
    if (f.keep_with_next && own.last) || (f.keep_together && !own.last) {
        s.push_str("<w:keepNext/>");
    }
    if f.keep_together {
        s.push_str("<w:keepLines/>");
    }
    if f.page_break_before && own.first {
        s.push_str("<w:pageBreakBefore/>");
    }
    if f.allow_lone_lines {
        s.push_str("<w:widowControl w:val=\"0\"/>");
    }
    s
}

/// A paragraph's tab stops (Phase WP), measured as Word does from the
/// margin.
fn tab_props(tabs: &[TabStop]) -> String {
    if tabs.is_empty() {
        return String::new();
    }
    let mut s = String::from("<w:tabs>");
    for t in tabs {
        let val = match t.align {
            TabAlign::Start => "left",
            TabAlign::Center => "center",
            TabAlign::End => "right",
            TabAlign::Decimal => "decimal",
        };
        let leader = match t.leader {
            TabLeader::None => "",
            TabLeader::Dots => " w:leader=\"dot\"",
            TabLeader::Dashes => " w:leader=\"hyphen\"",
            TabLeader::Line => " w:leader=\"underscore\"",
        };
        let _ = write!(
            s,
            "<w:tab w:val=\"{val}\"{leader} w:pos=\"{}\"/>",
            twips(f64::from(t.at_tenths_mm) / 10.0)
        );
    }
    s.push_str("</w:tabs>");
    s
}

/// A paragraph's border and shading (Phase WP) in Word's terms. Word joins
/// the borders of paragraphs that follow each other and have the same, so a
/// list's items share one frame.
fn box_props(f: &ParagraphFormat) -> String {
    let mut s = String::new();
    if let Some(b) = f.border.as_ref().filter(|b| !b.is_none()) {
        s.push_str("<w:pBdr>");
        // Word's left is the side the text starts at, also in Arabic.
        for (name, on) in [
            ("top", b.top),
            ("left", b.start),
            ("bottom", b.bottom),
            ("right", b.end),
        ] {
            if on {
                s.push_str(&border_edge(name, b));
            }
        }
        s.push_str("</w:pBdr>");
    }
    if let Some(fill) = &f.shading {
        let _ = write!(
            s,
            "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{}\"/>",
            &fill[1..]
        );
    }
    s
}

fn border_edge(name: &str, b: &ParagraphBorder) -> String {
    let val = match b.style {
        BorderStyle::Solid => "single",
        BorderStyle::Dashed => "dashed",
        BorderStyle::Dotted => "dotted",
        BorderStyle::Double => "double",
    };
    // Eighths of a point, 2 to 96; the room in whole points, 0 to 31.
    let sz = (u16::from(b.width_tenths_pt) * 8 / 10).clamp(2, 96);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let space = ((f64::from(b.padding_tenths_mm) / 10.0) * 72.0 / 25.4)
        .round()
        .min(31.0) as u8;
    let color = b.color.as_deref().map_or("auto", |c| &c[1..]);
    format!("<w:{name} w:val=\"{val}\" w:sz=\"{sz}\" w:space=\"{space}\" w:color=\"{color}\"/>")
}

fn twips(mm: f64) -> i64 {
    #[allow(clippy::cast_possible_truncation)]
    let t = (mm * 1440.0 / 25.4).round() as i64;
    t
}

fn emu(mm: f64) -> i64 {
    #[allow(clippy::cast_possible_truncation)]
    let e = (mm * EMU_PER_MM).round() as i64;
    e
}

fn half_points(pt: f64) -> i64 {
    #[allow(clippy::cast_possible_truncation)]
    let h = (pt * 2.0).round() as i64;
    h
}

fn hex(color: &str) -> String {
    color.trim_start_matches('#').to_ascii_uppercase()
}

fn is_arabic(c: char) -> bool {
    matches!(u32::from(c), 0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF)
}

fn is_bangla(c: char) -> bool {
    matches!(u32::from(c), 0x0980..=0x09FF)
}

/// How a block may be referred to ("Table 3", a heading's text, ...).
#[derive(Debug, Clone)]
struct Target {
    bookmark: String,
    text: String,
}

#[derive(Clone)]
struct Rel {
    id: String,
    kind: &'static str,
    target: String,
    external: bool,
}

/// A picture already in the package: (png rel, svg rel, aspect h/w).
#[derive(Clone)]
struct Picture {
    png: String,
    svg: Option<String>,
    aspect: f64,
}

struct Writer<'a> {
    input: Input<'a>,
    rels: Vec<Rel>,
    media: Vec<(String, Vec<u8>)>,
    parts: Vec<(String, String)>,
    content_overrides: Vec<(String, &'static str)>,
    charts: BTreeMap<String, Picture>,
    /// By their SVG.
    sparklines: BTreeMap<String, Picture>,
    images: BTreeMap<String, Picture>,
    comments: Comments,
    changes: Changes,
    /// What the block being written has from a style of the report's own.
    paragraph: own_styles::ParagraphLook,
    footnotes: Vec<String>,
    endnotes: Vec<String>,
    /// How many of the endnotes are in the documents before this one.
    endnotes_before: usize,
    /// The lists as Word numbers them, in order.
    lists: Vec<lists::WordList>,
    /// How many of them are in the documents before this one.
    lists_before: usize,
    /// The first numbers of the lists that don't start at 1.
    list_starts: BTreeMap<String, u32>,
    targets: BTreeMap<String, Target>,
    broken: BTreeSet<String>,
    warnings: Vec<String>,
    drawing_id: u32,
    bookmark_id: u32,
    /// Section being written (for headers, footers and widths).
    text_width_mm: f64,
    current: Option<(Section, MasterPage)>,
    /// The section's page numbers still have to restart.
    restart_pending: bool,
    /// The section's first page is still to be written.
    first_pending: bool,
    /// The headers (`false`) and footers (`true`) written so far, by which
    /// pages they are for: a later section shows them unless it has its own.
    running_kinds: BTreeSet<(bool, &'static str)>,
    running_count: usize,
    /// The files of pictures in headers and footers.
    running_pictures: BTreeMap<String, Picture>,
    /// The files of pictures behind the text.
    look_files: BTreeMap<String, String>,
    /// The Word section being written: a section with columns becomes
    /// several Word sections, one per run of columns or spanning blocks.
    part_cols: u8,
    part_gap_mm: f64,
    /// Draw a line between the columns (`w:sep`).
    part_line: bool,
    /// The part starts on a new page (else it follows on, "continuous").
    part_new_page: bool,
    part_empty: bool,
    /// How each source is cited (Phase 11).
    cites: Citations<'a>,
    /// Whether a contents list or an index is there for Word to fill.
    needs_update: bool,
    /// Where the document stands in its group; `None` for one by itself.
    place: Option<Place>,
    whole: Whole,
    /// The tables, figures and equations numbered so far.
    numbered: (u32, u32, u32),
    /// The text box being written, as a warning names it, and how its words
    /// are set when that is large.
    in_box: Option<&'static str>,
    large: Option<sidebars::LargeText>,
    /// The room for a picture or chart in the free-layout frame being
    /// written, in mm from its top.
    frame_height_mm: Option<f64>,
    /// The linked text boxes so far: each chain has a number in the file.
    chains: u16,
    /// The comments of the documents written so far.
    said: Vec<Comment>,
    /// Whether they have tracked changes, and Word goes on tracking.
    has_changes: bool,
    tracking: bool,
}

impl<'a> Writer<'a> {
    fn new(input: Input<'a>, whole: Whole) -> Self {
        Self {
            input,
            rels: Vec::new(),
            media: Vec::new(),
            parts: Vec::new(),
            content_overrides: Vec::new(),
            charts: BTreeMap::new(),
            sparklines: BTreeMap::new(),
            images: BTreeMap::new(),
            comments: Comments::new(input.document, 0),
            changes: Changes::default(),
            paragraph: own_styles::ParagraphLook::default(),
            footnotes: Vec::new(),
            endnotes: Vec::new(),
            endnotes_before: 0,
            lists: Vec::new(),
            lists_before: 0,
            list_starts: input
                .document
                .list_starts()
                .into_iter()
                .map(|(id, n)| (id.to_string(), n))
                .collect(),
            targets: BTreeMap::new(),
            broken: BTreeSet::new(),
            warnings: Vec::new(),
            drawing_id: 0,
            bookmark_id: 0,
            text_width_mm: 160.0,
            current: None,
            restart_pending: false,
            first_pending: false,
            running_kinds: BTreeSet::new(),
            running_count: 0,
            running_pictures: BTreeMap::new(),
            look_files: BTreeMap::new(),
            part_cols: 1,
            part_gap_mm: 6.0,
            part_line: false,
            part_new_page: true,
            part_empty: true,
            cites: Citations::new(input.document),
            needs_update: false,
            place: None,
            whole,
            numbered: (0, 0, 0),
            in_box: None,
            large: None,
            frame_height_mm: None,
            chains: 0,
            said: Vec::new(),
            has_changes: false,
            tracking: false,
        }
    }

    fn warn(&mut self, w: impl Into<String>) {
        let w = w.into();
        if !self.warnings.contains(&w) {
            self.warnings.push(w);
        }
    }

    fn rel(&mut self, kind: &'static str, target: String, external: bool) -> String {
        // rId1–rId9 are the fixed parts (styles, numbering, ...).
        let id = format!("rId{}", self.rels.len() + 10);
        self.rels.push(Rel {
            id: id.clone(),
            kind,
            target,
            external,
        });
        id
    }

    fn add_media(&mut self, ext: &str, bytes: Vec<u8>) -> String {
        let name = format!("media/image{}.{ext}", self.media.len() + 1);
        self.media.push((name.clone(), bytes));
        self.rel(REL_IMAGE, name, false)
    }

    /// Captions numbered the way the PDF numbers them, so cross-references
    /// read the same.
    fn scan(&mut self) {
        let typo = self.input.theme.typography.clone();
        let (mut tables, mut figures, mut equations) = self.numbered;
        let mark = self.place.as_ref().map_or_else(String::new, Place::mark);
        let data = self.input.data;
        for (n, block) in self
            .input
            .document
            .sections
            .iter()
            .flat_map(|s| s.blocks.iter())
            .enumerate()
        {
            // What was taken out has the number it would have, and leaves it
            // to the next one.
            let before = (tables, figures, equations);
            let text = match &block.content {
                BlockContent::Table { .. } => {
                    tables += 1;
                    format!("{} {tables}", typo.table_supplement)
                }
                BlockContent::Chart { .. } | BlockContent::Image { .. } => {
                    figures += 1;
                    format!("{} {figures}", typo.figure_supplement)
                }
                BlockContent::Equation { .. } if typo.number_equations => {
                    equations += 1;
                    format!("({equations})")
                }
                BlockContent::Equation { .. } => "equation".into(),
                BlockContent::Heading { inlines, .. } | BlockContent::Paragraph { inlines, .. } => {
                    plain(inlines, data).chars().take(60).collect()
                }
                BlockContent::List { .. } => "list".into(),
                BlockContent::PageBreak => "page".into(),
                BlockContent::ColumnBreak => "column".into(),
                BlockContent::Bibliography { .. } => "references".into(),
                BlockContent::Index => "index".into(),
                BlockContent::Contents { .. } => "contents".into(),
            };
            if block.is_gone() {
                (tables, figures, equations) = before;
            }
            self.targets.insert(
                block.id.as_str().to_string(),
                Target {
                    bookmark: format!("dg{mark}{n}"),
                    text,
                },
            );
        }
        self.numbered = (tables, figures, equations);
    }

    fn bookmark(&mut self, id: &BlockId) -> (String, String) {
        let Some(t) = self.targets.get(id.as_str()) else {
            return (String::new(), String::new());
        };
        self.bookmark_id += 1;
        let n = self.bookmark_id;
        (
            format!("<w:bookmarkStart w:id=\"{n}\" w:name=\"{}\"/>", t.bookmark),
            format!("<w:bookmarkEnd w:id=\"{n}\"/>"),
        )
    }

    // ---- runs ---------------------------------------------------------

    /// What goes in a run's `w:rPr`.
    fn run_props(&self, text: &str, marks: &Marks, lang: Option<Lang>) -> String {
        let large = self.large.as_ref().map(|l| l.under(marks));
        let marks = large.as_ref().unwrap_or(marks);
        let words = own_styles::Words::of(marks, &self.paragraph, &self.input.theme.styles);
        let marks = &words.direct;
        let mut p = String::new();
        if marks.link.is_some() {
            p.push_str("<w:rStyle w:val=\"Hyperlink\"/>");
        } else if let Some(id) = &words.style {
            let _ = write!(p, "<w:rStyle w:val=\"{}\"/>", own_styles::word_id(id));
        }
        let cs_font = if text.chars().any(is_arabic) || lang == Some(Lang::Ar) {
            Some("Noto Naskh Arabic")
        } else if text.chars().any(is_bangla) || lang == Some(Lang::Bn) {
            Some("Noto Sans Bengali")
        } else {
            None
        };
        // A font for the letters of another script comes with the font of the
        // rest, which a style may give.
        let family = match cs_font {
            Some(_) => words.font.as_deref(),
            None => marks.font.as_deref(),
        }
        .filter(|f| docugrid_typeset::fonts::FAMILIES.contains(f));
        if family.is_some() || cs_font.is_some() {
            let latin = family.unwrap_or("Noto Sans");
            let cs = cs_font.or(family).unwrap_or("Noto Sans");
            let _ = write!(
                p,
                "<w:rFonts w:ascii=\"{latin}\" w:hAnsi=\"{latin}\" w:cs=\"{cs}\"/>"
            );
        }
        for (on, off, names) in [
            (marks.bold, words.off.bold, &["b", "bCs"][..]),
            (marks.italic, words.off.italic, &["i", "iCs"]),
            (marks.small_caps, words.off.small_caps, &["smallCaps"]),
            (marks.strike, words.off.strike, &["strike"]),
        ] {
            for name in names {
                if on {
                    let _ = write!(p, "<w:{name}/>");
                } else if off {
                    let _ = write!(p, "<w:{name} w:val=\"0\"/>");
                }
            }
        }
        if let Some(c) = &marks.color {
            let _ = write!(p, "<w:color w:val=\"{}\"/>", hex(c.as_str()));
        }
        if let Some(tenths) = marks.letter_spacing_tenths_pt {
            let _ = write!(p, "<w:spacing w:val=\"{}\"/>", tenths * 2);
        }
        if let Some(size) = marks.size_half_pt {
            let _ = write!(p, "<w:sz w:val=\"{size}\"/><w:szCs w:val=\"{size}\"/>");
        }
        if marks.underline {
            p.push_str("<w:u w:val=\"single\"/>");
        } else if words.off.underline {
            p.push_str("<w:u w:val=\"none\"/>");
        }
        if let Some(h) = &marks.highlight {
            let _ = write!(
                p,
                "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{}\"/>",
                hex(h.as_str())
            );
        }
        match marks.script {
            Some(Script::Super) => p.push_str("<w:vertAlign w:val=\"superscript\"/>"),
            Some(Script::Sub) => p.push_str("<w:vertAlign w:val=\"subscript\"/>"),
            None => {}
        }
        if text.chars().any(is_arabic) || lang == Some(Lang::Ar) {
            p.push_str("<w:rtl/><w:lang w:bidi=\"ar-SA\"/>");
        } else if text.chars().any(is_bangla) || lang == Some(Lang::Bn) {
            p.push_str("<w:lang w:bidi=\"bn-BD\"/>");
        }
        p
    }

    fn text_run(&self, text: &str, marks: &Marks, lang: Option<Lang>) -> String {
        let mut props = self.run_props(text, marks, lang);
        if let Some(change) = marks.formatted.as_deref() {
            let was = self.run_props(text, &change.was, lang);
            props.push_str(&self.changes.look("w:rPr", &change.author, &change.at, &was));
        }
        if !props.is_empty() {
            props = format!("<w:rPr>{props}</w:rPr>");
        }
        // A tab is Word's own element; in `w:t` it would be a space.
        let body = text
            .split('\t')
            .map(|t| format!("<w:t xml:space=\"preserve\">{}</w:t>", esc(t)))
            .collect::<Vec<_>>()
            .join("<w:tab/>");
        format!("<w:r>{props}{body}</w:r>")
    }

    fn link(&mut self, link: &str, inner: &str) -> String {
        if let Some(id) = link.strip_prefix('#') {
            match self.targets.get(id) {
                Some(t) => format!(
                    "<w:hyperlink w:anchor=\"{}\" w:history=\"1\">{inner}</w:hyperlink>",
                    t.bookmark
                ),
                None => {
                    self.broken.insert(format!("#{id}"));
                    inner.to_string()
                }
            }
        } else {
            let rel = self.rel(REL_LINK, link.to_string(), true);
            format!("<w:hyperlink r:id=\"{rel}\" w:history=\"1\">{inner}</w:hyperlink>")
        }
    }

    fn inlines(&mut self, inlines: &[Inline], lang: Option<Lang>) -> String {
        let mut s = String::new();
        let data = self.input.data;
        for (n, i) in inlines.iter().enumerate() {
            let track = i.track();
            match i {
                Inline::Text { text, marks } => {
                    if let Some(index) = index_mark_at(inlines, n) {
                        s.push_str(&self.changes.runs(track, index_mark(index)));
                    }
                    let mut runs = String::new();
                    for (n, line) in text.split('\n').enumerate() {
                        if n > 0 {
                            runs.push_str("<w:r><w:br/></w:r>");
                        }
                        if !line.is_empty() {
                            runs.push_str(&self.text_run(line, marks, lang));
                        }
                    }
                    let runs = self.changes.runs(track, runs);
                    let (before, after) = self.comments.around(marks);
                    s.push_str(&before);
                    match &marks.link {
                        // It was taken out along with what it leads to.
                        Some(l)
                            if i.is_deleted()
                                && l.as_str()
                                    .strip_prefix('#')
                                    .is_some_and(|id| !self.targets.contains_key(id)) =>
                        {
                            s.push_str(&runs);
                        }
                        Some(l) => {
                            let l = l.as_str().to_string();
                            s.push_str(&self.link(&l, &runs));
                        }
                        None => s.push_str(&runs),
                    }
                    s.push_str(&after);
                }
                Inline::DataPill { reference, .. } => match data.pill(reference) {
                    Some(v) => {
                        let run = self.text_run(&v, &Marks::default(), lang);
                        s.push_str(&self.changes.runs(track, run));
                    }
                    None => {
                        self.broken.insert(format!("data pill {reference}"));
                    }
                },
                Inline::Sparkline(sparkline) => {
                    let run = self.sparkline(sparkline);
                    s.push_str(&self.changes.runs(track, run));
                }
                Inline::Citation(c) => match self.cites.cite(c) {
                    Some(label) => {
                        let run = self.text_run(&label, &Marks::default(), lang);
                        s.push_str(&self.changes.runs(track, run));
                    }
                    None => {
                        self.broken
                            .insert(format!("citation of source {}", c.source));
                    }
                },
                Inline::Math { latex, .. } => match to_omml(latex, &|r| data.pill(r)) {
                    Ok(c) => {
                        if !c.exact {
                            self.warn(format!(
                                "an equation ({}) was partly kept as text; check it in Word",
                                latex.chars().take(40).collect::<String>()
                            ));
                        }
                        let math = format!("<m:oMath>{}</m:oMath>", c.xml);
                        s.push_str(&self.changes.runs(track, math));
                    }
                    Err(r) => {
                        self.broken.insert(format!("data pill {r}"));
                    }
                },
                Inline::CrossRef { target, .. } => match self.targets.get(target.as_str()).cloned()
                {
                    Some(t) => {
                        let run = self.text_run(&t.text, &Marks::default(), lang);
                        let run = self.changes.runs(track, run);
                        let _ = write!(
                            s,
                            "<w:hyperlink w:anchor=\"{}\" w:history=\"1\">{run}</w:hyperlink>",
                            t.bookmark
                        );
                    }
                    // It was taken out along with what it refers to.
                    None if i.is_deleted() => {}
                    None => {
                        self.broken.insert(format!("#{target}"));
                    }
                },
                Inline::Footnote {
                    inlines, endnote, ..
                } => {
                    if let Some(place) = self.in_box {
                        // Word has no notes in text boxes.
                        self.warn(format!(
                            "a note in {place} is in brackets: Word has none in a text box"
                        ));
                        let inner = self.inlines(inlines, lang);
                        let edge = |t| self.text_run(t, &Marks::default(), lang);
                        let note = format!("{}{inner}{}", edge(" ("), edge(")"));
                        s.push_str(&self.changes.runs(track, note));
                        continue;
                    }
                    // Word has no comments in notes.
                    let comments = std::mem::take(&mut self.comments);
                    // Nor the look of the paragraph that the note is on.
                    let paragraph = std::mem::take(&mut self.paragraph);
                    let inner = self.inlines(inlines, lang);
                    self.comments = comments;
                    self.paragraph = paragraph;
                    let (notes, kind, style) = if *endnote {
                        (&mut self.endnotes, "endnote", "Endnote")
                    } else {
                        (&mut self.footnotes, "footnote", "Footnote")
                    };
                    let id = notes.len() + 1;
                    notes.push(format!(
                        "<w:{kind} w:id=\"{id}\"><w:p><w:pPr><w:pStyle w:val=\"{style}Text\"/></w:pPr><w:r><w:rPr><w:rStyle w:val=\"{style}Reference\"/></w:rPr><w:{kind}Ref/></w:r><w:r><w:t xml:space=\"preserve\"> </w:t></w:r>{inner}</w:p></w:{kind}>"
                    ));
                    let run = format!(
                        "<w:r><w:rPr><w:rStyle w:val=\"{style}Reference\"/></w:rPr><w:{kind}Reference w:id=\"{id}\"/></w:r>"
                    );
                    s.push_str(&self.changes.runs(track, run));
                }
                Inline::LineBreak { .. } => {
                    s.push_str(&self.changes.runs(track, "<w:r><w:br/></w:r>".into()));
                }
            }
        }
        s
    }

    // ---- blocks -------------------------------------------------------

    /// A paragraph's properties, in the order the schema asks for: how it
    /// flows from page to page (for the paragraph `own` describes), `list`
    /// (`w:numPr`), its tab stops, the text's direction, then `layout`
    /// (`w:spacing`, `w:ind`, `w:jc`). They go in `w:pPr`, see
    /// [`Self::p_pr`].
    fn para_props(
        style: Option<&str>,
        block: &Block,
        own: Option<Own>,
        list: &str,
        layout: &str,
    ) -> String {
        let mut p = String::new();
        if let Some(st) = style {
            let _ = write!(p, "<w:pStyle w:val=\"{st}\"/>");
        }
        if let Some(own) = own {
            p.push_str(&flow_props(&block.format, own));
        }
        p.push_str(list);
        let f = &block.format;
        if own.is_some() {
            if f.no_line_numbers {
                p.push_str("<w:suppressLineNumbers/>");
            }
            p.push_str(&box_props(f));
            p.push_str(&tab_props(&f.tabs));
            if f.no_hyphenation {
                p.push_str("<w:suppressAutoHyphens/>");
            }
        }
        if block.is_rtl() {
            p.push_str("<w:bidi/>");
        }
        p.push_str(layout);
        p
    }

    /// `w:pPr` with these properties, how the block looked `before` if that
    /// was changed, and whether the paragraph's end was put in or taken out.
    fn p_pr(&self, props: &str, block: &Block, before: Option<&str>, end: &Track) -> String {
        let end = self
            .changes
            .end(end.inserted.as_ref(), end.deleted.as_ref());
        let look = match (block.track.formatted.as_deref(), before) {
            (Some(by), Some(was)) => self.changes.look("w:pPr", &by.author, &by.at, was),
            _ => String::new(),
        };
        if props.is_empty() && end.is_empty() && look.is_empty() {
            return String::new();
        }
        format!("<w:pPr>{props}{end}{look}</w:pPr>")
    }

    /// The properties of a paragraph or heading, and the name of its style.
    fn text_props(&self, block: &Block) -> (String, Option<String>) {
        let styles = &self.input.theme.styles;
        let own_style = own_styles::word_style(block, styles);
        if own_style.is_some() && own_styles::is_only_styled(block) {
            let props = Self::para_props(own_style.as_deref(), block, None, "", "");
            return (props, own_style);
        }
        let mut styled = block.clone();
        styled.take_style_format(styles);
        let block = &styled;
        let (style, inset, jc) = match &block.content {
            BlockContent::Heading { level, align, .. } => (
                Some(format!(
                    "Heading{}",
                    (*level).clamp(1, BlockContent::MAX_HEADING_LEVEL)
                )),
                0,
                jc(*align),
            ),
            BlockContent::Paragraph { style, align, .. } => {
                let (style, inset) = match style {
                    ParagraphStyle::Normal => (None, 0),
                    ParagraphStyle::Callout => (Some("Callout".into()), CALLOUT_INSET),
                    ParagraphStyle::Quote => (Some("Quote".into()), QUOTE_INSET),
                };
                (style, inset, jc(*align))
            }
            _ => (None, 0, ""),
        };
        let own = Own::inset(inset);
        let style = own_style.or(style);
        let layout = format!("{}{jc}", self.layout_props(block, own));
        let props = Self::para_props(style.as_deref(), block, Some(own), "", &layout);
        (props, style)
    }

    /// `w:pPr` of a paragraph or heading, and the name of its style.
    fn text_p_pr(&self, block: &Block) -> (String, Option<String>) {
        let (props, style) = self.text_props(block);
        let by = block.track.formatted.as_deref();
        let was = by.map(|c| self.text_props(&changes::before(block, c)).0);
        let end = Track {
            inserted: block.track.inserted.clone(),
            deleted: block.track.deleted.clone(),
        };
        (self.p_pr(&props, block, was.as_deref(), &end), style)
    }

    /// Writes a paragraph's large first letter to `out`, as Word keeps it: in
    /// a frame of its own before the paragraph. Returns the rest of the text.
    fn drop_cap(
        &mut self,
        block: &Block,
        inlines: &[Inline],
        style: Option<&str>,
        out: &mut String,
    ) -> Option<Vec<Inline>> {
        let drop = block.drop_cap()?;
        if self.frame_height_mm.is_some() {
            self.warn("a large first letter in a frame is an ordinary one in the Word copy: Word has none in a text box");
            return None;
        }
        let mut rest = inlines.to_vec();
        let Some(Inline::Text { text, marks }) = rest.first_mut() else {
            return None;
        };
        let letter = text[..drop.len].to_owned();
        text.replace_range(..drop.len, "");
        let mut look = marks.clone();
        let taken_out = block.is_gone();
        if text.is_empty() {
            rest.remove(0);
            self.comments.skip(&look.comments, rest.first_mut());
        }
        let typo = &self.input.theme.typography;
        let percent = f64::from(block.format.line_percent.unwrap_or(100)) / 100.0;
        let pitch = typo.line_pitch_em() * typo.body_size_pt * percent;
        let lines = f64::from(drop.lines);
        let size = ((lines - 1.0) * pitch / CAP_HEIGHT_EM) + typo.body_size_pt;
        // Word stands the letter's descent on the foot of the frame; it goes
        // down to where the text's own last line stands.
        let lower = LETTER_DESCENT_EM * (size - typo.body_size_pt);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let half_pt = (size * 2.0).round() as u16;
        let large = |m: &mut Marks| {
            m.size_half_pt = Some(half_pt);
            (m.script, m.small_caps, m.letter_spacing_tenths_pt) = (None, false, None);
            (m.underline, m.strike, m.highlight, m.index) = (false, false, None, None);
        };
        // Without its frame's end, the letter goes on into its paragraph.
        // That is how a new large letter is rejected, and the first letter of
        // a new paragraph goes with the rest of it.
        let mut end = Track {
            inserted: look
                .track
                .inserted
                .clone()
                .and(block.track.inserted.clone()),
            deleted: block.track.deleted.clone().filter(|_| taken_out),
        };
        match block.track.formatted.as_deref() {
            Some(by) if by.was.format.drop_cap_lines.is_none() => {
                let was = match look.formatted.take() {
                    Some(was) => was.was,
                    None => Marks {
                        track: Track::NONE,
                        comments: Vec::new(),
                        index: None,
                        ..look.clone()
                    },
                };
                let (author, at) = (by.author.clone(), by.at.clone());
                end.inserted.get_or_insert_with(|| Change {
                    author: author.clone(),
                    at: at.clone(),
                });
                look.formatted = Some(Box::new(FormatChange { author, at, was }));
            }
            _ => {
                if let Some(was) = look.formatted.as_deref_mut() {
                    large(&mut was.was);
                }
            }
        }
        large(&mut look);
        #[allow(clippy::cast_possible_truncation)]
        let (exact, position) = (
            (lines * pitch * 20.0).round() as i64,
            (-lower * 2.0).round() as i64,
        );
        let run = self.text_run(&letter, &look, block.lang).replacen(
            "<w:sz ",
            &format!("<w:position w:val=\"{position}\"/><w:sz "),
            1,
        );
        let run = self.changes.runs(&look.track, run);
        let end = self
            .changes
            .end(end.inserted.as_ref(), end.deleted.as_ref());
        let style = style.map_or_else(String::new, |s| format!("<w:pStyle w:val=\"{s}\"/>"));
        let bidi = if block.is_rtl() { "<w:bidi/>" } else { "" };
        let _ = write!(
            out,
            "<w:p><w:pPr>{style}<w:keepNext/><w:framePr w:dropCap=\"drop\" w:lines=\"{}\" w:wrap=\"around\" w:vAnchor=\"text\" w:hAnchor=\"text\"/>{bidi}<w:spacing w:before=\"0\" w:after=\"0\" w:line=\"{exact}\" w:lineRule=\"exact\"/>{end}</w:pPr>{run}</w:p>",
            drop.lines
        );
        Some(rest)
    }

    /// The block's spacing and indents (Phase WP), added to `own`, what
    /// its style has already.
    fn layout_props(&self, block: &Block, own: Own) -> String {
        let f = &block.format;
        let mut spacing = String::new();
        if let Some(pt) = f.space_before_pt.filter(|_| own.first) {
            let _ = write!(spacing, " w:before=\"{}\"", pt * 20);
        }
        if let Some(pt) = f.space_after_pt.filter(|_| own.last) {
            let _ = write!(spacing, " w:after=\"{}\"", pt * 20);
        }
        if let Some(p) = f.line_percent {
            let line = word_line(&self.input.theme.typography, p);
            let _ = write!(spacing, " w:line=\"{line}\" w:lineRule=\"auto\"");
        }
        let mut s = String::new();
        if !spacing.is_empty() {
            let _ = write!(s, "<w:spacing{spacing}/>");
        }
        let i = f.indents(&block.content, self.text_width_mm);
        if i != Indents::default() {
            // Word's left indent is where the lines after the first start,
            // and the side the text starts at, also in Arabic.
            let further = (-i.first_line).max(0.0);
            let hanging = own.hanging + twips(further);
            let left = own.left + twips(i.start + further);
            let right = own.right + twips(i.end);
            let _ = write!(s, "<w:ind w:left=\"{left}\" w:right=\"{right}\"");
            if hanging > 0 {
                let _ = write!(s, " w:hanging=\"{hanging}\"");
            } else if i.first_line > 0.0 {
                let _ = write!(s, " w:firstLine=\"{}\"", twips(i.first_line));
            }
            s.push_str("/>");
        }
        s
    }

    fn caption(
        &mut self,
        block: &Block,
        caption: &[Inline],
        seq: &str,
        before: bool,
        props: &str,
    ) -> String {
        let label = self
            .targets
            .get(block.id.as_str())
            .map(|t| t.text.clone())
            .unwrap_or_default();
        let (supplement, number) = label.rsplit_once(' ').unwrap_or((label.as_str(), ""));
        let (bs, be) = self.bookmark(&block.id);
        let body = self.inlines(caption, block.lang);
        let keep = if before { "<w:keepNext/>" } else { "" };
        let from = if self.restarts(seq) { " \\r 1" } else { "" };
        format!(
            "<w:p><w:pPr><w:pStyle w:val=\"Caption\"/>{keep}{props}</w:pPr>{bs}<w:r><w:t xml:space=\"preserve\">{} </w:t></w:r><w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> SEQ {seq}{from} \\* ARABIC </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>{}</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>{be}{}{body}</w:p>",
            esc(supplement),
            esc(number),
            if caption.is_empty() {
                ""
            } else {
                "<w:r><w:t xml:space=\"preserve\">: </w:t></w:r>"
            }
        )
    }

    /// A picture or chart with its caption below it. When the text after it
    /// goes around it, both stand in one of Word's frames.
    fn figure(
        &mut self,
        block: &Block,
        drawing: &str,
        width_mm: f64,
        caption: &[Inline],
    ) -> String {
        let in_frame = self.frame_height_mm.is_some();
        let one_column = self.part_cols <= 1 && !in_frame;
        let side = block
            .content
            .wrap_side(width_mm, self.text_width_mm)
            .filter(|_| one_column);
        let place = match &block.content {
            BlockContent::Image { place, .. } | BlockContent::Chart { place, .. } => *place,
            _ => Placement::Center,
        };
        let (frame, jc) = match side {
            Some(side) => (
                format!(
                    "<w:framePr w:w=\"{}\" w:hSpace=\"{}\" w:wrap=\"around\" w:vAnchor=\"text\" w:hAnchor=\"margin\" w:xAlign=\"{}\" w:y=\"1\"/>",
                    twips(width_mm),
                    twips(docugrid_ast::WRAP_GAP_MM),
                    placement(side)
                ),
                placement(Placement::Center),
            ),
            None => (String::new(), placement(place)),
        };
        if in_frame {
            // Just as high as the picture, or its foot would be cut off.
            let spacing = |after| {
                format!(
                    "<w:spacing w:before=\"0\" w:after=\"{after}\" w:line=\"240\" w:lineRule=\"auto\"/><w:jc w:val=\"{jc}\"/>"
                )
            };
            if caption.is_empty() {
                let (bs, be) = self.bookmark(&block.id);
                let props = spacing(0);
                return format!("<w:p><w:pPr>{props}</w:pPr>{bs}{drawing}{be}</w:p>");
            }
            let cap = self.caption(block, caption, "Figure", false, &spacing(120));
            let props = spacing(0);
            return format!("<w:p><w:pPr><w:keepNext/>{props}</w:pPr>{drawing}</w:p>{cap}");
        }
        let cap = self.caption(
            block,
            caption,
            "Figure",
            false,
            &format!("{frame}<w:jc w:val=\"{jc}\"/>"),
        );
        format!(
            "<w:p><w:pPr><w:keepNext/>{frame}<w:jc w:val=\"{jc}\"/></w:pPr>{drawing}</w:p>{cap}"
        )
    }

    fn picture_xml(&mut self, pic: &Picture, width_mm: f64, alt: &str) -> String {
        self.shaped_xml(
            pic,
            (width_mm, width_mm * pic.aspect),
            &Shape::default(),
            alt,
        )
    }

    /// A picture `size` mm wide and high, turned and with a border, in its
    /// line of text.
    fn shaped_xml(&mut self, pic: &Picture, size: (f64, f64), shape: &Shape, alt: &str) -> String {
        self.drawing_id += 1;
        let id = self.drawing_id;
        let (cx, cy) = (emu(size.0), emu(size.1));
        format!(
            "<w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{cx}\" cy=\"{cy}\"/>{}{}</wp:inline></w:drawing></w:r>",
            shape.around,
            graphic(pic, size, shape, alt, (id, ""))
        )
    }

    /// An SVG as a picture: the SVG itself plus a PNG for Word versions
    /// that cannot draw SVG (Word 2013 and older).
    fn svg_picture(&mut self, svg: &[u8], width_mm: f64) -> Result<Picture, String> {
        let svg = docugrid_typeset::outline_text(svg)?;
        // 200 DPI at the width shown.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let px = (width_mm / 25.4 * 200.0).round().clamp(64.0, 3000.0) as u32;
        let (png, w, h) = docugrid_typeset::rasterize_svg(&svg, px)?;
        let png_rel = self.add_media("png", png);
        let svg_rel = self.add_media("svg", svg);
        Ok(Picture {
            png: png_rel,
            svg: Some(svg_rel),
            aspect: f64::from(h) / f64::from(w),
        })
    }

    /// A small chart in the line, in the size of the body text.
    fn sparkline(&mut self, sparkline: &Sparkline) -> String {
        let reference = &sparkline.reference;
        let Some(values) = self.input.data.series(reference) else {
            self.broken.insert(format!("sparkline {reference}"));
            return String::new();
        };
        let width_mm = SPARKLINE_WIDTH_EM * self.input.theme.typography.body_size_pt * 25.4 / 72.0;
        let made = draw_sparkline(sparkline, &values).and_then(|drawn| {
            let pic = match self.sparklines.get(&drawn.svg) {
                Some(p) => p.clone(),
                None => self.svg_picture(drawn.svg.as_bytes(), width_mm)?,
            };
            self.sparklines.insert(drawn.svg, pic.clone());
            Ok(self.picture_xml(&pic, width_mm, &drawn.alt))
        });
        made.unwrap_or_else(|error| {
            self.broken
                .insert(format!("sparkline {reference} ({error})"));
            String::new()
        })
    }

    fn chart(
        &mut self,
        block: &Block,
        chart: &str,
        width: ChartWidth,
        caption: &[Inline],
    ) -> Result<String, DocxError> {
        let drawn = self.drawn_chart(chart, width, caption)?;
        Ok(drawn.map_or_else(String::new, |d| self.drawn_figure(block, &d, caption)))
    }

    /// A drawing in the text, with its caption.
    fn drawn_figure(&mut self, block: &Block, d: &Drawn, caption: &[Inline]) -> String {
        let drawing = self.shaped_xml(&d.pic, d.size, &d.shape, &d.alt);
        self.figure(block, &drawing, d.room.0, caption)
    }

    /// A chart as large as it is where it is being written; `None` when there
    /// is no such chart.
    fn drawn_chart(
        &mut self,
        chart: &str,
        width: ChartWidth,
        caption: &[Inline],
    ) -> Result<Option<Drawn>, DocxError> {
        let Some(spec) = self.input.charts.charts.get(chart) else {
            self.broken.insert(format!("chart {chart}"));
            return Ok(None);
        };
        let mut width_mm = match width {
            ChartWidth::Half => self.text_width_mm / 2.0,
            _ => self.text_width_mm,
        };
        let pic = if let Some(p) = self.charts.get(chart) {
            p.clone()
        } else {
            let rendered = docugrid_charts::render(spec).map_err(|e| DocxError::Chart {
                chart: chart.to_string(),
                error: e.to_string(),
            })?;
            let p = self
                .svg_picture(rendered.svg.as_bytes(), self.text_width_mm)
                .map_err(|error| DocxError::Chart {
                    chart: chart.to_string(),
                    error,
                })?;
            self.charts.insert(chart.to_string(), p.clone());
            p
        };
        let data = self.input.data;
        let mut alt = plain(caption, data);
        if alt.is_empty() {
            alt = spec
                .title
                .clone()
                .unwrap_or_else(|| format!("Chart {chart}"));
        }
        // In a frame too low for it a chart is smaller, as in the PDF.
        if let Some(high) = self.frame_height_mm
            && pic.aspect > 0.0
        {
            let below = if caption.is_empty() { 0.0 } else { CAPTION_MM };
            width_mm = width_mm.min((high - below).max(10.0) / pic.aspect);
        }
        let size = (width_mm, width_mm * pic.aspect);
        Ok(Some(Drawn {
            pic,
            size,
            shape: Shape::default(),
            alt,
            room: size,
        }))
    }

    /// A picture of the report, ready to be shown `width_mm` wide, turned by
    /// `quarters` of a full turn.
    fn stored_picture(
        &mut self,
        asset: &str,
        bytes: &[u8],
        width_mm: f64,
        crop: Option<&docugrid_ast::Crop>,
        quarters: u8,
    ) -> Result<Picture, DocxError> {
        let crop = crop.map(|c| docugrid_media::Crop {
            left: c.left,
            top: c.top,
            right: c.right,
            bottom: c.bottom,
        });
        let err = |error: String| DocxError::Image {
            asset: asset.to_string(),
            error,
        };
        let prepared = docugrid_media::prepare_for_export(bytes, width_mm, crop, self.input.preset)
            .and_then(|p| docugrid_media::turn(p, quarters, self.input.preset))
            .map_err(|e| err(e.to_string()))?;
        Ok(match prepared.format {
            Format::Svg => self.svg_picture(&prepared.bytes, width_mm).map_err(err)?,
            f => {
                let aspect = if prepared.width > 0 {
                    f64::from(prepared.height) / f64::from(prepared.width)
                } else {
                    0.75
                };
                let rel = self.add_media(f.ext(), prepared.bytes);
                Picture {
                    png: rel,
                    svg: None,
                    aspect,
                }
            }
        })
    }

    fn image(&mut self, block: &Block) -> Result<String, DocxError> {
        let BlockContent::Image { caption, .. } = &block.content else {
            return Ok(String::new());
        };
        let drawn = self.drawn_image(block)?;
        Ok(drawn.map_or_else(String::new, |d| self.drawn_figure(block, &d, caption)))
    }

    /// A picture as large as it is where it is being written; `None` when its
    /// file isn't there.
    fn drawn_image(&mut self, block: &Block) -> Result<Option<Drawn>, DocxError> {
        let BlockContent::Image {
            asset,
            alt,
            crop,
            rotate,
            border,
            caption,
            ..
        } = &block.content
        else {
            return Ok(None);
        };
        let asset = asset.as_str();
        let room = Room {
            width: self.text_width_mm,
            height: self.frame_height_mm.is_none().then(|| {
                self.current
                    .as_ref()
                    .map_or(240.0, |(_, mp)| mp.text_height_mm())
            }),
        };
        let shown = self
            .input
            .assets
            .get(asset)
            .and_then(|bytes| Some((bytes, PictureBox::of(&block.content, bytes, room)?)));
        let Some((bytes, size)) = shown else {
            self.broken.insert(format!("image {asset}"));
            return Ok(None);
        };
        // Word is given it turned by quarters; the rest it turns itself.
        let (quarters, rest) = turns(*rotate);
        let key = format!("{asset}/{crop:?}/{quarters}");
        let pic = if let Some(p) = self.images.get(&key) {
            p.clone()
        } else {
            let p = self.stored_picture(asset, bytes, size.width, crop.as_ref(), quarters)?;
            self.images.insert(key, p.clone());
            p
        };
        let mut alt = alt.trim().to_string();
        if alt.is_empty() {
            alt = plain(caption, self.input.data);
        }
        if alt.is_empty() {
            alt = "Image".into();
        }
        let drawn = if quarters % 2 == 0 {
            (size.width, size.height)
        } else {
            (size.height, size.width)
        };
        let shape = Shape::of(&size, drawn, rest, border.as_ref());
        Ok(Some(Drawn {
            pic,
            size: drawn,
            shape,
            alt,
            room: (size.box_width, size.box_height),
        }))
    }

    fn table(
        &mut self,
        block: &Block,
        name: &str,
        (layout, lines): (TableLayout, TableLines),
        caption: &[Inline],
    ) -> String {
        let Some(data) = self.input.data.table(name) else {
            self.broken.insert(format!("table {name}"));
            return String::new();
        };
        // A wide table gets a landscape page of its own, as in the PDF; not
        // one that was taken out, or the page would stay when it goes.
        if layout == TableLayout::AutoLandscape
            && self.in_box.is_none()
            && !block.is_deleted()
            && let Some((section, mp)) = self.current.clone()
            && mp.orientation == Orientation::Portrait
            && needs_landscape(
                &data,
                self.text_width_mm,
                self.input.theme.typography.body_size_pt,
            )
        {
            let _ = section;
            let mut out = String::new();
            self.end_part(&mut out, false);
            let (saved_cols, saved_width) = (self.part_cols, self.text_width_mm);
            self.part_cols = 1;
            self.part_new_page = true;
            self.text_width_mm = mp.landscape_text_width_mm();
            let cap = self.caption(block, caption, "Table", true, "");
            let t = self.table_xml(&data, lines, block.lang);
            out.push_str(&cap);
            out.push_str(&t);
            self.part_empty = false;
            self.end_part(&mut out, true);
            // Back to portrait: the next part starts a new page.
            self.part_cols = saved_cols;
            self.text_width_mm = saved_width;
            self.part_new_page = true;
            return out;
        }
        let cap = self.caption(block, caption, "Table", true, "");
        let t = self.table_xml(&data, lines, block.lang);
        // A table must be followed by a paragraph before the next table.
        format!("{cap}{t}<w:p><w:pPr><w:pStyle w:val=\"AfterTable\"/></w:pPr></w:p>")
    }

    fn equation(&mut self, block: &Block, latex: &str) -> String {
        let data = self.input.data;
        let converted = match to_omml(latex, &|r| data.pill(r)) {
            Ok(c) => c,
            Err(r) => {
                self.broken.insert(format!("data pill {r}"));
                return String::new();
            }
        };
        if !converted.exact {
            self.warn(format!(
                "an equation ({}) was partly kept as text; check it in Word",
                latex.chars().take(40).collect::<String>()
            ));
        }
        let (bs, be) = self.bookmark(&block.id);
        let w = twips(self.text_width_mm);
        let number = if self.input.theme.typography.number_equations {
            self.targets
                .get(block.id.as_str())
                .map(|t| t.text.clone())
                .unwrap_or_default()
        } else {
            String::new()
        };
        format!(
            "<w:p><w:pPr><w:tabs><w:tab w:val=\"center\" w:pos=\"{}\"/><w:tab w:val=\"right\" w:pos=\"{w}\"/></w:tabs></w:pPr>{bs}<w:r><w:tab/></w:r><m:oMath>{}</m:oMath><w:r><w:tab/><w:t xml:space=\"preserve\">{}</w:t></w:r>{be}</w:p>",
            w / 2,
            converted.xml,
            esc(&number)
        )
    }

    fn block(&mut self, block: &Block, out: &mut String) -> Result<(), DocxError> {
        self.paragraph = own_styles::ParagraphLook::of(block, &self.input.theme.styles);
        let done = self.block_text(block, out);
        self.paragraph = own_styles::ParagraphLook::default();
        done
    }

    fn block_text(&mut self, block: &Block, out: &mut String) -> Result<(), DocxError> {
        match &block.content {
            BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } => {
                let (props, style) = self.text_p_pr(block);
                let mut styled = block.clone();
                styled.take_style_format(&self.input.theme.styles);
                let rest = self.drop_cap(&styled, inlines, style.as_deref(), out);
                let inlines = rest.as_deref().unwrap_or(inlines);
                let (bs, be) = self.bookmark(&block.id);
                let body = self.inlines(inlines, block.lang);
                let _ = write!(out, "<w:p>{props}{bs}{body}{be}</w:p>");
            }
            BlockContent::List {
                ordered,
                look,
                items,
            } => {
                let mut styled = block.clone();
                styled.take_style_format(&self.input.theme.styles);
                let block = &styled;
                let num = self.list_number(block, *ordered, look);
                let was = block.track.formatted.as_deref().map(|c| {
                    let was = changes::before(block, c);
                    let num = match &was.content {
                        BlockContent::List {
                            ordered: o,
                            look: l,
                            ..
                        } if (o, l) != (ordered, look) => self.list_number(&was, *o, l),
                        _ => num,
                    };
                    (was, num)
                });
                let mut s = String::new();
                self.list(items, num, 0, true, (block, was.as_ref()), &mut s);
                out.push_str(&s);
            }
            BlockContent::Table {
                table,
                layout,
                lines,
                caption,
            } => {
                let t = self.table(block, table, (*layout, *lines), caption);
                out.push_str(&t);
            }
            BlockContent::Chart {
                chart,
                width,
                caption,
                ..
            } => {
                let c = self.chart(block, chart, *width, caption)?;
                out.push_str(&c);
            }
            BlockContent::Equation { latex } => {
                let e = self.equation(block, latex);
                out.push_str(&e);
            }
            BlockContent::Image { .. } => {
                let i = self.image(block)?;
                out.push_str(&i);
            }
            BlockContent::PageBreak => {
                out.push_str("<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>");
            }
            BlockContent::Bibliography { all } => self.bibliography(block, *all, out),
            BlockContent::Index => {
                self.needs_update = true;
                let props = Self::para_props(None, block, None, "", "");
                let props = self.p_pr(&props, block, None, &Track::NONE);
                let _ = write!(
                    out,
                    "<w:p>{props}{}</w:p>",
                    list_field(&format!("INDEX{} \\e \", \" \\c \"1\"", self.within()))
                );
            }
            BlockContent::Contents {
                list,
                title,
                levels,
            } => self.contents(*list, title.as_deref(), *levels, out),
            BlockContent::ColumnBreak => {
                // In one column Word would treat it as a page break.
                if self.part_cols > 1 {
                    out.push_str("<w:p><w:r><w:br w:type=\"column\"/></w:r></w:p>");
                }
            }
        }
        Ok(())
    }

    /// A contents list as Word's own field; `title` `None` is the theme's,
    /// empty is none.
    fn contents(
        &mut self,
        list: ContentsList,
        title: Option<&str>,
        levels: Option<u8>,
        out: &mut String,
    ) {
        self.needs_update = true;
        let typo = &self.input.theme.typography;
        let (own, instr) = match list {
            ContentsList::Headings => {
                let n = levels.unwrap_or(BlockContent::USUAL_CONTENTS_LEVELS);
                let instr = format!("TOC \\o \"1-{n}\" \\h \\z \\u{}", self.within());
                (&typo.contents_title, instr)
            }
            ContentsList::Tables => (
                &typo.tables_title,
                format!("TOC \\h \\z \\c \"Table\"{}", self.within()),
            ),
            ContentsList::Figures => (
                &typo.figures_title,
                format!("TOC \\h \\z \\c \"Figure\"{}", self.within()),
            ),
        };
        let title = title.unwrap_or(own);
        if !title.trim().is_empty() {
            let _ = write!(
                out,
                "<w:p><w:pPr><w:pStyle w:val=\"TOCHeading\"/></w:pPr><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                esc(title)
            );
        }
        let field = self.group_contents().unwrap_or_else(|| list_field(&instr));
        let _ = write!(out, "<w:p>{field}</w:p>");
    }

    /// The reference list: one paragraph a work, with a hanging indent
    /// of 1 cm (Phase 11).
    fn bibliography(&mut self, block: &Block, all: bool, out: &mut String) {
        let props = Self::para_props(
            None,
            block,
            None,
            "",
            "<w:ind w:left=\"567\" w:hanging=\"567\"/>",
        );
        let props = self.p_pr(&props, block, None, &Track::NONE);
        let entries = self.cites.entries(all);
        let run = |w: &Self, text: &str, italic: bool| {
            let marks = Marks {
                italic,
                ..Marks::default()
            };
            w.text_run(text, &marks, block.lang)
        };
        if entries.is_empty() {
            let r = run(self, docugrid_typeset::NO_SOURCES, true);
            let _ = write!(out, "<w:p>{props}{r}</w:p>");
        }
        for e in entries {
            let mut body = String::new();
            if let Some(n) = &e.number {
                body.push_str(&run(self, &format!("{n} "), false));
            }
            for r in &e.runs {
                body.push_str(&run(self, &r.text, r.italic));
            }
            let _ = write!(out, "<w:p>{props}{body}</w:p>");
        }
    }

    // ---- sections -----------------------------------------------------

    /// Says where facing pages can come out otherwise in Word, which has
    /// mirrored margins for the whole file or not at all, and goes by the
    /// number a page shows.
    fn warn_facing_pages(&mut self) {
        let mirrored = self.whole.mirror_margins;
        if mirrored
            && pages_used(&self.input).any(|mp| {
                let m = mp.page_margins();
                !mp.mirror_margins && (m.left - m.right).abs() > 0.05
            })
        {
            self.warn("Word mirrors the margins of the whole copy, so pages whose margins do not mirror here can change on even pages");
        }
        let restart = pages_used(&self.input).any(|mp| mp.restart_numbering);
        if (mirrored || self.whole.even_pages) && (restart || self.pages_restart(0)) {
            self.warn("Word goes by the page number shown to tell odd pages from even ones, so where the numbers start again, facing pages can differ from the PDF");
        }
    }

    /// The references to `section`'s headers and footers, for the part
    /// that starts a page. Word's own way: one for the pages without one of
    /// their own (`default`), and with it one for even pages (once any page
    /// of the report has its own, `even_pages`) and the first page.
    /// What stands behind the text is in the headers (`size` is the page's,
    /// as it is turned).
    fn running_refs(
        &mut self,
        mp: &MasterPage,
        width_mm: f64,
        size: (f64, f64),
        section: &Section,
    ) -> String {
        let mut s = String::new();
        for footer in [false, true] {
            let side = |p: &RunningPair| (if footer { &p.footer } else { &p.header }).clone();
            let other = (if footer { &mp.footer } else { &mp.header }).clone();
            let even = self
                .whole
                .even_pages
                .then(|| mp.even_pages.as_ref().map_or_else(|| other.clone(), side));
            let first = mp
                .first_page
                .as_ref()
                .filter(|_| self.first_pending)
                .map(side);
            for (kind, running) in [("default", Some(other)), ("even", even), ("first", first)] {
                let Some(running) = running else { continue };
                // Word shows the section before's where one is left out: an
                // empty one is written once there is one to hide.
                let behind = (!footer && page_look::has_shapes(mp)).then_some(Behind {
                    size,
                    even: kind == "even",
                });
                if !self.running_kinds.contains(&(footer, kind)) {
                    if running.is_empty() && behind.is_none() {
                        continue;
                    }
                    self.running_kinds.insert((footer, kind));
                }
                let rel = self.running(&running, mp, width_mm, section, footer, behind);
                let tag = if footer { "footer" } else { "header" };
                let _ = write!(s, "<w:{tag}Reference w:type=\"{kind}\" r:id=\"{rel}\"/>");
            }
        }
        s
    }

    /// Writes a header or footer as a part of the file, and gives the
    /// reference to it.
    fn running(
        &mut self,
        r: &Running,
        mp: &MasterPage,
        width_mm: f64,
        section: &Section,
        footer: bool,
        behind: Option<Behind>,
    ) -> String {
        // A part names its pictures in relations of its own.
        let rels = std::mem::take(&mut self.rels);
        let shapes = behind.map_or_else(String::new, |page| self.shapes(mp, page));
        let mut slots = [&r.start, &r.center, &r.end].map(|_| String::new());
        for (s, list) in slots.iter_mut().zip([&r.start, &r.center, &r.end]) {
            for p in list {
                s.push_str(&self.running_part(p, mp, section, footer));
                s.push_str("<w:r><w:t xml:space=\"preserve\"> </w:t></w:r>");
            }
        }
        let own_rels = std::mem::replace(&mut self.rels, rels);
        let [start, center, end] = slots;
        let w = twips(width_mm);
        let tag = if footer { "ftr" } else { "hdr" };
        // Word has one distance from the edge for all of a section's
        // headers: one without a picture keeps its own by a space.
        let room = if r.has_picture() || r.is_empty() {
            0.0
        } else {
            let margin = if footer {
                mp.margins.bottom
            } else {
                mp.margins.top
            };
            usual_edge_mm(margin) - self.running_edge_mm(mp, footer)
        };
        let space = if room > 0.0 {
            let side = if footer { "after" } else { "before" };
            format!("<w:spacing w:{side}=\"{}\"/>", twips(room))
        } else {
            String::new()
        };
        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:{tag} {NS}><w:p><w:pPr><w:pStyle w:val=\"Running\"/><w:tabs><w:tab w:val=\"center\" w:pos=\"{}\"/><w:tab w:val=\"right\" w:pos=\"{w}\"/></w:tabs>{space}</w:pPr>{shapes}{start}<w:r><w:tab/></w:r>{center}<w:r><w:tab/></w:r>{end}</w:p></w:{tag}>",
            w / 2
        );
        self.running_count += 1;
        let kind = if footer { "footer" } else { "header" };
        let name = format!("{kind}{}.xml", self.running_count);
        self.parts.push((format!("word/{name}"), xml));
        if !own_rels.is_empty() {
            self.parts
                .push((format!("word/_rels/{name}.rels"), rels_xml("", &own_rels)));
        }
        self.content_overrides.push((
            format!("/word/{name}"),
            if footer {
                "application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"
            } else {
                "application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"
            },
        ));
        self.rel(if footer { REL_FOOTER } else { REL_HEADER }, name, false)
    }

    fn running_part(
        &mut self,
        part: &RunningPart,
        mp: &MasterPage,
        section: &Section,
        footer: bool,
    ) -> String {
        let words = match part {
            RunningPart::Text { text } => text.clone(),
            RunningPart::PageNumber => return field("PAGE", "1"),
            RunningPart::PageCount => return field(&self.page_count(), "1"),
            RunningPart::DocumentTitle => self.input.document.title.clone(),
            RunningPart::SectionTitle => section.title.clone().unwrap_or_default(),
            RunningPart::Date { style } => {
                let today = self.input.data.today();
                let written = today.map_or_else(String::new, |d| style.write(d));
                if let Some(format) = style.word() {
                    return field(&format!("DATE \\@ \"{format}\""), &written);
                }
                self.warn("a Bangla date in a header or footer is the day of the export in the Word copy: Word does not change it");
                written
            }
            RunningPart::Picture { asset, height_mm } => {
                return self.running_picture(asset.as_str(), *height_mm, mp, footer);
            }
        };
        self.text_run(&words, &Marks::default(), None)
    }

    /// A picture in a header or footer. Each part that shows it has a
    /// reference of its own to the one file.
    fn running_picture(
        &mut self,
        asset: &str,
        height_mm: u8,
        mp: &MasterPage,
        footer: bool,
    ) -> String {
        let Some(bytes) = self.input.assets.get(asset) else {
            self.broken.insert(format!("image {asset}"));
            return String::new();
        };
        let size = docugrid_media::picture_size(bytes).unwrap_or((1, 1));
        let width_mm = mp.running_picture_width_mm(height_mm, footer, size);
        let key = format!("{asset}/{width_mm}");
        let pic = if let Some(files) = self.running_pictures.get(&key).cloned() {
            Picture {
                png: self.rel(REL_IMAGE, files.png, false),
                svg: files.svg.map(|svg| self.rel(REL_IMAGE, svg, false)),
                aspect: files.aspect,
            }
        } else {
            let pic = match self.stored_picture(asset, bytes, width_mm, None, 0) {
                Ok(pic) => pic,
                Err(e) => {
                    self.broken.insert(e.to_string());
                    return String::new();
                }
            };
            let file = |id: &str| {
                let rel = self.rels.iter().find(|r| r.id == id);
                rel.map_or_else(String::new, |r| r.target.clone())
            };
            let files = Picture {
                png: file(&pic.png),
                svg: pic.svg.as_deref().map(file),
                aspect: pic.aspect,
            };
            self.running_pictures.insert(key, files);
            pic
        };
        self.picture_xml(&pic, width_mm, "")
    }

    /// How far the header (with `footer`, the footer) stands from the
    /// paper's edge: half the margin, or less where a picture needs the
    /// room. (Word moves the text to make room for more.)
    fn running_edge_mm(&self, mp: &MasterPage, footer: bool) -> f64 {
        let margin = if footer {
            mp.margins.bottom
        } else {
            mp.margins.top
        };
        let half = usual_edge_mm(margin);
        let picture = self.tallest_picture_mm(mp, footer);
        if picture > 0.0 {
            half.min((margin * 0.7 - picture).max(0.0))
        } else {
            half
        }
    }

    /// The height of the tallest picture in `mp`'s headers (with `footer`,
    /// its footers); 0 without one.
    fn tallest_picture_mm(&self, mp: &MasterPage, footer: bool) -> f64 {
        mp.all_running()
            .filter(|(place, _)| place.ends_with("footer") == footer)
            .flat_map(|(_, r)| r.parts())
            .filter_map(|p| {
                let RunningPart::Picture { asset, height_mm } = p else {
                    return None;
                };
                let size = docugrid_media::picture_size(self.input.assets.get(asset.as_str())?)?;
                let width = mp.running_picture_width_mm(*height_mm, footer, size);
                Some(width * f64::from(size.1) / f64::from(size.0.max(1)))
            })
            .fold(0.0, f64::max)
    }

    /// Sets the column count of the part being written, and the width
    /// pictures and tables get in it.
    fn set_part_cols(&mut self, cols: u8) {
        self.part_cols = cols.max(1);
        if let Some((_, mp)) = &self.current {
            let n = f64::from(self.part_cols);
            let gaps = if self.part_cols > 1 {
                self.part_gap_mm * (n - 1.0)
            } else {
                0.0
            };
            self.text_width_mm = ((mp.text_width_mm() - gaps) / n).max(10.0);
        }
    }

    /// Ends the Word section part being written, if it holds anything; the
    /// next part follows on the same page.
    fn end_part(&mut self, out: &mut String, turn: bool) {
        let Some((section, mp)) = self.current.clone() else {
            return;
        };
        if self.part_empty {
            return;
        }
        let restart = std::mem::take(&mut self.restart_pending);
        let sect = self.sect_pr(&section, &mp, turn, restart, false);
        let _ = write!(out, "<w:p><w:pPr>{sect}</w:pPr></w:p>");
        self.part_new_page = false;
        self.part_empty = true;
    }

    fn sect_pr(
        &mut self,
        section: &Section,
        mp: &MasterPage,
        turn: bool,
        restart: bool,
        last: bool,
    ) -> String {
        let sections = &self.input.document.sections;
        let is = |s: Option<&Section>| s.is_some_and(|s| s.id == section.id);
        let (first_section, last_section) = (is(sections.first()), is(sections.last()));
        let (w, h) = mp.paper.size_mm();
        let landscape = (mp.orientation == Orientation::Landscape) != turn;
        let (w, h, orient) = if landscape {
            (w.max(h), w.min(h), " w:orient=\"landscape\"")
        } else {
            (w.min(h), w.max(h), "")
        };
        let m = mp.margins;
        // Word has a binding margin of its own at the left or the right; at
        // the top it is a setting of the whole file, so the margin has it.
        let binding = mp.binding.width_mm;
        let (gutter, above) = match mp.binding.side {
            BindingSide::Top => (0.0, binding),
            BindingSide::Left | BindingSide::Right => (binding, 0.0),
        };
        let width_mm = if turn {
            mp.landscape_text_width_mm()
        } else {
            mp.text_width_mm()
        };
        let mut s = String::from("<w:sectPr>");
        // A part that follows on the same page keeps the headers and
        // footers of the part before (Word's "same as previous").
        if self.part_new_page {
            s.push_str(&self.running_refs(mp, width_mm, (w, h), section));
        }
        // Later parts of the section are not its first page.
        s.push_str(&self.notes_restart(first_section && self.part_new_page));
        let own_first = mp.first_page.is_some() && std::mem::take(&mut self.first_pending);
        let header_mm = above + self.running_edge_mm(mp, false);
        let footer_mm = self.running_edge_mm(mp, true);
        let start = if self.part_new_page {
            "nextPage"
        } else {
            "continuous"
        };
        let _ = write!(
            s,
            "<w:type w:val=\"{start}\"/><w:pgSz w:w=\"{}\" w:h=\"{}\"{orient}/><w:pgMar w:top=\"{}\" w:right=\"{}\" w:bottom=\"{}\" w:left=\"{}\" w:header=\"{}\" w:footer=\"{}\" w:gutter=\"{}\"/>",
            twips(w),
            twips(h),
            twips(m.top + above),
            twips(m.right),
            twips(m.bottom),
            twips(m.left),
            twips(header_mm),
            twips(footer_mm),
            twips(gutter),
        );
        s.push_str(&self.page_borders(mp));
        if let Some(l) = mp.line_numbers {
            let restart = match l.restart {
                LineRestart::Page => "newPage",
                LineRestart::Section => "newSection",
                LineRestart::Report => "continuous",
            };
            let _ = write!(
                s,
                "<w:lnNumType w:countBy=\"{}\" w:restart=\"{restart}\"/>",
                l.every.max(1)
            );
        }
        let fmt = match mp.numbering {
            Numbering::LowerRoman => Some("lowerRoman"),
            Numbering::UpperRoman => Some("upperRoman"),
            Numbering::ArabicIndic => Some("hindiNumbers"),
            Numbering::Bangla => {
                self.warn("Bangla page numbers are shown as 1, 2, 3 in the Word copy");
                Some("decimal")
            }
            Numbering::Arabic | Numbering::None => Some("decimal"),
        };
        let start = if restart { " w:start=\"1\"" } else { "" };
        if let Some(f) = fmt {
            let _ = write!(s, "<w:pgNumType w:fmt=\"{f}\"{start}/>");
        }
        if self.part_cols > 1 {
            let _ = write!(
                s,
                "<w:cols w:num=\"{}\" w:space=\"{}\"{}/>",
                self.part_cols,
                twips(self.part_gap_mm),
                if self.part_line { " w:sep=\"1\"" } else { "" }
            );
        }
        if self.endnotes_wait(last, last_section) {
            // The notes wait for the section's last part, or the last of the
            // document.
            s.push_str("<w:noEndnote/>");
        }
        if own_first {
            s.push_str("<w:titlePg/>");
        }
        if mp.binding.side == BindingSide::Right && gutter > 0.0 {
            s.push_str("<w:rtlGutter/>");
        }
        s.push_str("</w:sectPr>");
        s
    }

    /// A block with its comments and tracked changes.
    fn tracked_block(&mut self, block: &Block, out: &mut String) -> Result<(), DocxError> {
        let start = out.len();
        if block.content.is_text() || block.track.is_none() {
            self.block(block, out)?;
            self.comments.on_block(block, out, start);
            return Ok(());
        }
        // A caption's own changes go with the whole block's.
        let mut plain = vec![Block {
            track: BlockTrack::NONE,
            ..block.clone()
        }];
        docugrid_ast::accept_blocks(&mut plain);
        for b in &mut plain {
            b.track = block.track.clone();
            self.block(b, out)?;
        }
        self.comments.on_block(block, out, start);
        let whole = self.changes.whole(&block.track, &out[start..]);
        out.replace_range(start.., &whole);
        Ok(())
    }

    fn body(&mut self) -> Result<String, DocxError> {
        let mut body = String::new();
        let sections = self.input.document.sections.clone();
        let count = sections.len();
        for (n, section) in sections.iter().enumerate() {
            let Some(mp) = self
                .input
                .theme
                .master_pages
                .get(&section.master_page)
                .cloned()
            else {
                self.broken
                    .insert(format!("master page {}", section.master_page));
                continue;
            };
            let mp = match &section.canvas {
                Some(_) => canvas::bare(mp),
                None => mp,
            };
            self.current = Some((section.clone(), mp.clone()));
            self.restart_pending = mp.restart_numbering || self.pages_restart(n);
            self.first_pending = true;
            self.part_new_page = true;
            self.part_empty = true;
            self.part_gap_mm = section.columns.map_or(7.5, |c| f64::from(c.gap_mm));
            self.part_line = section.columns.is_some_and(|c| c.line);
            let first = match (section.columns, section.blocks.first()) {
                (Some(c), Some(b)) if !b.spans_columns() => c.count,
                (Some(_), _) => 1,
                (None, _) => mp.columns,
            };
            self.set_part_cols(first);
            if mp.show_document_title {
                let t = esc(&self.input.document.title);
                let _ = write!(
                    body,
                    "<w:p><w:pPr><w:pStyle w:val=\"Title\"/></w:pPr><w:r><w:t xml:space=\"preserve\">{t}</w:t></w:r></w:p>"
                );
            }
            for g in &mp.generated {
                let list = match g {
                    Generated::TableOfContents => ContentsList::Headings,
                    Generated::ListOfTables => ContentsList::Tables,
                    Generated::ListOfFigures => ContentsList::Figures,
                };
                self.contents(list, None, None, &mut body);
            }
            if let Some(canvas) = &section.canvas {
                self.part_empty = false;
                self.canvas(section, canvas, &mut body)?;
                if n + 1 == count && self.has_endnotes_after() {
                    // Not over the last page's frames.
                    body.push_str("<w:p><w:pPr><w:pageBreakBefore/></w:pPr></w:p>");
                }
            }
            let mut in_box = 0..0;
            for (at, block) in section.blocks.iter().enumerate() {
                if section.canvas.is_some() || in_box.contains(&at) {
                    continue;
                }
                if let Some(c) = section.columns {
                    let want = if block.spans_columns() { 1 } else { c.count };
                    if want != self.part_cols {
                        self.end_part(&mut body, false);
                        self.set_part_cols(want);
                    }
                }
                self.part_empty = false;
                let all = 0..section.blocks.len();
                if let Some(end) = self.sidebar(&section.blocks, &all, at, &mut body)? {
                    in_box = at..end;
                    continue;
                }
                self.tracked_block(block, &mut body)?;
            }
            let restart = std::mem::take(&mut self.restart_pending);
            let sect = self.sect_pr(section, &mp, false, restart, true);
            if n + 1 == count && self.ends_file() {
                body.push_str(&sect);
            } else {
                let _ = write!(body, "<w:p><w:pPr>{sect}</w:pPr></w:p>");
            }
        }
        if self.ends_file() && !body.ends_with("</w:sectPr>") {
            body.push_str("<w:sectPr/>");
        }
        if self.needs_update {
            self.warn(
                "contents lists and the index are Word fields: Word fills them when you choose Update Field",
            );
        }
        Ok(body)
    }
}

/// The Master Pages that the report's sections are on.
fn pages_used<'a>(input: &Input<'a>) -> impl Iterator<Item = &'a MasterPage> + use<'a> {
    let pages = &input.theme.master_pages;
    let sections = input.document.sections.iter();
    sections.filter_map(|s| pages.get(&s.master_page))
}

/// Where a header or footer without a tall picture stands from the paper's
/// edge.
fn usual_edge_mm(margin: f64) -> f64 {
    (margin / 2.0).max(5.0)
}

/// Word's name for a picture's place.
fn placement(place: Placement) -> &'static str {
    match place {
        Placement::Left => "left",
        Placement::Center => "center",
        Placement::Right => "right",
    }
}

/// A field that makes a list from the whole report (contents, index): Word
/// fills it when the report is opened or the field updated.
fn list_field(instr: &str) -> String {
    format!(
        "<w:r><w:fldChar w:fldCharType=\"begin\" w:dirty=\"true\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> {instr} </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>Right-click and choose Update Field to fill this list.</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>"
    )
}

/// Marks the words that follow for Word's index (Phase 11): a hidden
/// field `XE "term:term under it"`.
fn index_mark(index: &IndexTerm) -> String {
    let part = |t: &str| {
        let mut s = String::new();
        for c in t.split_whitespace().collect::<Vec<_>>().join(" ").chars() {
            if matches!(c, '"' | ':' | '\\') {
                s.push('\\');
            }
            s.push(c);
        }
        esc(&s)
    };
    let mut entry = part(&index.term);
    if let Some(sub) = &index.sub {
        entry.push(':');
        entry.push_str(&part(sub));
    }
    format!(
        "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> XE \"{entry}\" </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>"
    )
}

fn field(instr: &str, cached: &str) -> String {
    format!(
        "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> {instr} </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>{cached}</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>"
    )
}

fn plain(inlines: &[Inline], data: &dyn docugrid_typeset::DocumentData) -> String {
    let mut s = String::new();
    for i in inlines.iter().filter(|i| !i.is_deleted()) {
        match i {
            Inline::Text { text, .. } => s.push_str(text),
            Inline::DataPill { reference, .. } => {
                s.push_str(&data.pill(reference).unwrap_or_default())
            }
            Inline::Math { latex, .. } => s.push_str(latex),
            Inline::LineBreak { .. } => s.push(' '),
            Inline::CrossRef { .. }
            | Inline::Footnote { .. }
            | Inline::Sparkline(_)
            | Inline::Citation(_) => {}
        }
    }
    s.trim().to_string()
}

/// What a picture's drawing says of its turn and its border; nothing for one
/// with neither.
#[derive(Debug, Clone, Default)]
struct Shape {
    /// The attribute of `a:xfrm`.
    turned: String,
    /// The room it takes beyond its own size (`wp:effectExtent`).
    around: String,
    /// `a:ln`.
    line: String,
}

/// A picture or chart ready to be put on the page.
struct Drawn {
    pic: Picture,
    /// The size Word is given, in mm.
    size: (f64, f64),
    shape: Shape,
    alt: String,
    /// What it takes up, turned and with its border, in mm.
    room: (f64, f64),
}

/// A picture's own part of a drawing. `id` is the drawing's number and
/// `crop` what of the picture is left out (`a:srcRect`).
fn graphic(
    pic: &Picture,
    size: (f64, f64),
    shape: &Shape,
    alt: &str,
    (id, crop): (u32, &str),
) -> String {
    let (cx, cy) = (emu(size.0), emu(size.1));
    let svg = pic.svg.as_ref().map_or_else(String::new, |svg| {
        format!(
            "<a:extLst><a:ext uri=\"{{96DAC541-7B7A-43D3-8B79-37D633B846F1}}\"><asvg:svgBlip xmlns:asvg=\"http://schemas.microsoft.com/office/drawing/2016/SVG/main\" r:embed=\"{svg}\"/></a:ext></a:extLst>"
        )
    });
    let alt = esc(alt);
    let Shape { turned, line, .. } = shape;
    format!(
        "<wp:docPr id=\"{id}\" name=\"Picture {id}\" descr=\"{alt}\"/><wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect=\"1\"/></wp:cNvGraphicFramePr><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic><pic:nvPicPr><pic:cNvPr id=\"{id}\" name=\"Picture {id}\" descr=\"{alt}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"{}\">{svg}</a:blip>{crop}<a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm{turned}><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>{line}</pic:spPr></pic:pic></a:graphicData></a:graphic>",
        pic.png
    )
}

impl Shape {
    /// Neither turned nor with a border.
    fn is_plain(&self) -> bool {
        self.turned.is_empty() && self.line.is_empty()
    }

    /// `drawn`: the size Word is given; `rest`: the degrees it turns that.
    fn of(size: &PictureBox, drawn: (f64, f64), rest: i32, border: Option<&FrameLine>) -> Self {
        let mut shape = Self::default();
        if rest != 0 {
            shape.turned = format!(" rot=\"{}\"", rest.rem_euclid(360) * 60_000);
        }
        if rest != 0 || border.is_some() {
            let x = emu(((size.box_width - drawn.0) / 2.0).max(0.0));
            let y = emu(((size.box_height - drawn.1) / 2.0).max(0.0));
            shape.around = format!("<wp:effectExtent l=\"{x}\" t=\"{y}\" r=\"{x}\" b=\"{y}\"/>");
        }
        if let Some(l) = border {
            shape.line = format!(
                "<a:ln w=\"{}\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill><a:miter lim=\"800000\"/></a:ln>",
                emu(size.border),
                l.color.as_str().trim_start_matches('#')
            );
        }
        shape
    }
}

/// `degrees` (0 to 359) as quarters of a full turn and the rest, 45 degrees
/// at most either way.
fn turns(degrees: u16) -> (u8, i32) {
    let quarters = (degrees + 45) / 90;
    let rest = i32::from(degrees) - i32::from(quarters) * 90;
    (u8::try_from(quarters % 4).unwrap_or(0), rest)
}

/// Where a paragraph's lines stand (`w:jc`); nothing at their start.
fn jc(align: Align) -> &'static str {
    match align {
        Align::Start => "",
        Align::Center => "<w:jc w:val=\"center\"/>",
        Align::End => "<w:jc w:val=\"end\"/>",
        Align::Justify => "<w:jc w:val=\"both\"/>",
    }
}

/// Word's `w:line` for `percent` of the report's line spacing, in 240ths of
/// the font's own line height.
#[allow(clippy::cast_possible_truncation)]
fn word_line(t: &Typography, percent: u16) -> i64 {
    /// The line height of Noto Sans, by its size.
    const NOTO_SANS_LINE_EM: f64 = 1.362;
    let line = t.line_pitch_em() / NOTO_SANS_LINE_EM * f64::from(percent) / 100.0;
    (line * 240.0).round() as i64
}

fn styles(theme: &docugrid_typeset::Theme) -> String {
    let t = &theme.typography;
    let body = half_points(t.body_size_pt);
    let text = hex(&t.text_color);
    let heading = hex(&t.heading_color);
    let link = hex(&t.link_color);
    let callout = hex(&t.callout_fill);
    let line = word_line(t, 100);
    let mut s = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Noto Sans" w:hAnsi="Noto Sans" w:eastAsia="Noto Sans" w:cs="Noto Sans Bengali"/><w:color w:val="{text}"/><w:sz w:val="{body}"/><w:szCs w:val="{body}"/><w:lang w:val="en-GB" w:bidi="bn-BD"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:widowControl/><w:spacing w:after="120" w:line="{line}" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>
<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style>
<w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:spacing w:after="240"/></w:pPr><w:rPr><w:b/><w:bCs/><w:color w:val="{heading}"/><w:sz w:val="48"/><w:szCs w:val="48"/></w:rPr></w:style>
"#
    );
    for level in 1..=BlockContent::MAX_HEADING_LEVEL {
        let size = half_points(t.heading_size_pt.of(level));
        let _ = writeln!(
            s,
            r#"<w:style w:type="paragraph" w:styleId="Heading{level}"><w:name w:val="heading {level}"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:keepNext/><w:keepLines/><w:spacing w:before="240" w:after="120"/><w:outlineLvl w:val="{}"/></w:pPr><w:rPr><w:b/><w:bCs/><w:color w:val="{heading}"/><w:sz w:val="{size}"/><w:szCs w:val="{size}"/></w:rPr></w:style>"#,
            level - 1
        );
    }
    let _ = write!(
        s,
        r#"<w:style w:type="paragraph" w:styleId="Caption"><w:name w:val="caption"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:spacing w:before="60" w:after="200"/></w:pPr><w:rPr><w:i/><w:iCs/><w:color w:val="5B6470"/><w:sz w:val="{small}"/><w:szCs w:val="{small}"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Quote"><w:name w:val="Quote"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:ind w:left="{QUOTE_INSET}" w:right="{QUOTE_INSET}"/></w:pPr><w:rPr><w:i/><w:iCs/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Callout"><w:name w:val="Callout"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:shd w:val="clear" w:color="auto" w:fill="{callout}"/><w:ind w:left="{CALLOUT_INSET}" w:right="{CALLOUT_INSET}"/></w:pPr></w:style>
<w:style w:type="paragraph" w:styleId="ListParagraph"><w:name w:val="List Paragraph"/><w:basedOn w:val="Normal"/><w:qFormat/><w:pPr><w:spacing w:after="60"/></w:pPr></w:style>
<w:style w:type="paragraph" w:styleId="TableText"><w:name w:val="Table Text"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="0"/></w:pPr><w:rPr><w:sz w:val="{small}"/><w:szCs w:val="{small}"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="AfterTable"><w:name w:val="After Table"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="120" w:line="120" w:lineRule="exact"/></w:pPr></w:style>
<w:style w:type="paragraph" w:styleId="Running"><w:name w:val="Running Header"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="0"/></w:pPr><w:rPr><w:color w:val="5B6470"/><w:sz w:val="17"/><w:szCs w:val="17"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="TOCHeading"><w:name w:val="TOC Heading"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="240" w:after="120"/></w:pPr><w:rPr><w:b/><w:bCs/><w:color w:val="{heading}"/><w:sz w:val="28"/><w:szCs w:val="28"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="FootnoteText"><w:name w:val="footnote text"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="0"/></w:pPr><w:rPr><w:sz w:val="16"/><w:szCs w:val="16"/></w:rPr></w:style>
<w:style w:type="character" w:styleId="FootnoteReference"><w:name w:val="footnote reference"/><w:rPr><w:vertAlign w:val="superscript"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="EndnoteText"><w:name w:val="endnote text"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="0"/></w:pPr><w:rPr><w:sz w:val="{small}"/><w:szCs w:val="{small}"/></w:rPr></w:style>
<w:style w:type="character" w:styleId="EndnoteReference"><w:name w:val="endnote reference"/><w:rPr><w:vertAlign w:val="superscript"/></w:rPr></w:style>
<w:style w:type="character" w:styleId="Hyperlink"><w:name w:val="Hyperlink"/><w:rPr><w:color w:val="{link}"/><w:u w:val="single"/></w:rPr></w:style>
<w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/><w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style>
<w:style w:type="table" w:styleId="DocuGridTable"><w:name w:val="DocuGrid Table"/><w:basedOn w:val="TableNormal"/><w:tblPr><w:tblBorders><w:top w:val="single" w:sz="8" w:space="0" w:color="{heading}"/><w:bottom w:val="single" w:sz="8" w:space="0" w:color="{heading}"/><w:insideH w:val="single" w:sz="4" w:space="0" w:color="D5DAE0"/></w:tblBorders><w:tblCellMar><w:top w:w="40" w:type="dxa"/><w:bottom w:w="40" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style>
</w:styles>"#,
        small = (body - 2).max(12)
    );
    s
}

/// The part that holds the footnotes or the endnotes (`kind`).
fn notes_xml(kind: &str, notes: &[String]) -> String {
    let mut s = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:{kind}s {NS}><w:{kind} w:type=\"separator\" w:id=\"-1\"><w:p><w:pPr><w:spacing w:after=\"0\"/></w:pPr><w:r><w:separator/></w:r></w:p></w:{kind}><w:{kind} w:type=\"continuationSeparator\" w:id=\"0\"><w:p><w:pPr><w:spacing w:after=\"0\"/></w:pPr><w:r><w:continuationSeparator/></w:r></w:p></w:{kind}>"
    );
    for n in notes {
        s.push_str(n);
    }
    let _ = write!(s, "</w:{kind}s>");
    s
}

/// The relations file of a part: `fixed`, then `rels`.
fn rels_xml(fixed: &str, rels: &[Rel]) -> String {
    let mut xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{fixed}"#
    );
    for r in rels {
        let mode = if r.external {
            " TargetMode=\"External\""
        } else {
            ""
        };
        let _ = write!(
            xml,
            "<Relationship Id=\"{}\" Type=\"{}\" Target=\"{}\"{mode}/>",
            r.id,
            r.kind,
            esc(&r.target)
        );
    }
    xml.push_str("</Relationships>");
    xml
}

/// The file's properties beside its title, as Word's File > Info shows them.
fn details_props(details: &DocumentDetails) -> String {
    let author = match details.author.as_str() {
        "" => "DocuGrid",
        author => author,
    };
    let mut out = format!("<dc:creator>{}</dc:creator>", esc(author));
    if !details.subject.is_empty() {
        let _ = write!(out, "<dc:subject>{}</dc:subject>", esc(&details.subject));
    }
    if !details.keywords.is_empty() {
        let words = details.keywords.join(", ");
        let _ = write!(out, "<cp:keywords>{}</cp:keywords>", esc(&words));
    }
    out
}

/// Writes the Word copy.
///
/// # Errors
/// [`DocxError::Broken`] when a Data Pill, table, chart, picture, master
/// page or cross-reference does not resolve; chart and picture errors as
/// the PDF export reports them.
pub fn export(input: Input<'_>) -> Result<DocxOutput, DocxError> {
    let mut w = Writer::new(input, Whole::of(&input));
    let body = w.document(None)?;
    let styles = w.styles();
    w.file(&body, &styles, &input.document.title)
}

impl Writer<'_> {
    /// The document's `word/styles.xml`.
    fn styles(&self) -> String {
        self.with_own_styles(styles(self.input.theme))
    }

    /// The Word file with `body`, all that was written, called `title`.
    fn file(self, body: &str, styles: &str, title: &str) -> Result<DocxOutput, DocxError> {
        let mut w = self;
        if !w.broken.is_empty() {
            return Err(DocxError::Broken(w.broken.into_iter().collect()));
        }
        let said = comments::parts(&w.said);
        if !said.is_empty() {
            w.warn("the Word copy has the report's comments in it: delete them before you send it to someone who should not see them");
        }
        if w.has_changes {
            w.warn("the Word copy has the report's tracked changes in it, as Word's own: accept or reject them there before you send it to someone who should not see them");
        }
        for (name, content_type, relation, xml) in said {
            w.rel(relation, name.to_owned(), false);
            w.content_overrides
                .push((format!("/word/{name}"), content_type));
            w.parts.push((format!("word/{name}"), xml));
        }
        let doc = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document {NS}><w:body>{body}</w:body></w:document>"
        );
        let rels = rels_xml(
            r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering" Target="numbering.xml"/><Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes" Target="footnotes.xml"/><Relationship Id="rId4" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings" Target="settings.xml"/><Relationship Id="rId5" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/endnotes" Target="endnotes.xml"/>"#,
            &w.rels,
        );

        let mut types = String::from(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="jpg" ContentType="image/jpeg"/><Default Extension="svg" ContentType="image/svg+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/><Override PartName="/word/footnotes.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml"/><Override PartName="/word/endnotes.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.endnotes+xml"/><Override PartName="/word/settings.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/><Override PartName="/docProps/app.xml" ContentType="application/vnd.openxmlformats-officedocument.extended-properties+xml"/>"#,
        );
        for (part, ct) in &w.content_overrides {
            let _ = write!(
                types,
                "<Override PartName=\"{part}\" ContentType=\"{ct}\"/>"
            );
        }
        types.push_str("</Types>");

        // Settings of the whole file in Word.
        let mirror = if w.whole.mirror_margins {
            "<w:mirrorMargins/>"
        } else {
            ""
        };
        let even = if w.whole.even_pages {
            "<w:evenAndOddHeaders/>"
        } else {
            ""
        };
        let hyphens = if w.whole.hyphenate {
            "<w:autoHyphenation/>"
        } else {
            ""
        };
        // A page border measured from the text goes round the text alone.
        let borders = if w.whole.page_borders {
            "<w:bordersDoNotSurroundHeader/><w:bordersDoNotSurroundFooter/>"
        } else {
            ""
        };
        // Word goes on tracking when the report does.
        let tracking = if w.tracking {
            "<w:trackRevisions/>"
        } else {
            ""
        };
        let notes_at = if w.whole.endnotes_by_section {
            "<w:pos w:val=\"sectEnd\"/>"
        } else {
            "<w:pos w:val=\"docEnd\"/>"
        };
        let settings = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">{mirror}{borders}{tracking}<w:defaultTabStop w:val="720"/>{hyphens}{even}<w:characterSpacingControl w:val="doNotCompress"/><w:footnotePr><w:footnote w:id="-1"/><w:footnote w:id="0"/></w:footnotePr><w:endnotePr>{notes_at}<w:numFmt w:val="lowerRoman"/><w:endnote w:id="-1"/><w:endnote w:id="0"/></w:endnotePr><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat><m:mathPr><m:mathFont m:val="Cambria Math"/><m:dispDef/></m:mathPr></w:settings>"#
        );
        let core = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><dc:title>{}</dc:title>{}</cp:coreProperties>"#,
            esc(title),
            details_props(&w.input.document.details)
        );
        let app = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"><Application>DocuGrid</Application></Properties>"#;
        let package_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/><Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties" Target="docProps/app.xml"/></Relationships>"#;

        let mut files: Vec<(String, Vec<u8>)> = vec![
            ("[Content_Types].xml".into(), types.into_bytes()),
            ("_rels/.rels".into(), package_rels.as_bytes().to_vec()),
            ("docProps/core.xml".into(), core.into_bytes()),
            ("docProps/app.xml".into(), app.as_bytes().to_vec()),
            ("word/document.xml".into(), doc.into_bytes()),
            ("word/_rels/document.xml.rels".into(), rels.into_bytes()),
            ("word/styles.xml".into(), styles.as_bytes().to_vec()),
            (
                "word/numbering.xml".into(),
                lists::numbering(&w.lists).into_bytes(),
            ),
            ("word/settings.xml".into(), settings.into_bytes()),
        ];
        for (kind, notes) in [("footnote", &w.footnotes), ("endnote", &w.endnotes)] {
            let xml = notes_xml(kind, notes);
            // A link or a picture in a note is looked up in the notes' own
            // relations, not the document's.
            let used = |r: &&Rel| xml.contains(&format!("\"{}\"", r.id));
            let own: Vec<Rel> = w.rels.iter().filter(used).cloned().collect();
            if !own.is_empty() {
                files.push((
                    format!("word/_rels/{kind}s.xml.rels"),
                    rels_xml("", &own).into_bytes(),
                ));
            }
            files.push((format!("word/{kind}s.xml"), xml.into_bytes()));
        }
        for (name, xml) in std::mem::take(&mut w.parts) {
            files.push((name, xml.into_bytes()));
        }
        for (name, bytes) in std::mem::take(&mut w.media) {
            files.push((format!("word/{name}"), bytes));
        }
        let bytes = zip_files(&files).map_err(DocxError::Zip)?;
        Ok(DocxOutput {
            bytes,
            warnings: w.warnings,
        })
    }
}

fn zip_files(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in files {
        let method = if name.ends_with(".png") || name.ends_with(".jpg") {
            zip::CompressionMethod::Stored
        } else {
            zip::CompressionMethod::Deflated
        };
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(method)
            .last_modified_time(zip::DateTime::DEFAULT);
        zip.start_file(name.as_str(), options)
            .map_err(|e| e.to_string())?;
        zip.write_all(bytes).map_err(|e| e.to_string())?;
    }
    zip.finish()
        .map(Cursor::into_inner)
        .map_err(|e| e.to_string())
}
