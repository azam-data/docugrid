# Phase 18 notes: better pivot tables

Read this first instead of exploring the code. Keep it short; update it at the end of each
session. How to run the tests: `phase-13-notes.md`. The 10 rules: `CLAUDE.md`. The plan:
`roadmap-v2.md`, "Phases 18 and 19: Pivots".

## How this phase is built

- One branch, `phase-18`, made from `main` on 2027-01-01 (37d6ddb). Each session is a new thread: start
  from the newest commit, read this file, do your part, run quick local tests for what you
  touched, commit, push, add to this file and `phase-18-manual-checks.md`.
- One pull request after session 5, by a small session of its own (full checks, fixes, merge).
- **Disk:** a build of all test programs takes over 55 GB and fills the disk. Name the tests you need
  (`--lib --test pivot --test template`), and delete the old programs in `target/debug/deps`.

## The five sessions

1. **18-1, first half (done):** total rows with Column fields, a Total column, subtotals on top, number formats.
2. **18-1, second half (done):** the three layout forms (compact, outline, tabular), repeated row labels, a blank
   line after each group, groups that open and close.
3. **18-2, first half (done):** Show values as: shares, differences, ranks.
4. **18-2, second half (done):** running total (the last of the eight ways to show values); standard deviation, variance, product, first, last.
5. **18-3:** date and number grouping, sort by value, top and bottom N, value and label filters; guide, phase end.

## What session 1 built

- **Commands:** `add_pivot` and `change_pivot` took `subtotals_on_top`, `total_column` and `formats`
  (`["Sum of Amount: thousands"]`, by the value's name; a list replaces all). `totals` now works with `columns` too.
  The answer has `total_columns`. A template's pivot has the same, with `format` on each of `values`.
- **Steps** (`docugrid-pipeline`): `Pivot` has `totals`, `subtotals_on_top`, `total_names` (one for each summary);
  `Group` has `subtotals_on_top`. As text: `TOTAL AS (..)` before `ROWS`, then `WITH GRAND TOTAL` or
  `WITH SUBTOTALS [ON TOP]`. SQL: `labels` and `grouping` in `compile.rs`.
- **A Total is worked out again from the rows**, never from the cells beside it: right for averages and
  distinct counts. It takes only the values that are columns, so it agrees with them.
- **`docugrid-core/src/pivot.rs`:** `Totals`, `as_shown`, `read_format`, `column_formats` (which columns a format is for, from the
  steps), `format_columns` (called by `load_table`, so at each send and refresh, and by templates).
- **Window:** `pivotBuilder` and `formatSelect` in `data.js`.

## What session 2 built

- **The look is the report's only** (`docugrid-core/src/pivot_look.rs`): `lay_out` turns the Calc table's cells into the report's table
  in `ResolvedData::from_workbook`, which the page, the PDF and the Word copy all read. The steps, the Calc table, and so charts, formulas and
  pivots on the pivot, never see a blank line, a compact label or a closed group. No refresh is needed.
- **Levels come from where rows stand**, not from the word Total and not from the engine: the step puts the grand total last and each subtotal
  last (or first) in its group, so the groups can be read exactly (`read_tree`). A table that doesn't fit (changed by hand, not refreshed since
  the totals changed) is shown as it is in Calc. Steps changed in the Steps Editor drop the pivot layout, and the look with it.
- **Layout fields:** `form` (`tabular`, `outline`, `compact`), `labels_once`, `blank_lines`, `closed` (each group as its path of labels).
  Written only when used. Defaults are the old look.
- **Commands:** `add_pivot` and `change_pivot` took `form`, `repeat_labels`, `blank_lines`; `change_pivot` also `closed`
  (`["East", "East > Gulshan"]`, the whole list). A change of the look alone takes `put_look`, which asks no engine. `told.rs`
  says it in words of its own for a dry run. Templates have the first three.
- **Window:** `pb-form`, `pb-repeat-labels`, `pb-blank-lines` in `data.js`; the cell menu on the page (`pivotGroupItems` in `pagemath.js`,
  `closeGroups` in `pageedit.js`), from `pivot` in the `live_cell` answer.
- **`TableData::places`** says which Calc cell each cell of a laid out table shows, so a click finds the right one; `CellStyle::indent` moves a
  cell's text in, in the PDF and in Word.
- **Rounding:** `round_to_show` in `docugrid-ast/src/rounding.rs`, used by Calc (`docugrid-calc/src/shown.rs`: every formatted number
  goes through `CalcWorkbook::shown`) and by chart data labels (`labelled` in `docugrid-charts`). A half goes away from zero, judged on the 15 digits
  that Excel keeps, so 1.005 shows as 1.01. It also brought back the minus of a last digit of 1: the engine showed -0.1 as 0.1.

## What session 3 built

- **`ShowAs`** (`docugrid-pipeline/src/ast.rs`): share of grand, row, column or parent total; difference and % difference from an
  item of a field; rank (largest or smallest first). On `PivotSummary` (the layout), `AggregateColumn` (Group step), the Pivot step
  (`show`, for its first summary) and `PivotMeasure`. Written only when used, so other files still open in older builds.
- **SQL** (`Compiler::shown` in `compile.rs`, taken only when a summary has a `show`; otherwise the SQL is as before): every level
  of the row fields is grouped from the rows (`GROUPING SETS` of each prefix), window functions work the values out over those
  sums, then the rows asked for are kept (by `__dg_up`, how many fields are summed up) and put in order. So a divisor is the
  summary of the rows themselves (right for averages and distinct counts), worked out before any row is left out. A Pivot step
  also sums each summary over all the values that became columns (`__dg_t{i}`), for row shares and the grand total.
- **Rules of the values:** a share is a fraction (0 divisor: empty); parent of a first field is the grand total, the grand total's
  own share is 1. A difference is empty for the item itself, where the field is summed up (its subtotals), in the Total column
  when the field is the column one, and where no row has the item. A rank is among the rows of the same group at the same level
  (subtotals among subtotals); the grand total has none.
- **Commands:** nothing new. A value is written "Sum of Amount as share of grand total", "... as difference from Month = Jan",
  "... as % difference from Month = Jan", "... as rank", "... as rank smallest first" (`read_summary`, `read_show`, `check_show`
  in `pivot_ops.rs`). That is its name (`label` in `pivot.rs`), in `formats` and as a column. A split at " as " counts only where a
  way to show values follows, and a column of that whole name wins. Shares and % differences get the `percent` format unless one
  is given (`is_fraction`). Refused: a share or difference of text or dates (rank is fine), a field in neither rows nor columns,
  a column field when there are several, and an item that isn't there (`set_item`; from `values_in`, so after the filters).
- **Steps as text:** `SUM(Amount) SHOW SHARE OF GRAND TOTAL AS T`, `SHOW DIFFERENCE FROM Month = 'Jan'`,
  `SHOW PERCENT DIFFERENCE FROM ...`, `SHOW RANK [SMALLEST FIRST]`; in a Pivot step after each summary in `USING`.
- **Templates:** `show` on each of `values`, as the layout has it; `template/pivot.rs` (`Shows`) works out the first result the
  same way, from the rows. `check_items` refuses an item that isn't there.
- **Preview** (`told.rs`): "In the report, Name: show Sum of Amount as rank." **Window:** `showSelect` in `data.js` (a Show list,
  and a field list and item box with the field's values for a difference).
- **Tried:** every kind with each kind of totals, in PostgreSQL 16 with the same SQL (`DOUBLE` as `DOUBLE PRECISION`); the
  template's numbers match. The window in jsdom. Scripts: `run.py` and `show.mjs` in the project folder's `.task-notes`.

## What session 4 built

- **Running total:** `ShowAs::RunningTotal { field }`, in words "running total in Month", as step text `SHOW RUNNING TOTAL IN Month`.
  The field is always named (a row field, or the only column field). Along a row field it is a window over the rows with the other
  fields alike, ordered as the rows are put in order; along the column field, the sum of the columns up to this one (a row that
  lacks one keeps its total so far). Empty where the field is summed up. `ShowAs::field` is the field of a difference or a
  running total; `compared` only a difference's.
- **Only of a sum or a count** (`Aggregate::adds_up`); refused for the others, in the steps, commands and templates.
- **New summaries:** `standard_deviation`, `variance` (of a sample: `stddev_samp`, `var_samp`), `product`, `first`, `last`. In
  words as in `SUMMARIES`; as step text `STDDEV`, `VARIANCE`, `PRODUCT`, `FIRST`, `LAST`.
- **First and last go by a row number** (`arg_min` and `arg_max` over `__dg_row`; empty values are passed over), never by the
  engine's own `first`. `Compiler::pipeline_rows` numbers the rows from the source on, through the views that the pivot reads, only for
  a query that needs it; `numbered_step` keeps each number once after every kind of step (a sort renumbers, ties as they
  were; an append puts the second table after the first; distinct, group and pivot give rows in the order of their columns,
  as they have none of their own). A new kind of step that changes the order or the number of rows needs its arm there.
- A SQL view's rows are numbered as they come, so it needs an `ORDER BY` (said in the Help).
- **Tried:** the SQL of every kind and every new summary in PostgreSQL 16, with `product`, `arg_min` and `arg_max` made there
  (`run.py`, in the project folder's `.task-notes`). `EXCLUDE`, `REPLACE` and `ORDER BY ALL` in `numbered_step` exist only in
  DuckDB, so a test for each kind of step in `engine.rs` runs them first in CI.

## The points that were settled

- **Old reports look the same.** The old window saved `totals: grand` with Column fields too, where it did nothing.
  `as_shown` reads such a layout as no totals (its Pivot step has none), for Edit pivot and `change_pivot`.
  Show every layout through it.
- **Older builds refuse a file that uses a new setting** (unknown fields are refused). The fields are only written when they
  are used, so other files still open there. A test holds that.
- **`totals` with `columns` was ignored before, and isn't now.** So an old script or template that gave both gets
  the total rows that it asked for, and a change that adds columns to a pivot with a grand total keeps it.
- **A format wins over one set by hand** in the same columns of the Calc table at each refresh. With none, the table's stays.
  Taking a format off leaves the cells as they are; `general` resets them.
- **Number labels** (branch 9, 10): a Pivot step with totals sorts them as numbers (`min(..)` in `ORDER BY`). A Group step
  with totals sorts them as text, as before (10 before 9), to keep old reports the same; the template's first
  result sorts them as numbers, so it can change at the first refresh. Decide in session 2 or 5.

- **Closed groups need subtotals**, since that is what they show. Other `rows`, or totals without subtotals, open all groups.
- **The columns in Calc stay as in the steps**: a chart or formula on a pivot names `Region` and `Branch`, never the compact "Region / Branch".

## Seen on the way, not changed

- `TEXT(105.25, "0.0")` in a formula still gives 105.2: that is the engine's own function and a stored value. The numbers on a chart's axis are the
  chart library's, with one decimal at most, and a half there can still go to the even digit.
- Tab and Enter on the page go through Calc's cells and step over those that the report doesn't show (`stepCell`). After typing in the cell box, the
  next cell can be a hidden one; the caret then stays where it was.
- Merged cells in the data rows of a laid out pivot table are not shown in the report.

## For the next sessions

- Charts still tell total rows by the word Total (`is_total` in `session.rs`).
- **Session 5:** sorting by a value, top N and value filters must keep each subtotal last or first in its group and the grand total last, or
  `read_tree` can't read the groups and the report falls back to the plain table. Number labels in old Group steps with totals: still open.
- **Session 5:** the texts of the tools for a small AI model have about 30 bytes left of their 16,000
  (`small_tools_are_few_short_and_flat` in `docugrid-cli/tests/mcp.rs`; run it after any change to the doc comments of `AddPivot` in
  `ipc.rs`, then `dgd reference`). New fields of `add_pivot` need a shorter text elsewhere, or to be left out of the small set.
- **Session 5:** a running total goes in the order of the labels (`ShowAs::RunningTotal` in `shown`, and in `Shows` of
  `template/pivot.rs`). If rows or columns get another order, such as by value, it must follow that one. Month names in the order of the
  year would help it most: now Feb comes before Jan.
- **Session 5:** top N and value filters must come after `Compiler::shown`'s values (shares stay of all the rows). A difference
  from the previous item (Excel's "(previous)") is not there yet; it needs the items' order.
- Not done: a difference from an item of one of several Column fields (refused), and "Show values as" in the Steps Editor's form
  (only its text).
- With several Column fields there is one Total column, no subtotal for each of the first field's values.

## What isn't tested here

The data engine isn't on the cloud machine, so these run first in CI: the pivot part of
`dgd-dataworker/tests/engine.rs`, five tests in `docugrid-core/tests/pivot.rs` (and `running_totals_and_the_new_summaries_are_made_and_undone`; `values_are_shown_as_differences_and_ranks` too), `add_pivot` and `change_pivot` in
`docugrid-cli/tests/commands.jsonl`, and the browser tests (`data.spec.mjs`). The SQL's order and totals were
tried in PostgreSQL with the same query, and the window in jsdom with made-up answers.
