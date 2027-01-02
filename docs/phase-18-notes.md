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
5. **18-3 (done):** names of months in calendar order; date and number grouping, sort by value, top and bottom N, value and label filters; guide.

All five are built; the full checks and the merge are in PR #78.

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

## What session 5 built

- **Steps** (`docugrid-pipeline/src/arrange.rs`): `Group` and `Pivot` have `arrange`: `order` (a row field by `label`, `calendar`, `ranges` or
  `{"summary": 1}`, maybe `descending`) and `keep` (a row field's labels by a summary: `top`, `bottom`, `is`, `between`). Written only when used.
  As text, after the totals: `ORDER Month BY CALENDAR, Branch BY SUMMARY 1 DESC KEEP Branch TOP 10 BY SUMMARY 1, Branch WHERE SUMMARY 1 > 5`.
  Two new functions: `WEEK_START` (the Sunday) and `NUMBER_RANGE(x, size)`.
- **SQL:** a step with `arrange` goes through `Compiler::shown`. Over the grouped rows it works out each label's place (`__dg_q`), spreads it and
  the summaries that order and test over all the rows inside that label (`__dg_w`, `__dg_o`), then the shown values, and only then leaves rows
  out (`__dg_k`; `__dg_h` takes out a group with no row left). So shares and totals count all the rows, subtotals keep their place, and a running
  total takes its order from the same `keys_of` as the rows.
- **Calendar:** `month_place` reads Jan, January, Sept, Jan 2026, Jan-26, 2026 Jan and the Bangla names, also with Bangla digits; `month_place_sql`
  is the same for the engine. The pivot commands look at the field's values (50 at most, after the filters) and use the calendar when **all** are
  months. So it is settled when the pivot is made or saved, and written in its steps.
- **Old reports stay as they were:** a refresh runs the saved steps, which have no `arrange`. The calendar comes with the next `change_pivot` or
  Edit pivot (a change of the look alone doesn't make new steps). Values that became columns are put in calendar order then too.
- **Number labels in a Group step with totals (settled):** a pivot made or saved now says `ORDER Branch BY LABEL`, so 9 comes before 10; an old
  step without it still goes by text. Template and refresh now agree.
- **In words** (`docugrid-core/src/pivot_arrange.rs`, read and written back; the layout keeps the words in `sort` and `conditions`):
  - a grouping is the field's name: `Date by month` (year, quarter, month name, week, day), `Amount by 100000`, `Amount by 0, 100000, 500000`;
    a real column of that name wins. `group_field` adds it to the fields, and its step is a calculated column before the filters.
  - `sort`: `Branch by Sum of Amount`, `..., smallest first`, `Month descending`. A field in columns only turns round.
  - `conditions`: `Branch top 10 by Count`, `Branch where Count > 5`, and by the label, for any column: `contains`, `begins with`, `ends with`,
    `does not contain`, `=`, `<>`, `>`, `between 1 and 5`. The last kind is a Filter step before the sums. `>` on names of months is refused.
  - Both go by the plain summary, never by how it is shown. A saved one that no longer fits is dropped with a note.
- **Templates:** `sort` and `conditions`, and grouped names in `rows`, `columns`, `filters`; the first result is worked out the same way
  (`Groups::inside`, `drop_rows`).
- **Window** (`data.js`): `groupSelect`, `sortSelect`, `drawConditions` (**Keep only**). **Preview:** "in order: ...", "keep only: ...".
- **Small AI tools:** `sort` and `conditions` are in; `subtotals_on_top` and `total_column` went out of the small set to make room (they still
  work through `run_command`).
- **Tried:** the SQL of every order and test with each kind of totals, and of every grouping, in PostgreSQL 16 with stand-ins for DuckDB's own functions
  (`run.py`, `run2.py`); the window in jsdom (`arrange.mjs`). Scripts in the project folder's `.task-notes`.

## Limits of session 5

- A column field can't go by a value, and has no top or bottom; only the rows do.
- After a refresh new months become rows in the right place, but not new columns: columns are set when the pivot is saved, as before.
- Whether a field is all months is not looked at again at a refresh. A label that is no month then comes last.
- 50 values at most become columns, so a month column holds about four years.
- The month of a fiscal year (July first) isn't there. Weeks start on Sunday. Ranges are written 100,000 and not 1,00,000.
- No row for "the others" under a top 10.
- Older builds refuse a report with `arrange` in its steps, and now also get it from a plain pivot on months or on numbers with totals.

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
- **Closed groups need subtotals**, since that is what they show. Other `rows`, or totals without subtotals, open all groups.
- **The columns in Calc stay as in the steps**: a chart or formula on a pivot names `Region` and `Branch`, never the compact "Region / Branch".

## Seen on the way, not changed

- `TEXT(105.25, "0.0")` in a formula still gives 105.2: that is the engine's own function and a stored value. The numbers on a chart's axis are the
  chart library's, with one decimal at most, and a half there can still go to the even digit.
- Tab and Enter on the page go through Calc's cells and step over those that the report doesn't show (`stepCell`). After typing in the cell box, the
  next cell can be a hidden one; the caret then stays where it was.
- Merged cells in the data rows of a laid out pivot table are not shown in the report.

## For later

- Charts still tell total rows by the word Total (`is_total` in `session.rs`).
- A difference from the previous item (Excel's "(previous)") is not there; with the order of the items known it now could be.
- Not done: a difference from an item of one of several Column fields (refused), and "Show values as" in the Steps Editor's form
  (only its text).
- With several Column fields there is one Total column, no subtotal for each of the first field's values.

## What the full checks changed (PR #78)

- **Keep only** in the builder opened on "by its label" and not on "top": its first draw, before the fields are
  loaded, changed the choice. `drawConditions` now leaves the choice as it is when no field in Rows can use it.
- `ammonia` went from 4.2.7 to 4.2.9 for RUSTSEC-2026-0756, published after the last merge. Nothing to do with pivots.
- In `engine.rs`, the last test of part 3 expects 6 rows: its source now holds the five deals of the pivot tests.
- The test steps in `ci.yml` run with `--no-fail-fast`, so one run shows every failure.
- A difference from an item of the **column** field was refused by DuckDB: the item was bound as a parameter that the SQL
  never used. It is bound only where a row field needs it, and `show_values.rs` checks that every parameter is used.
- `core/tests/pivot.rs`: a table with a grand total and Column fields has its Total row in Calc too (3 rows, not 2).
- The tools of `--tools small` came to 16,026 bytes on Windows, where folder names are longer; the limit is 16,000. Their schemas
  no longer say `"default":[]`. There is little room left: a new field there has to push another out.
- Otherwise DuckDB gave the same results as PostgreSQL for the SQL of all the sessions.
- **Typing speed** (`typingcheck --in-process --keys 90` on the cloud machine, 95 keys in 100; the target is 100 ms):
  22 ms at 33 pages, 40 ms at 108 pages, as in Phases 14 and 15. Not measured: through the worker, or on Windows.
