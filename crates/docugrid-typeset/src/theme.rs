//! `theme.json`: Master Pages and typography (blueprint §5.2 "Master Pages",
//! §7).
//!
//! A Master Page is a named page design that sections point to by name
//! (`Section::master_page`): paper, orientation, margins, running header and
//! footer, watermark, background, borders, page numbering, columns and the generated lists
//! (contents, tables, figures) printed at the start of the section.
//!
//! Like `document.json`, the theme is data, never code: every field is a
//! closed choice, a number in range, a `#RRGGBB` colour or plain text that
//! the compiler escapes.

use std::collections::BTreeMap;

use docugrid_ast::{AssetRef, AstError, Styles};
use serde::{Deserialize, Serialize};

mod look;
mod ownlook;

pub use look::{
    BAND_MM, BORDER_DISTANCE_MM, BORDER_PT, BackgroundPicture, Band, Edge, LineStyle,
    PageBackground, PageBorder, WATERMARK_PT, WATERMARK_WIDTH, Watermark, WatermarkPicture,
};

/// Most Master Pages in one theme.
pub const MAX_MASTER_PAGES: usize = 64;
/// Shortest and longest side of a custom paper size, in millimetres (Word's
/// largest page is 558.8 mm).
pub const CUSTOM_PAPER_MM: std::ops::RangeInclusive<f64> = 50.0..=558.0;
/// Widest binding margin in millimetres.
pub const MAX_BINDING_MM: f64 = 50.0;
/// Least width and height left for text between the margins, in millimetres.
pub const MIN_TEXT_AREA_MM: f64 = 30.0;
/// Heights a picture in a header or footer can have, in millimetres.
pub const RUNNING_PICTURE_MM: std::ops::RangeInclusive<u8> = 3..=60;
/// The share of the top or bottom margin that a header or footer can take:
/// Typst keeps the rest between it and the text.
const RUNNING_SHARE: f64 = 0.7;
/// Longest text in a theme (header text, watermark, list titles).
pub const MAX_THEME_TEXT: usize = 200;

/// Errors in `theme.json`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ThemeError {
    /// Malformed JSON or unknown field.
    #[error("theme.json is not valid: {0}")]
    Json(String),
    /// A value is out of range.
    #[error("theme.json: {at}: {reason}")]
    Invalid { at: String, reason: &'static str },
}

/// The theme of a document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Theme {
    /// Body text and heading styles.
    #[serde(default)]
    pub typography: Typography,
    /// The report's own styles for paragraphs and words, by the ids that the
    /// text names them by (Phase 12).
    #[serde(default, skip_serializing_if = "Styles::is_empty")]
    pub styles: Styles,
    /// Keep this PC's fonts whole in the file, and not with the letters used
    /// only, for others to go on writing with them (Phase 17).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keep_whole_fonts: bool,
    /// Keep all the pixels of pictures when they are added, and not only what
    /// the largest page can show (Phase 17).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keep_full_pictures: bool,
    /// Master Pages by name (the names sections use).
    pub master_pages: BTreeMap<String, MasterPage>,
}

/// Heading sizes in points, for Heading 1 to 6. The file can have the first
/// three alone (all there were before Phase 12); the rest then follow the
/// third.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Vec<f64>", into = "Vec<f64>")]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(with = "Vec<f64>")
)]
pub struct HeadingSizes([f64; 6]);

impl HeadingSizes {
    /// Headings 4 to 6 where none are given, unless Heading 3 is smaller.
    const SMALL: [f64; 3] = [11.0, 10.5, 10.0];

    /// The sizes of Heading 1 to 3, with the rest following.
    #[must_use]
    pub fn from_three(first: [f64; 3]) -> Self {
        let [a, b, c] = first;
        let [d, e, f] = Self::SMALL.map(|s| s.min(c));
        Self([a, b, c, d, e, f])
    }

    #[must_use]
    pub const fn all(&self) -> &[f64; 6] {
        &self.0
    }

    /// The size of a heading of `level` 1 to 6.
    #[must_use]
    pub fn of(&self, level: u8) -> f64 {
        self.0[usize::from(level.clamp(1, 6)) - 1]
    }
}

impl Default for HeadingSizes {
    fn default() -> Self {
        Self::from_three([17.0, 13.5, 11.5])
    }
}

impl TryFrom<Vec<f64>> for HeadingSizes {
    type Error = String;

    fn try_from(sizes: Vec<f64>) -> Result<Self, String> {
        match sizes[..] {
            [a, b, c] => Ok(Self::from_three([a, b, c])),
            [a, b, c, d, e, f] => Ok(Self([a, b, c, d, e, f])),
            _ => Err("three sizes, for Heading 1 to 3, or six".into()),
        }
    }
}

impl From<HeadingSizes> for Vec<f64> {
    /// Three where the rest follow, so an older DocuGrid reads them too.
    fn from(sizes: HeadingSizes) -> Self {
        let [a, b, c, ..] = sizes.0;
        if HeadingSizes::from_three([a, b, c]) == sizes {
            return vec![a, b, c];
        }
        sizes.0.to_vec()
    }
}

/// Text styles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, default)]
pub struct Typography {
    /// Body size in points (6–24).
    pub body_size_pt: f64,
    /// Heading sizes in points for levels 1–6.
    pub heading_size_pt: HeadingSizes,
    /// Body text colour.
    pub text_color: String,
    /// Heading colour.
    pub heading_color: String,
    /// Link colour.
    pub link_color: String,
    /// Background of Callout paragraphs.
    pub callout_fill: String,
    /// Space between lines, as a multiple of the font size (0.3–2.0).
    pub leading_em: f64,
    /// Number headings 1, 1.1, 1.1.1.
    pub number_headings: bool,
    /// Number display equations (1), (2), ….
    pub number_equations: bool,
    /// Word used before table numbers ("Table").
    pub table_supplement: String,
    /// Word used before figure numbers ("Figure").
    pub figure_supplement: String,
    /// Title of the table of contents.
    pub contents_title: String,
    /// Title of the list of tables.
    pub tables_title: String,
    /// Title of the list of figures.
    pub figures_title: String,
    /// Document font for body text and headings (page view part 3): a
    /// bundled family or one installed on the PC. `None`: Noto Sans. Bangla
    /// and Arabic letters it lacks come from the bundled Noto fonts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// Breaks long English words at the end of a line with a hyphen
    /// (Phase WP). Left out, Typst's own: only justified text is hyphenated.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hyphenate: bool,
}

impl Default for Typography {
    fn default() -> Self {
        Self {
            body_size_pt: 10.5,
            heading_size_pt: HeadingSizes::default(),
            text_color: "#1F2328".into(),
            heading_color: "#0B3D6B".into(),
            link_color: "#0B5CAD".into(),
            callout_fill: "#EEF3F8".into(),
            leading_em: 0.65,
            number_headings: true,
            number_equations: true,
            table_supplement: "Table".into(),
            figure_supplement: "Figure".into(),
            contents_title: "Contents".into(),
            tables_title: "List of Tables".into(),
            figures_title: "List of Figures".into(),
            font: None,
            hyphenate: false,
        }
    }
}

/// Paper sizes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Paper {
    #[default]
    A4,
    A3,
    Letter,
    Legal,
    /// Any other size, upright: `width_mm` is the short side, and the
    /// orientation turns the page.
    Custom {
        width_mm: f64,
        height_mm: f64,
    },
}

impl Paper {
    /// Typst paper name; `None` for a custom size.
    #[must_use]
    pub fn typst(self) -> Option<&'static str> {
        match self {
            Self::A4 => Some("a4"),
            Self::A3 => Some("a3"),
            Self::Letter => Some("us-letter"),
            Self::Legal => Some("us-legal"),
            Self::Custom { .. } => None,
        }
    }

    /// Portrait width and height in millimetres.
    #[must_use]
    pub fn size_mm(self) -> (f64, f64) {
        match self {
            Self::A4 => (210.0, 297.0),
            Self::A3 => (297.0, 420.0),
            Self::Letter => (215.9, 279.4),
            Self::Legal => (215.9, 355.6),
            Self::Custom {
                width_mm,
                height_mm,
            } => (width_mm, height_mm),
        }
    }

    /// Width and height in millimetres, after turning for landscape.
    #[must_use]
    pub fn turned_mm(self, orientation: Orientation) -> (f64, f64) {
        let (w, h) = self.size_mm();
        match orientation {
            Orientation::Portrait => (w, h),
            Orientation::Landscape => (h, w),
        }
    }
}

/// Page orientation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Orientation {
    #[default]
    Portrait,
    Landscape,
}

/// Page number style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Numbering {
    /// No page numbers.
    None,
    /// 1, 2, 3.
    #[default]
    Arabic,
    /// i, ii, iii.
    LowerRoman,
    /// I, II, III.
    UpperRoman,
    /// ১, ২, ৩ (Bangla digits).
    Bangla,
    /// ١, ٢, ٣ (Arabic-Indic digits).
    ArabicIndic,
}

impl Numbering {
    /// Typst numbering pattern.
    #[must_use]
    pub fn typst(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Arabic => Some("1"),
            Self::LowerRoman => Some("i"),
            Self::UpperRoman => Some("I"),
            Self::Bangla => Some("১"),
            Self::ArabicIndic => Some("١"),
        }
    }
}

/// Margins in millimetres (5–80).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Margins {
    pub top: f64,
    pub bottom: f64,
    pub left: f64,
    pub right: f64,
}

impl Default for Margins {
    fn default() -> Self {
        Self {
            top: 25.0,
            bottom: 22.0,
            left: 22.0,
            right: 22.0,
        }
    }
}

impl Margins {
    /// Those of the facing page: left and right change places.
    #[must_use]
    pub fn facing(self) -> Self {
        Self {
            left: self.right,
            right: self.left,
            ..self
        }
    }

    /// The margin at `edge`.
    #[must_use]
    pub fn at(self, edge: Edge) -> f64 {
        match edge {
            Edge::Top => self.top,
            Edge::Bottom => self.bottom,
            Edge::Left => self.left,
            Edge::Right => self.right,
        }
    }
}

/// The edge of the page that is bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum BindingSide {
    #[default]
    Left,
    /// For reports read from right to left.
    Right,
    /// For landscape pages bound with upright ones.
    Top,
}

/// Room for the binding, added to the margin on one side.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Binding {
    /// Millimetres (0 to 50); 0 is no binding margin.
    pub width_mm: f64,
    #[serde(default)]
    pub side: BindingSide,
}

impl Binding {
    /// Whether there is no binding margin.
    #[must_use]
    pub fn is_none(&self) -> bool {
        self.width_mm <= 0.0
    }
}

/// One piece of a running header or footer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum RunningPart {
    /// Fixed text.
    Text { text: String },
    /// The current page number in the Master Page's style.
    PageNumber,
    /// The number of pages in the document.
    PageCount,
    /// The document title.
    DocumentTitle,
    /// The section's title.
    SectionTitle,
    /// The day the report is laid out: of the export in a PDF, and of the
    /// day it is opened in a Word copy.
    Date {
        #[serde(default)]
        style: DateStyle,
    },
    /// A picture of the report, such as a logo.
    Picture {
        asset: AssetRef,
        /// Millimetres (3 to 60). One too tall for the margin it is in is
        /// shown smaller.
        #[serde(default = "default_picture_height")]
        height_mm: u8,
    },
}

fn default_picture_height() -> u8 {
    10
}

/// A header or footer: three slots, start / centre / end.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, default)]
pub struct Running {
    pub start: Vec<RunningPart>,
    pub center: Vec<RunningPart>,
    pub end: Vec<RunningPart>,
}

impl Running {
    /// Whether nothing is in any slot.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.parts().next().is_none()
    }

    /// The parts of all three slots, in order.
    pub fn parts(&self) -> impl Iterator<Item = &RunningPart> {
        self.start.iter().chain(&self.center).chain(&self.end)
    }

    /// Whether it shows a picture.
    #[must_use]
    pub fn has_picture(&self) -> bool {
        self.parts()
            .any(|p| matches!(p, RunningPart::Picture { .. }))
    }

    /// With start and end changed over, as on the facing page.
    #[must_use]
    pub fn mirrored(&self) -> Self {
        Self {
            start: self.end.clone(),
            center: self.center.clone(),
            end: self.start.clone(),
        }
    }
}

/// The header and footer of some of a Master Page's pages.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, default)]
pub struct RunningPair {
    pub header: Running,
    pub footer: Running,
}

/// A day of the calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Day {
    pub year: i32,
    /// 1 to 12.
    pub month: u8,
    /// 1 to 31.
    pub day: u8,
}

/// How a date is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum DateStyle {
    /// 24 December 2026.
    #[default]
    Long,
    /// 24 Dec 2026.
    Short,
    /// 24/12/2026.
    Numeric,
    /// 2026-12-24.
    Iso,
    /// December 2026.
    Month,
    /// ২৪ ডিসেম্বর ২০২৬.
    Bangla,
}

impl DateStyle {
    /// `day` in this style.
    #[must_use]
    pub fn write(self, day: Day) -> String {
        let Day { year, month, day } = day;
        let name = |names: [&'static str; 12]| names[usize::from(month.clamp(1, 12)) - 1];
        match self {
            Self::Long => format!("{day} {} {year}", name(MONTHS)),
            Self::Short => {
                // "Sept" and the like would be uneven: three letters each.
                format!("{day} {} {year}", &name(MONTHS)[..3])
            }
            Self::Numeric => format!("{day:02}/{month:02}/{year}"),
            Self::Iso => format!("{year:04}-{month:02}-{day:02}"),
            Self::Month => format!("{} {year}", name(MONTHS)),
            Self::Bangla => format!("{day} {} {year}", name(BANGLA_MONTHS))
                .chars()
                .map(|c| match c.to_digit(10) {
                    Some(d) => char::from_u32('০' as u32 + d).unwrap_or(c),
                    None => c,
                })
                .collect(),
        }
    }

    /// The format of a Word date field that writes the same; `None` where
    /// Word has none.
    #[must_use]
    pub fn word(self) -> Option<&'static str> {
        match self {
            Self::Long => Some("d MMMM yyyy"),
            Self::Short => Some("d MMM yyyy"),
            Self::Numeric => Some("dd/MM/yyyy"),
            Self::Iso => Some("yyyy-MM-dd"),
            Self::Month => Some("MMMM yyyy"),
            Self::Bangla => None,
        }
    }
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const BANGLA_MONTHS: [&str; 12] = [
    "জানুয়ারি",
    "ফেব্রুয়ারি",
    "মার্চ",
    "এপ্রিল",
    "মে",
    "জুন",
    "জুলাই",
    "আগস্ট",
    "সেপ্টেম্বর",
    "অক্টোবর",
    "নভেম্বর",
    "ডিসেম্বর",
];

/// Lists generated at the start of a section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Generated {
    TableOfContents,
    ListOfTables,
    ListOfFigures,
}

/// A Master Page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct MasterPage {
    /// Name shown in the UI ("Report Body").
    pub label: String,
    #[serde(default)]
    pub paper: Paper,
    #[serde(default)]
    pub orientation: Orientation,
    #[serde(default)]
    pub margins: Margins,
    /// Room for the binding, on top of the margins.
    #[serde(default, skip_serializing_if = "Binding::is_none")]
    pub binding: Binding,
    /// The margins of facing pages mirror each other: `left` is the margin
    /// at the bound edge and `right` the one at the outer edge, on odd and
    /// even pages. A binding side of `right` is a report bound at the right
    /// (read from right to left); left and right change places.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mirror_margins: bool,
    /// 1 or 2 text columns.
    #[serde(default = "one")]
    pub columns: u8,
    #[serde(default)]
    pub header: Running,
    #[serde(default)]
    pub footer: Running,
    /// The header and footer of the first page of each section on this
    /// Master Page, when it has its own (often empty).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_page: Option<RunningPair>,
    /// The header and footer of even pages (the 2nd, 4th, 6th … of the
    /// report, whatever numbers they show), when they have their own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub even_pages: Option<RunningPair>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watermark: Option<Watermark>,
    /// What fills the page behind the text.
    #[serde(default, skip_serializing_if = "PageBackground::is_none")]
    pub background: PageBackground,
    /// A line round the page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border: Option<PageBorder>,
    /// Numbers beside the lines of the text (Phase WP).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_numbers: Option<LineNumbers>,
    #[serde(default)]
    pub numbering: Numbering,
    /// Start page numbers at 1 for each section using this Master Page.
    #[serde(default)]
    pub restart_numbering: bool,
    /// Print the document title large at the top (cover pages).
    #[serde(default)]
    pub show_document_title: bool,
    /// Lists printed at the start of each section using this Master Page.
    #[serde(default)]
    pub generated: Vec<Generated>,
}

fn one() -> u8 {
    1
}

/// Numbers in the margin beside the lines of the text, as in Word: not in
/// tables, headers, footers or notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LineNumbers {
    /// Where they start again at 1.
    #[serde(default)]
    pub restart: LineRestart,
    /// Shows every so many numbers (1 to 100): 5 shows 5, 10, 15 ….
    #[serde(default = "one")]
    pub every: u8,
}

impl Default for LineNumbers {
    fn default() -> Self {
        Self {
            restart: LineRestart::default(),
            every: 1,
        }
    }
}

/// Where line numbers start again at 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum LineRestart {
    /// On each page.
    #[default]
    Page,
    /// At the start of each section on this Master Page.
    Section,
    /// Never: they run on through the report.
    Report,
}

impl MasterPage {
    /// Page width and height in millimetres, after turning for landscape.
    #[must_use]
    pub fn page_size_mm(&self) -> (f64, f64) {
        self.paper.turned_mm(self.orientation)
    }

    /// The margins as laid out, with the binding margin on its side: of
    /// every page, or of odd pages when the margins mirror.
    #[must_use]
    pub fn page_margins(&self) -> Margins {
        let mut m = self.unbound_margins();
        match self.binding.side {
            BindingSide::Left => m.left += self.binding.width_mm,
            BindingSide::Right => m.right += self.binding.width_mm,
            BindingSide::Top => m.top += self.binding.width_mm,
        }
        m
    }

    /// As [`MasterPage::page_margins`], without the binding margin.
    #[must_use]
    pub fn unbound_margins(&self) -> Margins {
        if self.mirror_margins && self.binding.side == BindingSide::Right {
            self.margins.facing()
        } else {
            self.margins
        }
    }

    /// As [`MasterPage::page_margins`], of an even page.
    #[must_use]
    pub fn even_page_margins(&self) -> Margins {
        let m = self.page_margins();
        if self.mirror_margins { m.facing() } else { m }
    }

    /// Every header and footer that the page has, with its place in the
    /// file.
    pub fn all_running(&self) -> impl Iterator<Item = (&'static str, &Running)> {
        fn own<'a>(
            pair: Option<&'a RunningPair>,
            [header, footer]: [&'static str; 2],
        ) -> impl Iterator<Item = (&'static str, &'a Running)> {
            pair.into_iter()
                .flat_map(move |p| [(header, &p.header), (footer, &p.footer)])
        }
        let first = ["first_page.header", "first_page.footer"];
        let even = ["even_pages.header", "even_pages.footer"];
        [("header", &self.header), ("footer", &self.footer)]
            .into_iter()
            .chain(own(self.first_page.as_ref(), first))
            .chain(own(self.even_pages.as_ref(), even))
    }

    /// The width a picture is shown at in the header (with `footer`, the
    /// footer), in millimetres: `height_mm` tall, but no taller than its
    /// room in the margin and no wider than the text. `size` is its own
    /// width and height, in any unit.
    #[must_use]
    pub fn running_picture_width_mm(&self, height_mm: u8, footer: bool, size: (u32, u32)) -> f64 {
        let margin = if footer {
            self.margins.bottom
        } else {
            self.margins.top
        };
        let height = f64::from(height_mm).min(margin * RUNNING_SHARE);
        let aspect = f64::from(size.0.max(1)) / f64::from(size.1.max(1));
        (height * aspect).min(self.text_width_mm())
    }

    /// Text area width in millimetres.
    #[must_use]
    pub fn text_width_mm(&self) -> f64 {
        let m = self.page_margins();
        (self.page_size_mm().0 - m.left - m.right).max(10.0)
    }

    /// Text area height in millimetres.
    #[must_use]
    pub fn text_height_mm(&self) -> f64 {
        let m = self.page_margins();
        (self.page_size_mm().1 - m.top - m.bottom).max(10.0)
    }

    /// Text width of the same paper turned to landscape.
    #[must_use]
    pub fn landscape_text_width_mm(&self) -> f64 {
        let (w, h) = self.paper.size_mm();
        let m = self.page_margins();
        (w.max(h) - m.left - m.right).max(10.0)
    }

    /// Checks paper, margins and binding, which must leave room for text.
    fn validate_page(&self, at: &str) -> Result<(), ThemeError> {
        if self
            .line_numbers
            .is_some_and(|l| !(1..=100).contains(&l.every))
        {
            return Err(bad(format!("{at}.line_numbers.every"), "must be 1 to 100"));
        }
        if let Paper::Custom {
            width_mm,
            height_mm,
        } = self.paper
        {
            if ![width_mm, height_mm]
                .iter()
                .all(|v| CUSTOM_PAPER_MM.contains(v))
            {
                return Err(bad(
                    format!("{at}.paper"),
                    "a custom paper size must be 50 to 558 mm each way",
                ));
            }
            if width_mm > height_mm {
                return Err(bad(
                    format!("{at}.paper"),
                    "a custom paper's width is its short side: use landscape to turn the page",
                ));
            }
        }
        let m = self.margins;
        if [m.top, m.bottom, m.left, m.right]
            .iter()
            .any(|v| !(5.0..=80.0).contains(v))
        {
            return Err(bad(format!("{at}.margins"), "margins must be 5 to 80 mm"));
        }
        if !(0.0..=MAX_BINDING_MM).contains(&self.binding.width_mm) {
            return Err(bad(
                format!("{at}.binding"),
                "the binding margin must be 0 to 50 mm",
            ));
        }
        let (w, h) = self.page_size_mm();
        let m = self.page_margins();
        if w - m.left - m.right < MIN_TEXT_AREA_MM || h - m.top - m.bottom < MIN_TEXT_AREA_MM {
            return Err(bad(
                format!("{at}.margins"),
                "the margins must leave at least 30 mm for text each way",
            ));
        }
        Ok(())
    }
}

/// Names of the four built-in Master Pages.
pub mod names {
    pub const COVER: &str = "cover";
    pub const FRONT_MATTER: &str = "front-matter";
    pub const REPORT_BODY: &str = "report-body";
    pub const WIDE_LANDSCAPE: &str = "wide-landscape";
}

impl Default for Theme {
    fn default() -> Self {
        use RunningPart::{DocumentTitle, PageNumber, SectionTitle};
        let body_header = Running {
            start: vec![DocumentTitle],
            center: vec![],
            end: vec![SectionTitle],
        };
        let body_footer = Running {
            start: vec![],
            center: vec![PageNumber],
            end: vec![],
        };
        let mut master_pages = BTreeMap::new();
        master_pages.insert(
            names::COVER.into(),
            MasterPage {
                label: "Cover".into(),
                paper: Paper::A4,
                orientation: Orientation::Portrait,
                margins: Margins {
                    top: 60.0,
                    bottom: 30.0,
                    left: 30.0,
                    right: 30.0,
                },
                binding: Binding::default(),
                mirror_margins: false,
                columns: 1,
                header: Running::default(),
                footer: Running::default(),
                first_page: None,
                even_pages: None,
                watermark: None,
                background: PageBackground::default(),
                border: None,
                line_numbers: None,
                numbering: Numbering::None,
                restart_numbering: false,
                show_document_title: true,
                generated: vec![],
            },
        );
        master_pages.insert(
            names::FRONT_MATTER.into(),
            MasterPage {
                label: "Front Matter".into(),
                paper: Paper::A4,
                orientation: Orientation::Portrait,
                margins: Margins::default(),
                binding: Binding::default(),
                mirror_margins: false,
                columns: 1,
                header: Running::default(),
                footer: body_footer.clone(),
                first_page: None,
                even_pages: None,
                watermark: None,
                background: PageBackground::default(),
                border: None,
                line_numbers: None,
                numbering: Numbering::LowerRoman,
                restart_numbering: true,
                show_document_title: false,
                generated: vec![
                    Generated::TableOfContents,
                    Generated::ListOfTables,
                    Generated::ListOfFigures,
                ],
            },
        );
        master_pages.insert(
            names::REPORT_BODY.into(),
            MasterPage {
                label: "Report Body".into(),
                paper: Paper::A4,
                orientation: Orientation::Portrait,
                margins: Margins::default(),
                binding: Binding::default(),
                mirror_margins: false,
                columns: 1,
                header: body_header.clone(),
                footer: body_footer.clone(),
                first_page: None,
                even_pages: None,
                watermark: None,
                background: PageBackground::default(),
                border: None,
                line_numbers: None,
                numbering: Numbering::Arabic,
                restart_numbering: false,
                show_document_title: false,
                generated: vec![],
            },
        );
        master_pages.insert(
            names::WIDE_LANDSCAPE.into(),
            MasterPage {
                label: "Wide Landscape".into(),
                paper: Paper::A4,
                orientation: Orientation::Landscape,
                margins: Margins {
                    top: 20.0,
                    bottom: 18.0,
                    left: 20.0,
                    right: 20.0,
                },
                binding: Binding::default(),
                mirror_margins: false,
                columns: 1,
                header: body_header,
                footer: body_footer,
                first_page: None,
                even_pages: None,
                watermark: None,
                background: PageBackground::default(),
                border: None,
                line_numbers: None,
                numbering: Numbering::Arabic,
                restart_numbering: false,
                show_document_title: false,
                generated: vec![],
            },
        );
        Self {
            keep_whole_fonts: false,
            keep_full_pictures: false,
            styles: Styles::new(),
            typography: Typography::default(),
            master_pages,
        }
    }
}

fn is_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_name(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn text_ok(s: &str) -> bool {
    s.chars().count() <= MAX_THEME_TEXT && !s.chars().any(|c| c.is_control() && c != '\t')
}

fn bad(at: impl Into<String>, reason: &'static str) -> ThemeError {
    ThemeError::Invalid {
        at: at.into(),
        reason,
    }
}

impl Theme {
    /// Parses and validates `theme.json`.
    ///
    /// # Errors
    /// [`ThemeError`] for malformed JSON, unknown fields or bad values.
    pub fn from_json(bytes: &[u8]) -> Result<Self, ThemeError> {
        let theme: Self =
            serde_json::from_slice(bytes).map_err(|e| ThemeError::Json(e.to_string()))?;
        theme.validate()?;
        Ok(theme)
    }

    /// Serializes to `theme.json`.
    ///
    /// # Errors
    /// Only if serialization fails, which a valid theme never does.
    pub fn to_json(&self) -> Result<Vec<u8>, ThemeError> {
        serde_json::to_vec_pretty(self).map_err(|e| ThemeError::Json(e.to_string()))
    }

    /// Checks every value.
    ///
    /// # Errors
    /// [`ThemeError::Invalid`] naming the first bad field.
    pub fn validate(&self) -> Result<(), ThemeError> {
        let t = &self.typography;
        if !(6.0..=24.0).contains(&t.body_size_pt) {
            return Err(bad("typography.body_size_pt", "must be 6 to 24"));
        }
        if t.heading_size_pt
            .all()
            .iter()
            .any(|s| !(6.0..=48.0).contains(s))
        {
            return Err(bad("typography.heading_size_pt", "must be 6 to 48"));
        }
        if !(0.3..=2.0).contains(&t.leading_em) {
            return Err(bad("typography.leading_em", "must be 0.3 to 2.0"));
        }
        for (name, c) in [
            ("text_color", &t.text_color),
            ("heading_color", &t.heading_color),
            ("link_color", &t.link_color),
            ("callout_fill", &t.callout_fill),
        ] {
            if !is_color(c) {
                return Err(bad(format!("typography.{name}"), "colours must be #RRGGBB"));
            }
        }
        if let Some(font) = &t.font
            && !is_font_name(font)
        {
            return Err(bad(
                "typography.font",
                "font name has disallowed characters",
            ));
        }
        for (name, s) in [
            ("table_supplement", &t.table_supplement),
            ("figure_supplement", &t.figure_supplement),
            ("contents_title", &t.contents_title),
            ("tables_title", &t.tables_title),
            ("figures_title", &t.figures_title),
        ] {
            if s.is_empty() || !text_ok(s) {
                return Err(bad(
                    format!("typography.{name}"),
                    "1 to 200 printable characters",
                ));
            }
        }
        docugrid_ast::validate_styles(&self.styles).map_err(|e| match e {
            AstError::Invalid { at, reason } => bad(at, reason),
            AstError::Limit(reason) => bad("styles", reason),
            _ => bad("styles", "not valid"),
        })?;
        if self.master_pages.is_empty() || self.master_pages.len() > MAX_MASTER_PAGES {
            return Err(bad("master_pages", "1 to 64 Master Pages"));
        }
        for (name, mp) in &self.master_pages {
            let at = format!("master_pages.{name}");
            if !is_name(name) {
                return Err(bad(at, "names are 1-64 letters, digits, _ or -"));
            }
            if mp.label.is_empty() || !text_ok(&mp.label) {
                return Err(bad(format!("{at}.label"), "1 to 200 printable characters"));
            }
            mp.validate_page(&at)?;
            if !(1..=2).contains(&mp.columns) {
                return Err(bad(format!("{at}.columns"), "1 or 2 columns"));
            }
            for (part, running) in mp.all_running() {
                validate_running(&format!("{at}.{part}"), running)?;
            }
            mp.validate_look(&at)?;
            if mp.generated.len() > 3 {
                return Err(bad(format!("{at}.generated"), "at most 3 lists"));
            }
        }
        Ok(())
    }

    /// Whether a Master Page prints anything of its own on its pages.
    #[must_use]
    pub fn has_chrome(mp: &MasterPage) -> bool {
        mp.watermark.is_some()
            || !mp.background.is_none()
            || mp.border.is_some()
            || mp.all_running().any(|(_, r)| !r.is_empty())
    }
}

fn validate_running(at: &str, running: &Running) -> Result<(), ThemeError> {
    for part in running.parts() {
        match part {
            RunningPart::Text { text } if !text_ok(text) => {
                return Err(bad(at, "text too long or has control characters"));
            }
            RunningPart::Picture { height_mm, .. } if !RUNNING_PICTURE_MM.contains(height_mm) => {
                return Err(bad(
                    at,
                    "a picture in a header or footer must be 3 to 60 mm tall",
                ));
            }
            _ => {}
        }
    }
    if running.parts().count() > 24 {
        return Err(bad(at, "at most 24 parts"));
    }
    Ok(())
}

/// Font names reach CSS and Typst: letters, digits, space, `-`, `_`, `.`
/// only (the same rule as inline fonts in `document.json`).
fn is_font_name(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
}
