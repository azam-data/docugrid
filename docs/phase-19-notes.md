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
2. **19-1, second half:** links more than one step deep and both ways; the chart dialog lists linked columns.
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
