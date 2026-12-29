# Phase 14 notes (for the next session)

Read this first instead of exploring the code. Keep it short; update it at
the end of each session. Plan: `roadmap-v2.md`, "Phases 14 and 15"
(free-layout pages, text wrap, sidebars and picture tools, 6 sessions here;
linked frames, canvas export to Word and cover templates are Phase 15).
`phase-13-notes.md` covers the phase before, and how to run the tests.

## How this phase is built

- One branch, `phase-14`, made from `main` on 2026-12-28 (3130af2). Each
  session is a new thread: start from the branch's newest commit, read this
  file, do your part, run quick local tests for what you touched, commit and
  push at each working step, and add to this file and
  `phase-14-manual-checks.md`.
- One pull request for the phase, after session 6, by a small session of its
  own that runs the full checks, fixes and merges.
- Packages: the owner said yes on 2026-12-24 to the project's listed npm and
  Rust packages, jsdom and the Rust compiler, on the cloud machine, for the
  later v2 phases too. A package the project doesn't list yet needs a yes of
  its own.
- The download is about 82 of 85 MB, and 1,056 pages use 508 of 520 MB: add
  nothing large.
- Tests: as in `phase-13-notes.md` ("Running the quick tests"). Start the
  first `cargo test --no-run` with the usual packages in the background at
  once; it takes about 20 minutes.

## The six sessions

1. **14-1:** the free-layout model: frames, layers, reading order, checks,
   the PDF (PDF/UA) of a free-layout section; snapping, layer and reading
   order sums for the screen. (Done.)
2. **14-2:** the free-layout screen: new free-layout sections and pages,
   frames drawn, moved, resized and typed in, the Layers and Reading order
   lists, the Frame tab. (Done.)
3. **14-3:** text wrap on ordinary pages: a picture or chart placed left or
   right (WP-1, `Placement`) has the paragraphs that follow flow beside it,
   in the PDF, the page view and the Word copy (Word's square wrap); a
   "Wrap text" switch on the Picture and Chart tabs; where the wrap ends. (Done.)
4. **14-4:** sidebars and pull quotes: a box beside the text (left or
   right, a width, the frame's fill, line and inset reused), holding
   paragraphs, or a quote or key figure in large type; read after the
   paragraph it stands beside, in the PDF and the Word copy (a text box with
   its text also in reading order); Insert › Sidebar and Pull quote. (Done.)
5. **14-5:** picture tools on the Picture tab: crop (the `Crop` the file
   already has: handles on the pages and numbers on the tab), rotate (90°
   steps and free), a border (colour and thickness); in the PDF, the page
   view and the Word copy; on pictures in frames too. (Done.)
6. **14-6:** agent commands for all of it (frames, wrap, sidebars, picture
   tools) beside the plain `set_canvas`; the guide's pages; e2e tests; the
   speed test; tidy up, and notes for the checks session. (Done.)

## The free-layout model (session 1)

- **Where:** `docugrid-ast/src/canvas.rs`. A section with `canvas: Some(..)`
  is free-layout. `canvas.pages[].frames[]` are its pages and frames; each
  page's frames run from the back to the front (**layers**). The section's
  `blocks` are what the frames show, in **reading order**: each block is in
  one frame, a frame's blocks stand together, in order. So find, spelling,
  comments, tracked changes, the tagged PDF and the Word copy follow the
  reading order with nothing more to do. Shapes (rectangle, rounded
  rectangle, ellipse, line) hold no blocks: they are artifacts.
- **Lengths** are whole tenths of a mm (`Rect { x, y, w, h }`, from the
  paper's top left corner, not the bleed); `Rect::mm()` gives mm. A line may
  be 0 one way. A frame may stand 20 cm off the page.
- **One command:** `set_canvas { section, canvas }` (`None` makes the section
  ordinary again; refused on a section with text columns). It doesn't check
  the frames itself: `history.rs` checks every free-layout section **after
  the whole transaction** (`check_canvases`) and rolls it all back if a block
  is outside a frame, a frame names a block twice, and so on. So a block put
  in, taken out or moved in a free-layout section must come with its
  `set_canvas` in the same transaction; on its own it is refused.
- **Frame ids** (`FrameId`) differ across the whole document; block ids too,
  as before.
- **What a frame can show:** paragraphs, headings, lists, tables, charts,
  equations, pictures (`fits_in_frame`). Contents lists, the index, the
  reference list and breaks can't be in a free-layout section.
- **Draw order** (`CanvasPage::draw_plan`): a tagged PDF is read and drawn in
  the order it is written, so frames with blocks are written in reading
  order, and each shape where it is over the frames below it that it
  overlaps and under those above, when it can. Overlapping frames whose
  layers disagree with the reading order are **clashes**: the reading order
  wins (the frame read first is drawn under), and `clashes` names them for
  the screen to warn. A shape that can't be both over and under stays under.
- **The PDF** (`compile.rs`, `canvas`): the section's pages have no margins,
  header or footer (the page background is kept); each frame is
  `#place(top + left, dx, dy, block(width, height, inset, fill, stroke, clip:
  true))` holding its blocks, laid out with the frame's width as the text
  width (pictures and charts fit it). A shape is `pdf.artifact(kind:
  "other", ..)`. Each canvas page starts with `#box()` so an empty page is
  still a page. The next section starts a new page, as always.
- **The editor** (`ast.js`, `schema.js`): the section node has a `canvas`
  attribute, kept as it is; `diff` sends `set_canvas` after the block
  commands when it has changed.
- **Sums for the screen** (`canvasmodel.js`, unit tested): `snapMove`
  (left, middle or right edge to the page's edges and middle, the margins
  and the other frames, within 2 mm; else a 5 mm grid; `free` for Alt),
  `snapResize` (only the moving edges; `keepRatio` for Shift and pictures),
  `moveLayer` (front, back, forward, backward), `readingOrder`,
  `moveInReading` (moves a frame's run of blocks before or after the next
  frame's), `overlapping`.
- **For sidebars on ordinary pages (session 4):** reuse `Frame`'s look
  (`fill`, `line`, `inset`, `FrameLine`) and `FrameContent`, anchored to a
  block instead of a page position; don't make a second box type.

**Checked on the cloud machine:** the unit tests of `canvas.rs` and
`canvasmodel.js`, a typeset test (`tests/canvas.rs`: pages, the page map,
a PDF/UA export read back in reading order with H1 kept, a loose block
refused), `npm test`, `npm run check`, the ast, core, cli and docx
tests (the six known failures only), clippy on ast and typeset, and
`docs/samples/phase-14-cover.jsonl` through `dgd run` (a cover made, saved
and exported; its picture looked right). `templates/TEMPLATE-GUIDE.md` has a
free-layout section, as its test wants every key of the format named.
**Not run:** veraPDF on a free-layout PDF, the Windows app.

## The free-layout screen (session 2)

- **Four files:** `canvasmodel.js` (sums, unit tested), `canvasdoc.js` (the
  editor's document: each change as a transaction, and the plugin; unit
  tested with Rust's rule), `canvasedit.js` (mouse, keys and what is drawn
  over the page), `frametab.js` and `framelists.js` (the Frame tab, the
  lists). The tab and the lists only use `frames` from `canvasedit.js`.
- **Editing:** `canvasPlugin` puts the frames right after every change to the
  document (`fitBlocks`): a new block goes in the frame of the block before
  it, a frame whose blocks are gone goes too. So **a change that adds or
  takes out blocks needs nothing for the frames**; to delete a frame, delete
  its blocks. It also refuses blocks that belong to flowing pages. Backspace
  and Delete at a frame's edge do nothing (`atFrameEdge`).
- **An empty page:** a section needs a block in the editor, so one with none
  gets `emptyLines.make()`, a line that is in no frame and never sent to Rust.
- **The page editor asks `canvasedit.js`** through one object
  (`setCanvasHost`): what a press or key does, which page is free-layout, the
  blocks a click stays in. `pagesCanvas` is the way back.
- **A frame in use, or its text:** `ui.typing` says which. With no caret in
  text (`holds`) typed keys go nowhere, and undo leaves the frame in use.
- **Inserts:** a table, chart, picture or equation goes through
  `setFrameInserter` and gets a frame of its own, made as tall as its content
  once laid out, in the same undo step (`coalesce`, a transaction's meta).
- **Rust:** `live_layout` also answers `sections` (the page each starts on);
  `live_caret` takes `blocks`, to stay in a frame. In a frame a picture's
  width is a part of the frame's, and nothing turns to landscape
  (`in_frame`). Commands made in Rust that remove blocks must add
  `Document::frames_without(gone)`: accepting changes and deleting a chart do.
- **For session 5:** the frame of a picture (`kindOf` is `image`) has the
  Picture tab beside its own; crop handles must go before `press` moves the
  frame. Its width stays 100%: resize the frame.

**Checked on the cloud machine:** `npm test`, `npm run check`, the ast,
typeset, core, docx, cli tests (the six known failures only), and in jsdom
with the real app core: `frames.mjs` and `frames2.mjs` in the project folder's
`.task-notes` for this session's thread (draw, type, move, resize, layers,
order, lock, fit, picture, equation, pages, undo, tracked delete). **Not
run:** a real browser or Windows, so nobody has looked at it yet.

### Known limits (session 2)

- One frame at a time is selected; frames are not copied, or dragged to
  another page.
- The Down arrow at the end of a frame goes to the next line on the page,
  which may be another frame's. Ctrl+A selects the whole report.
- A line runs from the top left to the bottom right only.
- With changes tracked, moving, resizing and shapes are not tracked, and a
  page with text can't be deleted whole.
- The room Fit height leaves for a caption is one line (6 mm).

### Known limits (session 1)

- Text that doesn't fit its frame is cut off at the frame's edge.
- The Word copy shows a free-layout section's blocks one after another, in
  reading order, as ordinary text (Phase 15 places them).
- A free-layout page with the Print shop preset's bleed: frames are placed
  from the trim corner; not yet looked at in a print shop PDF.

## Text around pictures (session 3)

- **Model:** `wrap: bool` on `Image` and `Chart` (left out when false).
  `BlockContent::wrap_side(width_mm, text_mm)` says whether and where it wraps:
  placed left or right, and at least 30 mm for text beside a 5 mm gap. The PDF
  and the Word copy both ask it. A chart must be `half`. Not in columns, not in
  a frame (`Ctx::wraps`).
- **The layout is Typst's, patched** (`vendor/typst-layout`,
  `flow/beside.rs`; `DOCUGRID-PATCH.md`, "Fifth change"). The compiler writes
  `#place(right, block(width: ..)[figure]) <dg-wrap-50-30>` and, before the
  next block that isn't text, `#metadata(none) <dg-wrap-end>`. Paragraphs,
  headings and lists need nothing. So **session 4's sidebars can use the same
  label**: whatever stands in the `#place` is gone round.
- **Where it ends:** at the foot of the caption and 3 mm; sooner at a table,
  picture, chart, equation, contents list, index, reference list, page break or
  the section's end, which start below it. Headings go beside it, as in Word.
- **While `Ctx::wrapping`,** an indent is written as a block's inset, not
  `#pad`: only a plain block (`flows_around`) lets the picture through to the
  lines inside it. Anything else (shaded, bordered, callout, quote) is set
  narrower whole when it fits above the foot, else it starts below. Use plain
  blocks for new text wrappers.
- **Word:** the picture and its caption are paragraphs with the same
  `w:framePr` (`Writer::figure`), which Word shows as one frame with square
  wrap; they stay in reading order.
- **Screen:** `figureAfter` (`pagemath.js`, unit tested) has the rules of the
  switch: it moves a centred figure to the right, halves a wide one, and
  Centre or a full-width chart ends it. `editorCommands.figure` answers `wrap`
  and `canWrap`. Agents set `wrap` with `replace_block`, like `place`.
- **A chart in a free-layout frame** too low for it is made smaller
  (`fit: "contain"`); it was cut off at top and bottom.

**Checked on the cloud machine:** `tests/wrap.rs` (geometry left, right, Arabic,
lists, what starts below, page ends, the PDF/UA order), the Word test, the usual
packages' tests (the five that need the data engine fail only), `npm test`,
`npm run check`, clippy on ast, typeset and docx, a sample report looked at as a
PDF and as a Word file in LibreOffice, and in jsdom with the real app core
(`wrap.mjs` in this session's `.task-notes`). **Not run:** Windows, real Word,
veraPDF, e2e, and the speed test: pages with no wrapped picture are laid out as
before; typing beside one lays its paragraph out two or three times, which
session 6's speed test should measure.

### Known limits (session 3)

- A list item, or a quote, shaded or bordered paragraph, is narrow or full
  width as a whole; one that doesn't fit beside the picture leaves room empty.
- Beside a picture a justified paragraph breaks its lines first-fit.
- Tab stops in a paragraph beside a picture at the left count from the text
  beside it, so on the lines below its foot they stand further in.
- A footnote in the text beside a picture at a page's foot can push lines to
  the next page, where they stay narrow.
- Up from a full line can land in the caption when that is the nearest line.
- In Word a table or equation may stand beside the picture if there is room.

## Sidebars and pull quotes (session 4)

- **Model** (`docugrid-ast/src/sidebar.rs`): there is no list of boxes. A
  paragraph, heading or list says which box it is in, `Block::sidebar`
  (`side`, `width`, `text`, and a frame's `fill`, `line` and `inset`), and
  blocks one after another that say the same are one box, as Word does with
  framed paragraphs. So splitting, moving and deleting blocks need nothing
  more. `SidebarRun::at` finds a box and whether it stands `beside` the block
  above it; not below a table, picture, break or another box: then it stands
  beside the text below it. The PDF and the Word copy both ask it, and
  `Sidebar::has_room`.
- **PDF** (`compile/sidebars.rs`): the box is written after its paragraph as
  `#place(..) <dg-side-50-30>`, with `<dg-side-start>` before the paragraph.
  Our Typst sets it at that mark and reads it where it is written
  (`typst-layout`'s sixth change, `typst-pdf`'s second). A box taller than the
  page is an ordinary block there and goes on over the pages. In columns, in a
  frame or with no room it is a block among the text.
- **Word** (`docugrid-docx/src/sidebars.rs`): a text box anchored at the end of
  the paragraph's text, level with its top. Its height is reckoned from the
  letters; Word fits it to the text (`spAutoFit`). `Writer::large` is the look
  of large words, also for live values.
- **Editor:** the `sidebar` attribute of the three text nodes; `sidebarmodel.js`
  (no window), `sidebardoc.js` (transactions, Enter and Backspace at its edge,
  the plugin that keeps new text in the box), `sidebartab.js` (the tab and the
  Insert buttons, also **Key figure**). `cleanSidebar` keeps the keys in one
  order, since equal boxes are compared as JSON.
- **Agents** set `sidebar` with `insert_block` and `replace_block`; or with
  `add_sidebar` and `set_sidebar` (session 6). `TEMPLATE-GUIDE.md` has it.

**Checked on the cloud machine:** the unit tests, `tests/wrap.rs` (place, a page's
top, no room, taller than a page, the PDF/UA order also when the paragraph goes
on on the next page), the Word test, the usual packages' tests (the five that need
the data engine fail only), `npm test`, `npm run check`, clippy on ast, typeset
and docx, a sample report looked at as a PDF and as a Word file in LibreOffice,
and in jsdom with the real app core (`sidebar.mjs`, `quote.mjs` in this
session's `.task-notes`). **Not run:** Windows, real Word, veraPDF, e2e, the
speed test (typing in a paragraph with a box lays it out two or three times).

### Known limits (session 4)

- A box doesn't go along when the paragraph it stands beside is moved or
  deleted: it stands beside the one that is then above it.
- A quote is slanted only with a font that has italics; the built-in ones have
  none (the Word copy is slanted).
- Changes to a box's look are not tracked, like other settings of a block.
- A box near a page's foot can leave the first line of the next page narrow.
- In Word a box beside a list is level with the list's last item; notes in a box
  are in brackets, as Word has none in text boxes.
- Boxes hold text only: no pictures, tables or charts.

## Picture tools (session 5)

- **Model:** `Image` has `rotate` (whole degrees clockwise, 0 to 359, left out
  when 0) and `border` (a `FrameLine`) beside `crop`. First the crop, then the
  border round what is left, then the turn of both. `width` is that of the
  cropped picture with its border **before** it is turned, so turning doesn't
  change its size; it is made smaller only when it would be wider than the
  column or higher than 90% of the text. In a free-layout frame it is what the
  turned picture takes up, so 100 always fills the frame.
- **One place for the sizes:** `PictureBox::of` (`docugrid-typeset/src/picture.rs`,
  unit tested). The PDF and the Word copy both ask it. A picture of its own
  size, cropped, is as much smaller; a drawing (SVG) of its own size is now as
  wide in Word as in the PDF.
- **PDF:** `rotate(.., reflow: true, pad(.., block(image(..) + place(rect(..)))))`
  in the figure. The border is inside the width, half of it over the picture's
  edge (a block's `stroke` would be drawn under the picture).
- **Word:** `docugrid_media::turn` turns the picture itself by quarters; the
  rest, 45 degrees at most, is Word's own `rot`, with the room for it in
  `wp:effectExtent`. The border is `a:ln`.
- **Screen:** `picturemodel.js` (sums, unit tested) and `pictureedit.js` (the
  tab's groups, the crop handles on the pages). While cropping, `cropping` holds
  all of it and listens before the pages do; nothing changes in the report until
  it ends. `frameAfter` gives the frame of a picture alone in its frame, in the
  same undo step. `FigureBox::own` is a turned picture's size before it is
  turned; its box is what it takes up.
- **Agents** set `crop`, `rotate` and `border` with `replace_block`, or with
  `set_figure` (session 6).

**Checked on the cloud machine:** the unit tests of `picture.rs` and
`picturemodel.js`, `tests/wrap.rs` (a turned, cropped and bordered picture with
text around it, one in a frame), the Word and the media tests, the usual packages'
tests (the five that need the data engine fail only), `npm test`, `npm run check`,
clippy on ast, media, typeset and docx, a sample report looked at as a PDF and as a
Word file in LibreOffice, and in jsdom with the real app core (`picture.mjs` in
this session's `.task-notes`). **Not run:** Windows, real Word, veraPDF, e2e, the
speed test (typing is not touched), and nobody has seen the ribbon's new groups.

### Known limits (session 5)

- What is cut away stays in the .dgd file, so it can come back. It isn't in the
  PDF or the Word copy, but for drawings (SVG), whose hidden shapes stay in the
  file's data.
- The width is in whole percent of the column, so what a crop leaves can change
  size by half a percent.
- The classic editor shows a picture whole and upright, and doesn't fit a
  free-layout frame to it.
- A picture is turned by the buttons or a number, not by a handle on the pages.
- With changes tracked, crop, turn and border are not tracked, like other
  settings of a block.

## Agent commands and the guide (session 6)

- **Nine commands,** each one undo step. `frame_ops.rs` (docugrid-core): `frames`
  (lists pages, layers, reading order, clashes and the paper's size),
  `add_free_layout`, `add_frame`, `change_frame`, `delete_frame`,
  `delete_frame_page`. `figure_ops.rs`: `set_figure` (crop, rotate, border, width,
  place, wrap; a chart's width), `add_sidebar`, `set_sidebar`. All go through
  `Session::edit_step`, which `edit` and `insert_saved_text` now share. The
  screen doesn't use them: it makes the same changes in its editor.
- **Pages count from 1** in these commands, and the page after the last one is made
  when a frame is put on it. Frame and section ids are made up by the agent, as
  block ids are.
- **The same rules in two places:** `placed` and `change_figure` follow `figureAfter`
  in `pagemath.js`, and `new_sidebar` follows `newSidebar` in `sidebarmodel.js`.
  Change both.
- `insert_saved_text` after a block of a frame puts the text in that frame.
- **Guide:** new pages `free-layout.md` and `sidebars.md`; parts on wrapping, picture
  tools and what a crop hides in `inserting.md`; examples to ask for in `agents.md`.
  No new pictures.
- **e2e:** `pagelayout.spec.mjs` (a cover, a picture, a key figure), all new.

### Known limits (session 6)

- `set_figure` with `wrap: true` gives a picture of its own size 50% of the column
  (the screen first looks how wide it is).
- With changes tracked, `delete_frame`, `delete_frame_page` and leaving a block out in
  `change_frame` are refused when they would take text out.
- `change_frame` doesn't move a frame and change its blocks at once when the move
  changes the reading order.

### Typing speed

`typingcheck --in-process --keys 90` on the cloud machine (release, without link-time
optimisation), 95 keys in 100. The target is 100 ms.

| Report | As before | `--beside` (new: a wrapped picture and a sidebar at the paragraphs typed in) |
|---|---|---|
| 8 chapters | 17 ms at 33 pages | 17 ms at 39 pages |
| 28 chapters | 40 ms at 108 pages | 39 ms at 131 pages |

So the second and third layout of a paragraph beside something isn't felt. Phase 13
had 21 and 46 ms. Not measured: through the worker, on Windows, or with 1,056 pages.

## For the checks session

- **The Windows app's own code (`apps/desktop/src`) is untouched** in this phase, so a
  build that fails there fails in the crates. All crates were compiled on Linux only.
- **Never run:** veraPDF on a PDF with free-layout pages, wrapped pictures or sidebars
  (`vendor/typst-pdf` was patched for the reading order of sidebars), the whole
  red-team corpus, the 1,056-page memory check (508 of 520 MB before the phase) and
  the sandboxed worker on Windows.
- **e2e that never ran:** `pagelayout.spec.mjs`. Its likely weak spots are places
  on the page in pixels and the ribbon's buttons.
- **e2e that may fail for a good reason:** `ribbon.spec.mjs` checks that every tab fits
  the window. Insert has three more buttons, Picture three more groups, and Frame
  and Sidebar are new tabs.
- **The tests that fail on the cloud machine only:** five that need the data engine,
  and `only_the_font_styles_used_are_kept`.
- **Size:** no package or font was added in the phase.
- **Old pictures in the guide:** still those of before Phase 13 (see its notes).
