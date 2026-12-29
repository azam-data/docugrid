# Phase 15 notes (for the next session)

Read this first instead of exploring the code. Keep it short; update it at
the end of each session. Plan: `roadmap-v2.md`, "Phases 14 and 15".
`phase-14-notes.md` has the free-layout model, its screen, the sidebars and
the agent commands this phase builds on, and `phase-13-notes.md` how to run the
tests. The rules are those of Phase 14 ("How this phase is built"): branch
`phase-15`, made from `main` on 2026-12-29 (01542a2); no pull request until a
small session after the last one; add nothing large (the download is 82.7 of
85 MB); packages the project doesn't list yet need a yes of their own.

## The four sessions

1. **15-1:** linked frames in the model, its checks, the PDF and the agent
   commands. (Done.)
2. **15-2:** linked frames on the screen: a Link button on the Frame tab (then
   click the next frame, or draw a new one), Unlink, the chain shown on the
   pages and in the Frames list, the caret and the arrow keys from frame to
   frame, which frame's text is cut off (only the last of a chain's can be), Fit
   height for it. (Done.)
3. **15-3:** free-layout pages in the Word copy: each frame placed where it is
   on the page (text boxes, linked ones as Word's own linked text boxes, shapes
   and pictures), in reading order.
4. **15-4:** cover and flyer templates, the guide's pages, e2e tests, tidy up,
   notes for the checks session.

## Linked frames (session 1)

- **Model** (`docugrid-ast/src/canvas.rs`): `FrameContent::Linked { from }`. Only
  the first frame of a chain (its **head**) names blocks, all of them; a later one
  names the frame before it. So the rules on blocks are as before, a chain is read
  as one run in its head's place, and where the text breaks is never in the
  file. `check_links`: no forks or rings, from a shape or backwards over pages.
  Files without links are written as before; builds before this one refuse a file
  that has them.
- **Helpers:** `Canvas::head`, `chain`, `next`, `frame`, and `without_frame`, which
  gives the text to the next frame when its own goes, so text is only lost with
  the last frame of its chain. `keeping` drops a chain whose blocks are gone.
  `draw_plan` is now a method of `Canvas` (a chain's frames need each other).
- **PDF** (`compile/linked.rs`; `typst-layout`'s seventh change, `flow/linked.rs`):
  the text is written once (`#let dg-linked-0 = [..]`), and each frame is a block
  with that variable and `<dg-link:N:W:H.H.H:ID>`, which our Typst fills with part
  N. All parts have the head's `#place(..) <dg-chain:ID>` as their parent, so a
  paragraph cut between frames is one paragraph in the tags.
- **Width:** the text is set as wide as the narrowest frame of the chain
  (`text_width`), as Typst sets a paragraph in one width. Heights may differ. The
  screen keeps linked frames equally wide; an agent's may differ, and a wider
  one then has room left at its right.
- **Agents:** `add_frame` with `continues: <frame>`, and `link_frames {from, to}`, which
  puts the blocks of `to` after those of `from`'s chain. `delete_frame` and
  `delete_frame_page` keep text that has another frame. There is no unlink command:
  delete the later frame.
- `Canvas::head` walks all frames for each frame; fine for the hundreds a page has.

**Checked on the cloud machine:** the unit tests of `canvas.rs`, `canvasmodel.js` and
`canvasdoc.js`, `tests/canvas.rs` (a PDF/UA export of a text through three frames on
two pages, every paragraph once, whole and in reading order; the caret in the
later frames), `tests/agent.rs`, the usual packages' tests (the six known
failures only), `npm test`, `npm run check`, clippy on ast, typeset, core and cli,
and the picture of a PDF looked at. **Not run:** veraPDF
(`canvas-linked.pdf` is written for it in CI), Windows, a real browser or jsdom, the
speed test (typing in a chain lays the whole text of the chain out again).

### Known limits (session 1)

- Frames of different widths: see **Width** above.
- Text that doesn't fit the last frame of a chain is cut off there, as in a frame
  without links; nothing tells an agent so but `preview`.
- The Word copy shows the text once, in reading order, as before (15-3).
- A picture's or chart's size goes by the narrowest frame's width; one too tall for
  what is left of a frame goes to the next.
- Text links forwards only: to the same page or a later one of its section.


## Linked frames on the screen (session 2)

- **Sums** (`canvasmodel.js`): `chainOf` (the frames a text runs through, `{ page,
  frame }`), `nearestInChain`, `evenChain` (same width and inset).
- **Changes** (`canvasdoc.js`): `linkFrames` (from any frame of a chain it goes on after
  the last; the blocks of the frame linked to come after the text, an empty line
  goes), `addLinked` (a new frame), `unlinkFrame` (all the text stays before the cut;
  the frame after it gets an empty paragraph), `linkProblem` (why not, in words).
  `changeFrame` keeps a chain equally wide. A frame of a chain is always `kindOf`
  'text'.
- **Link button:** a tool, `'link'`, beside the ones that draw (`ui.tool`, `ui.link` in
  `canvasedit.js`); a click links, a drag makes a new frame. `edit` there refuses
  a new width while another frame of the chain is locked.
- **Which part a frame shows:** all frames of a chain name the same blocks, so
  `live_caret` and `live_blocks` take an `area` (`LiveArea`: the frame's box; the last
  one's has no bottom). `textOf(section, frame)` gives the page editor `{ blocks,
  tries(point) }`, where to look for a caret; `beside` and `press` answer with it now,
  not with a list of blocks. In a frame that the text doesn't reach, the caret goes
  to the text's end.
- **Up and Down** (`onward`, asked by `moveCaret`): from a frame's last line to the next
  frame of the chain, at the same distance from its left edge. Left and Right needed
  nothing.
- **Cut off and Fit height:** only for the frame that shows the end of its text
  (`showsEnd`).
- **Shown:** numbers and a dashed line for the chain in use (`chainMarks`); "2 of 3" in
  Layers, one row with its pages ("p. 1–2") in Reading order.

**Checked on the cloud machine:** `npm test`, `npm run check`, `tests/canvas.rs`,
`livehost.rs`, `caret.rs` and `wrap.rs` of typeset, clippy on typeset and core, and in
jsdom with the real app core: `links.mjs`, `links2.mjs` (link by a click and a drag,
marks, lists, caret, arrows over two pages, cut off, fit, widths, unlink, undo,
selecting) and Phase 14's `frames.mjs`, in the project folder's `.task-notes`. **Not
run:** a real browser or Windows, the core, cli and docx tests, the speed test.

### Known limits (session 2)

- A frame is linked after the last one of a chain only: to put one in between, unlink
  and link again.
- Only the page in use shows the chain's marks; those on other pages show when a
  frame there is in use.
- Two frames of one chain above each other, the last one on top: text without room
  in the last one runs over the other's place, and the cut-off warning may then be
  wrong.
- With changes tracked, linking and unlinking themselves are not tracked.
- Page Up and Page Down go by the page, not by the chain.

### For session 4

- The guide's free-layout page says nothing of Link and Unlink yet.
- Speed: typing in a chain lays the whole chain out again. Not measured in session 2;
  run the speed test at the phase's end.
