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
- 9-2 (done): Enter and Shift+Enter, empty lines shown with a caret, undo
  and redo (Ctrl+Z, Ctrl+Y), cut and paste (Ctrl+X, Ctrl+V) on the pages.
- 9-3 (done): formatting on the pages (Ctrl+B/I/U, the Home tab's buttons, style,
  font and size act on the page selection); typing in list items and
  captions.
- 9-4 (done): the Bangla and Arabic input methods (composition through a
  hidden text box at the caret); the caret and Backspace inside joined
  letters.
- 9-5 (done): right-to-left and mixed lines (click, arrows, selection,
  the caret where directions meet); speed test. The full check runs with
  Phase 10's, after Phase 10 (Human, 2026-12-21).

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

## Enter, empty lines, undo, cut and paste (9-2)

- Every edit goes through `editOnPage(edit, key, there)` in `pageedit.js`
  (maps the caret, runs `edit` on the editor, relayouts, follows).
  `pageText.split` (ProseMirror `splitBlock`), `lineBreak`, `paste`
  (`view.pasteHTML`/`pasteText`, same cleaning as a classic paste); all
  edits go through `runInText` (refuses one that leaves text).
- Empty lines: `compile.rs` `Ctx::empty_line` adds a no-break space
  (`EMPTY_LINE`; a zero-width space leaves no glyph) to a paragraph or heading with no inlines or ending in a
  line break, in every compile (PDF too, so the pages match it). In the
  live compile it is a run of length 0 at place `inlines: [len]`.
  `live.rs` `runs()` cuts run values to the run's length; `keys.rs`
  `letters()` clamps letters to it. Core `live_ops.rs`: `inline_place`
  gives `(len, 0)` on the empty line, `edit_offset` maps it back.
- Undo/redo: `undoKey` in `pagemath.js`; `undo(true)`/`redo(true)` in
  `editor.js` put the editor's cursor at the end of the change
  (`setDocument(doc, 'change')`), then the pages follow. `main.js`'s
  window Ctrl+Z skips `#page-editor`. `followEditor` falls back to
  `placeAgain` when the cursor is not in paragraph/heading text.
- Clicks: `live.rs` `nearest` now ranks the nearest line first, then the
  nearest letter on it (a click right of a short or empty line stays on
  it; a click in the bottom margin goes to a footnote there).
- Cut: `isCutKey` (Ctrl+X, Shift+Delete) → `cutSelection` (copy, then
  remove). Paste: the `paste` event on `#page-editor`.
- Tests: core `live_ops` (empty line), typeset `tests/livehost.rs`
  (`empty_lines_take_a_line_and_hold_the_caret`), unit `pagemath`, e2e
  "Enter, empty lines, undo, cut and paste …".

## Formatting, lists and captions (9-3)

- Places are now `{ block, slot, offset }`; `slot` is `'body'`,
  `{ item: path }` or `'caption'` (serde `LiveSlot`). Core `live_ops.rs`
  `slot_inlines` finds the text for a slot; `live_place` takes `slot`
  (default body); `live_edit_place` answers it back. `compile.rs`
  `empty_line` uses `self.slot`, so an empty list item holds a caret.
- `editor.js` `textPlace`/`textPos` walk list items (doc > section >
  list > list_item > item_text, sublist levels by twos). `pageText.split`
  uses `splitListItem` then `splitBlock`.
- Formatting: `setFormatRunner` (editor.js) — the Home tab's format
  buttons, style/font/size/language boxes and colour picks go through
  it; `pageedit.js` `formatOnPage` maps the page selection into the
  editor, runs the command, relayouts and follows. Ctrl+B/I/U:
  `formatKey` (pagemath.js).
- Captions are attrs, not editor text: `live.caption = { block, anchor,
  head }` while typing in one; `captionEdit` → `editPlainText`
  (pagemath.js) → `pageText.setCaption`. Plain text only (as the classic
  caption box); a caption with marks or values hands over.

## Input methods and joined letters (9-4)

- The keyboard's focus on the pages is `#page-input`, a textarea inside
  `#page-editor` (made in `initPageEditor`, styled `.page-input` in
  `ui/app.css`). `focusPages()` focuses it; a focus on `#page-editor`
  itself (now `tabindex="-1"`) bounces to it. `drawCaret` calls
  `placeInput` to keep it at the caret, so an input method's composing
  text and choices show there (`.composing` makes it visible).
- Keys: `onKeyDown` ignores input-method keys (`isInputMethodKey`:
  `isComposing`, `Process`, keyCode 229). Single letters still come
  through `keydown` (prevented, so the box stays empty). Text that comes
  as input instead (several letters, AltGr, Avro) is taken in
  `onBeforeInput` (`insertText`); `compositionend` types the composed
  letters (`typeText`), then empties the box. A handover with such text
  inserts it whole at the classic editor's cursor.
- Backspace takes one character (a conjunct comes apart as typed);
  Delete takes a whole letter (`firstLetterLength`, `Intl.Segmenter`
  graphemes) in `pageText.remove`.
- `LiveLayout::caret_box`: an offset inside a cluster (undo can leave it
  there) is drawn at the cluster's trailing edge (`inside`), so the caret
  never goes missing. Test `a_place_inside_joined_letters_is_drawn_after_them`
  (typeset `tests/caret.rs`).
- `.page-editor:not(:focus-within)` dims the caret (was `:focus`).
- Tests: unit `pagemath` (`isInputMethodKey`, `firstLetterLength`), e2e
  "input methods and joined letters on the pages …".

## Right-to-left and mixed lines (9-5)

- A glyph's direction (`PlacedGlyph::rtl`) now comes from its text item,
  not the language: `runs_right_to_left` in `live.rs` (glyph places go
  down in an RTL item; one letter goes by its script, `strong_direction`;
  a sign alone by the language). An English word or a number in Arabic
  text is LTR, an Arabic word in English text RTL.
- Left/Right (`keys.rs` `step_on_line`) are visual: over the next letter
  on the line the way the arrow points (letters = glyphs merged by run and
  `at`; zero-width ones skipped); past the line's edge, `continuation` on
  in the text's order (`line_is_rtl`). A place inside joined letters
  (`inside_letter`) still steps in the text's order. Ctrl+Left/Right go by
  the letter at the caret (`rtl_at`).
- Clicks: `CaretHit::at` is the edge of the letter clicked
  (`letter_edge`); livehost draws it, falling back to `caret_box`.
- `caret_box` where the letters on either side differ in direction: drawn
  by the letter before (where its script goes on), unless that is a space.
- `#page-input` has `dir="auto"` (Arabic composes right to left).
- Tests: typeset `tests/caret.rs` (`a_number_or_english_word_in_arabic_…`,
  `arrows_in_mixed_lines_…`, `a_click_where_directions_meet_…`).

## End of Phase 9 (for Phase 10)

Typing, deleting, Enter, undo/redo, cut/paste, formatting, lists,
captions, Bangla/Arabic input and RTL lines all work on the pages in
paragraph, heading, list and caption text. Still handed to the classic
editor (`typeHere`): table cells, captions with marks or values, edits
that would leave the text, the Home tab's insert buttons. Phase 10 takes
tables, columns, headers, footers and pictures; its last session runs the
one full check (all CI + Phase 9 items 1-25 and Phase 10's list).
Speed at 9-5 (Linux, render worker): keys 95 in 100 within 18 ms (33 pages), 47 ms (108), 89 ms (297); clicks 0.1 ms; peak 636 MB.

Hands over to the classic editor (`typeHere`, toast): blank report, no caret yet, table cells, a caption with more than
plain text, Backspace/Delete that would leave the text (next to a
table).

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
- Tests: core `live_ops` unit tests, typeset `tests/livehost.rs` and
  `tests/caret.rs`, unit
  `pagemath`, e2e `tests/e2e/pageedit.spec.mjs` ("typing on the pages …",
  "formatting and lists on the pages …").

## Known limits (open)

- A paragraph with only a value, equation or link (no text) still has no
  caret place; after such an inline the caret shows at the text before it.
- Cut hands over to the classic editor when either end of the selection
  is outside paragraph/heading text; the text is then copied, not removed.
- Undo puts the caret at the end of what changed (Word selects it).
- The editor's input rules (`# ` to a heading, `=` value picker) do not run
  on the pages.
- A caption emptied on the pages is no longer laid out, so the caret is
  not shown until a letter is typed again.
- Tab and Shift+Tab (indent list items) are not on the pages yet.
- The Home tab's insert buttons (picture, table, link, equation) still
  act at the classic editor's cursor.
- While an input method composes, its box at the caret covers the text to
  its right; the page shows the letters only once they are given.
- Undo can leave the caret inside joined letters: it is drawn after them,
  and the next key goes in at the real place (inside).
- Home and End go to the line's start and end in the text's order; in a
  mixed line that can be inside the line on the page (as in Word).
- Where directions meet, one place in the text has two edges; arrows
  reach one of them (the other by a click or End).
- RTL columns are not balanced yet (Phase 10 or later).

## Session workflow

Own branch + PR, minimum local tests (core `live_ops`, typeset
`livehost`, `npm test`, `npm run build` + `npm run check`; clippy on
changed crates), auto-merge (squash) on, end the turn. Manual items in
`docs/phase-9-manual-checks.md`. Speed test only when the layout path
changes (9-1 did not: same `live_layout` per edit) and in 9-5.
