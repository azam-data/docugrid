# Phase 7 part 3: the pages as the default editor

The third part of Phase 7, typing straight onto the laid-out pages
(WYSIWYG). Parts 1 and 2 built the live layout and the caret and selection
engine. This part puts them in the app: the window now opens on the
report's real pages, laid out as in the PDF, with a blinking caret where
you click and a selection that can run across pages. The editor of earlier
versions stays under **View › Classic editor**.

Typing on the pages comes in Phase 9. Until then, a key that would type
opens the classic editor at the caret's place and types there, so no work
waits on it.

## What was built

- **The live layout in the render worker.** The page editor's layout lives
  in the sandboxed render worker, like every other layout, so a hostile
  report is laid out out of reach of the PC's files and a stuck layout is
  stopped by ending that process. One worker of the pool (two at most)
  keeps the layout between edits; previews and exports use the other.
  Closing the page editor gives that worker back.
  - `docugrid-typeset/src/livehost.rs`: `LiveCall` (update, page pictures,
    caret, selection), `LiveReply`, `LiveHost` (holds the `LiveLayout`; a
    new world only when the files or fonts change), the `LiveRunner`
    trait and `LocalLive` (in this process, for tests and tools).
  - `docugrid-renderworker`: `Request::Live` / `Response::Live`; page
    pictures travel as blobs. `RenderPool` implements `LiveRunner`.
- **App commands** (`docugrid-core/src/live_ops.rs`): `live_layout`
  (sizes and changed pages), `live_svgs` (at most 20 pictures at a time),
  `live_caret`, `live_select`, `live_edit_place` (a caret's place in the
  classic editor) and `live_end`.
- **The page editor** (`frontend/src/pageedit.js`, arithmetic in
  `pagemath.js`): one sheet per page at its real size; pictures fetched
  only for pages on or near the screen; the caret drawn at the letter and
  blinking (still when Windows turns animations off); drag to select,
  with scrolling near the edges, and `Shift`+click to select from the
  caret; `Esc` clears. A blank report shows an empty page and starts no
  worker.
- **View menu:** **Pages** and **Classic editor** on the Document panel's
  View tab. Outline and "go to block" links open the classic editor at
  the block.

## Tests

| Where | What |
|---|---|
| `docugrid-typeset/tests/livehost.rs` | pages, changed pages, pictures, caret and selection through `LocalLive`; refusals before the first layout and after closing; calls survive JSON |
| `docugrid-renderworker/tests/pool.rs` | the layout is kept in one worker between edits (only the edited page changes), previews still run beside it, closing gives it back |
| `docugrid-core` `live_ops` unit test | the classic editor's offset from a page place (UTF-16, other inlines count 1, Bangla) |
| `frontend/tests/unit/pagemath.test.mjs` | points to pixels and back, caret and shading boxes, which keys type, which pictures to fetch |
| `frontend/tests/e2e/pageedit.spec.mjs` | opens on the pages; View switches editors; a click shows a blinking caret on page 2; `Shift`+click shades two pages; a drag starts a new selection; a key types in the classic editor at the caret |

Other end-to-end tests start in the classic editor (the `startEditor`
option of the test fixture), as they type.

## Limits in this part

- The choice of editor is not kept: the window always opens on the pages
  (the window keeps nothing in browser storage).
- Typing, the arrow keys and copying are not on the pages yet (arrow keys
  and copying in 7-4, typing in Phase 9). The ribbon's formatting buttons
  act on the classic editor.
- After every change the whole document is laid out again (Phase 8 lays
  out only the changed page), and the caret and selection are cleared.
- Outline clicks open the classic editor.
- No zoom (the pages show at their real size).

## Windows check

See [phase-7-manual-checks.md](phase-7-manual-checks.md), items 6 to 11.
