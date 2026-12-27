//! The report's own styles (Phase 12): a named look for paragraphs or for
//! words, kept beside the text (in the theme) and used by name. Text that
//! uses a style follows it: a change to the style changes all of it.
//!
//! A paragraph, heading or list names its style in
//! [`ParagraphFormat::style`], words in [`Marks::style`]. A name with no
//! style behind it (the style was deleted) says nothing. What draws the text
//! asks [`styled_blocks`] for it with its styles worked out, so only that
//! knows how they add up:
//!
//! * a paragraph takes from its style each [`FormatPart`] that it doesn't
//!   set itself;
//! * words take the paragraph style's font, size, colours and so on, then
//!   the words' own style's, then what is set on them;
//! * bold, italic, underlined, struck through and small capitals turn over
//!   (as in Word): what is bold on words in a bold style is not bold.
//!
//! The functions take the styles as a map, not from the file, so that the
//! documents of one file can each put changes of their own over the shared
//! styles (Phase MD).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::comments::each_text;
use crate::model::{Align, Block, BlockContent, Document, Inline, Marks};
use crate::ownlook::InParts;
use crate::track::each_text_mut;
use crate::validate::{check_format_values, check_text_look};
use crate::{AstError, ParagraphFormat};

/// A file's own styles, by their ids.
pub type Styles = BTreeMap<StyleId, OwnStyle>;

/// Most styles in a file.
pub const MAX_STYLES: usize = 100;

/// The id that text names a style by; it stays when the style is renamed.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct StyleId(String);

impl StyleId {
    /// Validates and wraps an id: 1 to 64 letters, digits, `_` or `-`.
    ///
    /// # Errors
    /// [`AstError::Invalid`] if it is not one.
    pub fn new(value: impl Into<String>) -> Result<Self, AstError> {
        let value = value.into();
        if crate::model::is_id(&value) {
            Ok(Self(value))
        } else {
            Err(invalid(
                "style",
                "a style's id is 1-64 characters of letters, digits, _ or -",
            ))
        }
    }

    /// A free id made from a style's name, which `taken` says of an id.
    #[must_use]
    pub fn from_name(name: &str, taken: impl Fn(&Self) -> bool) -> Self {
        let mut base: String = name
            .to_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join("-");
        base.truncate(50);
        if base.is_empty() {
            base.push_str("style");
        }
        let first = Self(base.clone());
        if !taken(&first) {
            return first;
        }
        (2_u32..)
            .map(|n| Self(format!("{base}-{n}")))
            .find(|id| !taken(id))
            .unwrap_or(first)
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for StyleId {
    type Error = AstError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<StyleId> for String {
    fn from(value: StyleId) -> Self {
        value.0
    }
}

impl std::fmt::Display for StyleId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// What a style is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum StyleKind {
    /// Whole paragraphs, headings and lists.
    #[default]
    Paragraph,
    /// Words within them.
    Character,
}

/// A named look.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct OwnStyle {
    /// As people see it, 1 to 80 characters. No two styles have the same;
    /// capitals don't tell them apart.
    pub name: String,
    #[serde(default)]
    pub kind: StyleKind,
    /// How its words look. Only the look: no link, index entry or comment,
    /// and no style of its own.
    #[serde(default, skip_serializing_if = "Marks::is_plain")]
    pub text: Marks,
    /// Paragraph styles only.
    #[serde(default, skip_serializing_if = "Align::is_start")]
    pub align: Align,
    /// Spacing, indents, borders and page flow, without a style of its own.
    /// Paragraph styles only.
    #[serde(default, skip_serializing_if = "ParagraphFormat::is_auto")]
    pub format: ParagraphFormat,
}

/// A part of a paragraph's look that comes from its style as a whole, or
/// else from the paragraph as a whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum FormatPart {
    Align,
    SpaceBefore,
    SpaceAfter,
    LineSpacing,
    /// All three indents.
    Indents,
    Tabs,
    /// Keeping with the next, keeping together, starting a page, and lone
    /// lines.
    PageFlow,
    Border,
    Shading,
    LineNumbers,
    Hyphenation,
    DropCap,
}

fn invalid(at: impl Into<String>, reason: &'static str) -> AstError {
    AstError::Invalid {
        at: at.into(),
        reason,
    }
}

impl OwnStyle {
    pub const MAX_NAME_CHARS: usize = 80;

    /// Checks a style by itself.
    ///
    /// # Errors
    /// [`AstError::Invalid`] naming the first bad field.
    pub fn validate(&self, at: &str) -> Result<(), AstError> {
        let name = self.name.trim();
        if name.is_empty()
            || name != self.name
            || name.chars().count() > Self::MAX_NAME_CHARS
            || name.chars().any(char::is_control)
        {
            return Err(invalid(
                format!("{at}.name"),
                "a style's name is 1 to 80 characters",
            ));
        }
        let text = &self.text;
        check_text_look(&format!("{at}.text"), text)?;
        let only_look = Marks {
            style: None,
            link: None,
            index: None,
            comments: Vec::new(),
            track: crate::Track::NONE,
            formatted: None,
            ..text.clone()
        };
        if only_look != *text {
            return Err(invalid(
                format!("{at}.text"),
                "a style's text has no link, index entry, comment or style of its own",
            ));
        }
        let format = &self.format;
        if format.style.is_some() || !format.not_from_style.is_empty() {
            return Err(invalid(
                format!("{at}.format"),
                "a style can't use another style",
            ));
        }
        if self.kind == StyleKind::Character && (!format.is_auto() || self.align != Align::Start) {
            return Err(invalid(
                format!("{at}.format"),
                "a style for words has no alignment, spacing or indents",
            ));
        }
        check_format_values(&format!("{at}.format"), format)
    }
}

/// Checks a file's own styles.
///
/// # Errors
/// [`AstError`] for a bad style, two of the same name, or too many.
pub fn validate_styles(styles: &Styles) -> Result<(), AstError> {
    if styles.len() > MAX_STYLES {
        return Err(AstError::Limit("a report has at most 100 styles"));
    }
    let mut names = BTreeSet::new();
    for (id, style) in styles {
        let at = format!("styles.{id}");
        style.validate(&at)?;
        if !names.insert(style.name.to_lowercase()) {
            return Err(invalid(at, "another style has this name"));
        }
    }
    Ok(())
}

/// The style of `kind` that `id` names.
fn style_of<'a>(styles: &'a Styles, id: Option<&StyleId>, kind: StyleKind) -> Option<&'a OwnStyle> {
    styles.get(id?).filter(|s| s.kind == kind)
}

impl ParagraphFormat {
    /// The paragraph style it names, if there is one.
    #[must_use]
    pub fn own_style<'a>(&self, styles: &'a Styles) -> Option<&'a OwnStyle> {
        style_of(styles, self.style.as_ref(), StyleKind::Paragraph)
    }

    /// This format with what it doesn't set taken from its style's `base`.
    #[must_use]
    pub fn over(&self, base: &Self) -> Self {
        self.over_base(base, &self.not_from_style)
    }
}

impl InParts for ParagraphFormat {
    type Part = FormatPart;
    /// All but [`FormatPart::Align`], which a format doesn't hold.
    const PARTS: &'static [FormatPart] = &[
        FormatPart::SpaceBefore,
        FormatPart::SpaceAfter,
        FormatPart::LineSpacing,
        FormatPart::Indents,
        FormatPart::Tabs,
        FormatPart::PageFlow,
        FormatPart::Border,
        FormatPart::Shading,
        FormatPart::LineNumbers,
        FormatPart::Hyphenation,
        FormatPart::DropCap,
    ];

    fn copy_part(&mut self, part: FormatPart, from: &Self) {
        match part {
            FormatPart::Align => {}
            FormatPart::SpaceBefore => self.space_before_pt = from.space_before_pt,
            FormatPart::SpaceAfter => self.space_after_pt = from.space_after_pt,
            FormatPart::LineSpacing => self.line_percent = from.line_percent,
            FormatPart::Indents => {
                self.indent_start_tenths_mm = from.indent_start_tenths_mm;
                self.indent_end_tenths_mm = from.indent_end_tenths_mm;
                self.first_line_tenths_mm = from.first_line_tenths_mm;
            }
            FormatPart::Tabs => self.tabs.clone_from(&from.tabs),
            FormatPart::PageFlow => {
                self.keep_with_next = from.keep_with_next;
                self.keep_together = from.keep_together;
                self.page_break_before = from.page_break_before;
                self.allow_lone_lines = from.allow_lone_lines;
            }
            FormatPart::Border => self.border.clone_from(&from.border),
            FormatPart::Shading => self.shading.clone_from(&from.shading),
            FormatPart::LineNumbers => self.no_line_numbers = from.no_line_numbers,
            FormatPart::Hyphenation => self.no_hyphenation = from.no_hyphenation,
            FormatPart::DropCap => self.drop_cap_lines = from.drop_cap_lines,
        }
    }
}

impl Marks {
    /// The style for words it names, if there is one.
    #[must_use]
    pub fn own_style<'a>(&self, styles: &'a Styles) -> Option<&'a OwnStyle> {
        style_of(styles, self.style.as_ref(), StyleKind::Character)
    }

    /// These marks on text that already looks as `base`: see the module for
    /// how they add up. A link keeps a link's colour and line.
    #[must_use]
    pub fn over(&self, base: &Self) -> Self {
        let link = self.link.is_some();
        Self {
            bold: self.bold ^ base.bold,
            italic: self.italic ^ base.italic,
            underline: self.underline ^ (base.underline && !link),
            strike: self.strike ^ base.strike,
            small_caps: self.small_caps ^ base.small_caps,
            color: self
                .color
                .clone()
                .or_else(|| base.color.clone().filter(|_| !link)),
            highlight: self.highlight.clone().or_else(|| base.highlight.clone()),
            font: self.font.clone().or_else(|| base.font.clone()),
            size_half_pt: self.size_half_pt.or(base.size_half_pt),
            script: self.script.or(base.script),
            letter_spacing_tenths_pt: self
                .letter_spacing_tenths_pt
                .or(base.letter_spacing_tenths_pt),
            ..self.clone()
        }
    }

    /// These marks as they look with their own style, on text of the
    /// paragraph style's look `base`. The look before a tracked change is
    /// worked out too.
    #[must_use]
    pub fn styled(&self, base: Option<&Self>, styles: &Styles) -> Self {
        let mut out = match self.own_style(styles) {
            Some(style) => self.over(&style.text),
            None => self.clone(),
        };
        if let Some(base) = base {
            out = out.over(base);
        }
        if let Some(change) = &mut out.formatted {
            change.was = change.was.styled(base, styles);
        }
        out
    }
}

impl Block {
    /// How its paragraph style makes its words look.
    #[must_use]
    pub fn style_text<'a>(&self, styles: &'a Styles) -> Option<&'a Marks> {
        self.format.own_style(styles).map(|s| &s.text)
    }

    /// Takes its paragraph style's format and alignment, not its text's
    /// look.
    pub fn take_style_format(&mut self, styles: &Styles) {
        let Some(style) = self.format.own_style(styles) else {
            return;
        };
        let mut format = self.format.over(&style.format);
        if let BlockContent::Paragraph { align, .. } | BlockContent::Heading { align, .. } =
            &mut self.content
            && *align == Align::Start
            && !format.not_from_style.contains(&FormatPart::Align)
        {
            *align = style.align;
        }
        if !matches!(self.content, BlockContent::Paragraph { .. }) {
            format.tabs.clear();
            format.drop_cap_lines = None;
        }
        self.format = format;
    }

    /// Calls `f` with each style that it or its words name, there or not.
    pub fn each_style<'a>(&'a self, f: &mut impl FnMut(&'a StyleId)) {
        fn each<'a>(inlines: &'a [Inline], f: &mut impl FnMut(&'a StyleId)) {
            for inline in inlines {
                match inline {
                    Inline::Text { marks, .. } => {
                        marks.style.iter().for_each(&mut *f);
                        let was = marks.formatted.as_ref();
                        was.and_then(|c| c.was.style.as_ref())
                            .into_iter()
                            .for_each(&mut *f);
                    }
                    Inline::Footnote { inlines, .. } => each(inlines, f),
                    _ => {}
                }
            }
        }
        self.format.style.iter().for_each(&mut *f);
        let was = self.track.formatted.as_ref();
        was.and_then(|c| c.was.format.style.as_ref())
            .into_iter()
            .for_each(&mut *f);
        match &self.content {
            BlockContent::Table { caption, .. }
            | BlockContent::Chart { caption, .. }
            | BlockContent::Image { caption, .. } => each(caption, f),
            _ => each_text(self, &mut |inlines| each(inlines, f)),
        }
    }

    fn uses_styles(&self) -> bool {
        let mut found = false;
        self.each_style(&mut |_| found = true);
        found
    }

    /// Works out its styles; see the module.
    fn take_styles(&mut self, styles: &Styles) {
        let base = self.style_text(styles).cloned();
        self.take_style_format(styles);
        // `each_text_mut` gives a footnote's text by itself, after the text
        // it is in: the paragraph's style is not for it.
        let mut notes_left = 0_usize;
        each_text_mut(self, &mut |inlines| {
            let base = if notes_left > 0 {
                notes_left -= 1;
                None
            } else {
                notes_left = inlines
                    .iter()
                    .filter(|i| matches!(i, Inline::Footnote { .. }))
                    .count();
                base.as_ref()
            };
            for inline in inlines.iter_mut() {
                if let Inline::Text { marks, .. } = inline {
                    *marks = marks.styled(base, styles);
                }
            }
        });
    }
}

impl Document {
    /// The styles that its text and saved texts name and its look changes,
    /// there or not.
    #[must_use]
    pub fn named_styles(&self) -> BTreeSet<&StyleId> {
        let mut out: BTreeSet<_> = self.look.styles.keys().collect();
        let saved = self.saved_texts.iter().flat_map(|t| &t.blocks);
        for block in self.sections.iter().flat_map(|s| &s.blocks).chain(saved) {
            block.each_style(&mut |id| {
                out.insert(id);
            });
        }
        out
    }
}

/// `blocks` with their styles worked out: each looks the same with only what
/// it sets itself. They still name their styles.
#[must_use]
pub fn styled_blocks<'a>(blocks: &'a [Block], styles: &Styles) -> Cow<'a, [Block]> {
    if styles.is_empty() || !blocks.iter().any(Block::uses_styles) {
        return Cow::Borrowed(blocks);
    }
    let mut blocks = blocks.to_vec();
    for block in blocks.iter_mut().filter(|b| b.uses_styles()) {
        block.take_styles(styles);
    }
    Cow::Owned(blocks)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn styles() -> Styles {
        serde_json::from_value(json!({
            "key": {"name": "Key", "align": "center",
                "text": {"bold": true, "color": "#112233"},
                "format": {"space_before_pt": 12, "indent_start_tenths_mm": 100,
                    "keep_with_next": true, "drop_cap_lines": 3}},
            "term": {"name": "Term", "kind": "character",
                "text": {"bold": true, "italic": true, "color": "#445566"}},
        }))
        .unwrap()
    }

    fn styled(block: Value) -> Value {
        let block: Block = serde_json::from_value(block).unwrap();
        let styles = styles();
        serde_json::to_value(&styled_blocks(&[block], &styles)[0]).unwrap()
    }

    fn text(text: &str, marks: Value) -> Value {
        json!({"type": "text", "text": text, "marks": marks})
    }

    #[test]
    fn words_go_over_the_styles_and_turn_over_bold() {
        let out = styled(json!({"id": "a", "format": {"style": "key"}, "content": {
        "type": "paragraph", "inlines": [
            text("a", json!({})),
            text("b", json!({"bold": true, "size_half_pt": 30})),
            text("c", json!({"style": "term"})),
            text("d", json!({"link": "https://example.com"})),
            {"type": "footnote", "inlines": [text("e", json!({})), text("f", json!({"style": "term"}))]},
            text("g", json!({})),
        ]}}));
        let looks = &out["content"]["inlines"];
        assert_eq!(looks[0]["marks"], json!({"bold": true, "color": "#112233"}));
        assert_eq!(
            looks[1]["marks"],
            json!({"color": "#112233", "size_half_pt": 30})
        );
        assert_eq!(
            looks[2]["marks"],
            json!({"style": "term", "italic": true, "color": "#445566"})
        );
        assert_eq!(
            looks[3]["marks"],
            json!({"bold": true, "link": "https://example.com"})
        );
        assert_eq!(looks[4]["inlines"][0].get("marks"), None);
        assert_eq!(looks[4]["inlines"][1]["marks"]["bold"], true);
        assert_eq!(looks[5]["marks"], looks[0]["marks"]);
        assert_eq!(out["content"]["align"], "center");
    }

    #[test]
    fn a_paragraph_keeps_the_parts_it_sets() {
        let format = |own: Value| {
            styled(
                json!({"id": "a", "format": own, "content": {"type": "paragraph", "inlines": []}}),
            )
        };
        let own = format(json!({"style": "key", "indent_end_tenths_mm": 50, "space_after_pt": 3}));
        assert_eq!(
            own["format"],
            json!({"style": "key", "space_before_pt": 12, "space_after_pt": 3,
                "indent_end_tenths_mm": 50, "keep_with_next": true, "drop_cap_lines": 3})
        );
        let none = format(json!({"style": "key",
            "not_from_style": ["align", "indents", "page_flow", "space_before", "drop_cap"]}));
        assert_eq!(none["content"]["align"], "start");
        assert_eq!(none["format"].as_object().unwrap().len(), 2, "{none}");
        // A list takes no large first letter; a style that is gone, or one
        // for words, says nothing.
        let list = styled(json!({"id": "a", "format": {"style": "key"}, "content": {
            "type": "list", "ordered": true, "items": [{"inlines": [text("x", json!({}))]}]}}));
        assert_eq!(list["format"].get("drop_cap_lines"), None);
        assert_eq!(
            list["content"]["items"][0]["inlines"][0]["marks"]["bold"],
            true
        );
        for id in ["gone", "term"] {
            assert_eq!(format(json!({"style": id}))["format"], json!({"style": id}));
        }
    }

    #[test]
    fn bad_styles_are_refused() {
        for (style, why) in [
            (json!({"name": " Key"}), "80 characters"),
            (json!({"name": "K", "text": {"link": "#a"}}), "no link"),
            (json!({"name": "K", "text": {"style": "key"}}), "no link"),
            (
                json!({"name": "K", "format": {"style": "key"}}),
                "another style",
            ),
            (
                json!({"name": "K", "kind": "character", "align": "end"}),
                "for words",
            ),
            (
                json!({"name": "K", "format": {"line_percent": 5}}),
                "70 to 400",
            ),
            (json!({"name": "K", "text": {"size_half_pt": 1}}), "size"),
            (json!({"name": "KEY"}), "this name"),
        ] {
            let mut all = styles();
            all.insert(
                StyleId::new("new").unwrap(),
                serde_json::from_value(style).unwrap(),
            );
            let err = validate_styles(&all).unwrap_err().to_string();
            assert!(err.contains(why), "{err}");
        }
        assert!(validate_styles(&styles()).is_ok());
    }

    #[test]
    fn ids_come_from_names() {
        let taken = ["key-message", "key-message-2"];
        let id = |name| StyleId::from_name(name, |id| taken.contains(&id.as_str())).to_string();
        assert_eq!(id("Key  message!"), "key-message-3");
        assert_eq!(id("বাংলা"), "style");
        assert_eq!(id(&"x".repeat(80)).len(), 50);
    }
}
