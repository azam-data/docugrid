//! Pictures, charts and the boxes beside the text, for agents (Phase 14): what
//! the Picture, Chart and Sidebar tabs do, with the same rules, so an agent
//! needn't send the whole block back to turn a picture. Each is one undo step.

use docugrid_ast::{
    Block, BlockContent, BlockId, ChartWidth, Command, Crop, FrameLine, ParagraphFormat, Placement,
    Section, Sidebar, SidebarRun, SidebarSide, SidebarText,
};

use super::{Result, Session};
use crate::host::Host;
use crate::ipc::{FigureChange, Response};

/// The widest picture that keeps its width when text goes around it, and the
/// width a wider one gets, in percent of the column (`figureAfter` in the
/// screen's `pagemath.js`).
const WRAP_WIDEST: u8 = 60;
const WRAP_WIDTH: u8 = 50;

/// The background of a new sidebar, as the screen's `newSidebar`.
const SIDEBAR_FILL: &str = "#EEF3F8";

/// Where a figure stands after a change: text goes around it at the left or
/// right only.
fn placed(
    place: Placement,
    wrap: bool,
    new_place: Option<Placement>,
    new_wrap: Option<bool>,
) -> (Placement, bool) {
    let place = new_place.unwrap_or(place);
    match (new_wrap, place) {
        (Some(true), Placement::Center) => (Placement::Right, true),
        (_, Placement::Center) => (place, false),
        _ => (place, new_wrap.unwrap_or(wrap)),
    }
}

/// `content` after `change`.
fn change_figure(content: &mut BlockContent, change: FigureChange) -> Result<()> {
    match content {
        BlockContent::Image {
            crop,
            rotate,
            border,
            width,
            place,
            wrap,
            ..
        } => {
            if change.chart_width.is_some() {
                return Err("chart_width is for charts; a picture has width, in percent.".into());
            }
            (*place, *wrap) = placed(*place, *wrap, change.place, change.wrap);
            if let Some(w) = change.width {
                *width = (w > 0).then_some(w);
            }
            if change.wrap == Some(true) && width.is_none_or(|w| w > WRAP_WIDEST) {
                *width = Some(WRAP_WIDTH);
            }
            if let Some(c) = change.crop {
                *crop = (c != Crop::default()).then_some(c);
            }
            if let Some(r) = change.rotate {
                *rotate = u16::try_from(r.rem_euclid(360)).unwrap_or(0);
            }
            if let Some(b) = change.border {
                *border = (b.width > 0).then_some(b);
            }
        }
        BlockContent::Chart {
            width, place, wrap, ..
        } => {
            let picture_only = change.width.is_some()
                || change.crop.is_some()
                || change.rotate.is_some()
                || change.border.is_some();
            if picture_only {
                return Err(
                    "width, crop, rotate and border are for pictures; a chart has chart_width."
                        .into(),
                );
            }
            (*place, *wrap) = placed(*place, *wrap, change.place, change.wrap);
            if let Some(w) = change.chart_width {
                *width = w;
            }
            if change.wrap == Some(true) {
                *width = ChartWidth::Half;
            }
            *wrap &= *width == ChartWidth::Half;
        }
        _ => return Err("That block is not a picture or a chart.".into()),
    }
    Ok(())
}

/// The places of the box that `blocks[at]` is in, or of that block alone.
pub(super) fn box_of(blocks: &[Block], at: usize) -> std::ops::Range<usize> {
    let all = 0..blocks.len();
    (0..=at)
        .rev()
        .find_map(|i| SidebarRun::at(blocks, &all, i))
        .map(|run| run.blocks)
        .filter(|run| run.contains(&at))
        .unwrap_or(at..at + 1)
}

fn check_flowing(section: &Section) -> Result<()> {
    if section.canvas.is_some() {
        return Err(
            "Sidebars stand beside text that runs down the page. On a free-layout page, add a \
             frame with add_frame."
                .into(),
        );
    }
    Ok(())
}

impl<H: Host> Session<H> {
    /// Changes what `change` names of a picture or chart.
    pub(super) fn set_figure(&mut self, id: &BlockId, change: FigureChange) -> Result<Response> {
        let doc = self.doc.document();
        let (si, bi) = doc
            .locate(id)
            .ok_or("That block is no longer in the document.")?;
        let section = &doc.sections[si];
        if change.wrap == Some(true) && (section.canvas.is_some() || section.columns.is_some()) {
            return Err(
                "Text goes around a picture only on ordinary pages with one column.".into(),
            );
        }
        let mut block = section.blocks[bi].clone();
        change_figure(&mut block.content, change)?;
        self.edit_step("Change figure", vec![Command::ReplaceBlock { block }])
    }

    /// The look that the Insert buttons give a new box.
    pub(super) fn new_sidebar(&self, text: SidebarText) -> Sidebar {
        let normal = text == SidebarText::Normal;
        let color = |c: &str| docugrid_ast::Color::new(c).ok();
        let line = || {
            color(&self.doc.theme.typography.heading_color)
                .map(|color| FrameLine { color, width: 5 })
        };
        Sidebar {
            side: SidebarSide::Right,
            width: 600,
            text,
            fill: normal.then(|| color(SIDEBAR_FILL)).flatten(),
            line: (!normal).then(line).flatten(),
            inset: if normal { 40 } else { 20 },
        }
    }

    /// Puts `blocks` in a box beside the block `after`.
    pub(super) fn add_sidebar(
        &mut self,
        after: &BlockId,
        blocks: Vec<Block>,
        text: SidebarText,
        look: Option<Sidebar>,
    ) -> Result<Response> {
        if blocks.is_empty() {
            return Err("A sidebar needs at least one block.".into());
        }
        let doc = self.doc.document();
        let (si, bi) = doc
            .locate(after)
            .ok_or("That block is no longer in the document.")?;
        let section = &doc.sections[si];
        check_flowing(section)?;
        let sidebar = look.unwrap_or_else(|| self.new_sidebar(text));
        // Never in the middle of another box.
        let at = box_of(&section.blocks, bi).end;
        let commands = (at..)
            .zip(blocks)
            .map(|(index, block)| Command::InsertBlock {
                section: section.id.clone(),
                index,
                block: Block {
                    sidebar: Some(sidebar.clone()),
                    ..block
                },
            })
            .collect();
        self.edit_step("Insert sidebar", commands)
    }

    /// Puts blocks in a box, changes the whole of the boxes they are in, or
    /// (without `look`) makes them ordinary text again.
    pub(super) fn set_sidebar(
        &mut self,
        ids: &[BlockId],
        look: Option<&Sidebar>,
    ) -> Result<Response> {
        let doc = self.doc.document();
        let mut places = std::collections::BTreeSet::new();
        for id in ids {
            let (si, bi) = doc
                .locate(id)
                .ok_or_else(|| format!("There is no block {id}."))?;
            let section = &doc.sections[si];
            check_flowing(section)?;
            places.extend(box_of(&section.blocks, bi).map(|b| (si, b)));
        }
        if places.is_empty() {
            return Err("Name the blocks of the sidebar.".into());
        }
        let commands = places
            .into_iter()
            .map(|(si, bi)| &doc.sections[si].blocks[bi])
            .map(|block| {
                if !ParagraphFormat::applies_to(&block.content) {
                    return Err("A sidebar holds paragraphs, headings and lists.".into());
                }
                let mut block = block.clone();
                block.sidebar = look.cloned();
                Ok(Command::ReplaceBlock { block })
            })
            .collect::<Result<Vec<_>>>()?;
        self.edit_step("Change sidebar", commands)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_figure_is_placed_as_on_the_screen() {
        use Placement::{Center, Left, Right};
        // Wrapping moves a centred figure to the right; centring ends it.
        assert_eq!(placed(Center, false, None, Some(true)), (Right, true));
        assert_eq!(placed(Left, false, None, Some(true)), (Left, true));
        assert_eq!(placed(Left, true, Some(Right), None), (Right, true));
        assert_eq!(placed(Left, true, Some(Center), None), (Center, false));
        assert_eq!(placed(Right, true, None, Some(false)), (Right, false));
    }
}
