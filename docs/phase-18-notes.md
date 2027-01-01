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
2. **18-1, second half:** the three layout forms (compact, outline, tabular), repeated row labels, a blank
   line after each group, groups that open and close.
3. **18-2, first half:** Show values as: shares, differences, ranks.
4. **18-2, second half:** the rest of Show values as; standard deviation, variance, product, first, last.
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

## Seen on the way, not changed

- Calc shows an exact half rounded to the even digit: 105.25 with `#,##0.0` is 105.2, where Excel shows 105.3. It is
  Calc's own way with every number format, not the pivot's. Only what is shown, not the value.

## For the next sessions

- Total rows are told apart only by the word Total in a label column (`is_total` in `session.rs` too, for charts). Layout forms,
  blank lines and groups that open and close need each row's level: add it in the step (`GROUPING(..)`), not by the word.
- Blank lines and compact labels must not reach charts, formulas and pivots on the pivot: do them where the Calc
  table is filled (`load_table`), or as a step that only that path runs.
- Show values as needs the totals as divisors: work them out in SQL from the same `CASE` expressions, before rows are left out.
- With several Column fields there is one Total column, no subtotal for each of the first field's values.

## What isn't tested here

The data engine isn't on the cloud machine, so these run first in CI: the pivot part of
`dgd-dataworker/tests/engine.rs`, four tests in `docugrid-core/tests/pivot.rs`, `add_pivot` and `change_pivot` in
`docugrid-cli/tests/commands.jsonl`, and the browser tests (`data.spec.mjs`). The SQL's order and totals were
tried in PostgreSQL with the same query, and the window in jsdom with made-up answers.
