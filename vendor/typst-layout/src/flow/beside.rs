//! DocuGrid patch: text beside a picture (see `DOCUGRID-PATCH.md`).
//!
//! `#place(left, ..) <dg-wrap-G-C>` puts something at the left or right edge
//! without taking room in the flow, as Typst does; here the text that follows
//! is set narrower until it is past its foot. [`Wrap`] is what the collector
//! knows about it while it goes through the children after it.

use typst_library::diag::SourceResult;
use typst_library::engine::Engine;
use typst_library::foundations::{Label, Packed, Resolve, Smart, StyleChain};
use typst_library::introspection::Locator;
use typst_library::layout::{
    Abs, BlockBody, BlockElem, Fragment, Frame, Length, Point, Region, Regions, Rel, Sizing,
};
use typst_library::model::{EnumElem, ListElem, ParElem};

use super::block::{layout_multi_block, layout_single_block};
use crate::inline::LinesBeside;

/// Room taken at one side of the top of a flow.
#[derive(Debug, Copy, Clone, PartialEq, Hash)]
pub struct Beside {
    /// At the left; else at the right.
    pub left: bool,
    /// How much narrower the text beside it is.
    pub width: Abs,
    /// What starts higher up than this is narrower.
    pub height: Abs,
    /// How much of `height` is below the foot of what stands there.
    pub clearance: Abs,
}

impl Beside {
    /// How many of these lines, one below the other, start beside it.
    fn lines(&self, lines: &[Frame], leading: Abs) -> usize {
        let mut top = Abs::zero();
        let mut count = 0;
        for line in lines {
            if !self.reaches(top) {
                break;
            }
            top += line.height() + leading;
            count += 1;
        }
        count
    }

    /// Whether it goes on below `top`.
    fn reaches(&self, top: Abs) -> bool {
        !top.fits(self.height)
    }
}

/// The gap at the side and below in the label `dg-wrap-G-C`, which has them in
/// tenths of a millimetre.
pub fn wrap_label(label: Label) -> Option<(Abs, Abs)> {
    let label = label.resolve();
    let name = label.as_str();
    let sizes = name.strip_prefix("dg-wrap-").or_else(|| name.strip_prefix("dg-side-"))?;
    let (gap, clearance) = sizes.split_once('-')?;
    let tenths = |s: &str| s.parse::<u16>().ok().map(|n| Abs::mm(f64::from(n) / 10.0));
    Some((tenths(gap)?, tenths(clearance)?))
}

/// Whether what has this label is a box that stands beside the block above it
/// and is read after it: `dg-side-G-C`, with a [`starts_side`] mark before that
/// block.
pub fn is_side(label: Label) -> bool {
    label.resolve().as_str().starts_with("dg-side-")
}

/// The label of the mark before the block that the next box stands beside.
pub fn starts_side(label: Label) -> bool {
    label.resolve().as_str() == "dg-side-start"
}

/// The label of a mark before what has to start below the picture.
pub fn ends_wrap(label: Label) -> bool {
    label.resolve().as_str() == "dg-wrap-end"
}

/// Where the collector is beside a picture.
pub struct Wrap {
    /// What is left of it below the last child.
    pub beside: Beside,
    /// The weak spacing after the last child, as the distributor will keep it.
    weak: Option<(Abs, u8)>,
    /// Whether anything stands beside it yet. Weak spacing before that is
    /// dropped, or moves the picture too.
    started: bool,
    /// Whether the picture is in a flow around this one, which then sees to
    /// what comes below it.
    pub outer: bool,
}

impl Wrap {
    pub fn new(beside: Beside, outer: bool) -> Self {
        Self { beside, weak: None, started: false, outer }
    }

    /// Counts spacing, collapsed as in `Distributor::rel`.
    pub fn space(&mut self, amount: Abs, weakness: u8) {
        let taken = match (weakness, self.weak) {
            (0, _) => amount,
            _ if !self.started => return,
            (_, None) => {
                self.weak = Some((amount, weakness));
                amount
            }
            (_, Some((before, w))) => {
                if weakness > w || (weakness == w && amount <= before) {
                    return;
                }
                self.weak = Some((amount, weakness));
                amount - before
            }
        };
        self.beside.height -= taken;
    }

    /// Counts a line or block.
    pub fn frame(&mut self, height: Abs) {
        self.beside.height -= height;
        self.weak = None;
        self.started = true;
    }

    /// The room left down to the picture's foot.
    pub fn to_foot(&self) -> Abs {
        (self.beside.height - self.beside.clearance).max(Abs::zero())
    }
}

/// The lines of a paragraph or heading, made by `layout`, and how many of them
/// stand beside the picture. Which those are depends on the lines' heights, and
/// the lines on which those are, so it is laid out until both agree.
pub fn lines_beside(
    beside: Option<Beside>,
    leading: Abs,
    mut layout: impl FnMut(Option<LinesBeside>) -> SourceResult<Vec<Frame>>,
) -> SourceResult<(Vec<Frame>, usize)> {
    let Some(b) = beside.filter(|b| b.reaches(Abs::zero())) else {
        return Ok((layout(None)?, 0));
    };
    let mut count = usize::MAX;
    let mut tries = 0;
    loop {
        let lines = layout(Some(LinesBeside { count, left: b.left, width: b.width }))?;
        let actual = b.lines(&lines, leading);
        let narrow = count.min(lines.len());
        // It may go back and forth between two; then one line more is narrow
        // than needs to be.
        if actual == narrow || (tries >= 3 && actual < narrow) || tries >= 6 {
            return Ok((lines, narrow));
        }
        count = actual;
        tries += 1;
    }
}

/// Whether the text of a block goes around the picture by itself: it is as
/// wide as the flow and draws nothing. Any other block is made narrower.
pub fn flows_around(elem: &Packed<BlockElem>, styles: StyleChain) -> bool {
    let full = match elem.width.get(styles) {
        Smart::Auto => true,
        Smart::Custom(width) => width == Rel::one(),
    };
    full && matches!(elem.height.get(styles), Sizing::Auto)
        && matches!(elem.body.get_ref(styles), Some(BlockBody::Content(_)))
        && elem.fill.get_ref(styles).is_none()
        && elem.stroke.resolve(styles).unwrap_or_default().iter().all(Option::is_none)
}

/// As `layout_multi_block`, beside a picture.
pub fn layout_multi_beside(
    elem: &Packed<BlockElem>,
    engine: &mut Engine,
    locator: Locator,
    styles: StyleChain,
    mut regions: Regions,
    beside: Option<Beside>,
) -> SourceResult<Fragment> {
    let Some(b) = beside.filter(|_| !flows_around(elem, styles)) else {
        return layout_multi_block(elem, engine, locator, styles, regions, beside);
    };
    regions.size.x -= b.width;
    let mut fragment = layout_multi_block(elem, engine, locator, styles, regions, None)?;
    for frame in fragment.iter_mut() {
        widen(frame, b);
    }
    Ok(fragment)
}

/// As `layout_single_block`, beside a picture.
pub fn layout_single_beside(
    elem: &Packed<BlockElem>,
    engine: &mut Engine,
    locator: Locator,
    styles: StyleChain,
    mut region: Region,
    beside: Option<Beside>,
) -> SourceResult<Frame> {
    let Some(b) = beside.filter(|_| !flows_around(elem, styles)) else {
        return layout_single_block(elem, engine, locator, styles, region, beside);
    };
    region.size.x -= b.width;
    let mut frame = layout_single_block(elem, engine, locator, styles, region, None)?;
    widen(&mut frame, b);
    Ok(frame)
}

/// Adds the picture's room to the frame of a block that was made narrower.
fn widen(frame: &mut Frame, b: Beside) {
    let mut size = frame.size();
    size.x += b.width;
    if b.left {
        frame.translate(Point::with_x(b.width));
    }
    frame.set_size(size);
}

/// A list, which can be set in two pieces: the items beside the picture and
/// those below it.
#[derive(Clone)]
pub enum AnyList {
    List(Packed<ListElem>),
    Enum(Packed<EnumElem>),
}

impl AnyList {
    pub fn len(&self) -> usize {
        match self {
            Self::List(list) => list.children.len(),
            Self::Enum(list) => list.children.len(),
        }
    }

    /// The space between its items.
    pub fn gutter(&self, styles: StyleChain) -> Abs {
        let (own, tight): (Smart<Length>, bool) = match self {
            Self::List(list) => (list.spacing.get(styles), list.tight.get(styles)),
            Self::Enum(list) => (list.spacing.get(styles), list.tight.get(styles)),
        };
        own.unwrap_or_else(|| {
            if tight { styles.get(ParElem::leading) } else { styles.get(ParElem::spacing) }
        })
        .resolve(styles)
    }

    /// Its first `at` items, as the block a show rule makes of a list.
    pub fn head(&self, at: usize) -> Packed<BlockElem> {
        let mut head = self.clone();
        match &mut head {
            Self::List(list) => list.children.truncate(at),
            Self::Enum(list) => list.children.truncate(at),
        }
        head.block()
    }

    /// The items from `at` on, numbered on.
    pub fn tail(&self, at: usize, styles: StyleChain) -> Packed<BlockElem> {
        let mut tail = self.clone();
        match &mut tail {
            Self::List(list) => {
                list.children.drain(..at);
            }
            Self::Enum(list) => {
                let start = list.start.get(styles).unwrap_or(1);
                let next = list.children.drain(..at).fold(start, |number, item| {
                    item.number.get(styles).unwrap_or(number).saturating_add(1)
                });
                list.start.set(Smart::Custom(next));
            }
        }
        tail.block()
    }

    fn block(self) -> Packed<BlockElem> {
        match self {
            Self::List(list) => {
                let span = list.span();
                Packed::new(BlockElem::multi_layouter(list, crate::lists::layout_list))
                    .spanned(span)
            }
            Self::Enum(list) => {
                let span = list.span();
                Packed::new(BlockElem::multi_layouter(list, crate::lists::layout_enum))
                    .spanned(span)
            }
        }
    }
}
