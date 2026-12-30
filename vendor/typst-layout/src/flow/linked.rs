//! DocuGrid patch: text that runs on from one frame to the next (see
//! `DOCUGRID-PATCH.md`, "Seventh change").
//!
//! Each frame of a chain is written as a block with the whole text and the
//! label `<dg-link:N:W:H.H.H:ID>`, and shows only its own part. The text is
//! laid out once (the layout is memoized) into the heights of all the frames,
//! with locations that depend on `ID` alone, so every frame sees the same
//! elements and each part of them is in one frame.

use ecow::eco_format;
use typst_library::diag::SourceResult;
use typst_library::engine::Engine;
use typst_library::foundations::{Content, Label, StyleChain};
use typst_library::introspection::{Location, Locator, QueryLabelIntrospection};
use typst_library::layout::{Abs, Axes, Frame, FrameParent, Inherit, Regions, Size};
use typst_utils::PicoStr;

use super::layout_fragment;

/// What the label of a linked frame's block says.
pub struct Linked {
    /// Which frame of the chain it is, from 0.
    index: usize,
    /// The text's width.
    width: Abs,
    /// The room in each frame of the chain.
    heights: Vec<Abs>,
    /// The chain's name.
    id: String,
}

impl Linked {
    /// Reads the label; the lengths are in tenths of a millimetre.
    pub fn parse(label: Label) -> Option<Self> {
        let label = label.resolve();
        let mut parts = label.as_str().strip_prefix("dg-link:")?.splitn(4, ':');
        let tenths = |s: &str| s.parse::<u32>().ok().map(|n| Abs::mm(f64::from(n) / 10.0));
        let linked = Self {
            index: parts.next()?.parse().ok()?,
            width: tenths(parts.next()?)?,
            heights: parts.next()?.split('.').map(tenths).collect::<Option<_>>()?,
            id: parts.next()?.into(),
        };
        (linked.index < linked.heights.len()).then_some(linked)
    }

    /// This frame's part of `body`. What the last frame has no room for runs
    /// over its foot.
    pub fn layout(
        &self,
        engine: &mut Engine,
        body: &Content,
        styles: StyleChain,
    ) -> SourceResult<Frame> {
        let regions = Regions {
            size: Size::new(self.width, self.heights[0]),
            expand: Axes::splat(true),
            full: self.heights[0],
            backlog: &self.heights[1..],
            last: None,
        };
        let location = Location::new(typst_utils::hash128(&("dg-link", &self.id)));
        let parts =
            layout_fragment(engine, body, Locator::synthesize(location), styles, regions)?;
        let mut frame = parts
            .into_iter()
            .nth(self.index)
            .unwrap_or_else(|| Frame::hard(Size::new(self.width, self.heights[self.index])));

        // Read with the rest of the text, where the chain's first frame is
        // placed: `#place(..) <dg-chain:ID>`.
        let head = Label::new(PicoStr::intern(&eco_format!("dg-chain:{}", self.id)));
        if let Some(location) = head
            .and_then(|label| {
                engine.introspect(QueryLabelIntrospection(label, body.span())).ok()
            })
            .and_then(|place| place.location())
        {
            frame.set_parent(FrameParent::new(location, Inherit::Yes));
        }
        Ok(frame)
    }
}
