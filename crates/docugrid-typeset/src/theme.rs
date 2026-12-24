//! `theme.json`: Master Pages and typography (blueprint §5.2 "Master Pages",
//! §7).
//!
//! A Master Page is a named page design that sections point to by name
//! (`Section::master_page`): paper, orientation, margins, running header and
//! footer, watermark, page numbering, columns and the generated lists
//! (contents, tables, figures) printed at the start of the section.
//!
//! Like `document.json`, the theme is data, never code: every field is a
//! closed choice, a number in range, a `#RRGGBB` colour or plain text that
//! the compiler escapes.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Most Master Pages in one theme.
pub const MAX_MASTER_PAGES: usize = 64;
/// Shortest and longest side of a custom paper size, in millimetres (Word's
/// largest page is 558.8 mm).
pub const CUSTOM_PAPER_MM: std::ops::RangeInclusive<f64> = 50.0..=558.0;
/// Widest binding margin in millimetres.
pub const MAX_BINDING_MM: f64 = 50.0;
/// Least width and height left for text between the margins, in millimetres.
pub const MIN_TEXT_AREA_MM: f64 = 30.0;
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
    /// Master Pages by name (the names sections use).
    pub master_pages: BTreeMap<String, MasterPage>,
}

/// Text styles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, default)]
pub struct Typography {
    /// Body size in points (6–24).
    pub body_size_pt: f64,
    /// Heading sizes in points for levels 1–3.
    pub heading_size_pt: [f64; 3],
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
}

impl Default for Typography {
    fn default() -> Self {
        Self {
            body_size_pt: 10.5,
            heading_size_pt: [17.0, 13.5, 11.5],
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
    fn is_empty(&self) -> bool {
        self.start.is_empty() && self.center.is_empty() && self.end.is_empty()
    }
}

/// Lists generated at the start of a section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Generated {
    TableOfContents,
    ListOfTables,
    ListOfFigures,
}

/// A diagonal text watermark.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Watermark {
    pub text: String,
    #[serde(default = "default_watermark_color")]
    pub color: String,
    /// 0 (invisible) to 100 (solid).
    #[serde(default = "default_watermark_opacity")]
    pub opacity_percent: u8,
}

fn default_watermark_color() -> String {
    "#9AA4AE".into()
}
fn default_watermark_opacity() -> u8 {
    18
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
    /// 1 or 2 text columns.
    #[serde(default = "one")]
    pub columns: u8,
    #[serde(default)]
    pub header: Running,
    #[serde(default)]
    pub footer: Running,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watermark: Option<Watermark>,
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

impl MasterPage {
    /// Page width and height in millimetres, after turning for landscape.
    #[must_use]
    pub fn page_size_mm(&self) -> (f64, f64) {
        let (w, h) = self.paper.size_mm();
        match self.orientation {
            Orientation::Portrait => (w, h),
            Orientation::Landscape => (h, w),
        }
    }

    /// The margins as laid out: with the binding margin on its side.
    #[must_use]
    pub fn page_margins(&self) -> Margins {
        let mut m = self.margins;
        match self.binding.side {
            BindingSide::Left => m.left += self.binding.width_mm,
            BindingSide::Right => m.right += self.binding.width_mm,
            BindingSide::Top => m.top += self.binding.width_mm,
        }
        m
    }

    /// Text area width in millimetres.
    #[must_use]
    pub fn text_width_mm(&self) -> f64 {
        let m = self.page_margins();
        (self.page_size_mm().0 - m.left - m.right).max(10.0)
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
                columns: 1,
                header: Running::default(),
                footer: Running::default(),
                watermark: None,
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
                columns: 1,
                header: Running::default(),
                footer: body_footer.clone(),
                watermark: None,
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
                columns: 1,
                header: body_header.clone(),
                footer: body_footer.clone(),
                watermark: None,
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
                columns: 1,
                header: body_header,
                footer: body_footer,
                watermark: None,
                numbering: Numbering::Arabic,
                restart_numbering: false,
                show_document_title: false,
                generated: vec![],
            },
        );
        Self {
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
        if t.heading_size_pt.iter().any(|s| !(6.0..=48.0).contains(s)) {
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
            for (part, running) in [("header", &mp.header), ("footer", &mp.footer)] {
                for p in running
                    .start
                    .iter()
                    .chain(&running.center)
                    .chain(&running.end)
                {
                    if let RunningPart::Text { text } = p
                        && !text_ok(text)
                    {
                        return Err(bad(
                            format!("{at}.{part}"),
                            "text too long or has control characters",
                        ));
                    }
                }
                if running.start.len() + running.center.len() + running.end.len() > 24 {
                    return Err(bad(format!("{at}.{part}"), "at most 24 parts"));
                }
            }
            if let Some(w) = &mp.watermark {
                if w.text.trim().is_empty() || !text_ok(&w.text) {
                    return Err(bad(
                        format!("{at}.watermark.text"),
                        "1 to 200 printable characters",
                    ));
                }
                if !is_color(&w.color) {
                    return Err(bad(
                        format!("{at}.watermark.color"),
                        "colours must be #RRGGBB",
                    ));
                }
                if w.opacity_percent > 100 {
                    return Err(bad(format!("{at}.watermark.opacity_percent"), "0 to 100"));
                }
            }
            if mp.generated.len() > 3 {
                return Err(bad(format!("{at}.generated"), "at most 3 lists"));
            }
        }
        Ok(())
    }

    /// Whether the header or footer of a Master Page has anything in it.
    #[must_use]
    pub fn has_chrome(mp: &MasterPage) -> bool {
        !mp.header.is_empty() || !mp.footer.is_empty() || mp.watermark.is_some()
    }
}

/// Font names reach CSS and Typst: letters, digits, space, `-`, `_`, `.`
/// only (the same rule as inline fonts in `document.json`).
fn is_font_name(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
}
