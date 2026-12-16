# Phase 4b part 7b: the Advanced Editor

Like Power Query's Advanced Editor, the Data panel can now show all of a
view's Applied Steps as one block of text. You can read it, change it, add
or remove lines, and save it back. Open it with **Advanced Editor** under
the Applied Steps list, or **Combine > Advanced** on the ribbon.

- **One step per line**, in a form that reads like SQL:

  ```text
  FILTER Amount > 100 AND Branch IN ('Dhaka', 'Khulna')
  ADD COLUMN Tax = Amount * 0.15
  GROUP BY Branch: SUM(Amount) AS Total, COUNT(*) AS Rows
  -- SORT BY Total DESC
  ```

- **Switched-off steps** start with `--`. Delete the `--` to switch the
  step on again; add it to switch a step off.
- **Every kind of step** has a line form, so nothing is hidden: Filter,
  Keep and Remove columns (`SELECT`, `DROP`), `RENAME a AS b`,
  calculated columns (`ADD COLUMN`), running totals and ranks
  (`ADD COLUMN Running = RUNNING_TOTAL(Amount) OVER (PARTITION BY Branch ORDER BY Date)`),
  `GROUP BY … WITH GRAND TOTAL` or `WITH SUBTOTALS`, Merge
  (`JOIN LEFT other_view ON Branch = Code TAKE Region, Manager AS Boss`),
  `APPEND`, `PIVOT`, `UNPIVOT`, `SORT BY`, `LIMIT`, `DISTINCT`,
  `CHANGE TYPE`, `FILL DOWN`, `SPLIT` and `REPLACE`. **How to write steps**
  in the dialog lists an example of each.
- **Names:** a column name with spaces, Bangla letters or other signs goes
  in double quotes (`"Due date"`); text goes in single quotes. Join and
  Append name other views by the same names the SQL editor uses; the
  dialog lists them.
- **Colours and suggestions** work as in the SQL editor: step words,
  functions, view names, text and numbers have their own colours, a
  switched-off line is grey, and the strip under the text offers the
  view's columns, step words and functions as you type.
- **Saving is checked in Rust.** Each line is read into the same typed
  step the step forms make, with the same rules and size limits. Only the
  functions the step forms offer can be used. The text never runs as SQL,
  so anything else (another function, `SELECT` inside a line, `LIKE`,
  reading a file) is refused.
- **A line that can't be read is named:** the status line says which line
  and why, the line is underlined in red, and **nothing changes** until
  every line reads.
- **Pivot views:** a view made with the pivot table builder opens too, and
  the dialog says that changing its steps here means **Edit pivot** can no
  longer open it (as with the step list).

## What changed

| Path | Purpose |
|---|---|
| `crates/docugrid-pipeline/src/steptext.rs` | writes steps as text and reads text back into steps (pure Rust, uses the SQL parser for conditions and formulas) |
| `crates/docugrid-core/src/ipc.rs`, `session.rs` | `data_steps_text` and `data_set_steps_text` requests; both step-saving requests share one path |
| `apps/desktop/frontend/src/data.js`, `ribbon.js`, `ui/index.html`, `ui/app.css` | the Advanced Editor dialog, its button and ribbon item |
| `apps/desktop/frontend/src/sqltext.js`, `sqledit.js` | the editor can take its own word list and always-offered columns |
| tests | Rust: every step type reads back exactly, names are quoted when needed, numbers keep their kind, bad lines give their line number, limits; session: save, read back, refusals change nothing; unit: step words and columns; e2e: "Advanced Editor edits Applied Steps as text" in `data.spec.mjs` (at 1280×720) |

## Limits in this part

- One step is one line. A long step stays on one line (the editor wraps it
  on screen).
- Lines that are not steps (notes of your own) are not kept: a line that
  starts with `--` must be a step.
- A text value with a line break in it cannot be shown; the dialog says
  which step, and that step is changed in its own form.
- `BETWEEN`, `LIKE`, `||` and `CAST` are not used here; the error says what
  to write instead (two comparisons, `CONTAINS`/`STARTS_WITH`/`ENDS_WITH`/
  `MATCHES`, `CONCAT`, `CHANGE TYPE`).
- Text tests (`CONTAINS` and the others) ignore upper and lower case unless
  you add `, MATCH_CASE`.

## Windows gate checklist (on your PC)

Download the `docugrid-phase4b7b-windows-unsigned` artifact from the pull
request's CI run, unzip it, and start `docugrid.exe` (keep
`docugrid-dataworker.exe`, `duckdb.dll` and `dictionaries/` next to it).

1. **Two tables:** in the Data panel, paste "Loans" with
   `Branch,Amount` and rows `Dhaka,120`, `Sylhet,80`, `Khulna,40`. Paste a
   second table "More loans" with `Branch,Amount` and `Barishal,500`. Pick
   Loans in the Sources list.
2. **Open it:** click **Advanced Editor** under the Applied Steps list.
   The text is empty (no steps yet), and "Other views" lists `more_loans`.
3. **Fits the screen:** at 1280 × 720 the whole dialog shows with no scroll
   bar, also with **How to write steps** open.
4. **Suggestions:** type `FILTER Am`. The strip offers `Amount`; press Tab.
   `FILTER` is blue.
5. **A bad line:** make the text
   ```text
   FILTER Amount > 50
   ADD COLUMN x = read_csv('C:/data.csv')
   ```
   and press Save. The status line says "Line 2: …" and "Nothing was
   changed"; line 2 is underlined in red; the step list is still empty.
6. **Save:** replace the text with
   ```text
   FILTER Amount > 50
   ADD COLUMN Twice = Amount * 2
   -- SORT BY Amount DESC
   APPEND more_loans
   ```
   and press Ctrl+Enter. The dialog closes; Applied Steps shows four steps
   with Sort marked "(off)"; the preview has Dhaka, Sylhet and Barishal
   with a Twice column.
7. **Round trip:** open the Advanced Editor again. The same four lines
   show.
8. **Switch on from text:** remove the `-- ` in front of `SORT BY`, save.
   Sort is on and the rows are largest first.
9. **Edit in a form, see it in text:** edit the Filter step with its ✎
   button (say `Amount > 70`), then open the Advanced Editor: line 1 now
   reads `FILTER Amount > 70`.
10. **Bangla and spaces:** rename `Branch` to `শাখা` with the Rename step
    form, then open the Advanced Editor: the name is in double quotes.
    Add a line `SORT BY "শাখা"` and save; it works.
11. **Pivot view:** build a pivot with the pivot table builder, pick it,
    and open the Advanced Editor. The dialog says Edit pivot will no
    longer open it if you change the steps. Press Cancel: Edit pivot still
    works.
