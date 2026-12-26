//! What does not print, to show on the pages (Phase 11, "hidden marks"):
//! spaces, the ends of paragraphs and lines, page and column breaks.
//!
//! The layout knows where spaces are. Where a paragraph or line ends, and
//! which blocks are breaks, only the document knows, so the call names
//! those places and this finds them on the pages.

use std::collections::BTreeMap;

use docugrid_ast::BlockId;
use typst::foundations::{Label, Selector, Value};
use typst::layout::Transform;
use typst::utils::PicoStr;

use super::{LiveLayout, PlacedGlyph, for_each_glyph};
use crate::textmap::{Caret, Slot};

/// How far (points) what follows a text on its line may stand off it.
const NEAR: f64 = 3.0;
/// How tall (points) the line of a break is.
const BREAK_LINE: f64 = 12.0;

/// A kind of mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum HiddenKind {
    Space,
    /// A space that keeps the words on either side on one line.
    FixedSpace,
    /// The end of a paragraph, heading or list item.
    Paragraph,
    /// A line break inside one.
    Line,
    PageBreak,
    ColumnBreak,
}

/// What to mark on `pages` (0-based) besides the spaces.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HiddenCall {
    pub pages: Vec<usize>,
    pub ends: Vec<HiddenEnd>,
    /// Page and column breaks, each by where it is.
    pub breaks: Vec<(HiddenKind, HiddenAt)>,
}

/// The end of a paragraph or line: after the text that ends at `text`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HiddenEnd {
    pub kind: HiddenKind,
    pub text: Caret,
    /// A live value, equation or footnote sign follows that text: the mark
    /// goes after it.
    pub followed: bool,
}

/// The start or the end of a block.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HiddenAt {
    Start(BlockId),
    End(BlockId),
}

/// One mark, in points from the page's top left: a space's middle, or the
/// edge of what a mark comes after.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct HiddenMark {
    pub kind: HiddenKind,
    pub page: usize,
    pub x: f64,
    pub top: f64,
    pub bottom: f64,
    /// In right-to-left text: the mark goes to the left of `x`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rtl: bool,
}

impl LiveLayout {
    /// The marks of `call`, page by page. Table cells have none: their text
    /// is Calc's.
    #[must_use]
    pub fn hidden(&self, call: &HiddenCall) -> Vec<HiddenMark> {
        let marks = self.text_marks(&call.pages, &call.ends, true);
        let mut out: Vec<_> = marks.into_iter().map(|(_, mark)| mark).collect();
        for (kind, at) in &call.breaks {
            let mark = self.break_mark(*kind, at);
            out.extend(mark.filter(|m| call.pages.contains(&m.page)));
        }
        out
    }

    /// The marks of `ends` on `pages`, each with its number in `ends`, and
    /// with `spaces` those of the spaces.
    pub(super) fn text_marks(
        &self,
        pages: &[usize],
        ends: &[HiddenEnd],
        spaces: bool,
    ) -> Vec<(Option<usize>, HiddenMark)> {
        let Some(document) = self.document.as_ref() else {
            return Vec::new();
        };
        let runs = self.runs();
        let places: Vec<_> = ends
            .iter()
            .enumerate()
            .map(|(i, e)| (i, e.text.clone(), e.text.clone()))
            .collect();
        // The run each named end is the end of.
        let run_ends: BTreeMap<usize, usize> = self
            .text
            .stretches(&places)
            .into_iter()
            .map(|(at, _, i)| (at.run, i))
            .collect();
        let mut out = Vec::new();
        for &page in pages {
            let Some(p) = document.pages().get(page) else {
                continue;
            };
            // The last letter on this page of each run that ends something.
            let mut last: BTreeMap<usize, PlacedGlyph> = BTreeMap::new();
            // Glyphs that are not the document's own text (a live value).
            let mut others = Vec::new();
            for_each_glyph(&p.frame, Transform::identity(), &mut |g| {
                let Some(run) = runs.run(g.span, page) else {
                    others.push(g);
                    return;
                };
                let text = runs.values.get(run).and_then(Option::as_deref);
                let kind = match text.and_then(|t| t.get(g.at..)?.chars().next()) {
                    Some(' ') => Some(HiddenKind::Space),
                    Some('\u{a0}') => Some(HiddenKind::FixedSpace),
                    _ => None,
                };
                let in_cell = || {
                    let place = self.text.place(run);
                    place.is_some_and(|p| matches!(p.slot, Slot::Cell { .. }))
                };
                if let Some(kind) = kind.filter(|_| spaces && !in_cell()) {
                    let mark = HiddenMark {
                        kind,
                        page,
                        x: f64::midpoint(g.left, g.right),
                        top: g.top,
                        bottom: g.bottom,
                        rtl: false,
                    };
                    out.push((None, mark));
                }
                if run_ends.contains_key(&run) {
                    keep_last(&mut last, run, g);
                }
            });
            for (run, g) in last {
                let text = runs.values[run].as_deref().unwrap_or_default();
                // A space at the end of a line is not laid out, so it may
                // be missing after the last letter; anything else there is
                // on the next page.
                if text
                    .get(g.at + g.len..)
                    .is_some_and(|t| !t.trim().is_empty())
                {
                    continue;
                }
                let number = run_ends[&run];
                let end = &ends[number];
                // An empty line holds a space of its own: at its start.
                let after = g.rtl == text.is_empty();
                let mut x = if after { g.right } else { g.left };
                if end.followed {
                    x = past(&others, &g, x);
                }
                let mark = HiddenMark {
                    kind: end.kind,
                    page,
                    x,
                    top: g.top,
                    bottom: g.bottom,
                    rtl: g.rtl,
                };
                out.push((Some(number), mark));
            }
        }
        out
    }

    /// Where a break is: at the marks the live compile puts round each
    /// block (see `Ctx::block_items`).
    pub(super) fn break_mark(&self, kind: HiddenKind, at: &HiddenAt) -> Option<HiddenMark> {
        let (label, block) = match at {
            HiddenAt::Start(b) => ("dg-b", b),
            HiddenAt::End(b) => ("dg-be", b),
        };
        let intro = self.document.as_ref()?.introspector();
        let label = Label::new(PicoStr::intern(label))?;
        let marks = intro.elements().query(&Selector::Label(label));
        let mark = marks.iter().find(|m| {
            matches!(m.get_by_name("value"), Ok(Value::Str(id)) if id.as_str() == block.as_str())
        })?;
        let position = intro.position(mark.location()?)?;
        let top = position.point.y.to_pt();
        Some(HiddenMark {
            kind,
            page: position.page.get() - 1,
            x: position.point.x.to_pt(),
            top,
            bottom: top + BREAK_LINE,
            rtl: false,
        })
    }
}

/// Keeps the glyph of `run` that is furthest in its text; of several glyphs
/// drawn for one letter, the one furthest along the line.
fn keep_last(last: &mut BTreeMap<usize, PlacedGlyph>, run: usize, g: PlacedGlyph) {
    let further = last.get(&run).is_none_or(|old| {
        let along = if g.rtl {
            g.left < old.left
        } else {
            g.right > old.right
        };
        g.at > old.at || (g.at == old.at && along)
    });
    if further {
        last.insert(run, g);
    }
}

/// The far edge of the `others` that follow glyph `g` (whose edge is `x`)
/// closely on its line: a live value, a footnote's sign.
fn past(others: &[PlacedGlyph], g: &PlacedGlyph, mut x: f64) -> f64 {
    let mut line: Vec<_> = others
        .iter()
        .filter(|o| o.top < g.bottom && o.bottom > g.top)
        .map(|o| {
            if g.rtl {
                (-o.right, -o.left)
            } else {
                (o.left, o.right)
            }
        })
        .collect();
    line.sort_by(|a, b| a.0.total_cmp(&b.0));
    if g.rtl {
        x = -x;
    }
    for (near, far) in line {
        if far > x && near >= x - NEAR && near <= x + NEAR {
            x = far;
        }
    }
    if g.rtl { -x } else { x }
}
