# Phase 4b part 6b-1: SQL tables, change log and undo

SQL can now make and change your own tables in the Data panel. Pasted
data, linked files, Calc tables and pivots stay read-only: SQL reads them
but never changes them.

- **Make a SQL table:** `CREATE TABLE name AS SELECT …` (from any view) or
  `CREATE TABLE name (col TYPE, …)`. It shows in the Sources list as
  "SQL table (saved in this file)" and in bold above the SQL box.
- **Change it:** `INSERT`, `UPDATE` (also `UPDATE … FROM` another view),
  `DELETE`, `ALTER TABLE` (add, drop or rename a column, change a column's
  type, rename the table), `DROP TABLE`, and `CREATE OR REPLACE TABLE`.
- **Saved in the `.dgd`:** each SQL table is kept in the file as a
  Parquet part (`snapshots/…`), so it opens on any PC with no linked file.
- **Change log:** every change is written to the file with the time, the
  statement, the table, the rows changed and a short fingerprint of the
  table before and after. Combine > SQL query > **Change log** lists it,
  newest first, and **Clear log** empties it.
- **Undo last change:** undoes the last SQL change, up to 5 changes, while
  the file stays open. The undo itself is logged as `UNDO`.

## How the checks work

A change is checked like a read (see `phase-4b-6a.md`), with more rules:

1. **DocuGrid's own check** (`crates/docugrid-pipeline/src/sql/change.rs`):
   one statement; the table it changes must be a SQL table made with SQL;
   every table it reads must be a view or SQL table; new names are plain
   ASCII (a letter first, up to 60 characters, not a SQL keyword, not
   starting `t_` or `table_`); column types come from a short list (numbers,
   text, dates and times, true/false); no defaults, keys, constraints or
   `TEMP`/`IF NOT EXISTS`.
2. **DuckDB's own parser:** in the data worker, DuckDB parses the text and
   each part it reads. It must be the same kind of statement, and read the
   same tables, as step 1 found.
3. **A working copy:** the change runs on a copy of the table. Only if it
   succeeds within the time limit is the result written back, as Parquet
   through the data engine's own folder (the only folder it may write to).
   A table over 16 MB is refused.

Dropping a SQL table that another view reads is refused until that view
is removed.

## What changed

| Path | Purpose |
|---|---|
| `crates/docugrid-pipeline/src/sql.rs`, `sql/change.rs`, `ast.rs` | the change check, SQL tables, the change log in the file |
| `crates/dgd-dataworker/src/engine.rs`, `engine/sqlrun.rs`, `duck.rs` | running a change on a working copy, the engine's own folder, Parquet in and out |
| `crates/dgd-dataworker/src/protocol.rs`, `worker.rs` | `import_snapshot`, `sql_changed` |
| `crates/docugrid-core/src/sql_ops.rs`, `data_ops.rs`, `session.rs`, `ipc.rs` | SQL tables in the file, change log, undo, Trust Banner check |
| `apps/desktop/frontend/src/data.js`, `ui/app.css` | Undo last change, Change log, SQL table labels |
| tests | Rust: every change type, hostile changes refused before DuckDB, save and reopen; e2e: SQL tables in `data.spec.mjs` |

## Limits in this part

- 16 MB per SQL table (Parquet, compressed).
- No defaults, keys or `NOT NULL` on columns.
- Undo keeps up to 5 changes and ends when the file is closed.
- Saved read-only SQL views and the Trust Banner for them come in part
  6b-2.

## Windows gate checklist (on your PC)

Download the `docugrid-phase4b6b1-windows-unsigned` artifact from the pull
request's CI run, unzip it, and start `docugrid.exe` (keep
`docugrid-dataworker.exe`, `duckdb.dll` and `dictionaries/` next to it).

1. **Make a table:** paste or link a table, for example "Loans" with
   Branch and Amount. Combine > SQL query. Run
   `create table targets as select Branch, sum(Amount) * 1.1 as goal from loans group by Branch`.
   It says "Made the SQL table targets with N rows". `targets` shows in
   bold above the box and in the Sources list as "SQL table (saved in this
   file)".
2. **Change it:** run `insert into targets values ('Rajshahi', 500)`,
   `update targets set goal = goal + 1 where Branch = 'Rajshahi'`,
   `delete from targets where goal < 100`. Each says how many rows it
   changed. `select * from targets` shows the result.
3. **Columns:** `alter table targets add column note varchar`, then
   `alter table targets rename column note to remark`.
4. **Undo:** press **Undo last change**. The column name goes back to
   `note`. Press it again: the column is gone.
5. **Change log:** press **Change log**. The changes are listed newest
   first, with `UNDO` lines. Hover a statement to see the before and after
   fingerprints.
6. **Read-only data:** `delete from loans` and `drop table loans` show a red
   message and change nothing.
7. **Saved in the file:** save, close and open the file again. `targets` is
   still there, and the change log too. Undo starts empty.
8. **Drop:** `drop table targets`. It leaves the Sources list. Save and
   reopen: it is gone.
9. **Refused:** `copy targets to 'C:\temp\x.csv'`,
   `create table x as select * from read_csv('C:\Windows\win.ini')`,
   `create table x (a int default 1)`, `create view v as select 1`.
   Each shows a red message. No file appears in `C:\temp`.
10. **Fits at 720p:** at 1280×720 the SQL box with its buttons fits on
    screen.
