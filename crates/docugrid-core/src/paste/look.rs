//! The look of pasted text: Word, Excel and web pages put it in style
//! attributes and in a `<style>` sheet with one rule per class. Both are
//! read as plain text; only the few properties below are taken, and their
//! values are checked.

use std::collections::BTreeMap;

use docugrid_ast::Script;
use docugrid_calc::{CellBorders, CellEdge, LineStyle};

use super::html::Element;

/// Most of a `<style>` text that is read, in bytes, and most rules.
const MAX_SHEET: usize = 2_000_000;
const MAX_RULES: usize = 5000;
const MAX_CLASSES: usize = 8;

/// The colour names Word, Excel and Outlook write.
const COLORS: [(&str, &str); 27] = [
    ("black", "#000000"),
    ("white", "#ffffff"),
    ("red", "#ff0000"),
    ("lime", "#00ff00"),
    ("blue", "#0000ff"),
    ("yellow", "#ffff00"),
    ("aqua", "#00ffff"),
    ("cyan", "#00ffff"),
    ("fuchsia", "#ff00ff"),
    ("magenta", "#ff00ff"),
    ("maroon", "#800000"),
    ("green", "#008000"),
    ("navy", "#000080"),
    ("olive", "#808000"),
    ("purple", "#800080"),
    ("teal", "#008080"),
    ("gray", "#808080"),
    ("grey", "#808080"),
    ("silver", "#c0c0c0"),
    ("orange", "#ffa500"),
    ("darkblue", "#00008b"),
    ("darkcyan", "#008b8b"),
    ("darkgreen", "#006400"),
    ("darkmagenta", "#8b008b"),
    ("darkred", "#8b0000"),
    ("darkyellow", "#808000"),
    ("darkgray", "#a9a9a9"),
];

/// What a page may say of how text stands, before right to left is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TextAlign {
    Start,
    Center,
    End,
    Justify,
    Left,
    Right,
}

impl TextAlign {
    pub fn read(v: &str) -> Option<Self> {
        Some(match v {
            "start" => Self::Start,
            "center" => Self::Center,
            "end" => Self::End,
            "justify" => Self::Justify,
            "left" => Self::Left,
            "right" => Self::Right,
            _ => return None,
        })
    }
}

/// How the text of an element looks: what it inherits, with its own on top.
#[derive(Debug, Clone, Default, PartialEq)]
#[allow(clippy::struct_excessive_bools)] // each is a look of its own
pub(super) struct Look {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub small_caps: bool,
    pub hidden: bool,
    pub script: Option<Script>,
    /// `#rrggbb`, as `highlight`.
    pub color: Option<String>,
    pub highlight: Option<String>,
    pub font: Option<String>,
    pub half_pt: Option<u16>,
    pub spacing_tenths_pt: Option<i16>,
    pub align: Option<TextAlign>,
    /// Of a cell: `top`, `middle` or `bottom`, and its lines.
    pub valign: Option<&'static str>,
    pub edges: CellBorders,
}

/// A colour as `#rrggbb`; `None` when there is none to see (automatic,
/// see-through) or it is written some other way.
pub(super) fn css_color(value: &str) -> Option<String> {
    let v = value.trim().to_ascii_lowercase();
    if let Some((_, hex)) = COLORS.iter().find(|(name, _)| *name == v) {
        return Some((*hex).to_owned());
    }
    if v == "lightgrey" || v == "lightgray" {
        return Some("#d3d3d3".into());
    }
    if let Some(hex) = v.strip_prefix('#') {
        let good = hex.bytes().all(|b| b.is_ascii_hexdigit());
        return match hex.len() {
            6 if good => Some(v),
            3 if good => Some(
                hex.chars()
                    .fold("#".into(), |s: String, c| format!("{s}{c}{c}")),
            ),
            _ => None,
        };
    }
    let inner = v.strip_prefix("rgba").or_else(|| v.strip_prefix("rgb"))?;
    let inner = inner.strip_prefix('(')?.strip_suffix(')')?;
    let mut parts = inner.split([',', ' ', '/']).filter(|p| !p.is_empty());
    let mut one = || -> Option<u8> {
        let part = parts.next()?;
        let short = part.len() <= 3 && part.bytes().all(|b| b.is_ascii_digit());
        let n = short.then(|| part.parse::<u16>().ok())??;
        u8::try_from(n.min(255)).ok()
    };
    let (r, g, b) = (one()?, one()?, one()?);
    if let Some(alpha) = parts.next()
        && alpha.trim_end_matches('%').parse::<f64>().ok()? == 0.0
    {
        return None;
    }
    parts
        .next()
        .is_none()
        .then(|| format!("#{r:02x}{g:02x}{b:02x}"))
}

/// A length in points: `11pt` or `15px`.
fn points(value: &str) -> Option<f64> {
    let (n, of) = value
        .strip_suffix("pt")
        .map(|n| (n, 1.0))
        .or_else(|| value.strip_suffix("px").map(|n| (n, 0.75)))?;
    let plain = n.trim_start_matches('-');
    let good = !plain.is_empty() && plain.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    good.then(|| n.parse::<f64>().ok())?.map(|n| n * of)
}

/// A font size in half points; `None` for one out of range or relative to
/// something else.
fn half_points(value: &str) -> Option<u16> {
    let n = (points(value)? * 2.0).round();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // in range
    (2.0..=1638.0).contains(&n).then_some(n as u16)
}

/// Room between letters in tenths of a point, within the report's limits.
fn letter_spacing(value: &str) -> Option<i16> {
    let n = (points(value)? * 10.0).round();
    #[allow(clippy::cast_possible_truncation)] // in range
    (n != 0.0 && (MIN_SPACING..=MAX_SPACING).contains(&n)).then_some(n as i16)
}
const MIN_SPACING: f64 = -50.0;
const MAX_SPACING: f64 = 200.0;

pub(super) fn is_font(name: &str) -> bool {
    let good = |b: u8| b.is_ascii_alphanumeric() || b == b' ';
    (1..=64).contains(&name.len()) && name.bytes().all(good)
}

/// The words of a value; what is in brackets stays together.
fn words(value: &str) -> Vec<&str> {
    let mut depth = 0usize;
    value
        .split(|c: char| {
            match c {
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                _ => {}
            }
            depth == 0 && c.is_whitespace()
        })
        .filter(|w| !w.is_empty())
        .collect()
}

/// One border of a cell (`.5pt solid windowtext`, in any order); `None` for
/// no line.
fn edge(value: &str) -> Option<CellEdge> {
    let words = words(value);
    let style = words.iter().find_map(|w| {
        Some(match *w {
            "solid" => {
                let pt = words.iter().find_map(|w| points(w)).unwrap_or(1.0);
                match pt {
                    0.0 => return Some(None),
                    pt if pt <= 1.0 => Some(LineStyle::Thin),
                    pt if pt <= 1.5 => Some(LineStyle::Medium),
                    _ => Some(LineStyle::Thick),
                }
            }
            "dashed" => Some(LineStyle::Dashed),
            "dotted" => Some(LineStyle::Dotted),
            "double" => Some(LineStyle::Double),
            _ => return None,
        })
    })??;
    let color = words.iter().find_map(|w| css_color(w));
    Some(CellEdge {
        style,
        color: color.filter(|c| c != "#000000"),
    })
}

impl Look {
    /// Puts what `text` (`a: b; c: d`) sets on top, in order. A value that
    /// isn't taken takes an inherited one back.
    pub fn apply(&mut self, text: &str) {
        for declaration in text.split(';') {
            let Some((name, value)) = declaration.split_once(':') else {
                continue;
            };
            let name = name.trim().to_ascii_lowercase();
            let value = value.trim();
            let mut v = value.to_ascii_lowercase();
            if let Some(at) = v.find("!important") {
                v.replace_range(at..at + "!important".len(), "");
                v = v.trim().to_owned();
            }
            if v != "inherit" {
                self.set(&name, value, &v);
            }
        }
    }

    /// `v` is `value` in lower case.
    fn set(&mut self, name: &str, value: &str, v: &str) {
        let has = |word: &str| {
            v.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
                .any(|w| w == word)
        };
        match name {
            "font-weight" => {
                let heavy = v.parse::<f64>().is_ok_and(|n| n >= 600.0);
                self.bold = v == "bold" || v == "bolder" || heavy;
            }
            "font-style" => self.italic = v == "italic" || v == "oblique",
            "text-decoration" | "text-decoration-line" => {
                // Lines add up down the tree in CSS; "none" is a plain start.
                if has("underline") {
                    self.underline = true;
                } else if v == "none" {
                    self.underline = false;
                }
                self.strike |= has("line-through");
            }
            "color" => self.color = css_color(v),
            "background" | "background-color" | "mso-highlight" => {
                let color = if name == "background" {
                    words(v).first().and_then(|w| css_color(w))
                } else {
                    css_color(v)
                };
                if color.is_some() || name == "mso-highlight" {
                    self.highlight = color;
                }
            }
            "font-family" => {
                let font = value.split(',').next().unwrap_or("");
                let font: String = font.chars().filter(|c| !matches!(c, '"' | '\'')).collect();
                self.font = Some(font.trim().to_owned()).filter(|f| is_font(f));
            }
            "font-size" => self.half_pt = half_points(v),
            "vertical-align" => match v {
                "super" => self.script = Some(Script::Super),
                "sub" => self.script = Some(Script::Sub),
                "baseline" => self.script = None,
                "top" => self.valign = Some("top"),
                "middle" => self.valign = Some("middle"),
                "bottom" => self.valign = Some("bottom"),
                _ => {}
            },
            "font-variant" | "font-variant-caps" => self.small_caps = has("small-caps"),
            "letter-spacing" => self.spacing_tenths_pt = letter_spacing(v),
            "text-align" => self.align = TextAlign::read(v),
            "border" => {
                let edge = edge(v);
                self.edges = CellBorders {
                    top: edge.clone(),
                    bottom: edge.clone(),
                    left: edge.clone(),
                    right: edge,
                };
            }
            "border-top" => self.edges.top = edge(v),
            "border-bottom" => self.edges.bottom = edge(v),
            "border-left" => self.edges.left = edge(v),
            "border-right" => self.edges.right = edge(v),
            "display" => self.hidden |= v == "none",
            "mso-hide" => self.hidden |= v == "all",
            _ => {}
        }
    }

    /// Puts the look an element's own rules and style attribute give it on
    /// top: its tag's rule, its classes', then the attribute.
    pub fn apply_element(&mut self, e: &Element, sheet: &Sheet) {
        let mut rule = |key: &str| {
            if let Some(rule) = sheet.0.get(key) {
                self.apply(rule);
            }
        };
        rule(&e.tag);
        for class in e.classes().take(MAX_CLASSES) {
            rule(&format!(".{class}"));
        }
        for class in e.classes().take(MAX_CLASSES) {
            rule(&format!("{}.{class}", e.tag));
        }
        if let Some(own) = e.attr("style") {
            self.apply(own);
        }
    }
}

/// The rules of `<style>` text for a tag, a class or a tag with a class
/// (`td`, `.xl65`, `p.MsoNormal`); every other selector and every @-rule is
/// left out.
#[derive(Debug, Default)]
pub(super) struct Sheet(BTreeMap<String, String>);

impl Sheet {
    pub fn read(text: &str) -> Self {
        let mut end = text.len().min(MAX_SHEET);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        let text = text[..end].replace("<!--", " ").replace("-->", " ");
        let text = without_comments(&text);
        let mut rules: BTreeMap<String, String> = BTreeMap::new();
        let mut rest = text.as_str();
        while let Some(at) = rest.find(['{', ';', '@', '}']) {
            if rest[at..].starts_with('@') {
                rest = after_at_rule(&rest[at..]);
                continue;
            }
            if !rest[at..].starts_with('{') {
                rest = &rest[at + 1..];
                continue;
            }
            let selectors = &rest[..at];
            let body = &rest[at + 1..];
            let Some(close) = body.find('}') else { break };
            for selector in selectors.split(',').map(str::trim) {
                let (tag, class) = selector.split_once('.').unwrap_or((selector, ""));
                let good_tag = tag.is_empty() || tag.starts_with(|c: char| c.is_ascii_alphabetic());
                let word = |s: &str, more: &[u8]| {
                    s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || more.contains(&b))
                };
                let whole = !selector.is_empty() && (class.is_empty() != selector.contains('.'));
                if !whole || !good_tag || !word(tag, b"") || !word(class, b"_-") {
                    continue;
                }
                let mut key = tag.to_ascii_lowercase();
                if !class.is_empty() {
                    key = format!("{key}.{class}");
                }
                if rules.len() < MAX_RULES || rules.contains_key(&key) {
                    let rule = rules.entry(key).or_default();
                    rule.push(';');
                    rule.push_str(&body[..close]);
                }
            }
            rest = &body[close + 1..];
        }
        Self(rules)
    }
}

fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("/*") {
        out.push_str(&rest[..at]);
        out.push(' ');
        rest = rest[at + 2..]
            .find("*/")
            .map_or("", |end| &rest[at + end + 4..]);
    }
    out.push_str(rest);
    out
}

/// What comes after the @-rule at the start of `s`: `@import …;`, or all of
/// `@media … { … }`.
fn after_at_rule(s: &str) -> &str {
    let mut depth = 0usize;
    for (i, c) in s.char_indices() {
        match c {
            ';' if depth == 0 => return &s[i + 1..],
            '{' => depth += 1,
            '}' if depth <= 1 => return &s[i + 1..],
            '}' => depth -= 1,
            _ => {}
        }
    }
    ""
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(style: &str) -> Look {
        let mut look = Look::default();
        look.apply(style);
        look
    }

    #[test]
    fn colours_come_out_as_rrggbb_or_not_at_all() {
        for (css, hex) in [
            ("red", "#ff0000"),
            ("#2F5496", "#2f5496"),
            ("#abc", "#aabbcc"),
            ("rgb(1, 2, 255)", "#0102ff"),
            ("rgba(1,2,3,.5)", "#010203"),
            ("rgb(1 2 3 / 50%)", "#010203"),
        ] {
            assert_eq!(css_color(css).as_deref(), Some(hex), "{css}");
        }
        for css in [
            "rgba(0, 0, 0, 0)",
            "windowtext",
            "transparent",
            "url(https://evil.example/)",
            "red;x",
            "",
            "rgb(1,2)",
            "rgb(-1,2,3)",
            "#12",
            "#éa",
        ] {
            assert_eq!(css_color(css), None, "{css}");
        }
    }

    #[test]
    fn sizes_come_out_in_half_points() {
        assert_eq!(half_points("11.0pt"), Some(22));
        assert_eq!(half_points("16px"), Some(24));
        for v in ["1.2em", "0pt", "9999pt", "large", "12", "pt", "1.2.3pt"] {
            assert_eq!(half_points(v), None, "{v}");
        }
    }

    #[test]
    fn a_style_sheet_gives_the_rules_of_tags_and_classes_only() {
        let sheet = Sheet::read(
            "<!-- /* Fonts */ @font-face {font-family:Calibri;}
            @page WordSection1 {size:8.5in 11in;} @media print { p {color:red} }
            p.MsoNormal, li.MsoNormal {font-size:11.0pt; font-family:\"Calibri\",sans-serif;}
            .xl65 {font-weight:700; background:#FFF2CC;} td {color:black}
            a:hover {color:red} div > p {color:red} #x {color:red} -->",
        );
        let keys: Vec<&str> = sheet.0.keys().map(String::as_str).collect();
        assert_eq!(keys, [".xl65", "li.MsoNormal", "p.MsoNormal", "td"]);
        let normal = look(&sheet.0["p.MsoNormal"]);
        assert_eq!(
            (normal.half_pt, normal.font.as_deref()),
            (Some(22), Some("Calibri"))
        );
        let cell = look(&sheet.0[".xl65"]);
        assert_eq!(
            (cell.bold, cell.highlight.as_deref()),
            (true, Some("#fff2cc"))
        );
    }

    #[test]
    fn styles_set_a_look_and_take_an_inherited_one_back() {
        let mut l = Look {
            bold: true,
            color: Some("#ff0000".into()),
            ..Look::default()
        };
        l.apply("font-weight: normal; color: windowtext; text-decoration: underline line-through; text-align: CENTER");
        assert_eq!(
            (l.bold, l.color.clone(), l.underline, l.strike),
            (false, None, true, true)
        );
        assert_eq!(l.align, Some(TextAlign::Center));
        assert!(look("display:none").hidden && look("mso-hide:all").hidden);
        assert_eq!(look("font-family: \"x\\\"; } body { y\"").font, None);
        assert_eq!(
            look("color: red !important").color.as_deref(),
            Some("#ff0000")
        );
        let edges = look("border:.5pt solid windowtext; border-bottom: 2.0pt double rgb(1, 2, 3); border-left:none").edges;
        assert_eq!(
            edges.top.map(|e| (e.style, e.color)),
            Some((LineStyle::Thin, None))
        );
        assert_eq!(
            edges.bottom.map(|e| (e.style, e.color)),
            Some((LineStyle::Double, Some("#010203".into())))
        );
        assert_eq!(edges.left, None);
    }
}
