//! The `document.json` schema.
//!
//! Every struct uses `deny_unknown_fields`: a field this version does not
//! know is an error, never silently carried along. Newtypes (`Color`,
//! `BlockId`, `Link`, `AssetRef`, ...) validate themselves when deserialised,
//! so an invalid value cannot exist in memory.

use std::fmt;

use serde::{Deserialize, Serialize};
use unicode_segmentation::UnicodeSegmentation as _;

use crate::{
    AstError, BlockTrack, FormatChange, ListLook, ParagraphFormat, Sidebar, StyleId, Track,
};

/// Schema version written by this build.
pub const SCHEMA_VERSION: u32 = 1;

macro_rules! checked_string {
    ($(#[$doc:meta])* $name:ident, $check:expr, $reason:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
        pub struct $name(String);

        impl $name {
            /// Validates and wraps a value.
            ///
            /// # Errors
            /// [`AstError::Invalid`] if the value is not allowed.
            pub fn new(value: impl Into<String>) -> Result<Self, AstError> {
                let value = value.into();
                let check: fn(&str) -> bool = $check;
                if check(&value) {
                    Ok(Self(value))
                } else {
                    Err(AstError::Invalid {
                        at: stringify!($name).to_string(),
                        reason: $reason,
                    })
                }
            }

            /// The validated string.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = AstError;
            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

pub(crate) use checked_string;

pub(crate) fn is_id(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub(crate) fn is_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_asset(s: &str) -> bool {
    let Some((hash, ext)) = s.split_once('.') else {
        return false;
    };
    hash.len() == 64
        && hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        && matches!(ext, "svg" | "png" | "jpg")
}

/// Allowed link targets (blueprint §4.2): `https://host...`, `mailto:` and
/// internal `#block-id` cross-references. Everything else (`http:`, `file:`,
/// `javascript:`, `ms-msdt:`, UNC paths, ...) is refused.
fn is_link(s: &str) -> bool {
    if s.is_empty() || s.len() > 2048 {
        return false;
    }
    if s.chars().any(|c| {
        c.is_control() || c.is_whitespace() || c == '\\' || c == '"' || c == '<' || c == '>'
    }) {
        return false;
    }
    if let Some(id) = s.strip_prefix('#') {
        return is_id(id);
    }
    if let Some(rest) = s.strip_prefix("https://") {
        // Authority only: no userinfo (`https://bank.example@evil.example`
        // phishing trick), ASCII host (IDN must be punycode, which blocks
        // look-alike Unicode hosts), optional port or IPv6 brackets.
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        return !authority.is_empty()
            && authority.bytes().all(|b| {
                b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':' | b'[' | b']')
            });
    }
    if let Some(addr) = s.strip_prefix("mailto:") {
        return addr.contains('@') && !addr.starts_with('@');
    }
    false
}

checked_string!(
    /// Section identifier: 1–64 of `A–Z a–z 0–9 _ -`.
    SectionId, is_id, "ids are 1-64 characters of letters, digits, _ or -"
);
checked_string!(
    /// Block identifier: 1–64 of `A–Z a–z 0–9 _ -`.
    BlockId, is_id, "ids are 1-64 characters of letters, digits, _ or -"
);
checked_string!(
    /// Comment identifier: 1–64 of `A–Z a–z 0–9 _ -`.
    CommentId, is_id, "ids are 1-64 characters of letters, digits, _ or -"
);
checked_string!(
    /// A frame on a free-layout page (Phase 14): 1–64 of `A–Z a–z 0–9 _ -`.
    FrameId, is_id, "ids are 1-64 characters of letters, digits, _ or -"
);
checked_string!(
    /// A colour, strictly `#RRGGBB`.
    Color, is_color, "colours must be #RRGGBB"
);
checked_string!(
    /// An embedded asset: `<64 lowercase hex BLAKE3>.<svg|png|jpg>`, stored in
    /// the archive as `assets/<name>`.
    AssetRef, is_asset, "asset references are <blake3 hex>.<svg|png|jpg>"
);
checked_string!(
    /// A source's key, used by the citations that point at it: 1–64 of
    /// `A–Z a–z 0–9 _ -` (Phase 11).
    SourceId, is_id, "ids are 1-64 characters of letters, digits, _ or -"
);
checked_string!(
    /// A hyperlink target: `https://`, `mailto:` or `#block-id`.
    Link, is_link, "links must be https://, mailto: or #block-id"
);

pub(crate) fn random_id(prefix: char) -> Result<String, AstError> {
    let mut raw = [0u8; 12];
    getrandom::fill(&mut raw).map_err(|_| AstError::Random)?;
    let mut s = String::with_capacity(25);
    s.push(prefix);
    for b in raw {
        s.push_str(&format!("{b:02x}"));
    }
    Ok(s)
}

impl SectionId {
    /// A new random ID (`s` + 24 hex digits).
    ///
    /// # Errors
    /// [`AstError::Random`] if the OS RNG fails.
    pub fn generate() -> Result<Self, AstError> {
        Ok(Self(random_id('s')?))
    }
}
impl BlockId {
    /// A new random ID (`b` + 24 hex digits).
    ///
    /// # Errors
    /// [`AstError::Random`] if the OS RNG fails.
    pub fn generate() -> Result<Self, AstError> {
        Ok(Self(random_id('b')?))
    }
}
impl CommentId {
    /// A new random ID (`c` + 24 hex digits).
    ///
    /// # Errors
    /// [`AstError::Random`] if the OS RNG fails.
    pub fn generate() -> Result<Self, AstError> {
        Ok(Self(random_id('c')?))
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde passes a reference
fn is_zero(n: &u16) -> bool {
    *n == 0
}

/// The whole document (`document.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Document {
    pub schema_version: u32,
    pub title: String,
    /// Ordered sections; at least one.
    pub sections: Vec<Section>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<Comment>,
    /// Standard texts kept with the report (Phase 11); not part of its
    /// pages until one is put in.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub saved_texts: Vec<SavedText>,
    /// The works the report cites (Phase 11).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<Source>,
    /// How citations and the reference list are written.
    #[serde(default, skip_serializing_if = "CitationStyle::is_author_date")]
    pub citation_style: CitationStyle,
    /// Where the report's endnotes are printed (Phase WP).
    #[serde(default, skip_serializing_if = "EndnotePlace::is_report")]
    pub endnotes_at: EndnotePlace,
    /// Changes to the text are kept as tracked changes (Phase TC). The app
    /// that makes a change marks it; a command changes just what it says.
    #[serde(default, skip_serializing_if = "is_false")]
    pub track_changes: bool,
    /// Who wrote the report and what it is about (Phase WP).
    #[serde(default, skip_serializing_if = "DocumentDetails::is_empty")]
    pub details: DocumentDetails,
    /// The named values that the file's shared data reads to give this
    /// document its own numbers (Phase MD).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<crate::Setting>,
    /// What it changes of the look that the file's documents share (Phase
    /// MD).
    #[serde(default, skip_serializing_if = "crate::DocumentLook::is_empty")]
    pub look: crate::DocumentLook,
    /// Marks of the tables whose figures came with a template as samples
    /// (Phase 12): the first [`SAMPLE_MARK_CHARS`] hex digits of the BLAKE3
    /// hash of a table's values. A table that no longer gives its mark has
    /// been filled in.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sample_data: Vec<String>,
}

/// Length of a mark in [`Document::sample_data`].
pub const SAMPLE_MARK_CHARS: usize = 32;

/// What the file says about the report beside its title: written to the
/// properties of the PDF and of the Word copy, never on the pages.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct DocumentDetails {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub subject: String,
    /// Words to find the file by; at most 50, without commas.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<String>,
}

impl DocumentDetails {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.author.is_empty() && self.subject.is_empty() && self.keywords.is_empty()
    }
}

/// Where endnotes are printed: after the last text of the report, or of
/// the section they are in. Their numbers run on through the report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum EndnotePlace {
    #[default]
    Report,
    Section,
}

impl EndnotePlace {
    #[allow(clippy::trivially_copy_pass_by_ref)] // serde's signature
    fn is_report(&self) -> bool {
        *self == Self::Report
    }
}

/// The number of an endnote as it is shown: i, ii, iii, iv.
#[must_use]
pub fn endnote_number(n: usize) -> String {
    const PARTS: [(usize, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut left = n;
    let mut out = String::new();
    for (value, letters) in PARTS {
        while left >= value {
            out.push_str(letters);
            left -= value;
        }
    }
    out
}

/// A work the report cites: a book, a circular, an article, a web page
/// (Phase 11). People are written `Family, Given`; a name with no comma
/// (an organisation) is used whole.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Source {
    pub id: SourceId,
    #[serde(default)]
    pub kind: SourceKind,
    /// Up to 100 authors, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub authors: Vec<String>,
    pub title: String,
    /// Year published; `None` is written "n.d.".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<u16>,
    /// The journal, book, newspaper or website it is part of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub container: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publisher: Option<String>,
    /// An `https://` address only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<Link>,
}

impl Source {
    pub const MAX_AUTHORS: usize = 100;
}

/// What kind of work a [`Source`] is; it decides what is in italics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum SourceKind {
    Book,
    /// Part of something else: a journal article, a chapter, a news story.
    Article,
    #[default]
    Report,
    Web,
    Law,
    Other,
}

/// How citations are written (Phase 11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum CitationStyle {
    /// "(Bangladesh Bank, 2023, p. 4)", the list in order of authors.
    #[default]
    AuthorDate,
    /// "[3, p. 4]", the list in order of first citation.
    Numbered,
}

impl CitationStyle {
    #[allow(clippy::trivially_copy_pass_by_ref)] // serde's signature
    fn is_author_date(&self) -> bool {
        *self == Self::AuthorDate
    }
}

/// A standard text, such as a disclaimer, kept under a name to put in
/// again (Phase 11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SavedText {
    /// 1 to 80 characters; capitals don't tell two names apart.
    pub name: String,
    /// 1 to 200 paragraphs, headings, lists and equations. Their ids are
    /// their own: a copy put in the report gets new ones.
    pub blocks: Vec<Block>,
}

impl SavedText {
    pub const MAX_NAME_CHARS: usize = 80;
    pub const MAX_BLOCKS: usize = 200;

    /// Whether this is the text called `name`.
    #[must_use]
    pub fn is_called(&self, name: &str) -> bool {
        self.name.to_lowercase() == name.trim().to_lowercase()
    }

    /// Whether a saved text can hold `content`: words and equations, not
    /// what lives elsewhere in the file (tables, charts, pictures).
    #[must_use]
    pub fn can_hold(content: &BlockContent) -> bool {
        matches!(
            content,
            BlockContent::Paragraph { .. }
                | BlockContent::Heading { .. }
                | BlockContent::List { .. }
                | BlockContent::Equation { .. }
        )
    }

    /// Its blocks with new ids, to put in the report.
    ///
    /// # Errors
    /// [`AstError::Random`] if ids cannot be generated.
    pub fn copy(&self) -> Result<Vec<Block>, AstError> {
        self.blocks
            .iter()
            .map(|b| {
                Ok(Block {
                    id: BlockId::generate()?,
                    ..b.clone()
                })
            })
            .collect()
    }
}

/// A section: a run of blocks laid out with one named master page
/// (`Cover`, `Front Matter`, `Report Body`, `Wide Landscape`, ... from `theme.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Section {
    pub id: SectionId,
    pub master_page: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Text columns for this section (2 to 4); `None` is one column, or
    /// whatever the master page sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub columns: Option<SectionColumns>,
    /// A free-layout section (Phase 14): its pages are drawn from frames
    /// placed by hand, and `blocks` holds what the frames show, in reading
    /// order. `None` is an ordinary section whose blocks flow down the pages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canvas: Option<crate::Canvas>,
    pub blocks: Vec<Block>,
}

/// Text columns of a section. Blocks run down the first column, then the
/// next; a block that spans the columns ends the run and sits full width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SectionColumns {
    /// 2 to 4.
    pub count: u8,
    /// Space between columns, 4 to 20 mm.
    pub gap_mm: u8,
    /// A thin line down the middle of each gap (page view part 1).
    #[serde(default, skip_serializing_if = "is_false")]
    pub line: bool,
}

impl SectionColumns {
    pub const MIN_COUNT: u8 = 2;
    pub const MAX_COUNT: u8 = 4;
    pub const MIN_GAP_MM: u8 = 4;
    pub const MAX_GAP_MM: u8 = 20;
    pub const DEFAULT_GAP_MM: u8 = 6;
}

/// Text direction of a block (blueprint §5.2: per-block `Auto | LTR | RTL`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Direction {
    #[default]
    Auto,
    Ltr,
    Rtl,
}

/// Language tag of a block (blueprint §5.2: `en`, `bn`, `ar`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Lang {
    En,
    Bn,
    Ar,
}

/// One top-level, addressable block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Block {
    pub id: BlockId,
    #[serde(default, skip_serializing_if = "is_auto")]
    pub dir: Direction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<Lang>,
    /// In a section with columns: `Some(true)` spans all columns,
    /// `Some(false)` stays in a column, `None` takes the default for its
    /// kind (see [`Block::spans_columns`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span: Option<bool>,
    /// Spacing, line spacing and indents (Phase WP); only on a paragraph, a
    /// heading or a list.
    #[serde(default, skip_serializing_if = "ParagraphFormat::is_auto")]
    pub format: ParagraphFormat,
    /// The box beside the text it is in, with the blocks next to it that say
    /// the same (Phase 14); only a paragraph, a heading or a list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sidebar: Option<Sidebar>,
    /// Who put it in, took it out or changed how it looks, when changes
    /// were tracked (Phase TC).
    #[serde(default, skip_serializing_if = "BlockTrack::is_none")]
    pub track: BlockTrack,
    pub content: BlockContent,
}

/// See [`Block::drop_cap`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DropCap {
    /// How many lines tall it is.
    pub lines: u8,
    /// Bytes of the first text that it takes.
    pub len: usize,
}

impl Block {
    /// Whether its text runs right to left.
    #[must_use]
    pub fn is_rtl(&self) -> bool {
        match self.dir {
            Direction::Rtl => true,
            Direction::Ltr => false,
            Direction::Auto => self.lang == Some(Lang::Ar),
        }
    }

    /// Its large first letter: when its format asks for one and its text
    /// starts with a letter (an opening quote or bracket goes with it).
    #[must_use]
    pub fn drop_cap(&self) -> Option<DropCap> {
        let lines = self.format.drop_cap_lines?;
        let BlockContent::Paragraph { inlines, .. } = &self.content else {
            return None;
        };
        let Some(Inline::Text { text, .. }) = inlines.first() else {
            return None;
        };
        let opening = |c: char| matches!(c, '"' | '\'' | '“' | '‘' | '„' | '«' | '‹' | '(' | '[');
        let start = text.len() - text.trim_start_matches(opening).len();
        let letter = text[start..].graphemes(true).next()?;
        letter.chars().next().filter(|c| c.is_alphanumeric())?;
        Some(DropCap {
            lines,
            len: start + letter.len(),
        })
    }

    /// Whether this block must span the columns whatever `span` says: a
    /// page break, and anything that turns the page to landscape.
    #[must_use]
    pub fn must_span(&self) -> bool {
        matches!(
            self.content,
            BlockContent::PageBreak
                | BlockContent::Table {
                    layout: TableLayout::AutoLandscape,
                    ..
                }
                | BlockContent::Chart {
                    width: ChartWidth::AutoLandscape,
                    ..
                }
        )
    }

    /// Whether the block spans by default: Heading 1, tables, and
    /// full-width charts.
    #[must_use]
    pub fn spans_by_default(&self) -> bool {
        match &self.content {
            BlockContent::Heading { level, .. } => *level <= 1,
            BlockContent::Table { .. } => true,
            BlockContent::Chart { width, .. } => *width != ChartWidth::Half,
            _ => self.must_span(),
        }
    }

    /// Whether, in a section with columns, this block sits full width
    /// across the columns.
    #[must_use]
    pub fn spans_columns(&self) -> bool {
        if matches!(self.content, BlockContent::ColumnBreak) || self.sidebar.is_some() {
            return false;
        }
        self.must_span() || self.span.unwrap_or_else(|| self.spans_by_default())
    }
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if signature
fn is_auto(d: &Direction) -> bool {
    *d == Direction::Auto
}

/// Paragraph styles bound to `theme.json` (blueprint §5.2 Layer A).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum ParagraphStyle {
    #[default]
    Normal,
    Callout,
    Quote,
}

/// Paragraph alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
    Justify,
}

impl Align {
    /// Whether it is where text stands by itself.
    #[must_use]
    #[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if signature
    pub fn is_start(&self) -> bool {
        *self == Self::Start
    }
}

/// Table layout policy (blueprint §5.2 Tables & Calc inspector).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum TableLayout {
    #[default]
    FitMargin,
    AutoLandscape,
    RepeatHeader,
}

/// The lines a table has of itself; the borders set on its cells in Calc
/// come over them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum TableLines {
    /// Round every cell.
    #[default]
    All,
    /// Between the rows only.
    Rows,
    /// Above and below the column names, and at the table's end.
    Header,
    None,
}

impl TableLines {
    #[allow(clippy::trivially_copy_pass_by_ref)] // serde passes a reference
    fn is_all(&self) -> bool {
        *self == Self::All
    }
}

/// Chart width presets (blueprint §6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum ChartWidth {
    #[default]
    FullMargin,
    Half,
    AutoLandscape,
}

/// Where a picture or chart narrower than the column stands, with its
/// caption (Phase WP).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Placement {
    Left,
    #[default]
    Center,
    Right,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if signature
fn is_centered(p: &Placement) -> bool {
    *p == Placement::Center
}

/// The width a picture is shown at, in mm: `width` percent of the column's
/// text width (`text_mm`) when set, else its own width (`natural_mm`, when
/// known) no wider than the column; never under 5 mm.
#[must_use]
pub fn image_width_mm(width: Option<u8>, natural_mm: Option<f64>, text_mm: f64) -> f64 {
    let shown = match width {
        Some(w) => text_mm * f64::from(w.clamp(10, 100)) / 100.0,
        None => natural_mm.unwrap_or(text_mm).min(text_mm),
    };
    shown.max(5.0)
}

/// The room between a picture or chart and the text beside it, in mm.
pub const WRAP_GAP_MM: f64 = 5.0;

/// How narrow the text beside a picture or chart may be, in mm. With less
/// room it goes on below.
pub const WRAP_TEXT_MM: f64 = 30.0;

impl BlockContent {
    /// Where a picture or chart `width_mm` wide stands when the paragraphs,
    /// headings and lists after it go around it, in a column `text_mm` wide:
    /// left or right. `None` when they start below it: it doesn't wrap, is in
    /// the middle, or leaves too little room.
    #[must_use]
    pub fn wrap_side(&self, width_mm: f64, text_mm: f64) -> Option<Placement> {
        let (Self::Image { place, wrap, .. } | Self::Chart { place, wrap, .. }) = self else {
            return None;
        };
        let room = text_mm - width_mm - WRAP_GAP_MM >= WRAP_TEXT_MM;
        (*wrap && *place != Placement::Center && room).then_some(*place)
    }
}

/// Non-destructive crop, in thousandths of the image size from each edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Crop {
    pub left: u16,
    pub top: u16,
    pub right: u16,
    pub bottom: u16,
}

impl Crop {
    /// The part of the picture's width and height that is left, 0 to 1.
    #[must_use]
    pub fn kept(&self) -> (f64, f64) {
        let left = |a: u16, b: u16| 1.0 - (f64::from(a) + f64::from(b)) / 1000.0;
        (left(self.left, self.right), left(self.top, self.bottom))
    }
}

/// What a block contains.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum BlockContent {
    Paragraph {
        #[serde(default)]
        style: ParagraphStyle,
        #[serde(default)]
        align: Align,
        inlines: Vec<Inline>,
    },
    Heading {
        /// 1–6 ([`BlockContent::MAX_HEADING_LEVEL`]).
        level: u8,
        /// Since Phase 12.
        #[serde(default, skip_serializing_if = "Align::is_start")]
        align: Align,
        inlines: Vec<Inline>,
    },
    List {
        ordered: bool,
        /// How its items are marked (Phase 12).
        #[serde(default, skip_serializing_if = "ListLook::is_auto")]
        look: ListLook,
        items: Vec<ListItem>,
    },
    /// A calculation table from `model.xlsx`, by name (resolved in Phase 2).
    Table {
        table: String,
        #[serde(default)]
        layout: TableLayout,
        #[serde(default, skip_serializing_if = "TableLines::is_all")]
        lines: TableLines,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        caption: Vec<Inline>,
    },
    /// A chart by spec ID (resolved in Phase 3/4).
    Chart {
        chart: String,
        #[serde(default)]
        width: ChartWidth,
        #[serde(default, skip_serializing_if = "is_centered")]
        place: Placement,
        /// The text after it goes around it (Phase 14), see
        /// [`BlockContent::wrap_side`].
        #[serde(default, skip_serializing_if = "is_false")]
        wrap: bool,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        caption: Vec<Inline>,
    },
    /// Display equation in LaTeX (translated by MiTeX in Phase 3).
    Equation {
        latex: String,
    },
    Image {
        asset: AssetRef,
        alt: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        crop: Option<Crop>,
        /// Turned clockwise by this many degrees, 0 to 359, once cropped
        /// (Phase 14).
        #[serde(default, skip_serializing_if = "is_zero")]
        rotate: u16,
        /// A line round the cropped picture, turned with it (Phase 14).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        border: Option<crate::FrameLine>,
        /// Width in percent of the column's text width (10 to 100), set by
        /// dragging a handle on the pages (Phase 10 part 4); `None` shows
        /// the picture at its own size, no wider than the column. It is the
        /// width before the picture is turned.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        width: Option<u8>,
        #[serde(default, skip_serializing_if = "is_centered")]
        place: Placement,
        /// The text after it goes around it (Phase 14), see
        /// [`BlockContent::wrap_side`].
        #[serde(default, skip_serializing_if = "is_false")]
        wrap: bool,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        caption: Vec<Inline>,
    },
    /// The list of works cited, made from the report's sources (Phase 11).
    Bibliography {
        /// List every source, not only those cited.
        #[serde(default, skip_serializing_if = "is_false")]
        all: bool,
    },
    /// The index: the terms marked in the text (`marks.index`) with their
    /// page numbers, in order of the alphabet (Phase 11).
    Index,
    /// A list of the report's headings, tables or figures with their page
    /// numbers (Phase WP); a Master Page can also start with one.
    Contents {
        #[serde(default)]
        list: ContentsList,
        /// Its title; `None` is the theme's own for that list, empty is none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        /// The lowest heading level listed, 1 to 6 (headings only); `None`
        /// is 3.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        levels: Option<u8>,
    },
    PageBreak,
    /// Ends the current column; the next block starts at the top of the
    /// next column (a page break when there is one column).
    ColumnBreak,
}

/// What a contents list lists; figures are charts and pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum ContentsList {
    #[default]
    Headings,
    Tables,
    Figures,
}

impl BlockContent {
    /// Headings are 1 to 6, as in HTML and the levels a PDF can say.
    pub const MAX_HEADING_LEVEL: u8 = 6;
    /// The headings that a contents list which doesn't say has.
    pub const USUAL_CONTENTS_LEVELS: u8 = 3;
}

/// A list item; nested items form sub-lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ListItem {
    pub inlines: Vec<Inline>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<ListItem>,
    /// Who put the item's end in or took it out, as for a paragraph
    /// ([`BlockTrack`]).
    #[serde(default, skip_serializing_if = "Track::is_none")]
    pub track: Track,
}

/// Character formatting (blueprint §5.2 Layer A/B). A closed set: no raw
/// CSS, no HTML attributes.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Marks {
    /// The style for words of the report's own that they follow (Phase 12;
    /// the theme's `styles`). One that isn't there says nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<StyleId>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub italic: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub underline: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub strike: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highlight: Option<Color>,
    /// Font family name, checked against the local/bundled allowlist at
    /// render time (Phase 3); here only its characters are checked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// Size in half-points (22 = 11 pt), 2..=1638.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_half_pt: Option<u16>,
    /// Raised or lowered and small (Phase WP).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script: Option<Script>,
    /// Shows small letters as small capitals (Phase WP); the text stays as
    /// it was typed.
    #[serde(default, skip_serializing_if = "is_false")]
    pub small_caps: bool,
    /// More room between the letters (or less, below 0), in tenths of a
    /// point, -50 to 200 (Phase WP). No effect on Arabic, whose letters
    /// join.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub letter_spacing_tenths_pt: Option<i16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<Link>,
    /// Lists these words in the report's index (Phase 11); they look the
    /// same as without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<IndexTerm>,
    /// The comments on these words (Phase TC); they print the same as
    /// without. One that the report has no [`Comment`] for says nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<CommentId>,
    /// Who put these words in or took them out, when changes were tracked
    /// (Phase TC).
    #[serde(default, skip_serializing_if = "Track::is_none")]
    pub track: Track,
    /// Who changed how these words look, and how they looked before (Phase
    /// TC).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formatted: Option<Box<FormatChange>>,
}

/// What the index lists a marked place under: "Liquidity", or under that,
/// "coverage ratio" (Phase 11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct IndexTerm {
    /// 1 to 100 characters.
    pub term: String,
    /// The term under `term`, 1 to 100 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub: Option<String>,
}

impl IndexTerm {
    pub const MAX_CHARS: usize = 100;
}

/// Text above or below the line, as in 10² and H₂O.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Script {
    Super,
    Sub,
}

impl Marks {
    pub const MIN_LETTER_SPACING_TENTHS_PT: i16 = -50;
    pub const MAX_LETTER_SPACING_TENTHS_PT: i16 = 200;
    /// Most comments on the same words.
    pub const MAX_COMMENTS: usize = 50;

    /// No formatting.
    #[must_use]
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }
}

/// Inline content inside a paragraph, heading, list item or caption.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Inline {
    Text {
        text: String,
        #[serde(default, skip_serializing_if = "Marks::is_plain")]
        marks: Marks,
    },
    /// A live value from a table, e.g. `Capital[TierTotal]` or `Summary!C2`
    /// (resolved in Phase 2; a reference that does not resolve is flagged).
    DataPill {
        reference: String,
        #[serde(default, skip_serializing_if = "Track::is_none")]
        track: Track,
    },
    /// A small chart in the line of text (Phase 11).
    Sparkline(Sparkline),
    /// Inline LaTeX math.
    Math {
        latex: String,
        #[serde(default, skip_serializing_if = "Track::is_none")]
        track: Track,
    },
    /// A citation of one of the report's [`Source`]s (Phase 11).
    Citation(Citation),
    /// Cross-reference to another block ("see Table 3").
    CrossRef {
        target: BlockId,
        #[serde(default, skip_serializing_if = "Track::is_none")]
        track: Track,
    },
    /// Footnote; may not contain another footnote.
    Footnote {
        inlines: Vec<Inline>,
        /// An endnote (Phase WP): printed where [`Document::endnotes_at`]
        /// says, not at the foot of the page.
        #[serde(default, skip_serializing_if = "is_false")]
        endnote: bool,
        #[serde(default, skip_serializing_if = "Track::is_none")]
        track: Track,
    },
    LineBreak {
        #[serde(default, skip_serializing_if = "Track::is_none")]
        track: Track,
    },
}

impl Inline {
    /// Plain text with no marks.
    #[must_use]
    pub fn text(s: impl Into<String>) -> Self {
        Self::Text {
            text: s.into(),
            marks: Marks::default(),
        }
    }

    #[must_use]
    pub fn line_break() -> Self {
        Self::LineBreak { track: Track::NONE }
    }
}

/// Where a work is cited, and which part of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Citation {
    pub source: SourceId,
    /// The pages cited, as written: `12`, `12-14`; shown "p. 12", "pp. 12-14".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pages: Option<String>,
    #[serde(default, skip_serializing_if = "Track::is_none")]
    pub track: Track,
}

/// A small chart, as high as a capital letter, of the numbers in one row or
/// column in Calc.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Sparkline {
    /// The numbers, in order: a table's column (`Loans[Balance]`), or part
    /// of one row or column (`Summary!B2:M2`). At least two numbers; empty
    /// cells and text are skipped.
    pub reference: String,
    #[serde(default, skip_serializing_if = "SparklineStyle::is_line")]
    pub style: SparklineStyle,
    /// `None` is DocuGrid's blue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    #[serde(default, skip_serializing_if = "Track::is_none")]
    pub track: Track,
}

/// How a [`Sparkline`] is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum SparklineStyle {
    #[default]
    Line,
    Bars,
}

impl SparklineStyle {
    #[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if signature
    fn is_line(&self) -> bool {
        *self == Self::Line
    }
}

/// A review comment, on the words whose `marks.comments` name it or, when
/// none do, on the whole of `block`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Comment {
    pub id: CommentId,
    /// The block it was put on. Its words can move to another block (a
    /// paragraph cut in two): [`Document::comment_block`] says where it is.
    pub block: BlockId,
    pub author: String,
    pub text: String,
    /// RFC 3339 timestamp, as written by the app.
    pub created: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub resolved: bool,
    /// The answers to it, oldest first (Phase TC).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replies: Vec<CommentReply>,
}

impl Comment {
    pub const MAX_REPLIES: usize = 200;
}

/// An answer to a [`Comment`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CommentReply {
    pub author: String,
    pub text: String,
    /// RFC 3339 timestamp, as written by the app.
    pub created: String,
}

impl Document {
    /// A new document with one empty Report Body section (`report-body`).
    ///
    /// # Errors
    /// [`AstError::Random`] if IDs cannot be generated.
    pub fn new(title: impl Into<String>) -> Result<Self, AstError> {
        Ok(Self {
            schema_version: SCHEMA_VERSION,
            title: title.into(),
            sections: vec![Section {
                id: SectionId::generate()?,
                master_page: "report-body".to_string(),
                title: None,
                columns: None,
                canvas: None,
                blocks: Vec::new(),
            }],
            comments: Vec::new(),
            saved_texts: Vec::new(),
            sources: Vec::new(),
            citation_style: CitationStyle::AuthorDate,
            endnotes_at: EndnotePlace::Report,
            track_changes: false,
            details: DocumentDetails::default(),
            settings: Vec::new(),
            look: crate::DocumentLook::default(),
            sample_data: Vec::new(),
        })
    }

    /// Parses and fully validates `document.json`.
    ///
    /// # Errors
    /// [`AstError::Schema`] for malformed JSON or schema mismatches, other
    /// variants for validation failures.
    pub fn from_json(bytes: &[u8]) -> Result<Self, AstError> {
        let doc: Self =
            serde_json::from_slice(bytes).map_err(|e| AstError::Schema(e.to_string()))?;
        doc.validate()?;
        Ok(doc)
    }

    /// Serialises to compact, deterministic JSON.
    ///
    /// # Errors
    /// Only if serialisation fails, which valid documents never do.
    pub fn to_json(&self) -> Result<Vec<u8>, AstError> {
        serde_json::to_vec(self).map_err(|e| AstError::Schema(e.to_string()))
    }

    /// Finds a block by ID: `(section index, block index)`.
    #[must_use]
    pub fn locate(&self, id: &BlockId) -> Option<(usize, usize)> {
        self.sections
            .iter()
            .enumerate()
            .find_map(|(si, s)| s.blocks.iter().position(|b| &b.id == id).map(|bi| (si, bi)))
    }

    /// Finds a section by ID.
    #[must_use]
    pub fn section_index(&self, id: &SectionId) -> Option<usize> {
        self.sections.iter().position(|s| &s.id == id)
    }

    /// Looks up a block.
    #[must_use]
    pub fn block(&self, id: &BlockId) -> Option<&Block> {
        self.locate(id).map(|(s, b)| &self.sections[s].blocks[b])
    }

    /// The saved text called `name`.
    #[must_use]
    pub fn saved_text(&self, name: &str) -> Option<&SavedText> {
        self.saved_texts.iter().find(|t| t.is_called(name))
    }

    /// Total number of blocks.
    #[must_use]
    pub fn block_count(&self) -> usize {
        self.sections.iter().map(|s| s.blocks.len()).sum()
    }

    /// Headings out of order, in plain words. A tagged PDF (PDF/UA) must
    /// start its headings at level 1 and may not skip a level on the way
    /// down (Heading 1 then Heading 3), so the export refuses such a
    /// report; this says which heading to change, and to what, before the
    /// export is tried.
    #[must_use]
    pub fn heading_order_problems(&self) -> Vec<String> {
        fn words(inlines: &[Inline]) -> String {
            let mut out = String::new();
            for i in inlines.iter().filter(|i| !i.is_deleted()) {
                match i {
                    Inline::Text { text, .. } => out.push_str(text),
                    Inline::Footnote { .. } => {}
                    Inline::LineBreak { .. } => out.push(' '),
                    _ => out.push('…'),
                }
            }
            let out = out.trim();
            if out.is_empty() {
                "(empty)".to_owned()
            } else if out.chars().count() > 40 {
                format!("{}…", out.chars().take(40).collect::<String>())
            } else {
                out.to_owned()
            }
        }
        let mut out = Vec::new();
        let mut last: Option<u8> = None;
        for s in &self.sections {
            for b in &s.blocks {
                let BlockContent::Heading { level, inlines, .. } = &b.content else {
                    continue;
                };
                let level = *level;
                match last {
                    None if level > 1 => out.push(format!(
                        "The first heading, \"{}\", is Heading {level}. Make it Heading 1: a PDF's headings must start at Heading 1.",
                        words(inlines)
                    )),
                    Some(prev) if level > prev + 1 => out.push(format!(
                        "The heading \"{}\" is Heading {level} straight after a Heading {prev}. Make it Heading {}: a PDF may not skip a heading level.",
                        words(inlines),
                        prev + 1
                    )),
                    _ => {}
                }
                last = Some(level);
            }
        }
        out
    }

    /// Cross-references and `#block` links that point at no block
    /// (shown in soft crimson by the editor; export is blocked until fixed).
    #[must_use]
    pub fn broken_references(&self) -> Vec<BlockId> {
        let mut out = Vec::new();
        let mut check = |target: &str| {
            if let Ok(id) = BlockId::new(target)
                && self.locate(&id).is_none()
                && !out.contains(&id)
            {
                out.push(id);
            }
        };
        fn walk(inlines: &[Inline], f: &mut dyn FnMut(&str)) {
            for i in inlines.iter().filter(|i| !i.is_deleted()) {
                match i {
                    Inline::CrossRef { target, .. } => f(target.as_str()),
                    Inline::Text { marks, .. } => {
                        if let Some(link) = &marks.link
                            && let Some(id) = link.as_str().strip_prefix('#')
                        {
                            f(id);
                        }
                    }
                    Inline::Footnote { inlines, .. } => walk(inlines, f),
                    _ => {}
                }
            }
        }
        fn walk_items(items: &[ListItem], f: &mut dyn FnMut(&str)) {
            for it in items {
                walk(&it.inlines, f);
                walk_items(&it.children, f);
            }
        }
        for s in &self.sections {
            for b in &s.blocks {
                match &b.content {
                    BlockContent::Paragraph { inlines, .. }
                    | BlockContent::Heading { inlines, .. } => {
                        walk(inlines, &mut check);
                    }
                    BlockContent::List { items, .. } => walk_items(items, &mut check),
                    BlockContent::Table { caption, .. }
                    | BlockContent::Chart { caption, .. }
                    | BlockContent::Image { caption, .. } => walk(caption, &mut check),
                    BlockContent::Equation { .. }
                    | BlockContent::PageBreak
                    | BlockContent::ColumnBreak
                    | BlockContent::Bibliography { .. }
                    | BlockContent::Index
                    | BlockContent::Contents { .. } => {}
                }
            }
        }
        out
    }
}
