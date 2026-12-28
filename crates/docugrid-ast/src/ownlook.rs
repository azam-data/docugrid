//! What a document changes of its file's look (Phase MD). The documents of a
//! file share one theme, the house style; each keeps only what it does
//! differently, so that a later change to the theme still reaches all the
//! rest of it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::AstError;
use crate::format::ParagraphFormat;
use crate::model::{Align, Color, Marks};
use crate::style::{FormatPart, MAX_STYLES, OwnStyle, StyleId, StyleKind};
use crate::validate::is_font_name;

/// A document's own changes to the look it shares with the others.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct DocumentLook {
    /// The report's look: its font, sizes and colours.
    #[serde(default, rename = "type", skip_serializing_if = "TypeChange::is_empty")]
    pub text: TypeChange,
    /// Changes to the theme's own styles, by their ids. One to a style that
    /// the theme no longer has says nothing.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub styles: BTreeMap<StyleId, StyleChange>,
}

impl DocumentLook {
    /// Whether the document looks as the file says.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.text.is_empty() && self.styles.is_empty()
    }

    /// Checks every value.
    ///
    /// # Errors
    /// [`AstError`] for the first bad one.
    pub fn validate(&self) -> Result<(), AstError> {
        self.text.validate()?;
        if self.styles.len() > MAX_STYLES {
            return Err(AstError::Limit(
                "a document changes at most 100 of the file's styles",
            ));
        }
        for (id, change) in &self.styles {
            change.validate(&format!("look.styles.{id}"))?;
        }
        Ok(())
    }
}

/// What a document changes of the theme's `typography`; `None` follows the
/// file.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TypeChange {
    /// A bundled family or one of the PC's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hyphenate: Option<bool>,
    /// 6 to 24.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body_size_pt: Option<f64>,
    /// Heading 1 to 6, each 6 to 48 or `null`. Where the file's Headings 4
    /// to 6 follow Heading 3, they follow the document's.
    #[serde(skip_serializing_if = "no_sizes")]
    pub heading_size_pt: [Option<f64>; 6],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_color: Option<Color>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heading_color: Option<Color>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link_color: Option<Color>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub callout_fill: Option<Color>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number_headings: Option<bool>,
}

// JSON has no NaN and `validate` refuses one, so a size equals itself.
impl Eq for TypeChange {}

fn no_sizes(sizes: &[Option<f64>; 6]) -> bool {
    sizes.iter().all(Option::is_none)
}

impl TypeChange {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn validate(&self) -> Result<(), AstError> {
        let bad = |at: &str, reason| {
            Err(AstError::Invalid {
                at: format!("look.type.{at}"),
                reason,
            })
        };
        if self.font.as_deref().is_some_and(|f| !is_font_name(f)) {
            return bad("font", "font name has disallowed characters");
        }
        if self
            .body_size_pt
            .is_some_and(|s| !(6.0..=24.0).contains(&s))
        {
            return bad("body_size_pt", "must be 6 to 24");
        }
        let mut sizes = self.heading_size_pt.iter().flatten();
        if sizes.any(|s| !(6.0..=48.0).contains(s)) {
            return bad("heading_size_pt", "must be 6 to 48");
        }
        Ok(())
    }
}

/// What a document changes of one of the theme's own styles. The name and
/// the kind are the file's.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct StyleChange {
    /// How its words look: only what differs from the file's style.
    #[serde(default, skip_serializing_if = "Marks::is_plain")]
    pub text: Marks,
    /// The parts of `text` that are as given here though the file's style
    /// sets them: `["bold"]` without `bold` is not bold.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_from_file: Vec<TextPart>,
    /// Paragraph styles only, as `format`.
    #[serde(default, skip_serializing_if = "Align::is_start")]
    pub align: Align,
    /// Only the parts that differ. Its `not_from_style` names those that are
    /// as given here though the file's style sets them, `align` too.
    #[serde(default, skip_serializing_if = "ParagraphFormat::is_auto")]
    pub format: ParagraphFormat,
}

/// A part of a style's look for words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum TextPart {
    Bold,
    Italic,
    Underline,
    Strike,
    SmallCaps,
    Color,
    Highlight,
    Font,
    Size,
    Script,
    LetterSpacing,
}

/// A look made of parts that each come from one place as a whole: from here,
/// or from what this one goes over.
pub(crate) trait InParts: Clone + Default + PartialEq {
    type Part: Copy + PartialEq + 'static;
    const PARTS: &'static [Self::Part];

    /// Makes `part` as `from` has it.
    fn copy_part(&mut self, part: Self::Part, from: &Self);

    /// Whether `part` is something else than automatic.
    fn sets(&self, part: Self::Part) -> bool {
        Self::default().differs(part, self)
    }

    /// Whether `other` has another `part`.
    fn differs(&self, part: Self::Part, other: &Self) -> bool {
        let mut with = self.clone();
        with.copy_part(part, other);
        with != *self
    }

    /// This look with each part that it doesn't set taken from `base`.
    /// `apart` names parts to keep as they are here all the same.
    fn over_base(&self, base: &Self, apart: &[Self::Part]) -> Self {
        let mut out = self.clone();
        for &part in Self::PARTS {
            if !self.sets(part) && !apart.contains(&part) {
                out.copy_part(part, base);
            }
        }
        out
    }

    /// The least that gives this look when it goes over `base`, with the
    /// parts to keep apart.
    fn since(&self, base: &Self) -> (Self, Vec<Self::Part>) {
        let (mut own, mut apart) = (Self::default(), Vec::new());
        for &part in Self::PARTS {
            if base.differs(part, self) {
                own.copy_part(part, self);
                if !self.sets(part) {
                    apart.push(part);
                }
            }
        }
        (own, apart)
    }
}

impl InParts for Marks {
    type Part = TextPart;
    const PARTS: &'static [TextPart] = &[
        TextPart::Bold,
        TextPart::Italic,
        TextPart::Underline,
        TextPart::Strike,
        TextPart::SmallCaps,
        TextPart::Color,
        TextPart::Highlight,
        TextPart::Font,
        TextPart::Size,
        TextPart::Script,
        TextPart::LetterSpacing,
    ];

    fn copy_part(&mut self, part: TextPart, from: &Self) {
        match part {
            TextPart::Bold => self.bold = from.bold,
            TextPart::Italic => self.italic = from.italic,
            TextPart::Underline => self.underline = from.underline,
            TextPart::Strike => self.strike = from.strike,
            TextPart::SmallCaps => self.small_caps = from.small_caps,
            TextPart::Color => self.color.clone_from(&from.color),
            TextPart::Highlight => self.highlight.clone_from(&from.highlight),
            TextPart::Font => self.font.clone_from(&from.font),
            TextPart::Size => self.size_half_pt = from.size_half_pt,
            TextPart::Script => self.script = from.script,
            TextPart::LetterSpacing => {
                self.letter_spacing_tenths_pt = from.letter_spacing_tenths_pt;
            }
        }
    }
}

impl StyleChange {
    /// What makes the file's style look as `wanted`. Its name and kind are
    /// not looked at.
    #[must_use]
    pub fn between(file: &OwnStyle, wanted: &OwnStyle) -> Self {
        let (text, not_from_file) = wanted.text.since(&file.text);
        let (mut format, mut apart) = wanted.format.since(&file.format);
        let mut align = Align::Start;
        if wanted.align != file.align {
            align = wanted.align;
            if align == Align::Start {
                apart.push(FormatPart::Align);
            }
        }
        format.not_from_style = apart;
        Self {
            text,
            not_from_file,
            align,
            format,
        }
    }

    /// The file's style as it looks in the document.
    #[must_use]
    pub fn over(&self, file: &OwnStyle) -> OwnStyle {
        let mut out = file.clone();
        out.text = self.text.over_base(&file.text, &self.not_from_file);
        if file.kind == StyleKind::Paragraph {
            let apart = &self.format.not_from_style;
            out.format = self.format.over_base(&file.format, apart);
            out.format.not_from_style = Vec::new();
            if self.align != Align::Start || apart.contains(&FormatPart::Align) {
                out.align = self.align;
            }
        }
        out
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn validate(&self, at: &str) -> Result<(), AstError> {
        let too_many = "names each part once at most";
        if self.not_from_file.len() > Marks::PARTS.len()
            || self.format.not_from_style.len() > ParagraphFormat::PARTS.len() + 1
        {
            return Err(AstError::Invalid {
                at: at.to_owned(),
                reason: too_many,
            });
        }
        // The rest is held to what a style can have.
        let mut format = self.format.clone();
        format.not_from_style = Vec::new();
        OwnStyle {
            name: "style".into(),
            kind: StyleKind::Paragraph,
            text: self.text.clone(),
            align: self.align,
            format,
        }
        .validate(at)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn style(value: Value) -> OwnStyle {
        serde_json::from_value(value).unwrap()
    }

    fn house() -> OwnStyle {
        style(
            json!({"name": "Key", "text": {"bold": true, "color": "#112233"}, "align": "center",
            "format": {"space_before_pt": 12, "indent_start_tenths_mm": 50, "keep_together": true}}),
        )
    }

    #[test]
    fn a_change_keeps_only_what_differs() {
        let wanted = style(
            json!({"name": "Key", "text": {"color": "#445566"}, "align": "start",
            "format": {"space_before_pt": 12, "space_after_pt": 6, "keep_together": true}}),
        );
        let change = StyleChange::between(&house(), &wanted);
        assert_eq!(
            serde_json::to_value(&change).unwrap(),
            json!({"text": {"color": "#445566"}, "not_from_file": ["bold"],
                "format": {"space_after_pt": 6, "not_from_style": ["indents", "align"]}})
        );
        change.validate("x").unwrap();
        assert_eq!(change.over(&house()), wanted);
        assert!(StyleChange::between(&house(), &house()).is_empty());

        // What the document didn't change follows the file.
        let mut file = house();
        file.name = "Summary".into();
        file.format.space_before_pt = Some(20);
        file.text.italic = true;
        file.text.color = None;
        let now = change.over(&file);
        assert_eq!(now.name, "Summary");
        assert_eq!(now.format.space_before_pt, Some(20));
        assert!(now.text.italic && !now.text.bold);
        assert_eq!(now.text.color.unwrap().as_str(), "#445566");
        assert_eq!(now.align, Align::Start);
    }

    #[test]
    fn a_style_for_words_takes_no_spacing() {
        let file = style(json!({"name": "Term", "kind": "character", "text": {"italic": true}}));
        let change: StyleChange = serde_json::from_value(
            json!({"text": {"bold": true}, "align": "center", "format": {"space_before_pt": 9}}),
        )
        .unwrap();
        let now = change.over(&file);
        now.validate("x").unwrap();
        assert!(now.text.bold && now.text.italic);
    }

    #[test]
    fn bad_changes_are_refused() {
        for bad in [
            json!({"type": {"body_size_pt": 40}}),
            json!({"type": {"heading_size_pt": [null, 60, null, null, null, null]}}),
            json!({"type": {"font": "a;b"}}),
            json!({"styles": {"key": {"text": {"link": "https://example.com"}}}}),
            json!({"styles": {"key": {"text": {"size_half_pt": 1}}}}),
            json!({"styles": {"key": {"format": {"style": "other"}}}}),
            json!({"styles": {"key": {"format": {"line_percent": 5}}}}),
            json!({"styles": {"key": {"not_from_file": vec!["bold"; 12]}}}),
        ] {
            let look: DocumentLook = serde_json::from_value(bad.clone()).unwrap();
            assert!(look.validate().is_err(), "{bad}");
        }
        for unreadable in [
            json!({"type": {"text_color": "red"}}),
            json!({"type": {"leading_em": 1}}),
            json!({"styles": {"key": {"name": "Other"}}}),
        ] {
            assert!(serde_json::from_value::<DocumentLook>(unreadable).is_err());
        }
    }
}
