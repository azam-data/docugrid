//! The look of characters (`docugrid_ast::Marks`) and a paragraph's large
//! first letter (Phase WP).
//!
//! Small capitals are drawn as Word draws them, as capitals of
//! [`SMALL_CAP_EM`]: few of a PC's fonts have small capitals of their own,
//! and in the others Typst would show no difference.

use std::fmt::Write as _;

use docugrid_ast::{BlockId, Inline, Marks, Script, Track};

use super::spacing::CAP_HEIGHT_EM;
use super::{Ctx, lit, num, rgb};

/// The size of a small capital, by the text's.
const SMALL_CAP_EM: f64 = 0.8;
/// How far up superscript goes and how far down subscript, by the text's size.
const SUPER_EM: f64 = -0.35;
const SUB_EM: f64 = 0.15;
/// The room between a large first letter and the text beside it, by the
/// text's size.
const DROP_GAP_EM: f64 = 0.15;

/// The large first letter that the next text starts with.
#[derive(Debug, Clone, Copy)]
pub(super) struct DropLetter {
    /// Bytes of the text that it takes.
    pub len: usize,
    /// How tall it is, from the baseline of its last line to the top of the
    /// first line's capitals, by the text's size.
    pub height_em: f64,
    pub rtl: bool,
}

/// Letters whose joined shapes letter spacing would pull apart.
fn is_joined(c: char) -> bool {
    matches!(u32::from(c), 0x0600..=0x07FF | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF)
}

/// Whether `c` is drawn as a small capital. A letter whose capital is written
/// longer or shorter (ß, ı) is not, so that every place in the drawn text is
/// also the place in the document's.
fn has_small_capital(c: char) -> bool {
    let mut upper = c.to_uppercase();
    c.is_lowercase()
        && upper.next().is_some_and(|u| u.len_utf8() == c.len_utf8())
        && upper.next().is_none()
}

/// `t` cut into the letters drawn as small capitals and the rest: where each
/// piece starts, and whether it is small.
fn small_caps(t: &str) -> Vec<(usize, &str, bool)> {
    let mut pieces = Vec::new();
    let mut start = 0;
    while let Some(first) = t[start..].chars().next() {
        let small = has_small_capital(first);
        let end = t[start..]
            .find(|c| has_small_capital(c) != small)
            .map_or(t.len(), |n| start + n);
        pieces.push((start, &t[start..end], small));
        start = end;
    }
    pieces
}

impl Ctx<'_> {
    /// A text of the document with its marks as markup, recorded as runs of
    /// block `id` in the live compile.
    pub(super) fn marked_text(&mut self, t: &str, marks: &Marks, id: &BlockId) -> String {
        self.note_letters(t, marks);
        let mut out = String::new();
        let mut from = 0;
        if let Some(drop) = self.drop.take() {
            from = drop.len.min(t.len());
            // The letter keeps its colour, font and weight.
            let look = Marks {
                bold: marks.bold,
                italic: marks.italic,
                color: marks.color.clone(),
                font: marks.font.clone(),
                link: marks.link.clone(),
                ..Marks::default()
            };
            let letter = self.text_piece(&t[..from], 0, id);
            let letter = self.marked(letter, &look);
            let _ = write!(
                out,
                "#box(height: {CAP_HEIGHT_EM}em, baseline: bottom, inset: ({}: {DROP_GAP_EM}em))[#text(size: {}em, top-edge: {CAP_HEIGHT_EM}em, bottom-edge: \"baseline\")[{letter}]];",
                if drop.rtl { "left" } else { "right" },
                num(drop.height_em / CAP_HEIGHT_EM),
            );
        }
        if from < t.len() {
            self.small_caps = marks.small_caps;
            let mut s = self.doc_text(&t[from..], from, id);
            self.small_caps = false;
            if let Some(tenths) = marks.letter_spacing_tenths_pt
                && !t.chars().any(is_joined)
            {
                s = format!("#text(tracking: {}pt)[{s}];", num(f64::from(tenths) / 10.0));
            }
            match marks.script {
                Some(Script::Super) => {
                    s = format!("#super(typographic: false, baseline: {SUPER_EM}em)[{s}];")
                }
                Some(Script::Sub) => {
                    s = format!("#sub(typographic: false, baseline: {SUB_EM}em)[{s}];")
                }
                None => {}
            }
            out.push_str(&self.marked(s, marks));
        }
        out
    }

    /// The piece `t` of a text, `from` bytes into it, in small capitals.
    pub(super) fn small_caps_piece(&mut self, t: &str, from: usize, id: &BlockId) -> String {
        let mut out = String::new();
        for (at, piece, small) in small_caps(t) {
            let piece = self.run_piece(piece, from + at, id);
            if small {
                let _ = write!(out, "#text(size: {SMALL_CAP_EM}em, upper[{piece}]);");
            } else {
                out.push_str(&piece);
            }
        }
        out
    }

    /// `s` (the text's markup) with the marks that Typst has as they are.
    pub(super) fn marked(&mut self, mut s: String, marks: &Marks) -> String {
        let args = self.text_args(marks);
        if !args.is_empty() {
            s = format!("#text({args})[{s}];");
        }
        if marks.underline {
            s = format!("#underline[{s}];");
        }
        if marks.strike {
            s = format!("#strike[{s}];");
        }
        if let Some(h) = &marks.highlight {
            s = format!("#highlight(fill: {})[{s}];", rgb(h.as_str()));
        }
        if let Some(link) = &marks.link {
            s = match link.as_str().strip_prefix('#') {
                // The pages show words whose target is gone without a link;
                // an export says so.
                Some(id) if self.runs.is_some() && !self.targets.contains_key(id) => s,
                Some(id) => format!("#dg-link({})[{s}];", lit(id)),
                None => format!("#link({})[{s}];", lit(link.as_str())),
            };
        }
        s
    }

    /// The arguments of Typst's `text` for `marks`: weight, colour, font and
    /// size; empty for none.
    pub(super) fn text_args(&mut self, marks: &Marks) -> String {
        let mut args = Vec::new();
        if marks.bold {
            args.push("weight: \"bold\"".to_string());
        }
        if marks.italic {
            args.push("style: \"italic\"".to_string());
        }
        if let Some(c) = &marks.color {
            args.push(format!("fill: {}", rgb(c.as_str())));
        }
        if let Some(font) = &marks.font
            && let Some(list) = self.font_list(font)
        {
            args.push(format!("font: {list}"));
        }
        if let Some(size) = marks.size_half_pt {
            args.push(format!("size: {}pt", num(f64::from(size) / 2.0)));
        }
        args.join(", ")
    }
}

/// The colours of the authors of tracked changes, in the order of
/// [`docugrid_ast::Document::change_authors`]; dark enough to read on white.
const CHANGE_COLORS: [&str; 8] = [
    "#1D4ED8", "#C2410C", "#15803D", "#7E22CE", "#BE185D", "#0E7490", "#854D0E", "#475569",
];

/// The colour of the changes of author `n` (from 0), as `#RRGGBB`.
#[must_use]
pub fn change_color(n: usize) -> &'static str {
    CHANGE_COLORS[n % CHANGE_COLORS.len()]
}

impl Ctx<'_> {
    /// `s` (an inline's markup) as the tracked change it is, in its author's
    /// colour: words put in are underlined, words taken out struck through,
    /// words that look different have dots under them. A change on what is
    /// already a change shows as the last one: taken out, then put in.
    pub(super) fn tracked(&self, s: String, inline: &Inline) -> String {
        // Typst draws those lines only on text.
        let picture = matches!(inline, Inline::Math { .. } | Inline::Sparkline(_));
        let drawn = |s: String, line: &str, author: &str| {
            let color = self.change_color(author);
            if picture {
                let at = if line == "strike" {
                    "horizon"
                } else {
                    "bottom"
                };
                return format!(
                    "#context {{ let b = text(fill: {color})[{s}]; box({{ b; place({at} + left, line(length: measure(b).width, stroke: 0.7pt + {color})) }}) }};"
                );
            }
            format!("#{line}(stroke: {color})[#text(fill: {color})[{s}];];")
        };
        match inline.track() {
            Track {
                deleted: Some(by), ..
            } => drawn(s, "strike", &by.author),
            Track {
                inserted: Some(by), ..
            } => drawn(s, "underline", &by.author),
            _ => match inline {
                Inline::Text { marks, .. } => match marks.formatted.as_deref() {
                    Some(by) => format!(
                        "#underline(offset: 0.22em, stroke: (paint: {}, thickness: 0.9pt, dash: \"dotted\"))[{s}];",
                        self.change_color(&by.author)
                    ),
                    None => s,
                },
                _ => s,
            },
        }
    }

    fn change_color(&self, author: &str) -> String {
        let n = self.change_authors.iter().position(|a| *a == author);
        rgb(change_color(n.unwrap_or(0)))
    }
}

#[cfg(test)]
mod tests {
    use super::small_caps;

    #[test]
    fn small_capitals_are_cut_from_the_rest() {
        assert_eq!(
            small_caps("Net Été, ß"),
            [
                (0, "N", false),
                (1, "et", true),
                (3, " É", false),
                (6, "té", true),
                (9, ", ß", false)
            ]
        );
        assert!(small_caps("").is_empty());
    }
}
