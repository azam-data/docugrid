# Phase 4b part 4a: formulas, pivot buttons, chart totals

This part adds what Excel users reach for when writing formulas, and fixes
two points from the part 3 review.

- A formula helper: while a formula is typed, a tip shows the syntax of
  the function the cursor is in, with the current argument in bold. While
  a function name is being typed, the tip lists the functions that start
  with it.
- A function library on Calc's Formulas tab, grouped as Excel groups it:
  Financial, Logical, Text, Date & Time, Lookup & Reference, Math & Trig
  and More functions (Statistical, Engineering, Information, Database,
  Compatibility), plus Insert function and AutoSum.
- The pivot table builder's field buttons are now F, R, C and V, one
  colour each, so the field names keep their room.
- Charts leave out "Total" rows by default, so a pivot's grand total no
  longer dwarfs the bars it adds up.

## What changed

| Path | Purpose |
|---|---|
| `apps/desktop/frontend/src/functions.js` | New. All 497 functions the Calc engine runs, in Excel's groups, with their syntax; reads which function and argument the cursor is in |
| `apps/desktop/frontend/src/fxhelp.js` | New. The syntax tip and the list of matching names |
| `apps/desktop/frontend/src/calc.js` | The helper on cells and the formula bar; function drop-downs, AutoSum and the Insert function box (Shift+F3) |
| `apps/desktop/frontend/src/ribbon.js` | Formulas tab: Function library group |
| `apps/desktop/frontend/src/data.js`, `ui/app.css` | F, R, C, V buttons in four colours; the area boxes carry the same letter and colour |
| `crates/docugrid-charts/src/spec.rs`, `crates/docugrid-core` | `skip_totals` on a chart's table link and on `chart_from_table`; the answer counts the table's Total rows |
| `apps/desktop/frontend/src/charts.js`, `ui/index.html` | "Leave out the Total row" tick box in the chart creator, shown when the table has one |
| `crates/docugrid-calc/src/lib.rs` | Test: every function in the library is one the engine runs |

## How it works

- **Syntax tip:** it reads the formula up to the cursor, skipping text in
  quotes, quoted sheet names and `{...}` arrays, to find the innermost
  function call and which argument the cursor is on. For functions with
  repeating arguments (`SUM`, `SUMIFS`, `IFS`) a later argument maps back
  onto the repeating one, as Excel's tip does.
- **Name list:** up to 8 names, shortest first. Tab puts the highlighted
  one in with its `(`; ↑ and ↓ pick another; Escape closes the list. Enter
  still finishes the cell.
- **Function library:** each group button opens a list; pointing at a
  name shows its syntax. Picking one puts `NAME()` in the formula being
  typed (with a `+` before it if needed), or starts a new formula in the
  selected cell, with the cursor between the brackets.
- **AutoSum:** `=SUM(...)` over the numbers just above the cell, or just
  to its left; with none, `=SUM()`.
- **Insert function:** search by name, narrow by group, see the syntax,
  Insert or double-click. A formula being typed stays open while the box
  is up.
- **Chart totals:** a row counts as a total row when one of its cells
  reads "Total", which is what a Group step's grand total and subtotals
  write. Saved charts keep the choice, and live charts keep leaving those
  rows out when the table is refreshed.

## Limits in this part

- The tip gives syntax, not a description of each function.
- Functions after a repeating group (`SWITCH`'s default, `LET`'s
  calculation) are shown on the repeating argument while typing.
- A real data row whose label is exactly "Total" is left out too; untick
  the box to keep it.
- Still to come in part 4b-4b: the Charts panel, New table and New chart
  from the document, pivot charts and Edit pivot.

## Windows gate checklist (on your PC)

Download the `docugrid-phase4b4a-windows-unsigned` artifact from the pull
request's CI run, unzip it, and start `docugrid.exe` (keep
`docugrid-dataworker.exe`, `duckdb.dll` and `dictionaries/` next to it).

1. **Name list:** in an empty cell type `=VLO`. A list under the cell
   shows VLOOKUP. Press Tab: the cell reads `=VLOOKUP(`.
2. **Syntax tip:** the tip shows
   `VLOOKUP(lookup_value, table_array, col_index_num, [range_lookup])`
   with `lookup_value` in bold. Type `A1,`: `table_array` turns bold. Press
   Escape.
3. **Formula bar:** click a cell, click in the formula bar, type
   `=ROUND(`. The same tip shows under the bar.
4. **Function library:** Formulas tab. Select an empty cell and open Math
   & Trig. Point at SUM to see its syntax, then click it: the cell reads
   `=SUM()` with the cursor inside. Click two cells to fill it in, Enter.
5. **More functions:** open More functions > Statistical and pick AVERAGE.
6. **AutoSum:** under a column of numbers, press AutoSum: the sum of the
   numbers above appears in the cell. Enter.
7. **Insert function:** press Shift+F3 (or Insert function), type `pmt`,
   check the syntax line, press Insert.
8. **Pivot buttons:** Data panel > Combine > Pivot table. Each field has
   four small coloured buttons F, R, C, V; pointing at one says what it
   does. The area boxes carry the same letters and colours, and long field
   names are no longer squeezed.
9. **Pivot chart without the total:** build a pivot with Rows only (Totals:
   Grand total row), send it to Calc, then make a chart from it. The chart
   has no Total bar, and the chart creator shows "Leave out the Total row"
   ticked. Untick it: the Total bar comes back.
10. **Fits at 720p:** at 1280×720 the Formulas tab fits with no scroll
    bar.
