# Phase 4b part 2: Calc essentials

This part makes Tables & Calc usable as a spreadsheet: typing straight into
cells, pasting blocks from Excel, making and managing tables, sheets and
named cells, rows and columns, simple cell formats, frozen panes, and an
undo that covers all of it. Renames carry into the report in the same step.

## What changed

| Path | Purpose |
|---|---|
| `crates/docugrid-calc/src/edit.rs` | New. Snapshots for undo; batched cell writes; tables from a range or blank, rename, delete, convert to range, resize; sheets rename, delete, duplicate, move, tab colour, freeze; named cells; insert and delete rows and columns (tables and formulas follow); widths, heights, hiding; formats (number presets, decimals, bold, italic, fill, alignment) |
| `crates/docugrid-calc/src/structref.rs` | `rename_refs`: rewrites table, name and sheet references in a formula or a Data Pill, leaving strings and bracketed column names alone |
| `crates/docugrid-core/src/calc_ops.rs` | New. Calc's undo stack (50 steps, 256 MB at most); one undo step per change; a failed change leaves nothing behind; renames rewrite the report as one joint step; the impact count before a rename or delete; the grid window with frozen panes and hidden rows and columns |
| `crates/docugrid-core/src/calcdoc.rs` | New. Finds and rewrites references in report blocks (Data Pills, `{{…}}` in equations, table blocks) |
| `crates/docugrid-core/src/ipc.rs` | 28 new typed Calc requests; `calc_changed`, `impact`, `location`, `functions` answers |
| `crates/docugrid-typeset` | Table cells keep their bold, italic, fill and alignment in the PDF |
| `apps/desktop/frontend/src/calc.js` | Typing in cells, keyboard moves, copy and paste, name box, dialogs, sheet right-click menu, frozen panes, cell looks |
| `apps/desktop/frontend/src/ribbon.js` | Calc tabs: Home, Insert, Formulas, Table, Sheet, View |
| `apps/desktop/frontend/tests/e2e/calc.spec.mjs` | Typing, paste, table, name box, bold, undo and redo; a table rename that rewrites the report and undoes as one step |

## How it works

- **Typing:** select a cell and start typing; Enter moves down, Tab moves
  right, Shift goes back, Esc cancels, F2 edits what is there, Delete
  clears. Arrows move; Shift+arrow selects; Ctrl+Home goes to A1.
- **Copy and paste:** Ctrl+C copies the selection as tab-separated text,
  which Excel and Word take. Ctrl+V pastes a block from Excel (up to 10,000
  cells at once). Table header cells are not overwritten.
- **Tables:** Insert > Table makes the selection a table (the first row can
  hold the names, or Column1, Column2… are added above it). Insert > Blank
  table makes an empty one. The next free name (Table1, Table2…) is offered
  and can be changed. A new table is in the Document's table list at once;
  a table on a hidden sheet stays in the background list, so "shown or
  hidden" follows the sheet it is on.
- **Names:** select cells and type a name in the name box (left of the
  formula bar), or use Formulas > Name cells. In the report, type `=` and
  the name. Formulas > Name manager renames, repoints or deletes them.
  Names and table names start with a letter or `_`, use letters, digits,
  `_` or `.`, are up to 64 characters, and cannot look like a cell address.
- **Renames and deletes:** before a sheet, table or name is renamed or
  deleted, a dialog says where it is used (sentences, report tables,
  charts, formulas, data pipelines). A rename rewrites every use in the
  report, charts and formulas. Undo puts both back in one step.
- **Undo:** in Tables & Calc, the top bar's Undo and Redo (and Ctrl+Z and
  Ctrl+Y on the grid) step through Calc's own changes. If a rename also
  changed the report and the report has been edited since, Calc asks you to
  undo those report edits first, so the two never drift apart.

## Limits in this part

- Undo is snapshot-based (the whole workbook per step), so a very large
  workbook keeps fewer steps.
- A formula that mixes a table reference with a plain cell address (for
  example `=Sales[@Amount]*B1`) does not shift the `B1` when rows or
  columns are inserted or deleted. Pure A1 formulas and pure table
  formulas do shift.
- Inserting or deleting columns through the middle of a table is refused;
  use Table > Resize. Deleting rows that hold a table's header is refused.
- Cell formats reach the PDF. The Word copy keeps the values but not yet
  the fills and bold.

## Windows gate checklist (on your PC)

Download the `docugrid-phase4b2-windows-unsigned` artifact from the pull
request's CI run, unzip it, and start `docugrid.exe` (keep
`docugrid-dataworker.exe`, `duckdb.dll` and `dictionaries/` next to it).

1. **Typing in cells:** open Tables & Calc, click A1 and type `Item`, Enter,
   `Cash`, Enter, `Loans`. Click B1 and type `Amount`, Enter, `10`, Enter,
   `20`. Each value lands in its cell without using the formula bar.
2. **Bangla and Arabic in a cell:** switch to your Bangla phonetic
   keyboard, select C2 and type শক্তিশালী. Switch to Arabic and type a word
   in C3. Both show correctly in the cell and in the formula bar.
3. **Paste from Excel:** copy a 3×3 block of numbers in Excel, click E1 in
   Calc and press Ctrl+V. All nine values appear. Copy them back with
   Ctrl+C and paste into Excel or Notepad.
4. **Make a table:** select A1:B3, Insert > Table, keep the offered name or
   type `Sales`, Create. The navigator shows `Sales (2)`.
5. **Name a cell and use it:** click B3, type `LoanTotal` in the name box,
   Enter. In the Document, type `=` and pick or type `LoanTotal`. The value
   20 shows in the sentence.
6. **Rename used in the report:** back in Calc, click inside Sales, Table >
   Rename. The dialog says where it is used. Rename it `Revenue`. The
   Document's Data Pills now read `Revenue[…]` and still show values.
7. **Undo the rename:** in Calc press Ctrl+Z (or the top bar's Undo). The
   table is `Sales` again and so are the Data Pills.
8. **Delete and undo:** Table > Delete on Sales; the report's pills show as
   broken. Undo brings the table and the values back.
9. **Formats reach the PDF:** insert Sales as a table in the report. In
   Calc, make its first data row bold with a yellow fill. Export the PDF:
   that row is bold on yellow.
10. **Sheets and panes:** right-click a sheet in the navigator: Rename,
    Duplicate, Move, Tab colour and Delete work. View > Top row keeps row 1
    in view while you page down.
11. **Fits at 720p:** at 1280×720, every Calc ribbon tab fits with no scroll
    bar.
