# Phase 9 notes (for the next session)

Read this first instead of exploring the code. Keep it short; update it at
the end of each session. Phase 8's notes (`phase-8-notes.md`) cover the
live layout, the render worker and the speed test.

## Goal and plan

Typing, deleting and formatting on the pages, with the Bangla and Arabic
input methods, right-to-left text and the caret in joined letters
(roadmap-v2 Phase 9). One session = one thread = one PR.

- 9-1 (done): letters, Backspace, Delete and typing over a selection in a
  paragraph's or heading's text; the caret follows the edit.
- 9-2: Enter and Shift+Enter, empty lines shown with a caret, undo and
  redo (Ctrl+Z, Ctrl+Y), cut and paste (Ctrl+X, Ctrl+V) on the pages.
- 9-3: formatting on the pages (Ctrl+B/I/U, the Home tab's buttons, style,
  font and size act on the page selection); typing in list items and
  captions.
- 9-4: the Bangla and Arabic input methods (composition through a hidden
  text box at the caret); the caret and Backspace inside joined letters.
- 9-5: right-to-left text (click, arrows and selection in RTL and mixed
  lines); speed test while typing; the phase's full check.

## How typing on the pages works (9-1)

The classic editor's ProseMirror document stays the one that is edited
(hidden while the pages show). A key on the pages:

1. `pageedit.js` `typeOnPage`: on the first key after a click or a caret
   move, `editorTakesCaret` maps the page caret (and selection start) to
   the editor with `live_edit_place` and selects there
   (`pageText.select`); `live.follow` is then true.
2. The edit runs in the editor (`pageText.insert` / `pageText.remove` in
   `editor.js`, Backspace and Delete from ProseMirror's `baseKeymap`), so
   it reaches the core through `sendChanges` (coalesced "Typing" undo
   step) like any classic edit.
3. `relayout()` (one at a time, keys meanwhile ride on the next one);
   when the layout has every key, `setPages` calls `followEditor`, which
   asks `live_place` (new: block + editor offset → caret) for the
   editor's selection and draws it.

A click, Escape or a moving key (`queueKey`, after `caughtUp`) ends
following; the next key maps the caret again. Typing keys are never
dropped (own chain on `live.keys`, no cap).

Hands over to the classic editor (`typeHere`, toast): Enter, input-method
keys, blank report, no caret yet, text outside paragraphs and headings
(lists, tables, captions), Backspace/Delete that would leave the text
(next to a table).

## Key files

- `apps/desktop/frontend/src/pageedit.js`: `typeOnPage`,
  `editorTakesCaret`, `followEditor`, `caughtUp`, `typeHere`.
- `apps/desktop/frontend/src/editor.js`: `pageText` (select, selection,
  insert, remove).
- `crates/docugrid-core/src/live_ops.rs`: `live_place`, `inline_place`
  (editor offset → text inline and byte; reverse of `edit_offset`).
  Request `LivePlace` in `ipc.rs`, `session.rs`; CLI policy list.
- `crates/docugrid-typeset/src/livehost.rs`: `LiveCall::Place { caret }`
  → `LiveReply::Caret` via `TextMap::pos` and `caret_box`.
- Tests: core `live_ops` unit test, typeset `tests/livehost.rs`, e2e
  `tests/e2e/pageedit.spec.mjs` ("typing on the pages …").

## Known limits (open)

- An empty paragraph has no text on the pages, so after deleting a
  paragraph's last letter the caret stays where it was drawn (9-2 shows
  empty lines).
- Ctrl+Z on the pages does nothing yet (9-2); undo in the classic editor
  undoes page typing.
- The editor's input rules (`# ` to a heading, `=` value picker) do not run
  on the pages.

## Session workflow

Own branch + PR, minimum local tests (core `live_ops`, typeset
`livehost`, `npm test`, `npm run build` + `npm run check`; clippy on
changed crates), auto-merge (squash) on, end the turn. Manual items in
`docs/phase-9-manual-checks.md`. Speed test only when the layout path
changes (9-1 did not: same `live_layout` per edit) and in 9-5.
