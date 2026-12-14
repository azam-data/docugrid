# Phase 4b part 4b-4b: pivot charts, chart names, Edit pivot

This part lets charts read the Data Panel directly, and closes the loop
between the pivot table builder and charts.

- **Charts from a Data view:** the chart creator's Source list holds Calc
  tables and Data views. A chart on a view stays live: it follows the view
  when the view is edited and when Refresh all runs. "Chart this data" in
  the Data panel now opens the chart creator on the view shown, with no
  Calc table in between.
- **Chart names:** each chart can have a name (separate from the title
  drawn on it). Edit chart now opens with the chart's own source, columns,
  type, name, title and labels filled in.
- **Pivot charts:** the pivot table builder has a Create pivot chart
  button next to Create pivot table. It makes the pivot view, then opens
  the chart creator on it, with the first Rows field as the labels and the
  other columns as values. The grand total is left out.
- **Edit pivot:** a view made with the builder keeps its layout (Filters,
  Rows, Columns, Values with their summaries, ticked filter values,
  Totals). Edit pivot (Data panel toolbar, the Combine tab, or the chart
  creator for a pivot chart) opens the builder on that layout, and Save
  pivot changes the same view, so charts and Calc tables that read it keep
  working.

## What changed

| Path | Purpose |
|---|---|
| `crates/docugrid-pipeline/src/ast.rs` | `PivotLayout` on a pipeline (typed, checked like the steps; only the builder reads it) |
| `crates/docugrid-charts/src/spec.rs` | `name` on a chart; a chart's link names one Calc table or one Data view |
| `crates/docugrid-core` | `chart_from_view`, `chart_get`, `data_update_view`; `data_add_view` takes the layout; view charts refresh on Edit pivot and Refresh all; removing a view leaves its charts with their last values |
| `apps/desktop/frontend/src/charts.js`, `ui/index.html`, `ui/app.css` | Source list with Data views, Chart name, Edit pivot button, Edit chart starts from the stored chart |
| `apps/desktop/frontend/src/data.js` | Create pivot chart, Edit pivot (builder in edit mode), Chart this data on the view |
| `apps/desktop/frontend/src/ribbon.js` | Combine tab: Edit pivot |
| `apps/desktop/frontend/src/editor.js` | Document charts redraw after Edit pivot |

## How it works

- A view chart runs the view through the data engine (same Trust Gate as
  everything else in the Data panel) and takes up to 5,000 rows, the
  chart point limit. A bigger view is refused with a note to add a Group
  step first.
- The layout is stored next to the view's steps but never turned into SQL;
  the steps the builder writes are what run. Changing a pivot view's steps
  by hand in Applied Steps drops its layout (Edit pivot would otherwise
  undo the hand edits), and the Edit pivot button goes away for it.
- Values in a pivot's columns are fixed when it is saved, as before; Edit
  pivot and Save pivot pick up new values.
- Old files open as before: charts without a view link read their Calc
  table.

## Limits in this part

- A view chart's values are as of the last Edit pivot or Refresh all; a
  change to the source file shows after Refresh all.
- Still to come in part 4b-4c: the Charts panel (all charts in one place),
  and New table from the document with its Document tables sheet.

## Windows gate checklist (on your PC)

Download the `docugrid-phase4b4b-windows-unsigned` artifact from the pull
request's CI run, unzip it, and start `docugrid.exe` (keep
`docugrid-dataworker.exe`, `duckdb.dll` and `dictionaries/` next to it).

1. **Pivot chart:** Data panel, paste or link some data, then Pivot table.
   Put a field in Rows (R) and a number in Values (V), name it, and press
   Create pivot chart. The chart creator opens with Source set to your
   pivot (marked "pivot"), Chart name filled in, labels from the Rows
   field, and "Leave out the Total row" ticked. Insert it.
2. **Edit pivot:** back in the Data panel, pick the pivot in Sources and
   press Edit pivot. The builder opens with your fields where you left
   them. Add a filter (F), untick a value, Save pivot. The preview and the
   chart in the document both lose that value.
3. **Layout kept:** press Edit pivot again: the unticked value is still
   unticked. Cancel.
4. **Edit pivot from the chart:** in the document press Edit chart on the
   pivot chart. The chart creator opens with the chart's own source,
   columns, type and name. Press Edit pivot next to Source: the builder
   opens on the pivot.
5. **Chart names:** in Edit chart, change the Chart name and press Update
   chart. Open Edit chart again: the new name is there.
6. **Chart this data:** pick any source in the Data panel and press Chart
   this data. The chart creator opens on that source with no Calc table
   made.
7. **Calc charts still work:** select a range in a Calc table and make a
   chart from it, as before.
8. **Hand edits:** add a step to a pivot view in Applied Steps. Edit pivot
   disappears for that view.
9. **Fits at 720p:** at 1280×720 the Data panel toolbar, the Combine tab
   and the chart creator fit with no scroll bar.
