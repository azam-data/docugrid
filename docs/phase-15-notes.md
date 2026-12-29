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
   height for it.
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
  (`text_width`), as Typst sets a paragraph in one width. Heights may differ. A
  wider frame has room left at its right. **The screen should keep linked frames
  equally wide** (15-2): give the next one the width, and resize them together.
- **Agents:** `add_frame` with `continues: <frame>`, and `link_frames {from, to}`, which
  puts the blocks of `to` after those of `from`'s chain. `delete_frame` and
  `delete_frame_page` keep text that has another frame. There is no unlink command:
  delete the later frame.
- **Screen so far:** a file with links opens and is drawn right; `headOf`,
  `withoutFrame`, `clashes`, `fitBlocks`, `removeFrame` and `removePage` know them, and a
  click in a linked frame puts the caret in its text. `cutOff`, `fit`, `kindOf` and the
  lists don't yet: a head is said to be cut off when its text ends lower on another
  page, and a linked frame is listed as an empty text frame.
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

