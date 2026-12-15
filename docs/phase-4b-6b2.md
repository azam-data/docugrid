# Phase 4b part 6b-2: saved SQL views and the Trust Banner for them

SQL in the Data panel can now save a query as a **view** that stays up to
date. A view keeps the query, not the rows: each time something reads it
(a Data view, a chart, a Calc table, another SQL query) the query runs
again on the data as it is then.

- **Save a view:** `CREATE VIEW name AS SELECT …` (also `WITH …` or
  `VALUES …`). It can read any Data view, SQL table or other saved view by
  its SQL name. It shows in the Sources list as "SQL view (saved in this
  file)" and in italics above the SQL box. Charts, Calc and Applied Steps
  use it like any other Data view.
- **Change it:** `CREATE OR REPLACE VIEW name AS SELECT …`.
- **Remove it:** `DROP VIEW name`.
- A view has no rows of its own, so `INSERT`, `UPDATE` and `DELETE` on it
  are refused with a hint. A view can't read itself, directly or through
  other views.
- Saving, replacing and removing a view are in the change log and can be
  undone, like changes to SQL tables.
- A view, or a SQL table, that another saved view reads can't be dropped
  or renamed until that view is changed or removed.

## How the checks work

1. **When you save it:** the same three checks as a read (see
   `phase-4b-6a.md`). DocuGrid's own parser, then DuckDB's own parser, must
   agree that it is one read-only query of your Data views, with only
   allowed functions and no files. Then DuckDB prepares the query over
   those views with `LIMIT 0`, so a query that can't run is refused before
   it is saved.
2. **Every time it runs:** the view's query is checked again by both
   parsers before anything that reads it runs. A file edited by hand can't
   slip a different query past the checks.

## The Trust Banner for views

A view is SQL that runs on your PC, so a view from someone else's file
waits in the amber Trust Banner, like a linked file. **Review** lists each
view with its whole query. Nothing reads it until you press **Allow** (or
**Allow all for this session**). Changing a view's query asks again.

When you save a file on this PC with every view allowed, DocuGrid adds a
**"saved here" mark**: a keyed hash (BLAKE3, a MAC) over each view's ID,
name and query, made with a key that only your Windows account can read.
The key is 32 random bytes in DocuGrid's local app data folder, sealed with
Windows DPAPI for your account (no admin rights needed). When you open a
file whose mark checks out, its views run without asking. A file from
another account or PC, or one whose views were edited elsewhere, has no
valid mark, so its views wait in the banner.

## What changed

| Path | Purpose |
|---|---|
| `crates/docugrid-pipeline/src/source.rs`, `compile.rs`, `trust.rs`, `ast.rs` | the `sql_view` source, views compiled inline, views in the Trust Gate, the mark field |
| `crates/docugrid-pipeline/src/sql.rs`, `sql/change.rs` | `CREATE [OR REPLACE] VIEW` and `DROP VIEW` checks; compiled query names (`q0`, `q1`, …) reserved |
| `crates/dgd-dataworker/src/engine.rs`, `engine/sqlrun.rs` | DuckDB's parser on every view each run; the test run when a view is saved |
| `crates/docugrid-core/src/sql_ops.rs`, `data_ops.rs`, `session.rs`, `ipc.rs` | views in the file, log and undo; the mark on save and open; the banner list |
| `apps/desktop/src/viewkey.rs`, `lib.rs` | the DPAPI-sealed key |
| `apps/desktop/frontend/src/main.js`, `trust.js`, `data.js`, `ui/index.html`, `ui/app.css` | banner wording, the query in the review list, view labels |
| tests | Rust: view checks, loops, live reads, mark with the right and a wrong key; e2e: views in `data.spec.mjs`; unit: banner wording |

## Limits in this part

- A file that holds a view opens only in this build or later.
- The mark is made only on Windows; on other systems every view from a
  file asks first.
- If DocuGrid's local app data folder is lost (for example a new Windows
  account), files saved earlier ask about their views once more; saving
  them again marks them with the new key.
- Views have no parameters; the full SQL editor comes in part 7.

## Windows gate checklist (on your PC)

Download the `docugrid-phase4b6b2-windows-unsigned` artifact from the pull
request's CI run, unzip it, and start `docugrid.exe` (keep
`docugrid-dataworker.exe`, `duckdb.dll` and `dictionaries/` next to it).

1. **Save a view:** paste or link a table, for example "Loans" with Branch
   and Amount. Combine > SQL query. Run
   `create view Branch_totals as select Branch, sum(Amount) as total from loans group by Branch`.
   It says "Saved the SQL view Branch_totals". The name shows in italics
   above the box, and in the Sources list as "SQL view (saved in this
   file)".
2. **It stays up to date:** make a SQL table (`create table more as select * from loans`),
   then `create or replace view branch_totals as select Branch, sum(Amount) as total from more group by Branch`.
   Run `insert into more values ('Rajshahi', 500)`, then
   `select * from branch_totals`: Rajshahi is there with no refresh.
3. **Use it:** open the view in the Data panel, make a chart from it, and
   send it to Calc. Change `more` again and refresh: the chart and Calc
   table follow.
4. **Refusals:** `delete from branch_totals` says to use CREATE OR REPLACE
   VIEW. `create or replace view branch_totals as select * from branch_totals`
   says a view can't read itself. `drop table more` says the view reads it.
5. **Undo and log:** Undo last change, then Change log: the view steps are
   listed.
6. **Saved here:** save the file, close DocuGrid, open the file again. No
   Trust Banner, and the view runs.
7. **Someone else's file:** copy the `.dgd` to another Windows account or
   PC with this build (or ask a colleague), and open it there. The amber
   banner says the report has saved SQL views. **Review** shows each
   view's query. Before you allow it, the view's Data view says "waiting
   to be allowed" and Refresh is blocked. Allow it: it runs. Save it there
   and reopen: no banner on that account now.
8. **Older build:** an older DocuGrid refuses a file that holds a view
   (expected).
9. **Screen fit:** at 1280×720, the Review list with a long query scrolls
   inside its box, with no page scroll bar.
