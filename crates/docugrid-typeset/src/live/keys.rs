//! Moving the caret with the keyboard and copying a selection (Phase 7
//! part 4).
//!
//! The caret moves over what the layout shows, so it never lands inside a
//! letter that the font draws as one (a Bangla conjunct, joined Arabic
//! letters): its stops are the edges of the laid-out letters.
//!
//! * Left and Right step one letter in the text's order; in right-to-left
//!   text (Arabic) Right steps back, so the caret moves the way the arrow
//!   points. Past the end of a text the caret goes on into the next one,
//!   also across blocks and pages.
//! * Up and Down go to the line above or below at the same distance from
//!   the page's left edge (the `goal` the app keeps while Up and Down are
//!   pressed in a row), on to the next or previous page at the end of one.
//! * Home and End go to the start and end of the line; Ctrl+Home and
//!   Ctrl+End to the start and end of the document.
//!
//! Footnotes are kept apart: the keys move in the body's text past a
//! footnote's mark, and inside a footnote they stay in that footnote.
//!
//! A place at a line's end and at the next line's start can be the same
//! place in the text. The app sends back the box where it drew the caret,
//! so Home, End, Up and Down work from the line the caret is shown on.

use docugrid_ast::BlockId;
use typst::layout::Transform;

use super::{CaretBox, LiveLayout, PlacedGlyph, for_each_glyph};
use crate::textmap::TextPos;

/// Lines whose tops differ by less than this (points) are one line.
const SAME_LINE: f64 = 0.01;

/// Where a key moves the caret.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum CaretMove {
    Left,
    Right,
    Up,
    Down,
    LineStart,
    LineEnd,
    DocStart,
    DocEnd,
}

/// Where the caret moved to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moved {
    pub pos: TextPos,
    /// Where to draw it, if that text is on a page.
    pub at: Option<CaretBox>,
}

/// One letter of the document's own text on a page.
#[derive(Debug, Clone, Copy)]
struct Letter {
    page: usize,
    run: usize,
    at: usize,
    len: usize,
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
    rtl: bool,
}

impl Letter {
    /// The caret's box before this letter, or after it when `after`.
    fn edge(&self, after: bool) -> CaretBox {
        // In right-to-left text the letter's start is its right edge.
        let x = if after == self.rtl {
            self.left
        } else {
            self.right
        };
        CaretBox {
            page: self.page,
            x,
            top: self.top,
            bottom: self.bottom,
        }
    }

    fn on_line(&self, page: usize, top: f64) -> bool {
        self.page == page && (self.top - top).abs() < SAME_LINE
    }
}

/// Which text a run's letters move within: the body's, or one footnote's.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Flow {
    Body,
    Note(BlockId, usize),
}

impl LiveLayout {
    /// Where `step` moves the caret from `pos`, drawn at `at` (the box the
    /// app shows it in, if any). `goal` is the distance from the page's
    /// left edge that Up and Down aim for (the caret's own when `None`).
    /// `None` when the caret can't move that way (at the document's start
    /// or end, or when `pos` is not in this layout).
    #[must_use]
    pub fn move_caret(
        &self,
        pos: TextPos,
        at: Option<CaretBox>,
        step: CaretMove,
        goal: Option<f64>,
    ) -> Option<Moved> {
        self.text.run_len(pos.run)?;
        let pos = match step {
            CaretMove::Left | CaretMove::Right => {
                let forward = (step == CaretMove::Right) != self.run_is_rtl(pos.run);
                return self.step_letter(pos, forward).map(|pos| Moved {
                    pos,
                    at: self.caret_box(pos),
                });
            }
            CaretMove::DocStart | CaretMove::DocEnd => {
                let pos = self.document_end(step == CaretMove::DocEnd)?;
                return Some(Moved {
                    pos,
                    at: self.caret_box(pos),
                });
            }
            CaretMove::Up | CaretMove::Down | CaretMove::LineStart | CaretMove::LineEnd => pos,
        };
        let shown = at.or_else(|| self.caret_box(pos))?;
        match step {
            CaretMove::LineStart => self.line_end(pos, shown, false),
            CaretMove::LineEnd => self.line_end(pos, shown, true),
            CaretMove::Up | CaretMove::Down => {
                let down = step == CaretMove::Down;
                self.next_line(pos, shown, down, goal.unwrap_or(shown.x))
                    // On the first or last line, Up and Down go to its
                    // start or end, as in a word processor.
                    .or_else(|| self.line_end(pos, shown, down))
            }
            _ => None,
        }
    }

    /// The document's text from `a` to `b` (in either order), as plain
    /// text: one line for each paragraph, heading, list item or caption.
    /// Only the text of the flow `a` or `b` starts in counts: footnotes are
    /// left out of a selection in the body.
    #[must_use]
    pub fn text_between(&self, a: TextPos, b: TextPos) -> String {
        let (from, to) = if a <= b { (a, b) } else { (b, a) };
        let runs = self.runs();
        let flow = self.flow(from.run);
        let mut out = String::new();
        let mut last: Option<usize> = None;
        for run in from.run..=to.run.min(self.text.len().saturating_sub(1)) {
            if self.flow(run) != flow {
                continue;
            }
            let Some(value) = runs.values.get(run).and_then(Option::as_deref) else {
                continue;
            };
            let start = if run == from.run { from.offset } else { 0 };
            let end = if run == to.run {
                to.offset
            } else {
                value.len()
            };
            let Some(piece) = value.get(start.min(end)..end.min(value.len())) else {
                continue;
            };
            if let Some(prev) = last
                && !self.same_text_line(prev, run)
            {
                out.push('\n');
            }
            out.push_str(piece);
            last = Some(run);
        }
        out
    }

    /// One letter forward or back from `pos`, on into the next or
    /// previous text of the same flow.
    fn step_letter(&self, pos: TextPos, forward: bool) -> Option<TextPos> {
        let stops = self.stops(pos.run);
        let within = if forward {
            stops.iter().copied().find(|s| *s > pos.offset)
        } else {
            stops.iter().rev().copied().find(|s| *s < pos.offset)
        };
        if let Some(offset) = within {
            return Some(TextPos {
                run: pos.run,
                offset,
            });
        }
        let flow = self.flow(pos.run)?;
        let mut run = pos.run;
        loop {
            run = if forward {
                run + 1
            } else {
                run.checked_sub(1)?
            };
            if run >= self.text.len() {
                return None;
            }
            if self.flow(run).as_ref() != Some(&flow) {
                // A footnote ends where its text ends.
                if matches!(flow, Flow::Note(..)) {
                    return None;
                }
                continue;
            }
            let stops = self.stops(run);
            let (Some(&first), Some(&last)) = (stops.first(), stops.last()) else {
                continue;
            };
            // The end of one text and the start of the next one in the same
            // line of text (a bold word in a paragraph) are one place on
            // the page, so that place is skipped.
            let joined = self.same_text_line(pos.run, run);
            let offset = match (forward, joined) {
                (true, false) => first,
                (true, true) => stops.get(1).copied().unwrap_or(first),
                (false, false) => last,
                (false, true) => stops.iter().rev().nth(1).copied().unwrap_or(last),
            };
            return Some(TextPos { run, offset });
        }
    }

    /// The start or end of the document's body text.
    fn document_end(&self, end: bool) -> Option<TextPos> {
        let count = self.text.len();
        let order: Vec<usize> = if end {
            (0..count).rev().collect()
        } else {
            (0..count).collect()
        };
        order
            .into_iter()
            .filter(|run| self.flow(*run) == Some(Flow::Body))
            .find_map(|run| {
                let stops = self.stops(run);
                let offset = if end { stops.last() } else { stops.first() };
                offset.map(|&offset| TextPos { run, offset })
            })
    }

    /// The start (`end` false) or end of the line the caret is shown on,
    /// within the caret's block.
    fn line_end(&self, pos: TextPos, shown: CaretBox, end: bool) -> Option<Moved> {
        let block = self.text.block(pos.run)?.clone();
        let flow = self.flow(pos.run);
        let line: Vec<Letter> = self
            .letters(shown.page)
            .into_iter()
            .filter(|l| {
                l.on_line(shown.page, shown.top)
                    && self.text.block(l.run) == Some(&block)
                    && self.flow(l.run) == flow
            })
            .collect();
        let letter = if end {
            line.iter().max_by_key(|l| (l.run, l.at))
        } else {
            line.iter().min_by_key(|l| (l.run, l.at))
        }?;
        Some(Moved {
            pos: TextPos {
                run: letter.run,
                offset: if end {
                    letter.at + letter.len
                } else {
                    letter.at
                },
            },
            at: Some(cluster_edge(&line, letter, end)),
        })
    }

    /// The place on the line below (or above) the one the caret is shown
    /// on, nearest to `goal` across. Lines below in the same column come
    /// first; past the page's last line, the next page's first one.
    fn next_line(&self, pos: TextPos, shown: CaretBox, down: bool, goal: f64) -> Option<Moved> {
        let flow = self.flow(pos.run);
        let in_flow = |l: &Letter| self.flow(l.run) == flow;
        // The column the caret is in: its line's width.
        let here: Vec<Letter> = self
            .letters(shown.page)
            .into_iter()
            .filter(|l| l.on_line(shown.page, shown.top) && in_flow(l))
            .collect();
        let left = here.iter().map(|l| l.left).fold(shown.x, f64::min);
        let right = here.iter().map(|l| l.right).fold(shown.x, f64::max);
        let pages: Box<dyn Iterator<Item = usize>> = if down {
            Box::new(shown.page..self.page_hashes.len())
        } else {
            Box::new((0..=shown.page).rev())
        };
        for page in pages {
            let letters: Vec<Letter> = self
                .letters(page)
                .into_iter()
                .filter(|l| {
                    in_flow(l)
                        && (page != shown.page
                            || if down {
                                l.top > shown.top + SAME_LINE
                            } else {
                                l.top < shown.top - SAME_LINE
                            })
                })
                .collect();
            let in_column = |l: &&Letter| l.right >= left && l.left <= right;
            let top = nearest_top(letters.iter().filter(in_column).map(|l| l.top), down)
                .or_else(|| nearest_top(letters.iter().map(|l| l.top), down));
            let Some(top) = top else { continue };
            let line: Vec<Letter> = letters
                .iter()
                .filter(|l| l.on_line(page, top))
                .copied()
                .collect();
            return closest_on_line(&line, goal);
        }
        None
    }

    /// The letters of the document's own text on `page`.
    fn letters(&self, page: usize) -> Vec<Letter> {
        let runs = self.runs();
        let mut out = Vec::new();
        let Some(p) = self.document.as_ref().and_then(|d| d.pages().get(page)) else {
            return out;
        };
        for_each_glyph(&p.frame, Transform::identity(), &mut |g: PlacedGlyph| {
            if let Some(run) = runs.run(g.span, page) {
                out.push(Letter {
                    page,
                    run,
                    at: g.at,
                    len: g.len,
                    left: g.left,
                    right: g.right,
                    top: g.top,
                    bottom: g.bottom,
                    rtl: g.rtl,
                });
            }
        });
        out
    }

    /// The places in a run's text where the caret can stand: the edges of
    /// its laid-out letters, in order.
    fn stops(&self, run: usize) -> Vec<usize> {
        let pages = self.run_pages(run);
        let mut stops: Vec<usize> = pages
            .flat_map(|page| self.letters(page))
            .filter(|l| l.run == run)
            .flat_map(|l| [l.at, l.at + l.len])
            .collect();
        stops.sort_unstable();
        stops.dedup();
        stops
    }

    /// The pages a run's letters can be on: its block's.
    fn run_pages(&self, run: usize) -> std::ops::RangeInclusive<usize> {
        let count = self.page_hashes.len();
        match self.runs().pages.get(run).copied().flatten() {
            Some((first, last)) => first..=last.min(count.saturating_sub(1)),
            None => 0..=count.saturating_sub(1),
        }
    }

    /// Whether a run's letters are set right to left.
    fn run_is_rtl(&self, run: usize) -> bool {
        self.run_pages(run)
            .find_map(|page| self.letters(page).into_iter().find(|l| l.run == run))
            .is_some_and(|l| l.rtl)
    }

    /// The body's text, or which footnote a run is in.
    fn flow(&self, run: usize) -> Option<Flow> {
        let place = self.text.place(run)?;
        Some(match place.inlines.as_slice() {
            [note, _, ..] => Flow::Note(place.block.clone(), *note),
            _ => Flow::Body,
        })
    }

    /// Whether two runs are in the same paragraph, heading, list item or
    /// caption (and the same footnote, if any).
    fn same_text_line(&self, a: usize, b: usize) -> bool {
        match (self.text.place(a), self.text.place(b)) {
            (Some(x), Some(y)) => {
                x.block == y.block && x.slot == y.slot && self.flow(a) == self.flow(b)
            }
            _ => false,
        }
    }
}

/// The top of the nearest line among `tops`: the highest below the caret
/// when `down`, else the lowest above it.
fn nearest_top(tops: impl Iterator<Item = f64>, down: bool) -> Option<f64> {
    tops.reduce(|a, b| if down { a.min(b) } else { a.max(b) })
}

/// The caret's box at the outer edge of `letter`'s cluster (the glyphs a
/// font draws for one letter) on its line: its end edge when `after`, else
/// its start edge.
fn cluster_edge(line: &[Letter], letter: &Letter, after: bool) -> CaretBox {
    let mut edge = letter.edge(after);
    for l in line
        .iter()
        .filter(|l| l.run == letter.run && l.at == letter.at)
    {
        let x = l.edge(after).x;
        // The start of left-to-right text is its leftmost edge, the end its
        // rightmost; right-to-left text the other way round.
        let leftmost = after == letter.rtl;
        edge.x = if leftmost {
            edge.x.min(x)
        } else {
            edge.x.max(x)
        };
    }
    edge
}

/// The place on one line nearest to `goal` across: before the letter
/// under it, or after it when `goal` is on its far half.
fn closest_on_line(line: &[Letter], goal: f64) -> Option<Moved> {
    let letter = line.iter().min_by(|a, b| {
        super::axis_distance(goal, a.left, a.right)
            .total_cmp(&super::axis_distance(goal, b.left, b.right))
    })?;
    let middle = f64::midpoint(letter.left, letter.right);
    let after = if letter.rtl {
        goal < middle
    } else {
        goal > middle
    };
    Some(Moved {
        pos: TextPos {
            run: letter.run,
            offset: letter.at + if after { letter.len } else { 0 },
        },
        at: Some(cluster_edge(line, letter, after)),
    })
}
