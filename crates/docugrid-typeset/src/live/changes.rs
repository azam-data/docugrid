//! Where tracked changes are on the pages (Phase TC): what the text itself
//! can't show, the ends of paragraphs, breaks and whole blocks, and beside
//! which lines a bar says that something changed.

use std::collections::{BTreeMap, BTreeSet};

use docugrid_ast::BlockId;
use typst::foundations::{Label, Selector, Value};
use typst::utils::PicoStr;

use super::{FigureBox, HiddenAt, HiddenEnd, HiddenKind, HiddenMark, LiveLayout};

/// How tall (points) the bar is of a block whose end is on another page, or
/// that has no text or picture of its own.
const LINE: f64 = 12.0;

/// What to look for on `pages` (0-based).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangesCall {
    pub pages: Vec<usize>,
    /// The blocks with a change in them.
    pub blocks: Vec<BlockId>,
    /// The ends of paragraphs that were put in or taken out.
    pub ends: Vec<HiddenEnd>,
    /// The page and column breaks that were.
    pub breaks: Vec<(HiddenKind, HiddenAt)>,
}

/// Where that is.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangesAt {
    /// A box for each page a block is on, and the left edge of its column
    /// there. A block without text or a picture of its own (a contents
    /// list) has a box without a width.
    pub blocks: Vec<(FigureBox, f64)>,
    /// By their numbers in the call.
    pub ends: Vec<(usize, HiddenMark)>,
    pub breaks: Vec<(usize, HiddenMark)>,
}

impl LiveLayout {
    /// Where the changes of `call` are, page by page.
    #[must_use]
    pub fn changes(&self, call: &ChangesCall) -> ChangesAt {
        let wanted: BTreeSet<&str> = call.blocks.iter().map(BlockId::as_str).collect();
        let starts = self.block_marks("dg-b", &wanted);
        let mut ends = None;
        let mut blocks = Vec::new();
        for &page in &call.pages {
            let mut boxes = self.boxes_on(page, &wanted, None);
            for (id, &(_, x, y)) in starts.iter().filter(|(_, at)| at.0 == page) {
                let at = boxes.remove(id).map_or_else(
                    || {
                        let ends = ends.get_or_insert_with(|| self.block_marks("dg-be", &wanted));
                        let end = ends.get(id).filter(|e| e.0 == page && e.2 > y);
                        FigureBox {
                            block: (*id).to_owned(),
                            page,
                            left: x,
                            top: y,
                            right: x,
                            bottom: end.map_or(y + LINE, |e| e.2),
                            equation: false,
                            own: None,
                        }
                    },
                    |b| b.at,
                );
                let edge = x.min(at.left);
                blocks.push((at, edge));
            }
            // Those that started on a page before.
            blocks.extend(boxes.into_values().map(|b| {
                let edge = b.at.left;
                (b.at, edge)
            }));
        }
        let ends = self.text_marks(&call.pages, &call.ends, false);
        let breaks = call.breaks.iter().enumerate();
        ChangesAt {
            blocks,
            ends: ends
                .into_iter()
                .filter_map(|(n, mark)| Some((n?, mark)))
                .collect(),
            breaks: breaks
                .filter_map(|(n, (kind, at))| Some((n, self.break_mark(*kind, at)?)))
                .filter(|(_, mark)| call.pages.contains(&mark.page))
                .collect(),
        }
    }

    /// Where the marks `label` are that the live compile puts round blocks
    /// (see `Ctx::block_items`), for those of `wanted`: page, x and y.
    fn block_marks<'a>(
        &self,
        label: &str,
        wanted: &BTreeSet<&'a str>,
    ) -> BTreeMap<&'a str, (usize, f64, f64)> {
        let mut out = BTreeMap::new();
        let (Some(document), Some(label)) =
            (self.document.as_ref(), Label::new(PicoStr::intern(label)))
        else {
            return out;
        };
        let intro = document.introspector();
        for mark in intro.elements().query(&Selector::Label(label)) {
            let Ok(Value::Str(id)) = mark.get_by_name("value") else {
                continue;
            };
            let Some(id) = wanted.get(id.as_str()) else {
                continue;
            };
            if let Some(at) = mark.location().and_then(|l| intro.position(l)) {
                let point = (at.page.get() - 1, at.point.x.to_pt(), at.point.y.to_pt());
                out.insert(*id, point);
            }
        }
        out
    }
}
