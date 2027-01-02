# Phase 19 notes: pivots, second part

Read this first instead of exploring the code. Keep it short; update it at the end of each session.
How pivots work: `phase-18-notes.md`. How to run the tests: `phase-13-notes.md`. The 10 rules: `CLAUDE.md`.
The plan: `roadmap-v2.md`, "Phases 18 and 19: Pivots".

## How this phase is built

- One branch, `phase-19`, made from `main` on 2027-01-02 (86c8da1). Each session is a new thread: start from the newest
  commit, read this file, do your part, run quick local tests for what you touched, commit, push, add to this file and
  `phase-19-manual-checks.md`.
- One pull request after session 5, by a small session of its own (full checks, fixes, merge).

## The five sessions

1. **19-1, first half (done):** calculated fields.
2. **19-1, second half (done):** links more than one step deep and both ways; the chart dialog lists linked columns.
3. **19-2:** the rows behind a value.
4. **19-3, first half:** slicers.
5. **19-3, second half:** the timeline, the filters in the PDF's caption, guide.

## What session 1 built

- **What a formula means** (`docugrid-pipeline/src/formula.rs`, `Calculated`): as in Excel, a column stands for its **sum** over the
  rows of a cell, and the formula is worked out from the sums, at every level from the rows. So a margin in a total is the whole
  profit by the whole sales. No other summary can be in it; `SUM(Sales)` is read as `Sales`.
- **Empty and zero:** an empty sum counts as 0 when another column of the formula has a number; with none the cell is empty.
  Dividing by 0 gives an empty cell (Excel shows #DIV/0!).
- **What it can hold:** `+ - * /`, brackets, numbers, ABS, ROUND, FLOOR, CEIL, COALESCE, IF and CASE WHEN. It is an `Expr`, read by the
  step reader (`expr_from_text`), so no text of it reaches the SQL; numbers are bound parameters. Checked again when the file
  is read (`Calculated::validate`). No text, no settings of the document.
- **Steps:** `Group` and `Pivot` have `calculated` (a name and an `Expr` each), written only when used. A summary with the new function
  `formula` names one in `column`. So totals, Show values as, order and Keep only work as they do for a sum. As text:
  `GROUP BY Branch: FORMULA(Margin) AS Margin CALCULATE Margin = (Sales - Cost) / Sales WITH GRAND TOTAL;`. `IF(a, b, c)` now works
  in every step's formula; it is kept as CASE WHEN.
- **SQL:** every summary goes through `Compiler::summary`. While `Compiler::sums` is set, `expr` writes a column as
  `coalesce(CAST(sum(...) AS DOUBLE), 0)` and a number as `CAST($n AS DOUBLE)`.
- **In words** (`docugrid-core/src/pivot_calculated.rs`): "Profit = Sales - Cost". The layout keeps the words in `calculated`; the steps
  get only those that Values names, with the fields that they name worked in. Names can stand as they are, the longest that fits
  first, or in `[ ]` or quotes; a name that is only a number needs them. Refused: a name that a column or summary has, one given
  twice, a formula of itself, a column of text, a wrong name (with the columns that hold numbers).
- **Commands:** `calculated_fields` on `add_pivot` and `change_pivot` (the whole list). In `values` a field goes by its name:
  `Profit`, `Profit as rank`; "Sum of Profit" is the same. In rows, columns and filters it is refused. Taking out one that is in
  values is refused. A field that a saved layout has and that can't be worked out any more is left out with a note.
- **Running total** only for a formula that adds up (`Calculated::adds_up`: Sales - Cost, Sales * 0.15; not Cost / Sales).
- **Templates:** `calculated_fields`, and `"function": "formula"` in `values`; `Calculated::value` works out the first result.
- **Window:** the box **Calculated fields** in the builder (`drawCalculated` in `data.js`). **Preview:** "calculated field: ...".
- **Small AI tools:** `calculated_fields` is in; `formats` went out to make room (`run_command` still takes it). 15.9 KB of 16 on Linux.
- **Tried:** the SQL of both steps with every kind of totals, an order, a top and five ways to show values, in PostgreSQL 16; the
  template's figures match. The window in jsdom (`calc.mjs` in the project folder's `.task-notes`).

## Limits of session 1

- A formula can't read a setting of the document, nor an average, count or another summary. Work per row (price times
  quantity) is a calculated column in the source's steps.
- A calculated field can't be in Rows, Columns or Filters, as in Excel. **Keep only** takes it: "Branch where Margin > 0.1".
- It lives in its pivot table: another pivot table on the same source needs its own. A pivot on a pivot reads it as a plain column.
- Adding up is by numbers with a point (15 digits), as in Calc, not by exact decimals.
- Older builds refuse a report that uses one, as with each new setting; other reports still open there.
- In the Steps Editor's form a formula summary can only be kept; its formula is changed in the text or the builder.

## What session 2 built

- **The Related step** (`docugrid-pipeline/src/ast.rs`) has `then`, the links after the first one (`Hop`: a link and which way it is read;
  5 links at most), and each column may have a `summary`. Written only when used. As text: `RELATED link1 THEN link2 TAKE Region;`,
  `RELATED link2 REVERSE THEN link1 REVERSE TAKE SUM(Amount) AS Amount;`. `Step::hops` gives all its links.
- **A way goes to the "one" side only, or to the "many" side only** (`validate_path`). Mixed, a value would count more than once, so such
  tables aren't listed. To the "many" side every column needs a summary that can be summed up again: sum, count, min, max.
- **SQL:** `Compiler::related` goes from the far table back, one row for each key at every link. A count with no row is 0, the others empty.
- **`docugrid-core/src/linked_ops.rs`** has all about linked columns: `ways` (which tables can be reached, never through one table twice, 64
  ways at most), `way_names`, `fields_of`, the steps, the notes and the checks. `Linked` on a `Field` has `many` and `way`.
- **Names:** columns one link away to the "one" side are called as before. When a table has several ways, the others are "Region via Buyer and
  Office" (the tables in between, else the link columns, else the links). "Region" alone is then refused with the choices. What a saved pivot
  table uses keeps its name and its way, read from its steps (`names_kept`), whatever links come later; `pivot_fields` takes `pivot` for that.
- **Sums of a "many" side** (targets by branch with amounts of the loans): the pivot table is made on the table of branches. `summed_first`,
  `first_steps` and `read_summed`: a count is then a sum of counts. So every total and calculated field is right. Columns of a "many" side go in
  values only; an average of one is refused and the answer says which table to take instead.
- **A key in more than one row** would add twice: refused when the pivot is made and again at each refresh, chart or send (`check_added_once`, from
  `view_rows`); the table in the report then keeps its last figures.
- **Notes in the answer:** how many rows of the "many" side match nothing (`left_out_notes`); a sum of a shared row ("added once for each row
  here"), as before, with what to do; which way a plain name goes when there are others.
- **Charts:** `chart_from_view` and `chart_save` take names of linked columns. Saving makes a Data view ("Deals with Region") in the same undo
  step, or uses one that is there; the answer has its name in `view`. A view made so is not built on again. Nothing new in the chart's own format.
- **Window:** headings by `linkedHeading` (`relations.js`), only **Values** for a "many" side (`data.js`), linked columns in `charts.js`. The form of
  a Related step with `then` or a summary can only keep it.
- **Trust and order:** `DataQueries::inputs_of` has the linked tables too, so an untrusted file behind a link is asked about before a view
  is read, and `behind` counts them when things are refreshed.
- **Tried:** the SQL of both ways with subtotals, a share and a calculated field in PostgreSQL 16; the window and the chart dialog in jsdom
  (`linked.mjs` in the project folder's `.task-notes`).
- **Seen on the way:** a test in `typed.rs` failed whenever the clock had a 42 in it. It looks for "42%" now.

## Limits of session 2

- Labels and filters can't come from a "many" side: a pivot on branches can't be split or filtered by the month of the loans. Filter the
  loans in a view of their own and link that one.
- Rows of the "many" side that match nothing are in no total. The answer says how many when the pivot is saved, not at a refresh.
- A target by branch in a pivot on the loans is still added once for each loan, as before; now it says so.
- A chart adds up a "many" side; for a count or the largest, make a pivot table. A view made for a chart stays when the chart goes.
- The preview in the Data panel doesn't look for keys that are there twice; sending and charts do.
- The step form (**Columns from a linked table**) still lists links of one step; the pivot builder, charts and the text take more.
- Templates use the columns of their own source only, as before.
- Older builds can't open a report that uses the new settings; other reports still open there.

## What session 3 needs to know

- The rows behind a value: of a pivot table with a "many" side, they are rows of the source (branches), each with its sums. To show the loans
  behind a sum, go the hops of the `Related` step the other way: `Hop` with `reverse` turned round, in the opposite order, is a way to the "one" side.
- The steps before the Group or Pivot step give the rows, the filters included; the Related steps of a "many" side come last, just before it.
- A summary of a "many" side reads another column than its name says (`Amount (count)`, summed): go by the layout, not by the steps.
- For slicers (sessions 4 and 5): a slicer on a label of the "many" side would have to filter that table before it is summed up; the step has no
  place for a condition yet.

## What the full checks run for the first time

- `a_calculated_field_is_worked_out_from_the_sums` in `core/tests/pivot.rs` and the examples of `change_pivot` in the
  CLI's `commands.rs`: they need the data engine.
- The step "a calculated field is worked out from the sums" in `data.spec.mjs`: it needs a browser.
- The size of the small tools on Windows, where folder names are longer.
- From session 2: `a_pivot_reads_tables_more_than_one_link_away`, `a_pivot_sums_up_the_many_side_first` and
  `a_chart_reads_columns_of_linked_tables` in `core/tests/pivot.rs` (the data engine), and two new steps in the test of relationships in
  `data.spec.mjs` (a browser). DuckDB has not run the new SQL yet.
