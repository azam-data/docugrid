//! Boxes beside the text of ordinary pages (Phase 14): sidebars, and pull
//! quotes and key figures in large type.
//!
//! A box has no list of its own: each of its blocks says which box it is in
//! ([`Block::sidebar`]), and blocks one after another that say the same are one
//! box, as paragraphs with the same frame are in Word. So splitting, joining,
//! moving and deleting blocks need nothing more, and find, spelling, comments,
//! tracked changes and the reading order see them where they stand in the list.
//!
//! The box stands beside the block above it ([`SidebarRun::beside`]), from its
//! top, and is read after it. Its look is that of a [`Frame`](crate::Frame) on a
//! free-layout page.

use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::model::{Block, Color, WRAP_GAP_MM, WRAP_TEXT_MM};
use crate::{AstError, Frame, FrameLine, ParagraphFormat};

/// The box beside the text that a block is in.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Sidebar {
    /// Which side of the text it stands at.
    #[serde(default)]
    pub side: SidebarSide,
    /// Its width in tenths of a millimetre, 250 to 1500. Where that leaves
    /// too little room beside it, it stands among the text, as wide as that.
    pub width: u16,
    /// How its text is set.
    #[serde(default, skip_serializing_if = "SidebarText::is_normal")]
    pub text: SidebarText,
    /// Background colour; `None` is see-through.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Color>,
    /// Outline; a quote or key figure has it above and below only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<FrameLine>,
    /// Space between the edge and the text, in tenths of a millimetre, as a
    /// frame's.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub inset: u16,
}

/// The side of the text a box stands at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum SidebarSide {
    Left,
    #[default]
    Right,
}

/// How the text of a box is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum SidebarText {
    /// As the report's own.
    #[default]
    Normal,
    /// Larger, in the colour of headings, and slanted when the font has italics.
    Quote,
    /// The first paragraph very large and bold in the colour of headings
    /// (the figure), the others as usual (what it is).
    KeyFigure,
}

impl SidebarText {
    #[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if signature
    fn is_normal(&self) -> bool {
        *self == Self::Normal
    }

    /// How large the words of the box's paragraph `n` (from 0) are, by the
    /// size they would have.
    #[must_use]
    pub fn scale(self, n: usize) -> f64 {
        match self {
            Self::Quote => 1.4,
            Self::KeyFigure if n == 0 => 2.4,
            _ => 1.0,
        }
    }

    /// Whether paragraph `n` has the colour of headings.
    #[must_use]
    pub fn stands_out(self, n: usize) -> bool {
        self.scale(n) > 1.0
    }
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if signature
fn is_zero(v: &u16) -> bool {
    *v == 0
}

impl Sidebar {
    pub const MIN_WIDTH: u16 = 250;
    pub const MAX_WIDTH: u16 = 1500;

    /// Its width in mm.
    #[must_use]
    pub fn width_mm(&self) -> f64 {
        f64::from(self.width) / crate::TENTHS_PER_MM
    }

    /// Whether text `text_mm` wide has room for it and for words beside it.
    #[must_use]
    pub fn has_room(&self, text_mm: f64) -> bool {
        text_mm - self.width_mm() - WRAP_GAP_MM >= WRAP_TEXT_MM
    }
}

/// The blocks of one box, by their place in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidebarRun {
    pub blocks: Range<usize>,
    /// Whether it stands beside the block above it and is read after it:
    /// a paragraph, heading or list that is in no box. Else it stands beside
    /// the text below it.
    pub beside: bool,
}

impl SidebarRun {
    /// The box that starts at `blocks[at]`, of those in `range`.
    #[must_use]
    pub fn at(blocks: &[Block], range: &Range<usize>, at: usize) -> Option<Self> {
        let look = |i: usize| blocks[i].sidebar.as_ref();
        if !range.contains(&at) {
            return None;
        }
        let sidebar = look(at)?;
        let above = (at > range.start).then(|| at - 1);
        if above.is_some_and(|i| look(i) == Some(sidebar)) {
            return None;
        }
        let end = (at..range.end)
            .find(|&i| look(i) != Some(sidebar))
            .unwrap_or(range.end);
        let beside = above
            .is_some_and(|i| look(i).is_none() && ParagraphFormat::applies_to(&blocks[i].content));
        Some(Self {
            blocks: at..end,
            beside,
        })
    }
}

/// Checks a block's box.
pub(crate) fn check_sidebar(at: &str, block: &Block) -> Result<(), AstError> {
    let Some(s) = &block.sidebar else {
        return Ok(());
    };
    let invalid = |part: &str, reason| {
        Err(AstError::Invalid {
            at: format!("{at}.sidebar{part}"),
            reason,
        })
    };
    if !ParagraphFormat::applies_to(&block.content) {
        return invalid("", "a sidebar holds paragraphs, headings and lists");
    }
    if !(Sidebar::MIN_WIDTH..=Sidebar::MAX_WIDTH).contains(&s.width) {
        return invalid(".width", "a sidebar is 25 to 150 mm wide");
    }
    if s.inset > Frame::MAX_INSET {
        return invalid(".inset", "the inset is 0 to 20 mm");
    }
    if let Some(l) = &s.line
        && !(1..=FrameLine::MAX_WIDTH).contains(&l.width)
    {
        return invalid(".line.width", "a sidebar's line is 0.1 to 5 mm thick");
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn blocks(kinds: &[(&str, Option<u16>)]) -> Vec<Block> {
        kinds
            .iter()
            .enumerate()
            .map(|(i, (kind, width))| {
                let content = match *kind {
                    "p" => serde_json::json!({"type": "paragraph", "inlines": []}),
                    _ => serde_json::json!({"type": "page_break"}),
                };
                let mut v = serde_json::json!({"id": format!("b{i}"), "content": content});
                if let Some(w) = width {
                    v["sidebar"] = serde_json::json!({"width": w});
                }
                serde_json::from_value(v).unwrap()
            })
            .collect()
    }

    #[test]
    fn blocks_that_say_the_same_are_one_box() {
        let b = blocks(&[
            ("p", None),
            ("p", Some(500)),
            ("p", Some(500)),
            ("p", Some(600)),
            ("break", None),
            ("p", Some(600)),
        ]);
        let run = |at| SidebarRun::at(&b, &(0..6), at).map(|r| (r.blocks, r.beside));
        assert_eq!(run(0), None);
        assert_eq!(run(1), Some((1..3, true)));
        assert_eq!(run(2), None, "in the box above");
        assert_eq!(run(3), Some((3..4, false)), "below another box");
        assert_eq!(run(5), Some((5..6, false)), "below a page break");
        let from = SidebarRun::at(&b, &(1..3), 1).unwrap();
        assert!(!from.beside, "nothing above it there");
    }

    #[test]
    fn a_box_holds_text_and_keeps_its_limits() {
        let ok = &blocks(&[("p", Some(500))])[0];
        check_sidebar("b", ok).unwrap();
        for bad in [
            blocks(&[("break", Some(500))]).remove(0),
            blocks(&[("p", Some(200))]).remove(0),
            blocks(&[("p", Some(1501))]).remove(0),
        ] {
            check_sidebar("b", &bad).unwrap_err();
        }
        let text = serde_json::to_string(ok).unwrap();
        assert!(text.contains(r#""sidebar":{"side":"right","width":500}"#));
        assert!(ok.sidebar.as_ref().unwrap().has_room(85.0));
        assert!(!ok.sidebar.as_ref().unwrap().has_room(84.0));
    }
}
