# Phase 4b part 3: Data panel

This part turns the Data panel into a full step editor: merging and
appending sources, pivots and a pivot table builder, new cleaning steps,
Calc tables as sources, and tools to edit, move and switch off steps. It
also fixes Calc formats not showing in the report, and adds three Calc
points from the part 2 review: clicking cells into a formula, selecting a
range by dragging, and a colour picker.

## What changed

| Path | Purpose |
|---|---|
| `crates/docugrid-pipeline/src/ast.rs`, `compile.rs` | New steps: Append, Unpivot, Change type, Fill down, Split a column, Replace values, Running total / Rank / Row number / Share of total / Previous / Next; Group subtotals and grand total; several summaries in one Pivot; named views on another step list; "Nearest earlier match" (ASOF) merge; pattern filter; Extract a pattern, Quarter, Month end, Month name, Weekday name; steps can be switched off. Every value is a bound parameter |
| `crates/docugrid-pipeline/src/source.rs` | A Calc table as a source (`calc_table`) |
| `crates/docugrid-pipeline/tests/part3_steps.rs` | Property tests: typed values never reach the SQL text; hostile column names stay quoted; bad steps are refused |
| `crates/dgd-dataworker/tests/engine.rs` | Every new step run against DuckDB |
| `crates/docugrid-core/src/data_ops.rs` | New. Calc tables as sources (sent to the worker as text, never as a path), the loop check, Find values, the merge match count, Summarise columns, previews up to a step, refresh in dependency order |
| `crates/docugrid-core/src/ipc.rs` | `data_add_calc_source`, `data_distinct`, `data_join_summary`, `data_summary`, `data_rename_source`, `data_add_view`; `steps` on `data_distinct`; removing a view; `upto` on `data_preview`; `off` on `data_set_steps` |
| `crates/docugrid-typeset`, `crates/docugrid-core/src/data.rs` | Header-row formats from Calc reach the PDF (body cells already did) |
| `apps/desktop/frontend/src/data.js` | Step forms, step edit / move / switch off, preview at a step, pivot table builder, Summarise columns, Use a Calc table |
| `apps/desktop/frontend/src/calc.js` | Click and drag cells into a formula, drag to select, colour picker; Calc edits tell the rest of the app |
| `apps/desktop/frontend/src/editor.js`, `main.js` | The report's table views show Calc formats and redraw after Calc edits; the split preview refreshes too |
| `apps/desktop/frontend/src/ribbon.js` | Data: new Combine tab (Merge, Append, Pivot table, Pivot, Unpivot); more steps on Transform; Calc table on Home |

## How it works

- **Merge:** pick the other source, which rows to keep (only matching,
  all rows here, all from the other, all from both, or nearest earlier
  match), up to 8 pairs of match columns, and the columns to bring in. A
  brought column whose name is taken here gets `_2`. The step card then
  says how many rows found a match, for example "2 of 3 rows matched, 1
  did not".
- **Nearest earlier match** joins each row to the latest row of the other
  source at or before it: the last match pair is the date (or number), the
  others must match exactly. Typical use: the exchange rate in force on
  each transaction date.
- **Append** adds the other source's rows; columns line up by name.
- **Pivot:** Row labels, the column whose values become columns, Find
  values (up to 50, tick the ones to keep), and the summary. The ticked
  list is saved, so the output keeps the same columns after a refresh.
- **Pivot table builder** (Data > Combine > Pivot table, or the toolbar),
  like Excel's field list: pick the source (any source or view), then put
  its fields in Filters, Rows, Columns and Values with the Filter / Row /
  Column / Value buttons. Each box takes several fields; ↑ ↓ reorder and ✕
  removes. Each value has its own summary (Sum, Average, Count, Min, Max,
  Median). Each filter lists its values to tick. Several Columns fields are
  joined into one key ("Jan · A"). The builder makes a new named view,
  "Pivot of Sales", on that source; the source itself is left as it is.
  The view holds ordinary steps (Filter, Group or Pivot, Sort), so they can
  be edited like any others. With no Columns field it can add a grand total
  row or subtotals. Send to Calc then makes a Calc table that updates with
  Refresh all. ✕ on a view removes it; removing a source removes the views
  built on it.
- **Fold the side lists:** ‹ in the Sources header folds it to a thin strip
  (› on Applied Steps likewise); click the strip, or View > Panes, to show
  it again.
- **Steps:** each step card has ↑ ↓ (move), ⏸ (switch off; ▶ switches it
  back on), ✎ (edit in place) and ✕. Click a card to preview the rows after
  that step; click Source for the rows before any step; Show all steps goes
  back.
- **Summarise columns:** for every column, its type and how many cells are
  filled, empty and different, with the lowest and highest value.
- **Calc table as a source:** + Calc table in Sources. Its rows go to the
  data worker as text. A step list that reads a Calc table cannot send its
  result back into that same table (or any table it reads from); Refresh
  all updates tables in dependency order and names any tables that read
  each other in a loop.
- **Calc formats in the report:** bold, italic, fill and alignment from
  Calc now show in the Document's table view as well as the PDF, header
  row included, and every view (table blocks, Data Pills, charts, split
  preview) redraws when a Calc cell changes.
- **Formulas by pointing:** after `=` (or `+`, `-`, `*`, `/`, `(`, `,`,
  `:` and similar), clicking a cell puts its address in the formula;
  clicking another cell replaces it; dragging puts in a range such as
  `B2:B9`. Works in the cell and in the formula bar.
- **Drag to select:** press on a cell and drag; the name box shows the
  range. Shift+click still works.
- **Colour picker:** Fill and Tab colour open the 16 theme colours, a
  system colour chooser for any other colour, and No fill.

## Limits in this part

- Pointing at cells works on the sheet being edited; to use another sheet,
  type its name (`Sheet2!B4`).
- A Calc table filled from a pivot is an ordinary table: its cells are not
  locked yet, and an "Edit pivot" button comes with pivot charts in part
  4b-4. Pivot values found later are not flagged; open the Pivot step's ✎
  and press Find values again.
- Summarise columns covers the first 100 columns.
- Editing a Group step keeps its extra summaries but the form shows only
  the first.

## Windows gate checklist (on your PC)

Download the `docugrid-phase4b3-windows-unsigned` artifact from the pull
request's CI run, unzip it, and start `docugrid.exe` (keep
`docugrid-dataworker.exe`, `duckdb.dll` and `dictionaries/` next to it).

1. **Merge two CSV files:** link two CSV files that share a column (for
   example branch code). On the first, Combine > Merge, pick the second and
   the shared column. The new columns appear, and the step says how many
   rows matched.
2. **Three sources:** link a third file and merge it too (or Append one
   with the same columns). The preview shows all three together.
3. **Step tools:** switch the first merge off and on (⏸ / ▶), move a step
   up, edit a step with ✎, and click a step to see the rows at that point.
4. **Pivot table:** Combine > Pivot table. Pick a source. Rows = a branch
   or category column, Columns = a month or type column, Values = an amount
   twice (set the second to Count), Filters = a branch with one value
   unticked. Create pivot table: "Pivot of …" appears in Sources with one
   column per month and summary. Send it to Calc as `PivotTest`.
5. **Refresh:** change a number in the source CSV file and save it. Press
   Refresh all. `PivotTest` in Calc shows the new total.
6. **Calc table as a source:** + Calc table, pick a Calc table; its rows
   show in the preview. Try to send that step list back into the same
   table: it is refused with a message about reading itself.
7. **Summarise columns:** the dialog lists every column with filled,
   empty and different counts.
8. **Calc formats in the report:** insert a Calc table in the report. In
   Calc, make its header row green and one data row bold and italic. Back
   in the Document the table view shows them; the split preview and the
   exported PDF show them too, header included.
9. **Formula by pointing:** in an empty cell type `=`, click B2, type `+`,
   click B3, Enter: the sum shows. Type `=SUM(` and drag from B2 to B5,
   type `)`, Enter.
10. **Drag to select and colour picker:** drag across A2:C4; the name box
    says `A2:C4`. Home > Fill: pick a swatch, then try "Another colour".
11. **Fold Sources:** press ‹ in the Sources header; the rows widen. Click
    the strip to bring it back.
12. **Fits at 720p:** at 1280×720 every Data ribbon tab (Home, Transform,
    Combine, View) fits with no scroll bar.
