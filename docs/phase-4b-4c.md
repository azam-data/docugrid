# Phase 4b part 4b-4c: Charts panel, New table from the document

This part adds a Charts panel with every chart in the file in one place,
and lets you make a new table straight from the document.

- **Charts panel** (new rail button between Data and Publish): the left
  list shows every chart with a small picture, grouped "In the document"
  and "Not placed yet". The middle shows the picked chart large; the right
  shows its details (name, title, type, where its data comes from, whether
  it follows its data, and how many places the document shows it).
  - **New chart** opens the chart creator; Save chart keeps the chart in
    the file without placing it in the document.
  - **Pivot chart** opens the pivot table builder in the Data Panel.
  - **Edit** (or double-click a chart) opens the chart creator on it.
  - **Rename**, **Duplicate** ("name (copy)", not placed yet).
  - **Delete**: a chart that is shown in the document is removed from the
    document too, after a warning. Undo brings both back in one step.
  - **Insert** puts the chart in the document where the cursor was.
  - **Go to** shows the chart in the document; press again for the next
    place when it is shown more than once.
  - Undo and Redo (buttons, Ctrl+Z, Ctrl+Y) on this panel undo chart
    renames, copies and deletes. They share the Calc undo list, because
    charts follow Calc tables.
- **New table from the document** (Insert ribbon tab > New table, the
  Insert table picker's "+ New table…", or the "+" menu on an empty line):
  asks for a name (filled in, change it if you like) and a size, or takes
  cells pasted from Excel (tab separated; tick whether the first row holds
  column names). The table is made in Tables & Calc on a sheet called
  "Document tables", below any tables already there, and placed in the
  document at the cursor.
- **Edit a document table in Calc:** double-click the table in the
  document, or press Open in Calc. Calc opens on the table, with a
  "← Back to document" button that returns to the same table.

## What changed

| Path | Purpose |
|---|---|
| `crates/docugrid-core/src/chart_ops.rs` | `chart_list`, `chart_rename`, `chart_duplicate`, `chart_delete` (with removal from the document as one joint undo step), `doc_new_table` |
| `crates/docugrid-core/src/calc_ops.rs` | `chart_change`: chart edits checked and recorded as Calc undo steps |
| `crates/docugrid-core/src/ipc.rs` | the five new requests, `ChartEntry`, `DocTable` answer |
| `crates/docugrid-calc/src/edit.rs` | `last_used_row` (where the next document table goes); `check_free_name` public |
| `apps/desktop/frontend/src/chartspanel.js` | the Charts panel |
| `apps/desktop/frontend/src/doctables.js` | the New table dialog |
| `apps/desktop/frontend/src/charts.js` | Save chart mode for charts made in the panel |
| `apps/desktop/frontend/src/editor.js`, `calc.js`, `main.js`, `ribbon.js` | New table entries, Open in Calc and Back to document, Go to, the Charts ribbon, undo on the Charts panel |
| `apps/desktop/ui/index.html`, `ui/app.css` | Charts panel layout (fits 1280×720) |
| `apps/desktop/frontend/tests/e2e/charts.spec.mjs` | browser tests for both features |

## Limits in this part

- Pasted cells are taken as typed, the same as typing them into Calc
  (numbers become numbers, text stays text). Up to 10,000 cells at once.
- A chart that uses a Data view keeps working when copied; the copy also
  follows the view.
- Left for later, not built here: a chart's created date in its details,
  named ranges as a chart source, and a "may be out of date" mark on
  charts in a file you have not trusted yet.

## Windows gate checklist (on your PC)

Download the `docugrid-phase4b4c-windows-unsigned` artifact from the pull
request's CI run, unzip it, and start `docugrid.exe` (keep
`docugrid-dataworker.exe`, `duckdb.dll` and `dictionaries/` next to it).

1. **New table, blank:** in the document, Insert tab > New table. Keep the
   name, set 3 columns and 4 rows, press Create table. The table appears
   at the cursor.
2. **New table, pasted:** copy a few cells with a header row in Excel,
   Insert > New table, paste them into the box, keep "first pasted row
   holds the column names" ticked, Create table. The table shows your
   cells.
3. **Document tables sheet:** open Tables & Calc. A sheet named "Document
   tables" holds both tables, one under the other.
4. **Edit in Calc and come back:** double-click a table in the document.
   Calc opens on it. Change a cell, then press "← Back to document": you
   land on the same table, showing the change.
5. **Charts panel:** press Charts on the left rail. Every chart you made
   is listed with a picture, split into "In the document" and "Not placed
   yet". Click one: it shows large, with its details on the right.
6. **New chart from the panel:** New chart, pick a table, Save chart. It
   shows under "Not placed yet". Press Insert: it is placed in the
   document where the cursor was.
7. **Rename and undo:** Rename a chart, then press Undo (or Ctrl+Z) on the
   Charts panel: the old name comes back.
8. **Duplicate:** Duplicate makes "name (copy)" under "Not placed yet".
9. **Go to:** pick a chart that is in the document and press Go to: the
   document opens with that chart selected.
10. **Delete and undo:** delete a chart that is in the document. The
    warning says it is shown there. Confirm: it is gone from the list and
    the document. Undo on the Charts panel brings both back.
11. **Pivot chart:** Pivot chart opens the pivot table builder in the Data
    Panel.
12. **Fits at 720p:** at 1280×720 the Charts panel, its ribbon and the New
    table dialog fit with no scroll bar.
