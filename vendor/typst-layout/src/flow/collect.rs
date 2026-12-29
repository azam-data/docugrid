use std::borrow::Cow;
use std::cell::{LazyCell, RefCell};
use std::fmt::{self, Debug, Formatter};
use std::hash::Hash;

use bumpalo::Bump;
use bumpalo::boxed::Box as BumpBox;
use comemo::{Track, Tracked, TrackedMut};
use typst_library::diag::{SourceResult, bail, warning};
use typst_library::engine::{Engine, Route, Sink, Traced};
use typst_library::foundations::{Packed, Resolve, Smart, StyleChain};
use typst_library::introspection::{
    Introspector, Location, Locator, LocatorLink, SplitLocator, Tag, TagElem,
};
use typst_library::layout::{
    Abs, AlignElem, Alignment, Axes, BlockElem, ColbreakElem, FixedAlignment, FlushElem,
    Fr, Fragment, Frame, FrameParent, Inherit, PagebreakElem, PlaceElem, PlacementScope,
    Ratio, Region, Regions, Rel, Size, Sizing, Spacing, VElem,
};
use typst_library::model::{EnumElem, ListElem, ParElem};
use typst_library::routines::Pair;
use typst_library::text::TextElem;
use typst_library::{Library, World};
use typst_utils::{LazyHash, Numeric, Protected, SliceExt};

use super::FlowMode;
use super::beside::{
    AnyList, Beside, Wrap, ends_wrap, flows_around, is_side, layout_multi_beside,
    layout_single_beside, lines_beside, starts_side, wrap_label,
};
use crate::inline::ParSituation;
use crate::modifiers::layout_and_modify;

/// Collects all elements of the flow into prepared children. These are much
/// simpler to handle than the raw elements.
#[typst_macros::time]
#[allow(clippy::too_many_arguments)]
pub fn collect<'a>(
    engine: &mut Engine,
    bump: &'a Bump,
    children: &[Pair<'a>],
    locator: Locator<'a>,
    base: Size,
    expand: bool,
    mode: FlowMode,
    beside: Option<Beside>,
) -> SourceResult<Vec<Child<'a>>> {
    Collector {
        engine,
        bump,
        children,
        locator: locator.split(),
        base,
        expand,
        output: Vec::with_capacity(children.len()),
        par_situation: ParSituation::First,
        wrap: beside.map(|b| Wrap::new(b, true)),
        list: None,
        side: None,
    }
    .run(mode)
}

/// State for collection.
struct Collector<'a, 'x, 'y> {
    engine: &'x mut Engine<'y>,
    bump: &'a Bump,
    children: &'x [Pair<'a>],
    base: Size,
    expand: bool,
    locator: SplitLocator<'a>,
    output: Vec<Child<'a>>,
    par_situation: ParSituation,
    /// DocuGrid patch: the picture the next children stand beside.
    wrap: Option<Wrap>,
    /// DocuGrid patch: the list whose block comes next.
    list: Option<AnyList>,
    /// DocuGrid patch: the child that already stands beside the block above it.
    side: Option<usize>,
}

impl<'a> Collector<'a, '_, '_> {
    /// Perform the collection.
    fn run(self, mode: FlowMode) -> SourceResult<Vec<Child<'a>>> {
        match mode {
            FlowMode::Root | FlowMode::Block => self.run_block(),
            FlowMode::Inline => self.run_inline(),
        }
    }

    /// Perform collection for block-level children.
    fn run_block(mut self) -> SourceResult<Vec<Child<'a>>> {
        for (i, &(child, styles)) in self.children.iter().enumerate() {
            if self.side == Some(i) {
                continue;
            }
            if let Some(elem) = child.to_packed::<TagElem>() {
                self.tag(&elem.tag);
                if let Tag::Start(elem, _) = &elem.tag
                    && elem.label().is_some_and(starts_side)
                {
                    self.side_ahead(i + 1)?;
                }
            } else if let Some(elem) = child.to_packed::<VElem>() {
                self.v(elem, styles);
            } else if let Some(elem) = child.to_packed::<ParElem>() {
                self.par(elem, styles)?;
            } else if let Some(elem) = child.to_packed::<BlockElem>() {
                self.block(elem, styles)?;
            } else if let Some(elem) = child.to_packed::<PlaceElem>() {
                // DocuGrid patch: a box too tall to stand beside the text is
                // set among it, and goes on from page to page.
                if !self.place(elem, styles)?
                    && let Some(block) = elem.body.to_packed::<BlockElem>()
                {
                    self.end_wrap();
                    self.block(block, styles)?;
                }
            } else if child.is::<FlushElem>() {
                self.output.push(Child::Flush);
            } else if let Some(elem) = child.to_packed::<ColbreakElem>() {
                self.output.push(Child::Break(elem.weak.get(styles)));
                self.par_situation = ParSituation::First;
            } else if child.is::<PagebreakElem>() {
                bail!(
                    child.span(), "pagebreaks are not allowed inside of containers";
                    hint: "try using a `#colbreak()` instead";
                );
            } else {
                self.engine.sink.warn(warning!(
                    child.span(),
                    "{} was ignored during paged export",
                    child.func().name(),
                ));
            }
        }

        if self.wrap.as_ref().is_some_and(|w| !w.outer) {
            self.end_wrap();
        }

        Ok(self.output)
    }

    /// DocuGrid patch: collects a tag, and notes what it says about text
    /// beside a picture.
    fn tag(&mut self, tag: &'a Tag) {
        if let Tag::Start(elem, _) = tag {
            if let Some(list) = elem.to_packed::<ListElem>() {
                self.list = Some(AnyList::List(list.clone()));
            } else if let Some(list) = elem.to_packed::<EnumElem>() {
                self.list = Some(AnyList::Enum(list.clone()));
            } else if elem.label().is_some_and(ends_wrap) {
                self.end_wrap();
            }
        }
        self.output.push(Child::Tag(tag));
    }

    /// DocuGrid patch: sets the next box among the children from `from` on here,
    /// so that the block before it goes around it. Its tags stay where it is
    /// written, and it is read there (`PlacedChild::layout`).
    fn side_ahead(&mut self, from: usize) -> SourceResult<()> {
        let children = self.children;
        let found = children[from..].iter().enumerate().find_map(|(i, &(child, styles))| {
            let elem = child.to_packed::<PlaceElem>()?;
            elem.label().is_some_and(is_side).then_some((from + i, elem, styles))
        });
        if let Some((i, elem, styles)) = found
            && self.place(elem, styles)?
        {
            self.side = Some(i);
        }
        Ok(())
    }

    /// DocuGrid patch: goes on below the picture.
    fn end_wrap(&mut self) {
        let Some(wrap) = self.wrap.take() else { return };
        if wrap.beside.height > Abs::zero() {
            self.output.push(Child::Rel(wrap.to_foot().into(), 0));
            // Weak spacing after it stays, as below any block.
            self.output.push(Child::Line(self.boxed(LineChild {
                frame: Frame::soft(Size::zero()),
                align: Axes::splat(FixedAlignment::Start),
                need: Abs::zero(),
            })));
        }
    }

    /// Collects relative spacing.
    fn rel(&mut self, amount: Rel<Abs>, weakness: u8) {
        if let Some(wrap) = &mut self.wrap {
            wrap.space(amount.relative_to(self.base.y), weakness);
        }
        self.output.push(Child::Rel(amount, weakness));
    }

    /// Perform collection for inline-level children.
    fn run_inline(mut self) -> SourceResult<Vec<Child<'a>>> {
        // Extract leading and trailing tags.
        let (start, end) = self.children.split_prefix_suffix(|(c, _)| c.is::<TagElem>());
        let inner = &self.children[start..end];

        // Compute the shared styles.
        let styles = StyleChain::trunk_from_pairs(inner).unwrap_or_default();

        let leading = styles.resolve(ParElem::leading);

        // Layout the lines.
        let (lines, beside) = if let Some(wrap) = &self.wrap {
            let locator = self.locator.next(&());
            lines_beside(Some(wrap.beside), leading, |beside| {
                crate::inline::layout_inline(
                    self.engine,
                    inner,
                    &mut locator.relayout().split(),
                    styles,
                    self.base,
                    self.expand,
                    beside,
                )
                .map(Fragment::into_frames)
            })?
        } else {
            let lines = crate::inline::layout_inline(
                self.engine,
                inner,
                &mut self.locator,
                styles,
                self.base,
                self.expand,
                None,
            )?;
            (lines.into_frames(), 0)
        };

        for (c, _) in &self.children[..start] {
            let elem = c.to_packed::<TagElem>().unwrap();
            self.output.push(Child::Tag(&elem.tag));
        }

        self.lines(lines, leading, styles, 0, beside);

        for (c, _) in &self.children[end..] {
            let elem = c.to_packed::<TagElem>().unwrap();
            self.output.push(Child::Tag(&elem.tag));
        }

        Ok(self.output)
    }

    /// Collect vertical spacing into a relative or fractional child.
    fn v(&mut self, elem: &'a Packed<VElem>, styles: StyleChain<'a>) {
        self.spacing(match elem.amount {
            Spacing::Rel(rel) => {
                Child::Rel(rel.resolve(styles), elem.weak.get(styles) as u8)
            }
            Spacing::Fr(fr) => Child::Fr(fr, elem.weak.get(styles) as u8),
        });
    }

    /// Collects relative or fractional spacing.
    fn spacing(&mut self, child: Child<'a>) {
        match child {
            Child::Rel(amount, weakness) => self.rel(amount, weakness),
            _ => {
                self.end_wrap();
                self.output.push(child);
            }
        }
    }

    /// Collect a paragraph into [`LineChild`]ren. This already performs line
    /// layout since it is not dependent on the concrete regions.
    fn par(
        &mut self,
        elem: &'a Packed<ParElem>,
        styles: StyleChain<'a>,
    ) -> SourceResult<()> {
        let locator = self.locator.next(&elem.span());
        let spacing = elem.spacing.resolve(styles);
        let leading = elem.leading.resolve(styles);

        self.rel(spacing.into(), 4);

        let beside = self.wrap.as_ref().map(|w| w.beside);
        let (lines, beside) = lines_beside(beside, leading, |beside| {
            crate::inline::layout_par(
                elem,
                self.engine,
                locator.relayout(),
                styles,
                self.base,
                self.expand,
                self.par_situation,
                beside,
            )
            .map(Fragment::into_frames)
        })?;

        // DocuGrid patch: the lines beside a large first letter stay with it.
        let drop = elem.label().and_then(crate::inline::drop_cap_lines);
        self.lines(lines, leading, styles, drop.unwrap_or(0), beside);

        self.rel(spacing.into(), 4);
        self.par_situation = ParSituation::Consecutive;

        Ok(())
    }

    /// Collect laid-out lines. The first `beside` are beside a picture.
    fn lines(
        &mut self,
        lines: Vec<Frame>,
        leading: Abs,
        styles: StyleChain<'a>,
        together: usize,
        beside: usize,
    ) {
        let align = styles.resolve(AlignElem::alignment);
        let costs = styles.get(TextElem::costs);

        // Determine whether to prevent widow and orphans.
        let len = lines.len();
        let prevent_orphans =
            costs.orphan() > Ratio::zero() && len >= 2 && !lines[1].is_empty();
        let prevent_widows =
            costs.widow() > Ratio::zero() && len >= 2 && !lines[len - 2].is_empty();
        let prevent_all = len == 3 && prevent_orphans && prevent_widows;

        // Store the heights of lines at the edges because we'll potentially
        // need these later when `lines` is already moved.
        let height_at = |i| lines.get(i).map(Frame::height).unwrap_or_default();
        let front_1 = height_at(0);
        let front_2 = height_at(1);
        let back_2 = height_at(len.saturating_sub(2));
        let back_1 = height_at(len.saturating_sub(1));

        let together: Abs = lines
            .iter()
            .take(together)
            .enumerate()
            .map(|(i, line)| line.height() + if i > 0 { leading } else { Abs::zero() })
            .sum();

        for (i, frame) in lines.into_iter().enumerate() {
            if i > 0 {
                self.rel(leading.into(), 5);
            }

            // To prevent widows and orphans, we require enough space for
            // - all lines if it's just three
            // - the first two lines if we're at the first line
            // - the last two lines if we're at the second to last line
            // - only their own beside a picture, or they would leave it
            let need = if i < beside {
                frame.height()
            } else if prevent_all && i == 0 {
                front_1 + leading + front_2 + leading + back_1
            } else if prevent_orphans && i == 0 {
                front_1 + leading + front_2
            } else if prevent_widows && i >= 2 && i + 2 == len {
                back_2 + leading + back_1
            } else {
                frame.height()
            };
            let need = if i == 0 { need.max(together) } else { need };

            if let Some(wrap) = &mut self.wrap {
                wrap.frame(frame.height());
            }
            self.output
                .push(Child::Line(self.boxed(LineChild { frame, align, need })));
        }
    }

    /// Collect a block into a [`SingleChild`] or [`MultiChild`] depending on
    /// whether it is breakable.
    fn block(
        &mut self,
        elem: &'a Packed<BlockElem>,
        styles: StyleChain<'a>,
    ) -> SourceResult<()> {
        let locator = self.locator.next(&elem.span());
        let align = styles.resolve(AlignElem::alignment);
        let alone = self.children.len() == 1;
        let sticky = elem.sticky.get(styles);
        let breakable = elem.breakable.get(styles);
        let fr = match elem.height.get(styles) {
            Sizing::Fr(fr) => Some(fr),
            _ => None,
        };

        let fallback = LazyCell::new(|| styles.resolve(ParElem::spacing));
        let spacing = |amount| match amount {
            Smart::Auto => Child::Rel((*fallback).into(), 4),
            Smart::Custom(Spacing::Rel(rel)) => Child::Rel(rel.resolve(styles), 3),
            Smart::Custom(Spacing::Fr(fr)) => Child::Fr(fr, 2),
        };

        self.spacing(spacing(elem.above.get(styles)));

        if fr.is_some() {
            self.end_wrap();
        }
        if self.wrap.is_some() && self.beside(elem, styles, &locator)? {
            self.spacing(spacing(elem.below.get(styles)));
            self.par_situation = ParSituation::Other;
            return Ok(());
        }
        if self.wrap.is_some() {
            // The space above it counts from the picture's foot.
            self.end_wrap();
            self.spacing(spacing(elem.above.get(styles)));
        }

        if !breakable || fr.is_some() {
            self.output.push(Child::Single(self.boxed(SingleChild {
                align,
                sticky,
                alone,
                fr,
                beside: None,
                elem: Cow::Borrowed(elem),
                styles,
                locator,
                cell: CachedCell::new(),
            })));
        } else {
            self.output.push(Child::Multi(self.boxed(MultiChild {
                align,
                sticky,
                alone,
                beside: None,
                elem: Cow::Borrowed(elem),
                styles,
                locator,
                cell: CachedCell::new(),
            })));
        };

        self.spacing(spacing(elem.below.get(styles)));
        self.par_situation = ParSituation::Other;
        Ok(())
    }

    /// DocuGrid patch: sets a block beside the picture. A block whose text
    /// goes around it by itself always can, another when it is no taller than
    /// what is left of the picture; the items of a list, as far as they start
    /// beside it. Returns whether it did.
    fn beside(
        &mut self,
        elem: &'a Packed<BlockElem>,
        styles: StyleChain<'a>,
        locator: &Locator<'a>,
    ) -> SourceResult<bool> {
        let list = self.list.take();
        let Some(beside) = self.wrap.as_ref().map(|w| w.beside) else {
            return Ok(false);
        };
        if beside.height <= Abs::zero() {
            // Past it.
            self.wrap = None;
            return Ok(false);
        }
        let around = flows_around(elem, styles);
        let whole = self.multi(Cow::Borrowed(elem), styles, locator, Some(beside));
        let height = self.height(&whole)?;
        if around || height <= beside.height {
            self.push_beside(whole, height);
            return Ok(true);
        }
        let Some(list) = list else { return Ok(false) };
        let gutter = list.gutter(styles);
        for at in 1..list.len() {
            let head =
                self.multi(Cow::Owned(list.head(at)), styles, locator, Some(beside));
            let height = self.height(&head)?;
            if height + gutter < beside.height {
                continue;
            }
            self.push_beside(head, height);
            self.rel(gutter.into(), 3);
            self.wrap = None;
            let tail = Cow::Owned(list.tail(at, styles));
            let locator = self.locator.next(&());
            let tail = self.multi(tail, styles, &locator, None);
            self.output.push(Child::Multi(self.boxed(tail)));
            return Ok(true);
        }
        self.push_beside(whole, height);
        Ok(true)
    }

    /// Collects a block beside the picture, whose height is known.
    fn push_beside(&mut self, block: MultiChild<'a>, height: Abs) {
        if let Some(wrap) = &mut self.wrap {
            wrap.frame(height);
        }
        let breakable = block.elem.breakable.get(block.styles);
        self.output.push(if breakable {
            Child::Multi(self.boxed(block))
        } else {
            let MultiChild { align, sticky, alone, beside, elem, styles, locator, .. } =
                block;
            Child::Single(self.boxed(SingleChild {
                align,
                sticky,
                alone,
                fr: None,
                beside,
                elem,
                styles,
                locator,
                cell: CachedCell::new(),
            }))
        });
    }

    /// A breakable block.
    fn multi(
        &self,
        elem: Cow<'a, Packed<BlockElem>>,
        styles: StyleChain<'a>,
        locator: &Locator<'a>,
        beside: Option<Beside>,
    ) -> MultiChild<'a> {
        MultiChild {
            align: styles.resolve(AlignElem::alignment),
            sticky: elem.sticky.get(styles),
            alone: self.children.len() == 1,
            beside,
            elem,
            styles,
            locator: locator.relayout(),
            cell: CachedCell::new(),
        }
    }

    /// How tall a block is where no page ends.
    fn height(&mut self, block: &MultiChild<'a>) -> SourceResult<Abs> {
        let region = Region::new(
            Size::new(self.base.x, Abs::inf()),
            Axes::new(self.expand, false),
        );
        let fragment = block.layout_full(self.engine, region.into())?;
        Ok(fragment.into_iter().map(|frame| frame.height()).sum())
    }

    /// Collects a placed element into a [`PlacedChild`]. DocuGrid patch: not a
    /// box ([`is_side`]) that is taller than the page; returns whether it did.
    fn place(
        &mut self,
        elem: &'a Packed<PlaceElem>,
        styles: StyleChain<'a>,
    ) -> SourceResult<bool> {
        let alignment = elem.alignment.get(styles);
        let align_x = alignment.map_or(FixedAlignment::Center, |align| {
            align.x().unwrap_or_default().resolve(styles)
        });
        let align_y = alignment.map(|align| align.y().map(|y| y.resolve(styles)));
        let scope = elem.scope.get(styles);
        let float = elem.float.get(styles);

        match (float, align_y) {
            (true, Smart::Custom(None | Some(FixedAlignment::Center))) => bail!(
                elem.span(),
                "vertical floating placement must be `auto`, `top`, or `bottom`"
            ),
            (false, Smart::Auto) => bail!(
                elem.span(),
                "automatic positioning is only available for floating placement";
                hint: "you can enable floating placement with `place(float: true, ..)`";
            ),
            _ => {}
        }

        if !float && scope == PlacementScope::Parent {
            bail!(
                elem.span(),
                "parent-scoped positioning is currently only available for floating placement";
                hint: "you can enable floating placement with `place(float: true, ..)`";
            );
        }

        let locator = self.locator.next(&elem.span());
        let clearance = elem.clearance.resolve(styles);
        let delta = Axes::new(elem.dx.get(styles), elem.dy.get(styles)).resolve(styles);
        let mut placed = PlacedChild {
            align_x,
            align_y,
            scope,
            float,
            clearance,
            delta,
            need: Abs::zero(),
            elem,
            styles,
            locator,
            alignment,
            cell: CachedCell::new(),
        };

        // DocuGrid patch: what follows is set beside it.
        if !float
            && self.base.x.is_finite()
            && let Some((gap, clearance)) = elem.label().and_then(wrap_label)
        {
            let size = placed.layout(self.engine, self.base)?.size();
            // Its frame is never taller than the page, whatever is in it.
            if elem.label().is_some_and(is_side) && size.y >= self.base.y {
                return Ok(false);
            }
            self.end_wrap();
            // As far below what is above it as a block would be.
            self.rel(styles.resolve(ParElem::spacing).into(), 4);
            placed.need = size.y.min(self.base.y);
            let beside = Beside {
                left: align_x == FixedAlignment::Start,
                width: size.x + gap,
                height: placed.need + clearance,
                clearance,
            };
            self.wrap = Some(Wrap::new(beside, false));
        }
        self.output.push(Child::Placed(self.boxed(placed)));

        Ok(true)
    }

    /// Wraps a value in a bump-allocated box to reduce its footprint in the
    /// [`Child`] enum.
    fn boxed<T>(&self, value: T) -> BumpBox<'a, T> {
        BumpBox::new_in(value, self.bump)
    }
}

/// A prepared child in flow layout.
///
/// The larger variants are bump-boxed to keep the enum size down.
#[derive(Debug)]
pub enum Child<'a> {
    /// An introspection tag.
    Tag(&'a Tag),
    /// Relative spacing with a specific weakness level.
    Rel(Rel<Abs>, u8),
    /// Fractional spacing with a specific weakness level.
    Fr(Fr, u8),
    /// An already layouted line of a paragraph.
    Line(BumpBox<'a, LineChild>),
    /// An unbreakable block.
    Single(BumpBox<'a, SingleChild<'a>>),
    /// A breakable block.
    Multi(BumpBox<'a, MultiChild<'a>>),
    /// An absolutely or floatingly placed element.
    Placed(BumpBox<'a, PlacedChild<'a>>),
    /// A place flush.
    Flush,
    /// An explicit column break.
    Break(bool),
}

/// A child that encapsulates a layouted line of a paragraph.
#[derive(Debug)]
pub struct LineChild {
    pub frame: Frame,
    pub align: Axes<FixedAlignment>,
    pub need: Abs,
}

/// A child that encapsulates a prepared unbreakable block.
#[derive(Debug)]
pub struct SingleChild<'a> {
    pub align: Axes<FixedAlignment>,
    pub sticky: bool,
    pub alone: bool,
    pub fr: Option<Fr>,
    /// DocuGrid patch: a picture beside its top.
    beside: Option<Beside>,
    elem: Cow<'a, Packed<BlockElem>>,
    styles: StyleChain<'a>,
    locator: Locator<'a>,
    cell: CachedCell<SourceResult<Frame>>,
}

impl SingleChild<'_> {
    /// Build the child's frame given the region's base size.
    pub fn layout(&self, engine: &mut Engine, region: Region) -> SourceResult<Frame> {
        self.cell.get_or_init(region, |mut region| {
            // Vertical expansion is only kept if this block is the only child.
            region.expand.y &= self.alone;
            layout_single_impl(
                engine.world,
                engine.library,
                engine.introspector.into_raw(),
                engine.traced,
                TrackedMut::reborrow_mut(&mut engine.sink),
                engine.route.track(),
                &self.elem,
                self.locator.track(),
                self.styles,
                region,
                self.beside,
            )
        })
    }
}

/// The cached, internal implementation of [`SingleChild::layout`].
#[comemo::memoize]
#[allow(clippy::too_many_arguments)]
fn layout_single_impl(
    world: Tracked<dyn World + '_>,
    library: &LazyHash<Library>,
    introspector: Tracked<dyn Introspector + '_>,
    traced: Tracked<Traced>,
    sink: TrackedMut<Sink>,
    route: Tracked<Route>,
    elem: &Packed<BlockElem>,
    locator: Tracked<Locator>,
    styles: StyleChain,
    region: Region,
    beside: Option<Beside>,
) -> SourceResult<Frame> {
    let introspector = Protected::from_raw(introspector);
    let link = LocatorLink::new(locator);
    let locator = Locator::link(&link);
    let mut engine = Engine {
        library,
        world,
        introspector,
        traced,
        sink,
        route: Route::extend(route),
    };

    layout_and_modify(styles, |styles| {
        layout_single_beside(elem, &mut engine, locator, styles, region, beside)
    })
}

/// A child that encapsulates a prepared breakable block.
#[derive(Debug)]
pub struct MultiChild<'a> {
    pub align: Axes<FixedAlignment>,
    pub sticky: bool,
    alone: bool,
    /// DocuGrid patch: a picture beside its top.
    beside: Option<Beside>,
    elem: Cow<'a, Packed<BlockElem>>,
    styles: StyleChain<'a>,
    locator: Locator<'a>,
    cell: CachedCell<SourceResult<Fragment>>,
}

impl<'a> MultiChild<'a> {
    /// Build the child's frames given regions.
    pub fn layout<'b>(
        &'b self,
        engine: &mut Engine,
        regions: Regions,
    ) -> SourceResult<(Frame, Option<MultiSpill<'a, 'b>>)> {
        let fragment = self.layout_full(engine, regions)?;
        let exist_non_empty_frame = fragment.iter().any(|f| !f.is_empty());

        // Extract the first frame.
        let mut frames = fragment.into_iter();
        let frame = frames.next().unwrap();

        // If there's more, return a `spill`.
        let mut spill = None;
        if frames.next().is_some() {
            spill = Some(MultiSpill {
                exist_non_empty_frame,
                multi: self,
                full: regions.full,
                first: regions.size.y,
                backlog: vec![],
                min_backlog_len: regions.backlog.len(),
            });
        }

        Ok((frame, spill))
    }

    /// The shared internal implementation of [`Self::layout`] and
    /// [`MultiSpill::layout`].
    fn layout_full(
        &self,
        engine: &mut Engine,
        regions: Regions,
    ) -> SourceResult<Fragment> {
        self.cell.get_or_init(regions, |mut regions| {
            // Vertical expansion is only kept if this block is the only child.
            regions.expand.y &= self.alone;
            layout_multi_impl(
                engine.world,
                engine.library,
                engine.introspector.into_raw(),
                engine.traced,
                TrackedMut::reborrow_mut(&mut engine.sink),
                engine.route.track(),
                &self.elem,
                self.locator.track(),
                self.styles,
                regions,
                self.beside,
            )
        })
    }
}

/// The cached, internal implementation of [`MultiChild::layout_full`].
#[comemo::memoize]
#[allow(clippy::too_many_arguments)]
fn layout_multi_impl(
    world: Tracked<dyn World + '_>,
    library: &LazyHash<Library>,
    introspector: Tracked<dyn Introspector + '_>,
    traced: Tracked<Traced>,
    sink: TrackedMut<Sink>,
    route: Tracked<Route>,
    elem: &Packed<BlockElem>,
    locator: Tracked<Locator>,
    styles: StyleChain,
    regions: Regions,
    beside: Option<Beside>,
) -> SourceResult<Fragment> {
    let introspector = Protected::from_raw(introspector);
    let link = LocatorLink::new(locator);
    let locator = Locator::link(&link);
    let mut engine = Engine {
        library,
        world,
        introspector,
        traced,
        sink,
        route: Route::extend(route),
    };

    layout_and_modify(styles, |styles| {
        layout_multi_beside(elem, &mut engine, locator, styles, regions, beside)
    })
}

/// The spilled remains of a `MultiChild` that broke across two regions.
#[derive(Debug, Clone)]
pub struct MultiSpill<'a, 'b> {
    pub(super) exist_non_empty_frame: bool,
    multi: &'b MultiChild<'a>,
    first: Abs,
    full: Abs,
    backlog: Vec<Abs>,
    min_backlog_len: usize,
}

impl MultiSpill<'_, '_> {
    /// Build the spill's frames given regions.
    pub fn layout(
        mut self,
        engine: &mut Engine,
        regions: Regions,
    ) -> SourceResult<(Frame, Option<Self>)> {
        // The first region becomes unchangeable and committed to our backlog.
        self.backlog.push(regions.size.y);

        // The remaining regions are ephemeral and may be replaced.
        let mut backlog: Vec<_> =
            self.backlog.iter().chain(regions.backlog).copied().collect();

        // Remove unnecessary backlog items to prevent it from growing
        // unnecessarily, changing the region's hash.
        while backlog.len() > self.min_backlog_len
            && backlog.last().copied() == regions.last
        {
            backlog.pop();
        }

        // Build the pod with the merged regions.
        let pod = Regions {
            size: Size::new(regions.size.x, self.first),
            expand: regions.expand,
            full: self.full,
            backlog: &backlog,
            last: regions.last,
        };

        // Extract the not-yet-processed frames.
        let mut frames = self
            .multi
            .layout_full(engine, pod)?
            .into_iter()
            .skip(self.backlog.len());

        // Ensure that the backlog never shrinks, so that unwrapping below is at
        // least fairly safe. Note that the whole region juggling here is
        // fundamentally not ideal: It is a compatibility layer between the old
        // (all regions provided upfront) & new (each region provided on-demand,
        // like an iterator) layout model. This approach is not 100% correct, as
        // in the old model later regions could have an effect on earlier
        // frames, but it's the best we can do for now, until the multi
        // layouters are refactored to the new model.
        self.min_backlog_len = self.min_backlog_len.max(backlog.len());

        // Save the first frame.
        let frame = frames.next().unwrap();

        // If there's more, return a `spill`.
        let mut spill = None;
        if frames.next().is_some() {
            spill = Some(self);
        }

        Ok((frame, spill))
    }

    /// The alignment of the breakable block.
    pub fn align(&self) -> Axes<FixedAlignment> {
        self.multi.align
    }
}

/// A child that encapsulates a prepared placed element.
#[derive(Debug)]
pub struct PlacedChild<'a> {
    pub align_x: FixedAlignment,
    pub align_y: Smart<Option<FixedAlignment>>,
    pub scope: PlacementScope,
    pub float: bool,
    pub clearance: Abs,
    pub delta: Axes<Rel<Abs>>,
    /// DocuGrid patch: the height the page must have left for it.
    pub need: Abs,
    elem: &'a Packed<PlaceElem>,
    styles: StyleChain<'a>,
    locator: Locator<'a>,
    alignment: Smart<Alignment>,
    cell: CachedCell<SourceResult<Frame>>,
}

impl PlacedChild<'_> {
    /// Build the child's frame given the region's base size.
    pub fn layout(&self, engine: &mut Engine, base: Size) -> SourceResult<Frame> {
        self.cell.get_or_init(base, |base| {
            let align = self.alignment.unwrap_or_else(|| Alignment::CENTER);
            let aligned = AlignElem::alignment.set(align).wrap();
            let styles = self.styles.chain(&aligned);

            let mut frame = layout_and_modify(styles, |styles| {
                crate::layout_frame(
                    engine,
                    &self.elem.body,
                    self.locator.relayout(),
                    styles,
                    Region::new(base, Axes::splat(false)),
                )
            })?;

            // DocuGrid patch: a box is read where it is written too.
            if self.float || self.elem.label().is_some_and(is_side) {
                frame.set_parent(FrameParent::new(
                    self.elem.location().unwrap(),
                    Inherit::Yes,
                ));
            }

            Ok(frame)
        })
    }

    /// The element's location.
    pub fn location(&self) -> Location {
        self.elem.location().unwrap()
    }
}

/// Wraps a parameterized computation and caches its latest output.
///
/// - When the computation is performed multiple times consecutively with the
///   same argument, reuses the cache.
/// - When the argument changes, the new output is cached.
#[derive(Clone)]
struct CachedCell<T>(RefCell<Option<(u128, T)>>);

impl<T> CachedCell<T> {
    /// Create an empty cached cell.
    fn new() -> Self {
        Self(RefCell::new(None))
    }

    /// Perform the computation `f` with caching.
    fn get_or_init<F, I>(&self, input: I, f: F) -> T
    where
        I: Hash,
        T: Clone,
        F: FnOnce(I) -> T,
    {
        let input_hash = typst_utils::hash128(&input);

        let mut slot = self.0.borrow_mut();
        if let Some((hash, output)) = &*slot
            && *hash == input_hash
        {
            return output.clone();
        }

        let output = f(input);
        *slot = Some((input_hash, output.clone()));
        output
    }
}

impl<T> Default for CachedCell<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Debug for CachedCell<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.pad("CachedCell(..)")
    }
}
