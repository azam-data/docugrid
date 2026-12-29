//! Free-layout pages (Phase 14).
//!
//! A canvas section draws its pages from frames placed by hand, as for a
//! brochure or a cover. The model keeps two orders apart:
//!
//! * **Layers:** each page's `frames`, from the back to the front. A frame
//!   later in the list is drawn over one before it.
//! * **Reading order:** the section's `blocks`. Every block belongs to one
//!   frame, a frame's blocks stand together in the list, and frames are read
//!   in the order of their blocks. Find, spelling, comments, tracked changes
//!   and the tagged PDF all walk the blocks, so they follow the reading order
//!   with nothing more to do. Shapes have no blocks: they are decoration, left
//!   out of what is read aloud.
//!
//! Text may run on from one frame to the next (Phase 15): the first frame of
//! such a chain names all the blocks, and each later one only the frame it
//! goes on from ([`FrameContent::Linked`]). Where the text breaks is up to the
//! layout, so it is not in the file. A chain is read as a whole, in the place
//! of its first frame.
//!
//! The same [`Frame`] geometry is meant to place boxes beside the text on
//! ordinary pages later in the phase (sidebars, pull quotes).

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::AstError;
use crate::command::Command;
use crate::model::{Block, BlockContent, BlockId, Color, FrameId, Section};

/// Lengths on a canvas are whole tenths of a millimetre, so a file compares
/// and round-trips exactly.
pub const TENTHS_PER_MM: f64 = 10.0;

/// A free-layout section's pages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Canvas {
    /// At least one; the paper is the section's master page's.
    pub pages: Vec<CanvasPage>,
}

/// One free-layout page.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CanvasPage {
    /// From the back to the front.
    #[serde(default)]
    pub frames: Vec<Frame>,
}

/// A box placed on a page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Frame {
    pub id: FrameId,
    /// Where it stands and how large it is.
    pub rect: Rect,
    /// Can't be moved or resized on the screen until unlocked.
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
    /// Background colour; `None` is see-through.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Color>,
    /// Outline; `None` has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<FrameLine>,
    /// Space between the outline and what the frame holds, in tenths of a
    /// millimetre (0 to [`Frame::MAX_INSET`]).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub inset: u16,
    pub content: FrameContent,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if signature
fn is_false(b: &bool) -> bool {
    !*b
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if signature
fn is_zero(v: &u16) -> bool {
    *v == 0
}

/// A rectangle in tenths of a millimetre from the page's top left corner
/// (its trim, not its bleed).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    /// Smallest side: 2 mm.
    pub const MIN_SIDE: i32 = 20;
    /// Largest side: 2 m.
    pub const MAX_SIDE: i32 = 20_000;
    /// How far a frame may stand off the page (into the bleed or beyond, as
    /// for a picture that runs off the edge): 20 cm.
    pub const MAX_OFF: i32 = 2_000;

    /// Whether the two share more than an edge.
    #[must_use]
    pub fn overlaps(&self, other: &Self) -> bool {
        self.x < other.x + other.w
            && other.x < self.x + self.w
            && self.y < other.y + other.h
            && other.y < self.y + self.h
    }

    /// The four numbers in millimetres: x, y, width, height.
    #[must_use]
    pub fn mm(&self) -> [f64; 4] {
        [self.x, self.y, self.w, self.h].map(|v| f64::from(v) / TENTHS_PER_MM)
    }
}

/// A frame's outline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FrameLine {
    pub color: Color,
    /// Thickness in tenths of a millimetre, 1 to [`FrameLine::MAX_WIDTH`].
    pub width: u16,
}

impl FrameLine {
    /// 5 mm.
    pub const MAX_WIDTH: u16 = 50;
}

/// What a frame shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum FrameContent {
    /// Blocks of the section, standing together in its list: text, a
    /// picture, a chart, a table or an equation.
    Blocks { blocks: Vec<BlockId> },
    /// The text of the frame `from` that didn't fit there. `from` holds
    /// blocks or is linked itself, and stands on this page or an earlier one.
    Linked { from: FrameId },
    /// A drawn shape, filled with the frame's fill and outlined with its
    /// line. Decoration: not read aloud.
    Shape { shape: Shape },
}

/// A drawn shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Shape {
    Rectangle,
    RoundedRectangle,
    Ellipse,
    /// From the frame's top left corner to its bottom right one.
    Line,
}

impl Frame {
    /// 2 cm.
    pub const MAX_INSET: u16 = 200;
    /// Most frames on one page.
    pub const MAX_PER_PAGE: usize = 500;

    /// The blocks it names; none for a shape, or a frame that goes on with
    /// another's text.
    #[must_use]
    pub fn blocks(&self) -> &[BlockId] {
        match &self.content {
            FrameContent::Blocks { blocks } => blocks,
            FrameContent::Shape { .. } | FrameContent::Linked { .. } => &[],
        }
    }

    /// Whether it is decoration only.
    #[must_use]
    pub fn is_shape(&self) -> bool {
        matches!(self.content, FrameContent::Shape { .. })
    }

    /// The frame whose text it goes on with.
    #[must_use]
    pub fn linked_from(&self) -> Option<&FrameId> {
        match &self.content {
            FrameContent::Linked { from } => Some(from),
            _ => None,
        }
    }

    /// Width and height inside its inset, in tenths of a millimetre.
    #[must_use]
    pub fn inner(&self) -> (i32, i32) {
        let inset = 2 * i32::from(self.inset);
        ((self.rect.w - inset).max(10), (self.rect.h - inset).max(10))
    }
}

impl Canvas {
    /// Most pages in one free-layout section.
    pub const MAX_PAGES: usize = 100;

    /// Every frame, with its page.
    pub fn frames(&self) -> impl Iterator<Item = (usize, &Frame)> {
        self.pages
            .iter()
            .enumerate()
            .flat_map(|(p, page)| page.frames.iter().map(move |f| (p, f)))
    }

    /// The frame `id`, with its page.
    #[must_use]
    pub fn frame(&self, id: &FrameId) -> Option<(usize, &Frame)> {
        self.frames().find(|(_, f)| &f.id == id)
    }

    /// The frame that goes on with the text of `id`.
    #[must_use]
    pub fn next(&self, id: &FrameId) -> Option<(usize, &Frame)> {
        self.frames().find(|(_, f)| f.linked_from() == Some(id))
    }

    /// The frames that the text beginning in `head` runs through, `head`
    /// first, with their pages: one for a frame without links.
    #[must_use]
    pub fn chain<'a>(&'a self, head: &'a Frame) -> Vec<(usize, &'a Frame)> {
        let mut out: Vec<(usize, &Frame)> = self.frame(&head.id).into_iter().collect();
        while let Some(next) = out.last().and_then(|(_, f)| self.next(&f.id)) {
            // A checked canvas has no rings.
            if out.iter().any(|(_, f)| f.id == next.1.id) {
                break;
            }
            out.push(next);
        }
        out
    }

    /// The frame that names the blocks `frame` shows, and how many links
    /// `frame` is after it.
    #[must_use]
    pub fn head<'a>(&'a self, frame: &'a Frame) -> (&'a Frame, usize) {
        let (mut head, mut links) = (frame, 0);
        while let Some((_, before)) = head.linked_from().and_then(|id| self.frame(id)) {
            // A checked canvas has no rings.
            if links == self.frames().count() {
                break;
            }
            head = before;
            links += 1;
        }
        (head, links)
    }

    /// The frames without `id`, and the blocks that go with it: none while
    /// its text has another frame to run through, which takes its place.
    #[must_use]
    pub fn without_frame(&self, id: &FrameId) -> (Self, Vec<BlockId>) {
        let mut out = self.clone();
        let Some(gone) = self.frame(id).map(|(_, f)| f.content.clone()) else {
            return (out, Vec::new());
        };
        for page in &mut out.pages {
            page.frames.retain(|f| &f.id != id);
        }
        let mut frames = out.pages.iter_mut().flat_map(|p| &mut p.frames);
        match frames.find(|f| f.linked_from() == Some(id)) {
            Some(next) => {
                next.content = gone;
                (out, Vec::new())
            }
            None => match gone {
                FrameContent::Blocks { blocks } => (out, blocks),
                _ => (out, Vec::new()),
            },
        }
    }

    /// The frames with only the blocks that are `kept`: a frame whose blocks
    /// are all gone goes too, with those its text ran on to, and so do their
    /// places in the layers.
    #[must_use]
    pub fn keeping(&self, kept: impl Fn(&BlockId) -> bool) -> Self {
        let mut out = self.clone();
        for page in &mut out.pages {
            page.frames.retain_mut(|f| match &mut f.content {
                FrameContent::Blocks { blocks } => {
                    blocks.retain(&kept);
                    !blocks.is_empty()
                }
                FrameContent::Shape { .. } | FrameContent::Linked { .. } => true,
            });
        }
        // Each round takes the next frame of the chains that went.
        loop {
            let there: HashSet<FrameId> = out.frames().map(|(_, f)| f.id.clone()).collect();
            for page in &mut out.pages {
                page.frames
                    .retain(|f| f.linked_from().is_none_or(|from| there.contains(from)));
            }
            if out.frames().count() == there.len() {
                return out;
            }
        }
    }

    /// The frame that names `block`, with its page: the first of its chain.
    #[must_use]
    pub fn frame_of(&self, block: &BlockId) -> Option<(usize, &Frame)> {
        self.frames().find(|(_, f)| f.blocks().contains(block))
    }
}

/// Blocks a frame may show. Lists of contents, the index, the reference list
/// and breaks belong to flowing pages.
#[must_use]
pub fn fits_in_frame(block: &Block) -> bool {
    matches!(
        block.content,
        BlockContent::Paragraph { .. }
            | BlockContent::Heading { .. }
            | BlockContent::List { .. }
            | BlockContent::Table { .. }
            | BlockContent::Chart { .. }
            | BlockContent::Equation { .. }
            | BlockContent::Image { .. }
    )
}

impl crate::Document {
    /// The commands that take `gone` out of the frames that show them, to go
    /// with those that remove the blocks: none on ordinary pages.
    #[must_use]
    pub fn frames_without(&self, gone: &[BlockId]) -> Vec<Command> {
        let mut out = Vec::new();
        for section in &self.sections {
            let Some(canvas) = &section.canvas else {
                continue;
            };
            let left = canvas.keeping(|b| !gone.contains(b));
            if left != *canvas {
                out.push(Command::SetCanvas {
                    section: section.id.clone(),
                    canvas: Some(left),
                });
            }
        }
        out
    }
}

fn invalid(at: impl Into<String>, reason: &'static str) -> AstError {
    AstError::Invalid {
        at: at.into(),
        reason,
    }
}

/// Checks a free-layout section's frames against its blocks. `frame_ids`
/// collects the frame ids of the whole document, which must differ.
pub(crate) fn check_canvas(
    at: &str,
    section: &Section,
    canvas: &Canvas,
    frame_ids: &mut HashSet<String>,
) -> Result<(), AstError> {
    let at = format!("{at}.canvas");
    if section.columns.is_some() {
        return Err(invalid(at, "a free-layout section has no text columns"));
    }
    if canvas.pages.is_empty() || canvas.pages.len() > Canvas::MAX_PAGES {
        return Err(invalid(
            format!("{at}.pages"),
            "a free-layout section has 1 to 100 pages",
        ));
    }
    let position: HashMap<&str, usize> = section
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| (b.id.as_str(), i))
        .collect();
    let mut shown = vec![false; section.blocks.len()];
    for (pi, page) in canvas.pages.iter().enumerate() {
        if page.frames.len() > Frame::MAX_PER_PAGE {
            return Err(AstError::Limit("too many frames on a page"));
        }
        for (fi, f) in page.frames.iter().enumerate() {
            let at = format!("{at}.pages[{pi}].frames[{fi}]");
            if !frame_ids.insert(f.id.to_string()) {
                return Err(AstError::DuplicateId(f.id.to_string()));
            }
            check_rect(&at, &f.rect)?;
            if f.inset > Frame::MAX_INSET {
                return Err(invalid(format!("{at}.inset"), "the inset is 0 to 20 mm"));
            }
            if let Some(l) = &f.line
                && !(1..=FrameLine::MAX_WIDTH).contains(&l.width)
            {
                return Err(invalid(
                    format!("{at}.line.width"),
                    "a frame's line is 0.1 to 5 mm thick",
                ));
            }
            let FrameContent::Blocks { blocks } = &f.content else {
                continue;
            };
            if blocks.is_empty() {
                return Err(invalid(
                    format!("{at}.content"),
                    "a frame shows at least one block",
                ));
            }
            let mut last = None;
            for b in blocks {
                let Some(&i) = position.get(b.as_str()) else {
                    return Err(AstError::UnknownBlock(b.to_string()));
                };
                if shown[i] {
                    return Err(invalid(
                        format!("{at}.content"),
                        "a block is shown by one frame only",
                    ));
                }
                if last.is_some_and(|l| i != l + 1) {
                    return Err(invalid(
                        format!("{at}.content"),
                        "a frame's blocks stand together, in reading order",
                    ));
                }
                if !fits_in_frame(&section.blocks[i]) {
                    return Err(invalid(
                        format!("{at}.content"),
                        "this kind of block can't be put in a frame",
                    ));
                }
                shown[i] = true;
                last = Some(i);
            }
        }
    }
    if let Some(i) = shown.iter().position(|s| !s) {
        return Err(invalid(
            format!("{at}: block {}", section.blocks[i].id),
            "every block of a free-layout section is in a frame",
        ));
    }
    check_links(&at, canvas)
}

/// Checks that the links between frames make chains: each starts at a frame
/// with blocks, doesn't fork, and runs from page to page forwards.
fn check_links(at: &str, canvas: &Canvas) -> Result<(), AstError> {
    let known: HashMap<&FrameId, (usize, &Frame)> =
        canvas.frames().map(|(p, f)| (&f.id, (p, f))).collect();
    let mut next: HashMap<&FrameId, &FrameId> = HashMap::new();
    let mut heads = Vec::new();
    let mut linked = 0;
    for (page, f) in canvas.frames() {
        let Some(from) = f.linked_from() else {
            if !f.is_shape() {
                heads.push(&f.id);
            }
            continue;
        };
        linked += 1;
        let refuse = |reason| Err(invalid(format!("{at}: frame {}", f.id), reason));
        match known.get(from) {
            None => return refuse("it goes on from a frame that is not in its section"),
            Some((_, before)) if before.is_shape() => {
                return refuse("it goes on from a shape, which has no text");
            }
            Some((earlier, _)) if *earlier > page => {
                return refuse("text runs on to a frame on the same page or a later one");
            }
            Some(_) => {}
        }
        if next.insert(from, &f.id).is_some() {
            return refuse("a frame's text runs on to one other frame only");
        }
    }
    let reached: usize = heads
        .into_iter()
        .map(|head| std::iter::successors(next.get(head), |id| next.get(*id)).count())
        .sum();
    if reached != linked {
        return Err(invalid(at, "linked frames go round in a ring"));
    }
    Ok(())
}

/// Checks every free-layout section of `doc` (after a transaction).
pub(crate) fn check_canvases(doc: &crate::Document) -> Result<(), AstError> {
    let mut ids = HashSet::new();
    for (si, s) in doc.sections.iter().enumerate() {
        if let Some(canvas) = &s.canvas {
            check_canvas(&format!("sections[{si}]"), s, canvas, &mut ids)?;
        }
    }
    Ok(())
}

fn check_rect(at: &str, r: &Rect) -> Result<(), AstError> {
    let side = Rect::MIN_SIDE..=Rect::MAX_SIDE;
    // A line may be flat one way.
    if !(side.contains(&r.w) || r.w == 0)
        || !(side.contains(&r.h) || r.h == 0)
        || (r.w == 0 && r.h == 0)
    {
        return Err(invalid(
            format!("{at}.rect"),
            "a frame is 2 mm to 2 m wide and high",
        ));
    }
    let off = -Rect::MAX_OFF..=Rect::MAX_SIDE;
    if !off.contains(&r.x) || !off.contains(&r.y) {
        return Err(invalid(
            format!("{at}.rect"),
            "a frame stands at most 20 cm off the page",
        ));
    }
    Ok(())
}

/// The order a page's frames are written out in. A tagged PDF is read in
/// the order its content is written, and drawn in that order too, so the
/// two orders have to be reconciled:
///
/// * frames that hold blocks are written in reading order, always, and those
///   of a chain one after another;
/// * a shape goes where it is drawn over the frames below it that it
///   overlaps and under those above it, when it can.
///
/// `clashes` names the overlapping pairs whose layers say one thing and the
/// reading order another: the reading order wins, so the frame read first is
/// drawn underneath.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DrawPlan {
    /// Indexes into the page's `frames`.
    pub order: Vec<usize>,
    pub clashes: Vec<(FrameId, FrameId)>,
}

impl Canvas {
    /// See [`DrawPlan`]. `reading` gives a block's place in the section's
    /// list.
    #[must_use]
    pub fn draw_plan(&self, page: usize, reading: impl Fn(&BlockId) -> usize) -> DrawPlan {
        self.pages[page].draw_plan(|frame| {
            let (head, links) = self.head(frame);
            (head.blocks().first().map_or(usize::MAX, &reading), links)
        })
    }
}

impl CanvasPage {
    /// `reading` gives a frame's place among all that is read: its chain's,
    /// and its own in the chain.
    fn draw_plan(&self, reading: impl Fn(&Frame) -> (usize, usize)) -> DrawPlan {
        let frames = &self.frames;
        // Frames holding blocks, in reading order (layer index).
        let mut content: Vec<usize> = (0..frames.len())
            .filter(|&i| !frames[i].is_shape())
            .collect();
        content.sort_by_key(|&i| reading(&frames[i]));
        let mut clashes = Vec::new();
        for (a, &i) in content.iter().enumerate() {
            for &j in &content[a + 1..] {
                // i is read before j, so it is drawn first, underneath.
                if i > j && frames[i].rect.overlaps(&frames[j].rect) {
                    clashes.push((frames[i].id.clone(), frames[j].id.clone()));
                }
            }
        }
        // Each shape's slot: how many content frames are written before it.
        let mut slots: Vec<(usize, usize)> = Vec::new(); // (slot, layer index)
        for s in (0..frames.len()).filter(|&i| frames[i].is_shape()) {
            let rect = &frames[s].rect;
            let mut lo = 0;
            let mut hi = content.len();
            for (k, &c) in content.iter().enumerate() {
                if frames[c].rect.overlaps(rect) {
                    if c < s {
                        lo = lo.max(k + 1);
                    } else {
                        hi = hi.min(k);
                    }
                }
            }
            // Over the shapes below it that it overlaps.
            for &(slot, other) in &slots {
                if frames[other].rect.overlaps(rect) {
                    lo = lo.max(slot);
                }
            }
            if lo > hi {
                // It can't be both over and under: it stays under the text
                // so the text can be read, and the clash is named.
                if let Some(&c) = content.get(hi) {
                    clashes.push((frames[c].id.clone(), frames[s].id.clone()));
                }
                lo = hi;
            }
            slots.push((lo, s));
        }
        let mut order = Vec::with_capacity(frames.len());
        for k in 0..=content.len() {
            order.extend(slots.iter().filter(|(slot, _)| *slot == k).map(|(_, s)| *s));
            if let Some(&c) = content.get(k) {
                order.push(c);
            }
        }
        DrawPlan { order, clashes }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn frame(id: &str, x: i32, y: i32, w: i32, h: i32, blocks: &[&str]) -> Frame {
        Frame {
            id: FrameId::new(id).unwrap(),
            rect: Rect { x, y, w, h },
            locked: false,
            fill: None,
            line: None,
            inset: 0,
            content: if blocks.is_empty() {
                FrameContent::Shape {
                    shape: Shape::Rectangle,
                }
            } else {
                FrameContent::Blocks {
                    blocks: blocks.iter().map(|b| BlockId::new(*b).unwrap()).collect(),
                }
            },
        }
    }

    fn reading(b: &BlockId) -> usize {
        b.as_str()[1..].parse().unwrap()
    }

    fn ids(page: &CanvasPage, plan: &DrawPlan) -> Vec<String> {
        plan.order
            .iter()
            .map(|&i| page.frames[i].id.to_string())
            .collect()
    }

    fn plan_of(page: &CanvasPage) -> DrawPlan {
        let pages = vec![page.clone()];
        Canvas { pages }.draw_plan(0, reading)
    }

    fn linked(id: &str, from: &str) -> Frame {
        let from = FrameId::new(from).unwrap();
        Frame {
            content: FrameContent::Linked { from },
            ..frame(id, 0, 0, 100, 100, &[])
        }
    }

    fn canvas(pages: &[&[Frame]]) -> Canvas {
        let page = |frames: &&[Frame]| CanvasPage {
            frames: frames.to_vec(),
        };
        Canvas {
            pages: pages.iter().map(page).collect(),
        }
    }

    fn names(canvas: &Canvas) -> Vec<&str> {
        canvas.frames().map(|(_, f)| f.id.as_str()).collect()
    }

    #[test]
    fn a_chain_is_drawn_in_its_order_at_its_first_frames_place() {
        let page = CanvasPage {
            frames: vec![
                linked("a3", "a2"),
                frame("b", 0, 0, 100, 100, &["b2"]),
                linked("a2", "a1"),
                frame("a1", 0, 0, 100, 100, &["b1"]),
            ],
        };
        assert_eq!(ids(&page, &plan_of(&page)), ["a1", "a2", "a3", "b"]);
        let canvas = canvas(&[&page.frames]);
        let chain = canvas.chain(&page.frames[3]);
        let chain: Vec<&str> = chain.iter().map(|(_, f)| f.id.as_str()).collect();
        assert_eq!(chain, ["a1", "a2", "a3"]);
    }

    #[test]
    fn links_make_chains_only() {
        let a = || frame("a", 0, 0, 100, 100, &["b1"]);
        let shape = || frame("s", 0, 0, 100, 100, &[]);
        let check = |pages: &[&[Frame]]| check_links("canvas", &canvas(pages));
        assert!(check(&[&[linked("b", "a"), a()], &[linked("c", "b")]]).is_ok());
        for (pages, says) in [
            (vec![vec![a(), linked("b", "none")]], "not in its section"),
            (vec![vec![shape(), linked("b", "s")]], "shape"),
            (vec![vec![linked("b", "a")], vec![a()]], "later one"),
            (
                vec![vec![a(), linked("b", "a"), linked("c", "a")]],
                "one other",
            ),
            (vec![vec![a(), linked("b", "c"), linked("c", "b")]], "ring"),
        ] {
            let pages: Vec<&[Frame]> = pages.iter().map(Vec::as_slice).collect();
            let err = check(&pages).unwrap_err().to_string();
            assert!(err.contains(says), "{err}");
        }
    }

    #[test]
    fn text_stays_while_its_chain_has_a_frame() {
        let c = canvas(&[
            &[frame("a", 0, 0, 100, 100, &["b1"]), linked("b", "a")],
            &[linked("c", "b")],
        ]);
        let id = |s: &str| FrameId::new(s).unwrap();
        // A frame in the middle: the next one goes on from the one before.
        let (left, gone) = c.without_frame(&id("b"));
        assert_eq!((names(&left), gone.len()), (vec!["a", "c"], 0));
        assert_eq!(left.pages[1].frames[0].linked_from(), Some(&id("a")));
        // The first one: the next one holds the blocks.
        let (left, gone) = c.without_frame(&id("a"));
        assert_eq!((names(&left), gone.len()), (vec!["b", "c"], 0));
        assert_eq!(left.pages[0].frames[0].blocks().len(), 1);
        // With the text, all its frames go.
        assert!(names(&c.keeping(|_| false)).is_empty());
    }

    #[test]
    fn content_frames_are_written_in_reading_order() {
        let page = CanvasPage {
            frames: vec![
                frame("late", 0, 0, 100, 100, &["b2"]),
                frame("early", 500, 0, 100, 100, &["b1"]),
            ],
        };
        let plan = plan_of(&page);
        assert_eq!(ids(&page, &plan), ["early", "late"]);
        assert!(plan.clashes.is_empty(), "they don't overlap");
    }

    #[test]
    fn a_background_shape_goes_under_the_text_it_backs() {
        let page = CanvasPage {
            frames: vec![
                frame("band", 0, 0, 2100, 500, &[]),
                frame("title", 100, 100, 1000, 200, &["b1"]),
                frame("badge", 900, 150, 300, 300, &[]),
                frame("photo", 0, 600, 2100, 1000, &["b2"]),
            ],
        };
        let plan = plan_of(&page);
        assert_eq!(ids(&page, &plan), ["band", "title", "badge", "photo"]);
        assert!(plan.clashes.is_empty());
    }

    #[test]
    fn overlapping_frames_against_the_reading_order_are_named() {
        // The caption is read first but lies under the picture in layers.
        let page = CanvasPage {
            frames: vec![
                frame("photo", 0, 0, 1000, 1000, &["b2"]),
                frame("caption", 0, 900, 1000, 200, &["b1"]),
            ],
        };
        let plan = plan_of(&page);
        assert_eq!(ids(&page, &plan), ["caption", "photo"]);
        assert_eq!(plan.clashes.len(), 1);
        assert_eq!(plan.clashes[0].0.as_str(), "caption");
    }

    #[test]
    fn a_shape_that_cant_be_both_over_and_under_stays_under() {
        // a (read 2nd) under the shape, the shape under b (read 1st).
        let page = CanvasPage {
            frames: vec![
                frame("a", 0, 0, 500, 500, &["b2"]),
                frame("shape", 0, 0, 500, 500, &[]),
                frame("b", 0, 0, 500, 500, &["b1"]),
            ],
        };
        let plan = plan_of(&page);
        assert_eq!(ids(&page, &plan), ["shape", "b", "a"]);
        assert!(!plan.clashes.is_empty());
    }

    #[test]
    fn rects_touching_at_an_edge_do_not_overlap() {
        let a = Rect {
            x: 0,
            y: 0,
            w: 10,
            h: 10,
        };
        assert!(!a.overlaps(&Rect {
            x: 10,
            y: 0,
            w: 10,
            h: 10
        }));
        assert!(a.overlaps(&Rect {
            x: 9,
            y: 9,
            w: 10,
            h: 10
        }));
        assert_eq!(a.mm(), [0.0, 0.0, 1.0, 1.0]);
    }
}
