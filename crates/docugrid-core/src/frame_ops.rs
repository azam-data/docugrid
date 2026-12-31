//! Free-layout pages for agents (Phase 14): the frames as a list, and one
//! command for each thing the Frame tab does. The screen makes the same
//! changes in its editor, and `edit`'s `set_canvas` can still set all of a
//! section's frames at once.
//!
//! The section's blocks are the reading order and the frames name them, so
//! each command here changes the two together, in one undo step.

use docugrid_ast::{
    Block, BlockContent, BlockId, Canvas, CanvasPage, Command, Document, Frame, FrameContent,
    FrameId, Inline, Section, SectionId,
};

use super::{Result, Session};
use crate::host::Host;
use crate::ipc::{FrameChange, FrameSectionView, FrameView, LayerMove, NewFrame, Response};

/// Letters of a frame's text that the list shows.
const SHOWN_CHARS: usize = 60;

/// Where a frame is: its section, page and layer.
struct Place<'a> {
    section: &'a Section,
    canvas: &'a Canvas,
    page: usize,
    layer: usize,
}

impl<'a> Place<'a> {
    fn of(doc: &'a Document, id: &FrameId) -> Result<Self> {
        doc.sections
            .iter()
            .filter_map(|s| s.canvas.as_ref().map(|c| (s, c)))
            .find_map(|(section, canvas)| {
                canvas.pages.iter().enumerate().find_map(|(page, p)| {
                    let layer = p.frames.iter().position(|f| &f.id == id)?;
                    Some(Self {
                        section,
                        canvas,
                        page,
                        layer,
                    })
                })
            })
            .ok_or_else(|| format!("There is no frame {id}. frames lists them."))
    }

    fn frame(&self) -> &'a Frame {
        &self.canvas.pages[self.page].frames[self.layer]
    }
}

/// The free-layout section `id` with its frames.
fn free_layout<'a>(doc: &'a Document, id: &SectionId) -> Result<(&'a Section, &'a Canvas)> {
    let section = doc
        .section_index(id)
        .map(|i| &doc.sections[i])
        .ok_or_else(|| format!("There is no section {id}."))?;
    let canvas = section.canvas.as_ref().ok_or(
        "That section's text runs down its pages. add_free_layout adds one that has frames.",
    )?;
    Ok((section, canvas))
}

/// Where in the section's blocks a frame's own begin and end.
fn run_of(section: &Section, frame: &Frame) -> Option<(usize, usize)> {
    let first = frame.blocks().first()?;
    let start = section.blocks.iter().position(|b| &b.id == first)?;
    Some((start, start + frame.blocks().len()))
}

/// The place in the section's blocks after all that is read on the pages up
/// to `page`.
fn end_of_page(section: &Section, canvas: &Canvas, page: usize) -> usize {
    let frames = canvas.pages.iter().take(page + 1).flat_map(|p| &p.frames);
    frames
        .filter_map(|f| run_of(section, f))
        .map(|(_, end)| end)
        .max()
        .unwrap_or(0)
}

/// The place in the section's blocks where the frame `id` begins, which must
/// be on page `page`.
fn start_of(section: &Section, canvas: &Canvas, page: usize, id: &FrameId) -> Result<usize> {
    let frame = canvas.pages[page]
        .frames
        .iter()
        .find(|f| &f.id == id)
        .ok_or_else(|| format!("Frame {id} is not on that page."))?;
    run_of(section, frame)
        .map(|(start, _)| start)
        .ok_or_else(|| no_blocks(canvas, frame))
}

/// Why `frame`, which names no blocks, can't be asked for them.
fn no_blocks(canvas: &Canvas, frame: &Frame) -> String {
    let id = &frame.id;
    if frame.is_shape() {
        return format!("Frame {id} is a shape, which holds no blocks and is not read.");
    }
    let head = &canvas.head(frame).0.id;
    format!("Frame {id} goes on with the text of {head}. Name {head} instead.")
}

/// Refuses a link from a frame that has one already.
fn check_free_end(canvas: &Canvas, from: &FrameId) -> Result<()> {
    match canvas.next(from) {
        Some((_, next)) => Err(format!(
            "The text of {from} runs on to {} already. Name the last frame it runs through.",
            next.id
        )),
        None => Ok(()),
    }
}

/// The page called `page`, from 1; the one after the last is made.
fn page_index(canvas: &mut Canvas, page: usize) -> Result<usize> {
    if page == canvas.pages.len() + 1 {
        canvas.pages.push(CanvasPage::default());
    }
    if (1..=canvas.pages.len()).contains(&page) {
        return Ok(page - 1);
    }
    Err(format!(
        "The section has {} free-layout pages; the next one is {}.",
        canvas.pages.len(),
        canvas.pages.len() + 1
    ))
}

/// Moves the frame at `layer` of `page`.
fn move_layer(page: &mut CanvasPage, layer: usize, to: LayerMove) {
    let last = page.frames.len() - 1;
    let at = match to {
        LayerMove::Front => last,
        LayerMove::Back => 0,
        LayerMove::Forward => (layer + 1).min(last),
        LayerMove::Backward => layer.saturating_sub(1),
    };
    let frame = page.frames.remove(layer);
    page.frames.insert(at, frame);
}

/// The commands that move the blocks `[start, end)` of `section`, in their
/// order, to stand before the one that is now at `to`.
fn move_run(section: &Section, (start, end): (usize, usize), to: usize) -> Vec<Command> {
    if (start..=end).contains(&to) {
        return Vec::new();
    }
    section.blocks[start..end]
        .iter()
        .enumerate()
        .map(|(i, b)| Command::MoveBlock {
            block: b.id.clone(),
            section: section.id.clone(),
            // Taking a block out from before `to` moves that place up by one.
            index: if start < to { to - 1 } else { to + i },
        })
        .collect()
}

/// The commands that make `blocks` what stands at `[start, end)`: a block
/// that is there keeps its comments, one left out goes.
fn fill_run(section: &Section, (start, end): (usize, usize), blocks: Vec<Block>) -> Vec<Command> {
    let old = &section.blocks[start..end];
    let mut commands: Vec<Command> = old
        .iter()
        .filter(|o| !blocks.iter().any(|b| b.id == o.id))
        .map(|o| Command::RemoveBlock {
            block: o.id.clone(),
        })
        .collect();
    for (index, block) in (start..).zip(blocks) {
        let id = block.id.clone();
        if old.iter().any(|o| o.id == id) {
            commands.push(Command::ReplaceBlock { block });
            commands.push(Command::MoveBlock {
                block: id,
                section: section.id.clone(),
                index,
            });
        } else {
            commands.push(Command::InsertBlock {
                section: section.id.clone(),
                index,
                block,
            });
        }
    }
    commands
}

/// Text isn't taken out whole while changes are tracked: it has to stay,
/// marked as deleted, until someone accepts that.
fn check_untracked(doc: &Document, removes_text: bool) -> Result<()> {
    if doc.track_changes && removes_text {
        return Err(
            "Changes are tracked. Mark the frame's text as deleted with edit instead.".into(),
        );
    }
    Ok(())
}

/// The first words of a frame's text, or what else it shows.
fn shows(section: &Section, frame: &Frame) -> String {
    if let Some(from) = frame.linked_from() {
        return format!("the text of {from}, going on");
    }
    let kind = |b: &Block| -> String {
        let inlines = match &b.content {
            BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } => {
                inlines
            }
            BlockContent::List { items, .. } => match items.first() {
                Some(item) => &item.inlines,
                None => return "a list".into(),
            },
            BlockContent::Table { .. } => return "a table".into(),
            BlockContent::Chart { .. } => return "a chart".into(),
            BlockContent::Equation { .. } => return "an equation".into(),
            BlockContent::Image { alt, .. } => return format!("a picture: {alt}"),
            _ => return String::new(),
        };
        inlines
            .iter()
            .map(|i| match i {
                Inline::Text { text, .. } => text.as_str(),
                _ => "",
            })
            .collect()
    };
    let blocks = run_of(section, frame).map_or(&[][..], |(a, b)| &section.blocks[a..b]);
    let words: Vec<String> = blocks.iter().map(kind).filter(|w| !w.is_empty()).collect();
    words.join(" / ").chars().take(SHOWN_CHARS).collect()
}

impl<H: Host> Session<H> {
    /// Every free-layout section with its pages and frames.
    pub(super) fn frames(&self) -> Response {
        let sections = self.doc.document().sections.iter();
        Response::Frames {
            sections: sections
                .filter_map(|s| s.canvas.as_ref().map(|c| self.frame_section(s, c)))
                .collect(),
        }
    }

    fn frame_section(&self, section: &Section, canvas: &Canvas) -> FrameSectionView {
        let paper = self
            .doc
            .theme
            .master_pages
            .get(&section.master_page)
            .map(docugrid_typeset::theme::MasterPage::page_size_mm);
        let place = |id: &BlockId| {
            let found = section.blocks.iter().position(|b| &b.id == id);
            found.unwrap_or(usize::MAX)
        };
        let mut frames = Vec::new();
        let mut clashes = Vec::new();
        for (page, p) in canvas.pages.iter().enumerate() {
            let mut starts: Vec<usize> = p
                .frames
                .iter()
                .filter_map(|f| run_of(section, f).map(|(start, _)| start))
                .collect();
            starts.sort_unstable();
            frames.extend(p.frames.iter().map(|f| {
                FrameView {
                    page: page + 1,
                    read: run_of(section, f)
                        .and_then(|(start, _)| starts.iter().position(|&s| s == start))
                        .map(|i| i + 1),
                    shows: shows(section, f),
                    frame: f.clone(),
                }
            }));
            clashes.extend(canvas.draw_plan(page, place).clashes);
        }
        FrameSectionView {
            section: section.id.clone(),
            title: section.title.clone(),
            paper_mm: paper,
            pages: canvas.pages.len(),
            frames,
            clashes,
        }
    }

    /// Adds a section of one empty free-layout page beside `beside`, or at
    /// the end (at the start with `before`), on the same master page.
    pub(super) fn add_free_layout(
        &mut self,
        id: SectionId,
        title: Option<String>,
        beside: Option<&SectionId>,
        before: bool,
    ) -> Result<Response> {
        let doc = self.doc.document();
        let at = match beside {
            Some(s) => doc
                .section_index(s)
                .ok_or_else(|| format!("There is no section {s}."))?,
            None if before => 0,
            None => doc.sections.len() - 1,
        };
        let section = Section {
            id,
            master_page: doc.sections[at].master_page.clone(),
            title,
            columns: None,
            canvas: Some(Canvas {
                pages: vec![CanvasPage::default()],
            }),
            blocks: Vec::new(),
        };
        let index = if before { at } else { at + 1 };
        self.edit_step(
            "Add free-layout page",
            vec![Command::InsertSection { index, section }],
        )
    }

    /// Puts a new frame with its blocks, or a shape, on a page.
    pub(super) fn add_frame(&mut self, new: NewFrame) -> Result<Response> {
        let doc = self.doc.document();
        let (section, canvas) = free_layout(doc, &new.section)?;
        let mut canvas = canvas.clone();
        let page = page_index(&mut canvas, new.page)?;
        let content = match (new.blocks.is_empty(), new.shape, new.continues) {
            (false, None, None) => FrameContent::Blocks {
                blocks: new.blocks.iter().map(|b| b.id.clone()).collect(),
            },
            (true, Some(shape), None) => FrameContent::Shape { shape },
            (true, None, Some(from)) => {
                check_free_end(&canvas, &from)?;
                FrameContent::Linked { from }
            }
            _ => {
                return Err(
                    "A frame shows either blocks or a shape, or continues another's text.".into(),
                );
            }
        };
        let at = match &new.read_before {
            Some(other) => start_of(section, &canvas, page, other)?,
            None => end_of_page(section, &canvas, page),
        };
        let frames = &mut canvas.pages[page].frames;
        frames.push(Frame {
            id: new.id,
            rect: new.rect,
            locked: false,
            fill: new.look.fill,
            line: new.look.line,
            inset: new.look.inset,
            content,
        });
        if let Some(to) = new.layer {
            let layer = frames.len() - 1;
            move_layer(&mut canvas.pages[page], layer, to);
        }
        let mut commands = fill_run(section, (at, at), new.blocks);
        commands.push(Command::SetCanvas {
            section: new.section,
            canvas: Some(canvas),
        });
        self.edit_step("Add frame", commands)
    }

    /// Changes what `change` names of a frame.
    pub(super) fn change_frame(&mut self, id: &FrameId, change: FrameChange) -> Result<Response> {
        let doc = self.doc.document();
        let place = Place::of(doc, id)?;
        let (section, frame) = (place.section, place.frame());
        let moves = change.rect.is_some() || change.page.is_some();
        if moves && frame.locked && change.locked != Some(false) {
            return Err("That frame is locked. Send locked: false as well to move it.".into());
        }
        let mut canvas = place.canvas.clone();
        let mut changed = frame.clone();
        if let Some(rect) = change.rect {
            changed.rect = rect;
        }
        if let Some(look) = change.look {
            changed.fill = look.fill;
            changed.line = look.line;
            changed.inset = look.inset;
        }
        if let Some(locked) = change.locked {
            changed.locked = locked;
        }

        let page = match change.page {
            Some(p) => page_index(&mut canvas, p)?,
            None => place.page,
        };
        let run = run_of(section, frame);
        let to = match &change.read_before {
            Some(other) => Some(start_of(section, &canvas, page, other)?),
            None if page != place.page => Some(end_of_page(section, &canvas, page)),
            None => None,
        };
        let mut commands = match (run, to) {
            (Some(run), Some(to)) => move_run(section, run, to),
            (None, Some(_)) if change.read_before.is_some() => {
                return Err(no_blocks(&canvas, frame));
            }
            _ => Vec::new(),
        };
        if let Some(blocks) = change.blocks {
            let Some(run) = run else {
                return Err(no_blocks(&canvas, frame));
            };
            if !commands.is_empty() {
                return Err("Move the frame first, then change its blocks.".into());
            }
            let goes = |old: &BlockId| !blocks.iter().any(|b| &b.id == old);
            check_untracked(doc, frame.blocks().iter().any(goes))?;
            changed.content = FrameContent::Blocks {
                blocks: blocks.iter().map(|b| b.id.clone()).collect(),
            };
            commands = fill_run(section, run, blocks);
        }

        canvas.pages[place.page].frames.remove(place.layer);
        let frames = &mut canvas.pages[page].frames;
        let layer = if page == place.page {
            place.layer
        } else {
            frames.len()
        };
        frames.insert(layer, changed);
        if let Some(to) = change.layer {
            move_layer(&mut canvas.pages[page], layer, to);
        }
        commands.push(Command::SetCanvas {
            section: section.id.clone(),
            canvas: Some(canvas),
        });
        self.edit_step("Change frame", commands)
    }

    /// Lets the text that ends in `from` run on to `to`, whose own blocks are
    /// read after it from then on.
    pub(super) fn link_frames(&mut self, from: &FrameId, to: &FrameId) -> Result<Response> {
        let doc = self.doc.document();
        let place = Place::of(doc, to)?;
        let (section, frame) = (place.section, place.frame());
        let mut canvas = place.canvas.clone();
        let Some((_, before)) = place.canvas.frame(from) else {
            return Err(format!("Frame {from} is not in the section of {to}."));
        };
        let head = place.canvas.head(before).0;
        let (Some((start, end)), Some((_, at))) = (run_of(section, frame), run_of(section, head))
        else {
            let without = if head.is_shape() { head } else { frame };
            return Err(no_blocks(&canvas, without));
        };
        if head.id == *to {
            return Err("A frame's text can't run on to itself.".into());
        }
        check_free_end(&canvas, from)?;
        let mut blocks = head.blocks().to_vec();
        blocks.extend_from_slice(frame.blocks());
        for f in canvas.pages.iter_mut().flat_map(|p| &mut p.frames) {
            if f.id == *to {
                f.content = FrameContent::Linked { from: from.clone() };
            } else if f.id == head.id {
                f.content = FrameContent::Blocks {
                    blocks: blocks.clone(),
                };
            }
        }
        let mut commands = move_run(section, (start, end), at);
        commands.push(Command::SetCanvas {
            section: section.id.clone(),
            canvas: Some(canvas),
        });
        self.edit_step("Link frames", commands)
    }

    /// Takes a frame out with what it shows; text that runs through other
    /// frames too stays in those.
    pub(super) fn delete_frame(&mut self, id: &FrameId) -> Result<Response> {
        let doc = self.doc.document();
        let place = Place::of(doc, id)?;
        let frame = place.frame();
        if frame.locked {
            return Err("That frame is locked. Unlock it with change_frame first.".into());
        }
        let (canvas, gone) = place.canvas.without_frame(id);
        check_untracked(doc, !gone.is_empty())?;
        let mut commands = removals(&gone);
        commands.push(Command::SetCanvas {
            section: place.section.id.clone(),
            canvas: Some(canvas),
        });
        self.edit_step("Delete frame", commands)
    }

    /// Takes a free-layout page out with all that is on it; the section goes
    /// with its last page.
    pub(super) fn delete_frame_page(&mut self, id: &SectionId, page: usize) -> Result<Response> {
        let doc = self.doc.document();
        let (section, canvas) = free_layout(doc, id)?;
        let gone = page
            .checked_sub(1)
            .and_then(|i| canvas.pages.get(i))
            .ok_or_else(|| match canvas.pages.len() {
                1 => "That section has only page 1.".to_owned(),
                n => format!("That section has no page {page}. Pages here: 1 to {n}."),
            })?;
        if gone.frames.iter().any(|f| f.locked) {
            return Err(
                "A frame on that page is locked. Unlock it with change_frame first.".into(),
            );
        }
        let mut left = canvas.clone();
        let mut blocks: Vec<BlockId> = Vec::new();
        for frame in &gone.frames {
            let (without, lost) = left.without_frame(&frame.id);
            left = without;
            blocks.extend(lost);
        }
        check_untracked(doc, !blocks.is_empty())?;
        let commands = if canvas.pages.len() == 1 {
            if doc.sections.len() == 1 {
                return Err("That page is all the report has.".into());
            }
            vec![Command::RemoveSection {
                section: section.id.clone(),
            }]
        } else {
            left.pages.remove(page - 1);
            let mut commands = removals(&blocks);
            commands.push(Command::SetCanvas {
                section: section.id.clone(),
                canvas: Some(left),
            });
            commands
        };
        self.edit_step("Delete free-layout page", commands)
    }
}

fn removals(blocks: &[BlockId]) -> Vec<Command> {
    blocks
        .iter()
        .map(|block| Command::RemoveBlock {
            block: block.clone(),
        })
        .collect()
}
