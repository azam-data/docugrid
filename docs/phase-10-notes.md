# Phase 10 notes (for the next session)

Read this first instead of exploring the code. Keep it short; update it at
the end of each session. `phase-9-notes.md` covers typing on the pages
(how a key reaches the classic editor's document and the caret follows);
`phase-8-notes.md` the live layout, the render worker and the speed test.

## Goal and plan

Tables, columns, headers, footers and pictures edited in place on the
pages, and a clean fallback to the classic editor for what the pages
can't edit yet (roadmap-v2 Phase 10, the last of "typing on pages"). One
session = one thread = one PR, sized for one day's usage.

- 10-1 (done): typing in table cells. A cell's text is Calc's: a box over
  the cell (as Excel's cell editor) sets the Calc cell; Tab and Enter
  step through the table; Delete empties a cell; Ctrl+Z undoes it in Calc.
  Empty cells hold a no-break space so they can be clicked.
- 10-2 (done): table rows and columns on the pages: a right-click menu on
  a cell (insert row above/below, delete row, insert/delete column, Open
  in Calc, table layout), Tab in the last cell adds a row; the insert
  buttons (table, picture, link, equation, value, page break, section) act
  at the page caret.
- 10-3 (done): running headers and footers edited in place: double-click the top
  or bottom margin to edit the section's header or footer (start, centre,
  end; text and page number fields) on the pages; master pages in
  `docugrid-typeset/src/theme.rs` (`Running`).
- 10-4 (done): pictures and charts on the pages: click to select (frame
  and handles), drag a handle to resize, Delete removes, arrows step past;
  zoom (Ctrl+wheel, Ctrl+plus/minus/0, a zoom box) for the pages.
- 10-5 (done): columns: balanced right-to-left columns; the fallback made clean
  (an equation, value or link opens its own editor from the page; the rest
  hands over with a "Back to pages" button). Then the speed test, the
  phase's ONE full check (all CI checks), and the combined manual list:
  Phase 9 items 1-25 (`phase-9-manual-checks.md`) plus Phase 10's
  (`phase-10-manual-checks.md`) (Human, 2026-12-21). Sessions 10-1 to
  10-4 run no full check.

Exact line breaks and split paragraphs (v1 page view limits) closed in
Phase 7: the pages are the PDF's own layout.

## Table cells (10-1)

- `docugrid-typeset/src/textmap.rs`: `Slot::Cell { row, col }` (row 0 the
  header row, data rows from 1). `compile.rs` `Ctx::cell_text` records each
  cell's text as one run (inline 0) in the live compile; an empty cell
  holds `EMPTY_LINE` (no-break space, PDF too) with a run of no length.
  Clicks, arrows and copy now reach cell text like any run.
- Core: `LiveSlot::Cell`, request `LiveCell { block, row, col }` →
  `Response::LiveCell` (table, sheet, Calc row/col 1-based, `input` as
  typed: formula with `=` or the formatted value, `header`, `source`
  pipeline, `rows`, `columns`). `live_place` takes a cell slot (offset 0).
  `live_ops.rs` `live_cell`, `cell_row`, `cell_col`. CLI policy `live_cell`
  (Read).
- Frontend `pageedit.js` "table cells" section: `cellKey` (Tab/Enter
  step, F2 edits, a letter or Backspace starts afresh, Delete empties,
  Ctrl+B and the like give a note), `editCell` → `openCellBox`
  (`.page-cell-box` in `app.css`), `finishCell` → `commitCell` →
  `calc.js` `setCellFromPages` (`calc_set_cell`, emits calc-changed) →
  `relayout`, then `setPages` places the caret in `live.cellTarget`.
  `live.cellUndo`/`cellRedo`: Ctrl+Z/Y run Calc's undo for cell changes
  made since the last report edit. Paste and input-method text in a cell
  open the box with that text. `pagemath.js` `cellStep`, `cellOf`.
- Column names (row 0) stay Calc's (renaming changes the report's uses).

## Table rows and columns, inserts (10-2)

- Calc (`docugrid-calc/src/edit.rs`): `insert_table_rows(name, at, n)`
  (data row 1-based; `rows + 1` adds after the last, above totals),
  `delete_table_rows`, `insert_table_columns(name, at, n)` (0-based; new
  columns named `ColumnN`, header cell written), `delete_table_columns`
  (one column stays). They share `insert_rows_growing`,
  `insert_columns_growing`, `delete_columns_shrinking` with the sheet-wide
  versions: whole sheet rows/columns move, as Calc's Insert rows does.
- Core: request `calc_table_edit { table, edit, row, col }`, `edit` one of
  `row_above`, `row_below`, `delete_row`, `column_left`, `column_right`,
  `delete_column` (`ipc::TableEdit`); one `calc_change` = one Calc undo
  step. CLI policy Change.
- Frontend `pageedit.js` "table rows and columns": `onContextMenu` →
  `cellMenu` (`#page-cell-menu`, made on first use, `.context-menu`,
  `.menu-sep`), `tableEdit` (counts in `live.cellUndo`; caret via
  `live.cellTarget`, `pagemath.js` `cellAfterEdit`), `deleteColumn`
  (confirm dialog), `setTableLayout` (`editorCommands.tableLayout`, a
  report change). Tab in the last cell: `addsRow` in `stepCell` and
  `finishCell`. Pipeline-filled tables: row/column items disabled.
- Inserts: `editor.js` `setInsertRunner(run, rect)`; `insertBlockAfter`,
  `insertInline`, `link` and `section` go through it. `pageedit.js`
  `insertAtCaret` puts the classic editor's cursor at the page caret
  (`editorTakesCaret`), or selects the caret's block (a table cell,
  caption, picture: the block goes after it); inline inserts and links
  need the caret in text. `insertRect` opens the equation and value
  popovers at the page caret.
- `.page-cell-box` CSS (missing from 10-1) is now in `ui/app.css`.

## Headers and footers (10-3)

- A header or footer belongs to a Master Page (`theme.rs` `Running`:
  start/centre/end lists of `RunningPart`), not to a section: a change shows
  in every section on that Master Page (the box says so).
- Core: request `set_running { master_page, part: header|footer, running }`
  (`ipc::RunningPlace`), `session.rs` `set_running`: like
  `set_document_font`, a theme change (validated, marks the file changed,
  answers the document state with new `page_looks`). Not in the report's
  undo history. CLI policy Change.
- Frontend `pageedit.js` "headers and footers": `onDoubleClick` →
  `runningAt` (`pagemath.js` `marginAt` with the section's Master Page
  margins; section from the clicked caret's block, `sectionOfBlock`, else
  the first text on this or the next 4 pages, `sectionOfPage`) →
  `openRunningBox` (`.page-running-box` in `app.css`; three slots as text
  with fields `{page}` `{pages}` `{title}` `{section}`,
  `runningToText`/`textToRunning`; Enter/Done/click elsewhere keeps,
  Escape/Cancel drops) → `setRunning` (`callInOrder('set_running')`,
  `setState`, `relayout`).
- Undo: `live.cellUndo`/`cellRedo` counts became `live.sideUndo`/`sideRedo`
  stacks: `'cell'` (Calc undoes) or `{ master, part, before, after }`
  (set back with `set_running`). A later report edit clears them
  (`clearSideUndo`), as before.
- Guide: `docs/guide/outline-sections.md` "Change a header or footer".

## Pictures, charts and zoom (10-4)

- AST: `BlockContent::Image { width: Option<u8> }`, percent of the column
  (10-100, validated); `docugrid_ast::image_width_mm` is the shown width
  for typeset `compile.rs` `image` and docx (none = own size, no wider
  than the column, as before). A chart's width stays its preset
  (`half`/`full_margin`/`auto_landscape`).
- Typeset `live.rs`: `LiveLayout::figures(page)` → `FigureBox { block,
  page, left, top, right, bottom }` (points), from `FrameItem::Image`
  items whose markup sits in a `#figure(..)` followed by its `<block-id>`
  label (`figure_of`); theme drawings are left out. `LiveCall::Figures`,
  core request `live_figures { pages }` → `Response::LiveFigures`. CLI
  policy Read.
- Frontend `pageedit.js` "pictures and charts": `figuresOn` (per page,
  `live.figures` dropped for changed pages in `setPages`), `selectFigure`,
  `drawFigure` (`.live-figure`, `.live-fig-handle` in `app.css`),
  `startResize`/`dragResize`/`endResize` (centred: grows both sides,
  `pagemath.js` `draggedWidth`, `widthPercent`, `columnWidthPt` from the
  section's Master Page look, `chartWidthFor`), `figureKey` (Delete via
  `blockMoves.remove`, arrows via a caret lookup just below/above).
  Width goes through `editorCommands.figure(id, width)` (one undo step).
  `refreshFigure` finds the selection again after a layout.
- Zoom: `live.zoom`, `scale()` = PX_PER_PT × zoom for sheets, caret,
  shade (`live.shade` kept) and frame; `setZoom` keeps the point under the
  mouse; `onWheel` (Ctrl), `zoomKey`, `#page-zoom` select (`ZOOMS`, Page
  width). Not saved between runs (the UI keeps nothing in storage).
- Guide: `docs/guide/inserting.md` "Make a picture or chart bigger or
  smaller", "Zoom the pages". Unit tests `tests/unit/pagefigures.test.mjs`;
  typeset `caret.rs` `a_picture_on_the_pages_is_found_with_its_box_and_width`.

## Columns and the hand-over (10-5)

- Typeset `compile.rs`: Arabic runs of columns go through `DG_RUN_FN` too
  (`dg-run(.., rtl, items)`, with `#set text(dir: rtl)` before the call):
  `columns` and the balancing grid both fill from the right. The "starts
  in the first column" test is a column index (`col == n - 1` right to
  left). A display equation is followed by `#metadata(id) <dg-eq-end>`.
- Typeset `live.rs`: `FigureBox.equation` (serde default false);
  `LiveLayout::equations(page)` (inside `figures`) takes the top from the
  equation's label and the bottom from its `<dg-eq-end>` mark, via the
  introspector; `right` = `left` (the frontend adds the column's width,
  `pagemath.js` `equationAt`). `picturesOf` keeps equations out of
  selecting and resizing.
- Frontend: `pageedit.js` `onDoubleClick` → `editItemAt` (after headers
  and cells): a display equation → `editor.js` `openEquation`; else the
  caret into the classic editor (`editorTakesCaret`) and
  `openItemAtCursor(dx)`: a link round the cursor → `editLink` (now takes
  the whole link when nothing is selected, also for Ctrl+K in the classic
  editor); an inline equation, value (`openValuePicker({ pos, reference })`
  changes it in place) or footnote (`editFootnote`) on the side the click
  was (`dx` ≥ 3 pt; right to left reversed). Ctrl+K on the pages →
  `editorCommands.link()`.
- Hand-over: `typeHere` shows `#back-to-pages` (note + button, `app.css`
  `.back-to-pages`, sticky at the top of the classic editor) instead of a
  toast; `setEditorMode` hides it on any change of view.
- Tests: typeset `caret.rs` `right_to_left_columns_are_balanced`,
  `a_display_equation_on_the_pages_is_found_between_its_paragraphs`; unit
  `pagefigures.test.mjs` (equations).

Speed at 10-5 (Linux, render worker): keys 95 in 100 within 25 ms (33
pages), 50 ms (108), 119 ms (297); main before 10-5 measured the same on
this machine (26, 56, 120 ms), so the session added no time; the machine
was slower than at 9-5 (18, 47, 89 ms).

## Key files

- `apps/desktop/frontend/src/pageedit.js`, `pagemath.js`, `calc.js`.
- `crates/docugrid-core/src/live_ops.rs`, `ipc.rs`, `session.rs`.
- `crates/docugrid-typeset/src/compile.rs` (`table`, `cell_text`),
  `textmap.rs`.
- Tests: typeset `tests/caret.rs` (`a_click_on_a_table_cell_names_the_cell`),
  core `tests/session.rs` (`live_cell_finds_the_calc_cell_of_a_table_cell`,
  `calc_table_edit_adds_and_deletes_rows_and_columns`,
  `set_running_changes_a_master_pages_header_and_footer`), calc unit
  `table_rows_and_columns_from_the_pages`, unit `pagemath.test.mjs`.

## Known limits (open)

- A cross-reference is changed in the Classic editor (the pages hand
  over); a footnote holds plain text only, as in the Classic editor.
- A double-click within 3 points of a value's or inline equation's edge
  is taken as a click on the letter beside it.
- After a box opened from the pages closes, click the pages to type again.

- Column names are changed in Tables & Calc, not on the pages.
- A cell's look (bold, fill, alignment) is set in Tables & Calc.
- Enter in the last row stops there (Tab in the last cell adds a row).
- Rows and columns are added across the whole sheet, as Calc's Insert
  rows does: a table beside it on the same sheet grows too when the row is
  inside it, and a column that would cut through another table on the
  sheet is refused.
- Delete column names no counts of what uses the column; formulas and
  values that use it by name show as broken (Ctrl+Z brings it back).
- A pipeline-filled table's rows and columns come from its pipeline.
- A cell holding a formatted number opens with the number as shown
  ("1,250"), as Calc's own cell editor does.
- Ctrl+Z after a cell change undoes it in Calc; after a later report edit,
  the cell change is undone from Tables & Calc.
- Leaving the cell box by switching windows also puts its text into Calc.
- A header or footer change is undone with Ctrl+Z on the pages only until
  the next report edit; after that, edit the header again. The top bar's
  Undo doesn't undo it.
- A picture's width is set on the pages only (no box for it in the
  Classic editor, which shows it); a chart is half or full width only.
- Arrows past a picture at the very bottom of a page put the caret on the
  nearest text of that page, not the next page.
- A picture's crop is still set where it was (not on the pages).
- Zoom goes back to 100% when the app starts again.
- Headers and footers hold text and the four fields only (no pictures,
  no bold); a page of generated lists finds its section from the text on
  the next pages.

## Session workflow

Own branch + PR, minimum local tests for what changed (typeset `caret`,
core `session` test by name, `npm test`, `npm run build` + `npm run
check`; clippy on changed crates), auto-merge (squash) on, end the turn.
Manual items in `docs/phase-10-manual-checks.md`. Speed test only when the
layout path changes and in 10-5.
