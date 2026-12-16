# Phase 4b part 7a: the SQL editor

The SQL box in the Data panel (Combine > SQL query) is now a small SQL
editor. What SQL may do has not changed: every statement is still checked
in Rust, by DocuGrid's parser and then DuckDB's, before it runs (see
`phase-4b-6a.md`, `phase-4b-6b1.md` and `phase-4b-6b2.md`).

- **Colours:** keywords, function names, your view and table names,
  text in quotes, numbers and `--` comments each have their own colour, in
  the light and the dark theme.
- **Suggestions:** as you type a word, a strip under the editor offers
  matching names: after `FROM`, `JOIN`, `INTO` or `UPDATE` your views and
  tables come first; elsewhere the columns of the views named in the
  query come first, then SQL keywords and functions. After `sales.` only
  the columns of `sales` are offered. **Tab** takes the first one;
  **Up**/**Down** pick another and **Enter** takes it; **Esc** closes the
  strip (not the dialog); **Ctrl+Space** asks for suggestions at any
  point. A function is put in with its `(`. Nothing is suggested inside
  quotes or comments.
- **Columns** come from `DESCRIBE`, run through the same checks as any
  other statement, the first time a view is named. They are forgotten when
  the dialog closes or SQL changes a table.
- **Functions** offered are only those the SQL rules allow (the same list
  Rust checks against), so a suggested function never gets refused.
- **Run part of the text:** select a statement or part of one and press
  Ctrl+Enter (or Run): only the selected text runs, and the status line
  says so.
- **Mistakes are marked:** when the check finds a syntax error, the word
  it points at is underlined in red and the caret moves there.
- **Tidy up:** puts each main clause (`SELECT`, `FROM`, `WHERE`,
  `GROUP BY`, `ORDER BY`, joins, …) on its own line and keywords in
  capitals. Text in quotes and comments stay exactly as typed. With text
  selected, only the selection is tidied.
- **History:** the last 30 statements you ran, newest first. Click one to
  put it back in the editor. History is kept while DocuGrid is open; it is
  not saved in the file.

**Fix to part 6c:** when two data workers started at the same moment,
Windows could refuse to set up the worker's AppContainer (error
`0x8000FFFF`), and that worker quietly ran in the older Low-integrity
sandbox, which has no network block. DocuGrid now sets the AppContainer up
one worker at a time and tries again a few times before it falls back.
The shield popover still says which sandbox is on.

The Advanced Editor (all Applied Steps of a Data view as one block of text
you can edit and save back) is part 7b.

## What changed

| Path | Purpose |
|---|---|
| `apps/desktop/frontend/src/sqltext.js` | tokens and colours, suggestions, tidy-up, error positions, history (no page access, unit-tested) |
| `apps/desktop/frontend/src/sqledit.js` | the editor: coloured layer behind the textarea, suggestion strip, keys |
| `apps/desktop/frontend/src/data.js`, `ui/app.css` | the SQL dialog uses the editor; Tidy up and History buttons; run the selected part |
| `crates/docugrid-pipeline/src/sql.rs` | `completion_functions()`: the allowlist as a name list for suggestions |
| `crates/docugrid-core/src/ipc.rs`, `session.rs` | `data_sql_functions` request |
| `crates/dgd-dataworker/src/sandbox/windows.rs` | AppContainer set up one worker at a time, with retries (6c fix) |
| tests | unit: `tests/unit/sqltext.test.mjs`; Rust: function list matches the allowlist, syntax errors give a line and column; e2e: "SQL editor colours, suggests, tidies and remembers" in `data.spec.mjs` (at 1280×720) |

## Limits in this part

- The editor is a plain text box with colours behind it: no code folding,
  no find and replace, no multiple carets.
- Suggestions are by the start of the name only (typing `amt` does not
  find `Amount`).
- Only DocuGrid's own syntax check gives a line and column; an error from
  DuckDB that names no column is not marked.
- History is not saved in the file.
- Tidy up is simple: it does not indent nested `CASE` or long lists.

## Windows gate checklist (on your PC)

Download the `docugrid-phase4b7a-windows-unsigned` artifact from the pull
request's CI run, unzip it, and start `docugrid.exe` (keep
`docugrid-dataworker.exe`, `duckdb.dll` and `dictionaries/` next to it).

1. **Open it:** paste or link a table, for example "Loans" with Branch
   and Amount. Combine > SQL query.
2. **Colours:** type `select Branch, sum(Amount) as total from loans -- by branch`.
   `select`, `as` and `from` are blue, `sum` purple, `loans` green, the
   comment grey. Switch to the dark theme and check the colours are easy
   to read.
3. **Caret lines up:** type a long query that wraps onto several lines,
   with text in quotes. Click in the middle of a word on the third line:
   the caret lands on the letter you clicked, and selecting with the
   mouse highlights the letters you see.
4. **Suggestions:** clear the box and type `select * from lo`: `loans`
   shows under the box. Press Tab. Then put the caret after `select ` and
   type `Am`: `Amount` shows (press Ctrl+Space if it does not show at
   once). Press Down and Enter to pick from the list. Type `su`: `sum`
   and `SUMMARIZE` show; picking `sum` adds `sum(`.
5. **Esc:** with suggestions showing, press Esc: the strip closes and the
   dialog stays open. Press Esc again: the dialog closes.
6. **Mistake marked:** run `select *` then a new line `fro loans`. The
   status line is red and the word it points at is underlined in red.
7. **Tidy up:** type
   `select branch, sum(amount) as t from loans where note = 'from x' group by branch`
   and press Tidy up: `FROM`, `WHERE` and `GROUP BY` start new lines;
   `'from x'` is unchanged. Run it.
8. **Run a part:** type `select 1 as a;` then a new line `select 2 as b`.
   Select the second line and press Ctrl+Enter: the result has column
   `b`, and the status says "selected part only".
9. **History:** press History: the statements you ran are listed, newest
   first. Click one: it is back in the editor.
10. **Still checked:** run `select * from read_csv('C:\Windows\win.ini')`:
    refused, as before.
11. **Sandbox still on:** click the shield in the top bar: the data
    worker line says it runs in its AppContainer.
12. **Screen fit:** at 1280×720, with a result or the history list
    showing, the dialog fits with no page scroll bar.
