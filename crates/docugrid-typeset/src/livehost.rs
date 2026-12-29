//! A live layout kept on one side of a pipe (Phase 7 part 3: the page
//! editor in the app).
//!
//! The app asks for the pages, for the caret under a click and for the
//! shading of a selection; where the layout lives is up to the
//! [`LiveRunner`]. In the app it lives in the sandboxed render worker
//! (`docugrid-renderworker`), like every other layout, so a hostile
//! document is laid out out of reach of your files and a stuck layout can
//! be stopped by ending that process. [`LocalLive`] keeps it in this
//! process, for tests and tools that run without the worker.
//!
//! [`LiveHost`] is the part both share: it holds the [`LiveLayout`] and
//! answers one [`LiveCall`] at a time. Call it on a thread with a
//! [`crate::job::STACK_SIZE`] stack.

use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use typst::utils::hash128;

use crate::TypesetError;
use crate::job::{Prepared, STACK_SIZE};
use crate::live::{
    CaretBox, CaretMove, ChangesAt, ChangesCall, FigureBox, HiddenCall, HiddenMark, LiveArea,
    LiveLayout, MarkBox, SelectionBox,
};
use crate::textmap::{Caret, TextMap, TextPos};

/// Which document a layout is of (Phase MD): `file` is a number that no
/// other file opened meanwhile has.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LiveDocument {
    pub file: u64,
    pub id: String,
}

/// One thing asked of a live layout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum LiveCall {
    /// Lay the document out again, with the [`Prepared`] document sent
    /// with the call and its map of the text.
    Update {
        document: LiveDocument,
        text: TextMap,
    },
    /// When typing pauses (Phase 8 part 4): start laying the document out
    /// again from nothing on a thread of its own, unless that runs
    /// already. Answers [`LiveReply::Checking`] while it runs; once it
    /// ended, answers like an update, having shown that layout if any page
    /// differed. No document is sent; an update stops a running check.
    Recheck,
    /// These pages (0-based) as SVG images.
    Svgs(Vec<usize>),
    /// Where a click at (`x`, `y`) points from the top left of `page` puts
    /// the caret; with `blocks` (and `area`), by their text (in it) alone.
    Caret {
        page: usize,
        x: f64,
        y: f64,
        blocks: Vec<docugrid_ast::BlockId>,
        area: Option<LiveArea>,
    },
    /// The boxes to shade between two places.
    Select { from: TextPos, to: TextPos },
    /// Where a key moves the caret from `pos`, shown at `at`; `goal` is
    /// the distance across Up and Down aim for (see
    /// [`LiveLayout::move_caret`]).
    Move {
        pos: TextPos,
        at: Option<CaretBox>,
        step: CaretMove,
        goal: Option<f64>,
    },
    /// The text between two places, to copy.
    Text { from: TextPos, to: TextPos },
    /// Where a place in the document is on the pages (Phase 9 part 1: the
    /// caret after typing on them).
    Place { caret: Caret },
    /// The pictures and charts on these pages (0-based) (Phase 10 part 4:
    /// selecting them on the pages).
    Figures(Vec<usize>),
    /// Where these blocks are (Phase TC: a comment on a whole block), or
    /// what of them is in an area.
    BlockBoxes(Vec<docugrid_ast::BlockId>, Option<LiveArea>),
    /// The boxes of these numbered stretches of the document's text, from
    /// one place to another (Phase 11: what a search found).
    Marks(Vec<(usize, Caret, Caret)>),
    /// The blocks with text on these pages (0-based) (Phase 11: the
    /// spellcheck looks only at what is on screen).
    Blocks(Vec<usize>),
    /// What does not print on these pages: spaces, and the ends and breaks
    /// named in the call (Phase 11: "hidden marks").
    Hidden(HiddenCall),
    /// Where the tracked changes named in the call are (Phase TC).
    Changes(ChangesCall),
}

/// The answer to a [`LiveCall`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum LiveReply {
    /// After [`LiveCall::Update`] and [`LiveCall::Recheck`]: the pages now, which of them changed,
    /// and each page's width and height in points.
    Laid {
        pages: usize,
        changed: Vec<usize>,
        sizes: Vec<(f64, f64)>,
        /// The page each section starts on.
        sections: Vec<crate::PagePlace>,
    },
    /// After [`LiveCall::Recheck`]: the check is still running; ask again.
    Checking,
    /// After [`LiveCall::Svgs`]: the pages asked for, in that order.
    Svgs(Vec<String>),
    /// After [`LiveCall::Caret`]: `None` when the page holds none of the
    /// document's own text. After [`LiveCall::Move`]: `None` when the
    /// caret can't move that way. After [`LiveCall::Place`]: `None` when
    /// that text is not laid out.
    Caret(Option<LiveCaret>),
    /// After [`LiveCall::Select`].
    Selection(Vec<SelectionBox>),
    /// After [`LiveCall::Text`].
    Text(String),
    /// After [`LiveCall::Figures`]: every page's figures, in page order.
    /// After [`LiveCall::BlockBoxes`]: a box for each block laid out.
    Figures(Vec<FigureBox>),
    /// After [`LiveCall::Marks`]: the boxes, in page order.
    Marks(Vec<MarkBox>),
    /// After [`LiveCall::Blocks`]: their ids, in reading order.
    Blocks(Vec<String>),
    /// After [`LiveCall::Hidden`]: the marks to draw, page by page.
    Hidden(Vec<HiddenMark>),
    /// After [`LiveCall::Changes`].
    Changes(ChangesAt),
}

/// Where a click put the caret.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LiveCaret {
    /// The place in this layout (valid until the next update).
    pub pos: TextPos,
    /// The same place in the document.
    pub caret: Caret,
    /// Where to draw it, if that text is on a page.
    pub at: Option<CaretBox>,
}

/// The message when a call other than an update reaches a host with no
/// layout (a fresh worker, after the last one was stopped).
pub const NOT_LAID_OUT: &str = "the pages are not laid out yet";

/// Most documents besides the one on show whose layouts are kept, and the
/// most pages they may have together: going back to one of these takes no
/// time, and long reports don't fill the memory.
const KEPT_LAYOUTS: usize = 3;
const KEPT_PAGES: usize = 200;

/// A document's layout, for as long as its files and fonts stay the same.
#[derive(Debug)]
struct Kept {
    document: LiveDocument,
    world: String,
    layout: LiveLayout,
}

/// Holds the live layout of the document on show and answers calls about
/// it; beside it, those of the file's documents that were on show last
/// (Phase MD).
#[derive(Debug, Default)]
pub struct LiveHost {
    shown: Option<Kept>,
    /// The latest first.
    others: Vec<Kept>,
}

impl LiveHost {
    /// Makes `document` the one on show; true when another was. Its own
    /// layout is taken up again if it is still there.
    fn show(&mut self, document: LiveDocument, prepared: Prepared, world: String) -> bool {
        let same = self.shown.as_ref().is_some_and(|k| k.document == document);
        if !same && let Some(mut left) = self.shown.take() {
            left.layout.stop_check();
            self.others.insert(0, left);
            self.others.retain(|k| k.document.file == document.file);
            let back = self.others.iter().position(|k| k.document == document);
            self.shown = back.map(|at| self.others.remove(at));
            let mut pages = 0;
            self.others.truncate(KEPT_LAYOUTS);
            self.others.retain(|k| {
                pages += k.layout.document().map_or(0, |d| d.pages().len());
                pages <= KEPT_PAGES
            });
        }
        if self.shown.as_ref().is_none_or(|k| k.world != world) {
            self.shown = Some(Kept {
                document,
                world,
                layout: LiveLayout::new(prepared),
            });
        }
        !same
    }

    /// Lets go of the layouts of documents that aren't on show, when memory
    /// runs short.
    pub fn drop_others(&mut self) {
        self.others.clear();
    }

    /// Answers `call`. An update needs the document, with a name for its
    /// files and fonts (`world`): while that stays the same, the layout
    /// before is kept and Typst reuses whatever the edit did not change.
    /// The other calls ignore the document.
    ///
    /// # Errors
    /// [`TypesetError::Compile`] when the markup does not compile, when an
    /// update comes without its document, or when a question comes before
    /// the first update ([`NOT_LAID_OUT`]).
    pub fn handle(
        &mut self,
        document: Option<(Prepared, String)>,
        call: LiveCall,
    ) -> Result<LiveReply, TypesetError> {
        if let LiveCall::Update { document: of, text } = call {
            let (prepared, world) =
                document.ok_or_else(|| compile_error("no document to lay out"))?;
            let markup = prepared.markup.clone();
            let another = self.show(of, prepared, world);
            let layout = &mut self
                .shown
                .as_mut()
                .ok_or_else(|| compile_error(NOT_LAID_OUT))?
                .layout;
            let update = layout.update(&markup, text)?;
            return Ok(LiveReply::Laid {
                pages: update.pages,
                // The pages drawn so far are another document's.
                changed: if another {
                    (0..update.pages).collect()
                } else {
                    update.changed
                },
                sizes: layout.page_sizes(),
                sections: layout.section_places(),
            });
        }
        if matches!(call, LiveCall::Recheck) {
            let shown = self.shown.as_mut();
            let layout = &mut shown.ok_or_else(|| compile_error(NOT_LAID_OUT))?.layout;
            layout.start_check()?;
            let Some(update) = layout.finish_check(false) else {
                return Ok(LiveReply::Checking);
            };
            let update = update?;
            return Ok(LiveReply::Laid {
                pages: update.pages,
                changed: update.changed,
                sizes: layout.page_sizes(),
                sections: layout.section_places(),
            });
        }
        let layout = self
            .shown
            .as_ref()
            .map(|k| &k.layout)
            .filter(|l| l.document().is_some())
            .ok_or_else(|| compile_error(NOT_LAID_OUT))?;
        Ok(match call {
            LiveCall::Update { .. } | LiveCall::Recheck => unreachable!("handled above"),
            LiveCall::Svgs(pages) => LiveReply::Svgs(
                pages
                    .into_iter()
                    .map(|p| layout.page_svg(p).unwrap_or_default())
                    .collect(),
            ),
            LiveCall::Caret {
                page,
                x,
                y,
                blocks,
                area,
            } => {
                let hit = layout.caret_in(page, x, y, &blocks, area);
                LiveReply::Caret(hit.map(|hit| LiveCaret {
                    pos: hit.pos,
                    caret: hit.caret,
                    at: hit.at.or_else(|| layout.caret_box(hit.pos)),
                }))
            }
            LiveCall::Select { from, to } => LiveReply::Selection(layout.selection(from, to)),
            LiveCall::Move {
                pos,
                at,
                step,
                goal,
            } => LiveReply::Caret(layout.move_caret(pos, at, step, goal).and_then(|moved| {
                Some(LiveCaret {
                    pos: moved.pos,
                    caret: layout.text_map().caret(moved.pos)?,
                    at: moved.at,
                })
            })),
            LiveCall::Text { from, to } => LiveReply::Text(layout.text_between(from, to)),
            LiveCall::BlockBoxes(blocks, area) => {
                LiveReply::Figures(layout.block_boxes_in(&blocks, area))
            }
            LiveCall::Figures(pages) => {
                LiveReply::Figures(pages.into_iter().flat_map(|p| layout.figures(p)).collect())
            }
            LiveCall::Marks(places) => LiveReply::Marks(layout.marks(&places)),
            LiveCall::Blocks(pages) => LiveReply::Blocks(layout.blocks_on(&pages)),
            LiveCall::Hidden(call) => LiveReply::Hidden(layout.hidden(&call)),
            LiveCall::Changes(call) => LiveReply::Changes(layout.changes(&call)),
            LiveCall::Place { caret } => {
                LiveReply::Caret(layout.text_map().pos(&caret).map(|pos| LiveCaret {
                    pos,
                    at: layout.caret_box(pos),
                    caret,
                }))
            }
        })
    }
}

fn compile_error(message: &str) -> TypesetError {
    TypesetError::Compile(vec![message.to_owned()])
}

/// Somewhere a live layout is kept: the render worker in the app,
/// [`LocalLive`] elsewhere.
pub trait LiveRunner: Send + Sync {
    /// Answers `call` within about `timeout` (see [`LiveHost::handle`]).
    ///
    /// # Errors
    /// As [`LiveHost::handle`], or [`TypesetError::Timeout`].
    fn live(
        &self,
        prepared: Option<Prepared>,
        call: LiveCall,
        timeout: Duration,
    ) -> Result<LiveReply, TypesetError>;

    /// Drops the live layout (the page editor was closed), giving back
    /// what it held.
    fn end_live(&self);
}

/// A live layout kept in this process, laid out on a thread of its own.
/// A layout that runs past its time limit can't be stopped here: the call
/// returns [`TypesetError::Timeout`] and the layout is dropped when it
/// ends. The app uses the render worker instead, which is stopped.
#[derive(Debug, Clone, Default)]
pub struct LocalLive {
    host: Arc<Mutex<LiveHost>>,
}

impl LiveRunner for LocalLive {
    fn live(
        &self,
        prepared: Option<Prepared>,
        call: LiveCall,
        timeout: Duration,
    ) -> Result<LiveReply, TypesetError> {
        let document = prepared.map(|p| {
            let world = world_name(&p);
            (p, world)
        });
        let host = Arc::clone(&self.host);
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("docugrid-live".into())
            .stack_size(STACK_SIZE)
            .spawn(move || {
                let mut host = host.lock().unwrap_or_else(PoisonError::into_inner);
                let _ = tx.send(host.handle(document, call));
            })
            .map_err(|e| compile_error(&e.to_string()))?;
        match rx.recv_timeout(timeout) {
            Ok(result) => result,
            Err(mpsc::RecvTimeoutError::Timeout) => Err(TypesetError::Timeout(timeout)),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                Err(compile_error("typesetting stopped unexpectedly"))
            }
        }
    }

    fn end_live(&self) {
        *self.host.lock().unwrap_or_else(PoisonError::into_inner) = LiveHost::default();
    }
}

/// A name for a document's files and fonts, from their contents.
fn world_name(prepared: &Prepared) -> String {
    let fonts: Vec<(&[u8], u32)> = prepared
        .fonts
        .iter()
        .map(|f| (f.data().as_slice(), f.index()))
        .collect();
    format!("{:032x}", hash128(&(&prepared.files, fonts)))
}
