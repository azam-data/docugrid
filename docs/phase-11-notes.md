# Phase 11 notes (for the next session)

Read this first instead of exploring the code. Keep it short; update it at
the end of each session. Plan: `roadmap-v2.md`, Phase 11 (writing tools,
11 sessions). `phase-10-notes.md` covers the page editor.

## How this phase is built

- One branch, `phase-11`, made from `main` on 2026-12-23. Each session is a
  new thread: start from the branch's newest commit, read this file, do
  your part, run quick local tests for what you touched, commit, push, and
  add to this file and `phase-11-manual-checks.md`.
- No pull request until the last session (the second of 11-8). A push to `phase-11`
  starts no CI. The last session opens the one PR, runs the full checks,
  fixes, merges, and brings the guide pages up to date (`docs/guide`).
- This machine has no Chromium for Playwright (downloads are blocked), so
  e2e tests are written but first run in the last session's CI.

## Calc copy, cut and paste (11-1, done)

- Cause: `calc.js` copied `selectionText()` (the shown text of on-screen
  cells only) and cut also cleared the cells at once, so formulas were lost.
- `docugrid-calc/src/moveref.rs`: `move_refs(formula, map)` rewrites each
  A1 reference end (`RefEnd`: row/col, `$` flags; whole columns/rows too);
  `RefEnd::shifted` moves the parts without `$`. Quotes, `[...]`, sheet
  names, functions and names are left alone; off the sheet gives `#REF!`.
- `docugrid-calc/src/clip.rs`: `copy_cells(sheet, range, cut)` →
  `CellClip` (input as written, value, whole IronCalc `Style`, shown text,
  max 10,000 cells); `paste_cells(clip, sheet, top, left, PasteMode,
  transpose)`, modes `all`, `formulas`, `values`, `formats`. Transpose
  swaps the offsets of fully relative refs. A cut re-reads the source at
  paste time, pastes formulas unchanged, empties the source (except where
  it landed), and only pastes as `all`, untransposed.
- Core: requests `calc_copy {sheet, range, cut}` → `calc_clip {text,
  sheet, range, cut}`; `calc_paste {sheet, top, left, mode, transpose}`
  (undo labels "Paste in Calc", "Move cells in Calc"). The clip is
  `OpenDoc.calc_clip` (session only, dropped with the document; a cut
  pastes once). CLI policy: copy Read, paste Change.
- UI `calc.js` "copy and paste" section: the copy event puts the on-screen
  text on the clipboard at once, then `holdCopy` asks Rust and writes the
  full text with `navigator.clipboard.writeText`. Ctrl+V pastes the held
  cells when the clipboard text matches (`sameText`), else plain text as
  before. Dashed mark `cell-copied` / `cell-cut` (`app.css`), Escape drops
  it. **Paste** button (Home > Edit) and `Ctrl+Alt+V` open `pasteMenu`;
  `popMenu` is the shared pop-up menu (the sheet menu uses it too). The
  app can't read the system clipboard (policy), so the button pastes only
  cells copied in Calc and says so otherwise.
- Known limits: a cut doesn't update other formulas that point at the
  moved cells (Excel does); error values paste as text with Values only;
  pasting from Excel still brings text only (11-2 covers richer paste).
- Tests: `cargo test -p docugrid-calc` (clip, moveref), core
  `tests/session.rs` `calc_copy_and_cut_keep_formulas`, e2e
  `calc.spec.mjs` "copy, cut and paste keep formulas" (not yet run).
