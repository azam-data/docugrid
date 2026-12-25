//! Moving the caret with the keyboard and copying a selection (Phase 7
//! part 4).
//!
//! The caret moves over what the layout shows, so it never lands inside a
//! letter that the font draws as one (a Bangla conjunct, joined Arabic
//! letters): its stops are the edges of the laid-out letters.
//!
//! * Left and Right step over the next letter on the line the way the
//!   arrow points (Phase 9 part 5): in right-to-left text (Arabic) Right
//!   steps back in the text, and in a line that mixes directions (an
//!   English word or a number in Arabic text) the caret still moves one
//!   letter left or right on the page. Past a line's end the caret goes on
//!   into the next line in the text's order (past the left end of a
//!   right-to-left line, into the next one), also across blocks and pages.
//! * Up and Down go to the line above or below at the same distance from
//!   the page's left edge (the `goal` the app keeps while Up and Down are
//!   pressed in a row), on to the next or previous page at the end of one.
//!   At the bottom of a column, Down goes to the top of the next column
//!   (and Up at a column's top to the bottom of the one before), as the
//!   text runs on there.
//! * Home and End go to the start and end of the line; Ctrl+Home and
//!   Ctrl+End to the start and end of the document.
//! * Ctrl+Left and Ctrl+Right step a word: to the start of the word before
//!   or after (Right also stops at the end of a paragraph's text).
//! * Page Up and Page Down go to the same place on the page before or
//!   after, in the body's text; on the first or last page, to the
//!   document's start or end.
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

/// Tops that differ by less than this (points) are the same.
const SAME_LINE: f64 = 0.01;

/// Letters more than this many times as tall as the others of their line are
/// not on it: a large first letter stands beside several lines.
const TALL: f64 = 2.3;

/// The most letters one word step passes (a long text with no spaces).
const MAX_WORD: usize = 400;

/// How far (points) the caret may sit from a letter's edge and still be
/// at that edge.
const NEAR: f64 = 0.3;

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
    /// Ctrl+Left: the start of this word or the one before (on screen).
    WordLeft,
    /// Ctrl+Right: the start of the next word (on screen).
    WordRight,
    PageUp,
    PageDown,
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
    /// The top of its line's first letter: the same for smaller or raised
    /// letters on the line.
    line: f64,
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
        self.page == page && (self.line - top).abs() < SAME_LINE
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
                let right = step == CaretMove::Right;
                // A place inside joined letters (undo can leave one) is
                // drawn after them: the key steps out to their edge.
                if !self.inside_letter(pos)
                    && let Some(shown) = at.or_else(|| self.caret_box(pos))
                {
                    return self.step_on_line(pos, self.on_its_line(shown), right);
                }
                let forward = right != self.rtl_at(pos);
                return self.step_letter(pos, forward).map(|pos| Moved {
                    pos,
                    at: self.caret_box(pos),
                });
            }
            CaretMove::WordLeft | CaretMove::WordRight => {
                let forward = (step == CaretMove::WordRight) != self.rtl_at(pos);
                return self.step_word(pos, forward).map(|pos| Moved {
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
            CaretMove::Up
            | CaretMove::Down
            | CaretMove::LineStart
            | CaretMove::LineEnd
            | CaretMove::PageUp
            | CaretMove::PageDown => pos,
        };
        let shown = self.on_its_line(at.or_else(|| self.caret_box(pos))?);
        match step {
            CaretMove::LineStart => self.line_end(pos, shown, false),
            CaretMove::LineEnd => self.line_end(pos, shown, true),
            CaretMove::Up | CaretMove::Down => {
                let down = step == CaretMove::Down;
                self.next_column(pos, shown, down)
                    .or_else(|| self.next_line(pos, shown, down, goal.unwrap_or(shown.x)))
                    // On the first or last line, Up and Down go to its
                    // start or end, as in a word processor.
                    .or_else(|| self.line_end(pos, shown, down))
            }
            CaretMove::PageUp | CaretMove::PageDown => {
                let down = step == CaretMove::PageDown;
                self.next_page(shown, down, goal.unwrap_or(shown.x))
                    .or_else(|| {
                        let pos = self.document_end(down)?;
                        Some(Moved {
                            pos,
                            at: self.caret_box(pos),
                        })
                    })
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

    /// Left (or Right, when `right`) from `pos`, shown at `shown`: over
    /// the letter next to the caret on the page that way, whichever
    /// direction it runs. Past the line's edge that way, on into the next
    /// (or previous) line in the text's order.
    fn step_on_line(&self, pos: TextPos, shown: CaretBox, right: bool) -> Option<Moved> {
        let line: Vec<Letter> = self
            .letters(shown.page)
            .into_iter()
            .filter(|l| l.on_line(shown.page, shown.top) && self.same_text_line(l.run, pos.run))
            .collect();
        // One letter is all the glyphs the font draws for it.
        let mut letters: Vec<Letter> = Vec::new();
        for l in &line {
            match letters.iter_mut().find(|c| c.run == l.run && c.at == l.at) {
                Some(c) => {
                    c.left = c.left.min(l.left);
                    c.right = c.right.max(l.right);
                    c.len = c.len.max(l.len);
                }
                None => letters.push(*l),
            }
        }
        // Letters with no width (a space trimmed at a line's end) are not
        // a step on the page, nor an empty line's sign, which is no text.
        let wide = letters
            .iter()
            .filter(|l| l.right - l.left > NEAR && l.len > 0);
        let next = if right {
            wide.filter(|l| l.left >= shown.x - NEAR)
                .min_by(|a, b| a.left.total_cmp(&b.left))
        } else {
            wide.filter(|l| l.right <= shown.x + NEAR)
                .max_by(|a, b| a.right.total_cmp(&b.right))
        };
        if let Some(l) = next {
            // Over a left-to-right letter going right is to its end; over
            // a right-to-left one, to its start.
            let pos = TextPos {
                run: l.run,
                offset: l.at + if right == l.rtl { 0 } else { l.len },
            };
            let at = CaretBox {
                page: l.page,
                x: if right { l.right } else { l.left },
                top: l.top,
                bottom: l.bottom,
            };
            return Some(Moved { pos, at: Some(at) });
        }
        let forward = right != line_is_rtl(&line);
        if let Some((next, at)) = self.continuation(pos, shown, forward)
            && next != pos
        {
            return Some(Moved {
                pos: next,
                at: Some(at),
            });
        }
        // An empty line, or a text that is not on a page (hidden): in the
        // text's order.
        self.step_letter(pos, forward).map(|pos| Moved {
            pos,
            at: self.caret_box(pos),
        })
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
        // The column the caret is in: its line's width, in its own block
        // (a line in the next column can be at the same height).
        let block = self.text.block(pos.run).cloned();
        let here: Vec<Letter> = self
            .letters(shown.page)
            .into_iter()
            .filter(|l| {
                l.on_line(shown.page, shown.top)
                    && in_flow(l)
                    && self.text.block(l.run).cloned() == block
            })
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
                                l.line > shown.top + SAME_LINE
                            } else {
                                l.line < shown.top - SAME_LINE
                            })
                })
                .collect();
            let in_column = |l: &&Letter| l.right >= left && l.left <= right;
            let mut top = nearest_top(letters.iter().filter(in_column).map(|l| l.line), down);
            if top.is_none() && page == shown.page {
                // Past the column's last line, the text may run on below
                // it on this page (a heading across the columns); other
                // lines below (another column) don't follow on.
                match self.continuation(pos, shown, down) {
                    Some((_, at)) if at.page == page => top = Some(self.on_its_line(at).top),
                    _ => continue,
                }
            }
            let top = top.or_else(|| nearest_top(letters.iter().map(|l| l.line), down));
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

    /// One word forward or back from `pos`: on to the next place where a
    /// word starts (a letter after a space, or the first letter of a
    /// paragraph's text). Forward also stops at the end of a paragraph's
    /// text, as in a word processor.
    fn step_word(&self, pos: TextPos, forward: bool) -> Option<TextPos> {
        let mut at = pos;
        for _ in 0..MAX_WORD {
            let Some(next) = self.step_letter(at, forward) else {
                return (at != pos).then_some(at);
            };
            at = next;
            let (before, after) = (self.char_before(at), self.char_after(at));
            let starts_word =
                after.is_some_and(|c| !c.is_whitespace()) && before.is_none_or(char::is_whitespace);
            if starts_word || (forward && after.is_none()) {
                return Some(at);
            }
        }
        Some(at)
    }

    /// The letter after `pos` in its line of text (`None` at its end).
    fn char_after(&self, pos: TextPos) -> Option<char> {
        let value = self.run_text(pos.run)?;
        match value.get(pos.offset..).and_then(|rest| rest.chars().next()) {
            Some(c) => Some(c),
            None => {
                let next = self.joined_run(pos.run, true)?;
                self.run_text(next)?.chars().next()
            }
        }
    }

    /// The letter before `pos` in its line of text (`None` at its start).
    fn char_before(&self, pos: TextPos) -> Option<char> {
        let value = self.run_text(pos.run)?;
        match value
            .get(..pos.offset)
            .and_then(|head| head.chars().next_back())
        {
            Some(c) => Some(c),
            None => {
                let prev = self.joined_run(pos.run, false)?;
                self.run_text(prev)?.chars().next_back()
            }
        }
    }

    /// A run's text, as the document holds it.
    fn run_text(&self, run: usize) -> Option<&str> {
        self.runs().values.get(run).and_then(Option::as_deref)
    }

    /// The next (or previous) run of the same flow, when it carries on the
    /// same line of text (a bold word after plain text); footnotes between
    /// are passed over.
    fn joined_run(&self, run: usize, forward: bool) -> Option<usize> {
        let flow = self.flow(run)?;
        let mut other = run;
        loop {
            other = if forward {
                other + 1
            } else {
                other.checked_sub(1)?
            };
            if other >= self.text.len() {
                return None;
            }
            if self.flow(other).as_ref() == Some(&flow) {
                return self.same_text_line(run, other).then_some(other);
            }
            if matches!(flow, Flow::Note(..)) {
                return None;
            }
        }
    }

    /// Where the text runs on after the line the caret is shown on (or
    /// came from before it, when `!down`), and where that place is drawn:
    /// the next (previous) letter of the same text on another line, or the
    /// next (previous) block's text. `None` at the end (start) of the
    /// flow, or when that place is not on a page.
    fn continuation(
        &self,
        pos: TextPos,
        shown: CaretBox,
        down: bool,
    ) -> Option<(TextPos, CaretBox)> {
        // The place where this line ends (starts): the same place in the
        // text as where the next (previous) line starts (ends).
        let edge = self.line_end(pos, shown, down)?.pos;
        // Within the text: its next (previous) letter. A space at the
        // line's end has no letter of its own.
        let flow = self.flow(edge.run);
        let letters = self
            .run_pages(edge.run)
            .flat_map(|page| self.letters(page))
            .filter(|l| l.run == edge.run && self.flow(l.run) == flow);
        let near = if down {
            letters.filter(|l| l.at >= edge.offset).min_by_key(|l| l.at)
        } else {
            letters
                .filter(|l| l.at + l.len <= edge.offset)
                .max_by_key(|l| l.at + l.len)
        };
        if let Some(l) = near {
            let offset = if down { l.at } else { l.at + l.len };
            let pos = TextPos {
                run: edge.run,
                offset,
            };
            return Some((pos, l.edge(!down)));
        }
        // At the text's end (start): on into the next (previous) text.
        let next = self.step_letter(edge, down)?;
        Some((next, self.caret_box(next)?))
    }

    /// Down at the bottom of a column (or Up at its top): where the text
    /// runs on in the next column (or came from in the one before), when
    /// that is on the same page but higher up (or lower down). Down lands
    /// at the start of the next column's first line, Up at the end of the
    /// last line of the column before. `None` when the text runs on below
    /// (above) as usual.
    fn next_column(&self, pos: TextPos, shown: CaretBox, down: bool) -> Option<Moved> {
        let (pos, at) = self.continuation(pos, shown, down)?;
        let jumped = at.page == shown.page
            && if down {
                self.on_its_line(at).top < shown.top - SAME_LINE
            } else {
                self.on_its_line(at).top > shown.top + SAME_LINE
            };
        jumped.then_some(Moved { pos, at: Some(at) })
    }

    /// Page Up and Page Down: the place in the body's text on the page
    /// before or after `shown`'s, on the line nearest the caret's height,
    /// nearest to `goal` across. Pages with no text are passed over.
    fn next_page(&self, shown: CaretBox, down: bool, goal: f64) -> Option<Moved> {
        let mut page = shown.page;
        loop {
            page = if down { page + 1 } else { page.checked_sub(1)? };
            if page >= self.page_hashes.len() {
                return None;
            }
            let letters: Vec<Letter> = self
                .letters(page)
                .into_iter()
                .filter(|l| self.flow(l.run) == Some(Flow::Body))
                .collect();
            let Some(top) = letters
                .iter()
                .map(|l| l.line)
                .min_by(|a, b| (a - shown.top).abs().total_cmp(&(b - shown.top).abs()))
            else {
                continue;
            };
            let line: Vec<Letter> = letters
                .into_iter()
                .filter(|l| l.on_line(page, top))
                .collect();
            return closest_on_line(&line, goal);
        }
    }

    /// The caret's box with its line's top (see [`Letter::line`]) for its own.
    fn on_its_line(&self, shown: CaretBox) -> CaretBox {
        let same = |a: f64, b: f64| (a - b).abs() < SAME_LINE;
        let letters = self.letters(shown.page);
        let beside = letters
            .iter()
            .filter(|l| same(l.top, shown.top) && same(l.bottom, shown.bottom))
            .min_by(|a, b| {
                let far = |l: &Letter| super::axis_distance(shown.x, l.left, l.right);
                far(a).total_cmp(&far(b))
            });
        CaretBox {
            top: beside.map_or(shown.top, |l| l.line),
            ..shown
        }
    }

    /// The letters of the document's own text on `page`.
    fn letters(&self, page: usize) -> Vec<Letter> {
        let runs = self.runs();
        let mut out: Vec<Letter> = Vec::new();
        // The line the last letter is on, from its top to its bottom.
        let mut line = (0.0, 0.0);
        let Some(p) = self.document.as_ref().and_then(|d| d.pages().get(page)) else {
            return out;
        };
        for_each_glyph(&p.frame, Transform::identity(), &mut |g: PlacedGlyph| {
            if let Some(run) = runs.run(g.span, page) {
                // An empty line's letter is no text: it has no length.
                let size = self.text.run_len(run).unwrap_or(0);
                let at = g.at.min(size);
                let last = out.last().copied();
                let goes_on = last.filter(|l| {
                    share_a_line(line, (g.top, g.bottom))
                        && (l.run == run || self.same_text_line(l.run, run))
                });
                line = match goes_on {
                    Some(_) => (line.0.min(g.top), line.1.max(g.bottom)),
                    None => (g.top, g.bottom),
                };
                out.push(Letter {
                    page,
                    run,
                    at,
                    len: g.len.min(size - at),
                    left: g.left,
                    right: g.right,
                    top: g.top,
                    bottom: g.bottom,
                    line: goes_on.map_or(g.top, |l| l.line),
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

    /// Whether `pos` falls inside a laid-out letter, not at its edge.
    fn inside_letter(&self, pos: TextPos) -> bool {
        let stops = self.stops(pos.run);
        let (Some(&first), Some(&last)) = (stops.first(), stops.last()) else {
            return false;
        };
        first < pos.offset && pos.offset < last && !stops.contains(&pos.offset)
    }

    /// Whether the letter at `pos` (or, at a text's end, the one before
    /// it) is set right to left.
    fn rtl_at(&self, pos: TextPos) -> bool {
        let letters: Vec<Letter> = self
            .run_pages(pos.run)
            .flat_map(|page| self.letters(page))
            .filter(|l| l.run == pos.run)
            .collect();
        letters
            .iter()
            .find(|l| l.at <= pos.offset && pos.offset < l.at + l.len)
            .or_else(|| letters.iter().find(|l| l.at + l.len == pos.offset))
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

/// Whether a letter from `b.0` down to `b.1` is on the line that so far
/// reaches from `a.0` to `a.1`: raised, lowered and smaller ones are.
fn share_a_line(a: (f64, f64), b: (f64, f64)) -> bool {
    let (tall, short) = {
        let (a, b) = (a.1 - a.0, b.1 - b.0);
        (a.max(b), a.min(b))
    };
    let shared = a.1.min(b.1) - a.0.max(b.0);
    shared > short / 2.0 && tall < short * TALL
}

/// Whether a line of text runs right to left: its text starts on the
/// right (a line of one letter goes by that letter).
fn line_is_rtl(line: &[Letter]) -> bool {
    let first = line.iter().min_by_key(|l| (l.run, l.at));
    let last = line.iter().max_by_key(|l| (l.run, l.at));
    match (first, last) {
        (Some(a), Some(b)) if (a.run, a.at) != (b.run, b.at) => a.left > b.left,
        (Some(a), _) => a.rtl,
        _ => false,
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
