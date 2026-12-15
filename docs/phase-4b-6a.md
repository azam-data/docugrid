# Phase 4b part 6a: SQL engine, reading

The Data panel can now be read with SQL. Every view in the Sources list
(a linked file, a pasted table, a Calc table, a pivot) has a SQL name, and a
query reads the view after its Applied Steps.

- **SQL query** (Data panel > Combine > SQL query): type a query, press
  Run or Ctrl+Enter. The first 1,000 rows show, with the row count and the
  time taken. Click a name above the box to insert it.
- **SQL names:** a view's name in plain lower case, with `_` for spaces
  and the file extension left off: "Sales 2024.csv" is `sales_2024`. Two
  views with the same name get `_2`, `_3`. A name that starts with a digit
  gets `t_` in front.
- **What you can write:** `SELECT`, `WITH`, `VALUES`, `DESCRIBE` and
  `SUMMARIZE`, with joins, unions, window functions, `PIVOT` and
  `UNPIVOT`, `range()` and `generate_series()`, and about 730 of DuckDB's
  functions.
- **Time limit:** 30 seconds to start; set 5 to 300 seconds in the box. A
  query that runs over is stopped. If DuckDB does not stop within 5 more
  seconds, DocuGrid stops the data engine and starts it again on the next
  run.
- **Linked files from someone else** must be approved in the Trust Banner
  before a query can read them, as for the Applied Steps.

## How the checks work

SQL text is checked in Rust before the data engine sees it, three times:

1. **DocuGrid's own check** (`crates/docugrid-pipeline/src/sql.rs`): the
   text is parsed (up to 64 KB, 64 levels deep). Only one read statement is
   allowed. Every table must be a view's SQL name or a `WITH` name, every
   function must be on the allowlist (`sql_functions.txt`), and file names,
   `schema.table` names, `ATTACH`, `COPY`, `INSTALL`, `LOAD`, `SET`,
   `PRAGMA`, `EXPORT`, `CALL`, parameters and `SELECT … INTO` are refused.
2. **DuckDB's own parser** (`crates/dgd-dataworker/src/engine/sqlrun.rs`):
   in the data worker, DuckDB parses the text again without running it.
   The tables and functions it finds must match step 1 exactly. This
   catches text that the two parsers read differently.
3. **The worker's lockdown** from Phase 4: external access off, settings
   locked, extensions off. Part 6c adds the Windows AppContainer, so the
   worker process itself has no network and no file access.

The views are made as temporary views for the one query and dropped after
it, so nothing is written to the file.

## What changed

| Path | Purpose |
|---|---|
| `crates/docugrid-pipeline/src/sql.rs`, `sql_functions.txt` | SQL names for views, the read check, the function allowlist |
| `crates/dgd-dataworker/src/duck.rs`, `engine/sqlrun.rs` | DuckDB's parser check, temporary views, the time limit (DuckDB interrupt) |
| `crates/dgd-dataworker/src/protocol.rs`, `worker.rs`, `client.rs` | the `sql` request and its time limit |
| `crates/docugrid-core` | `data_sql_tables`, `data_sql_run`, the Trust Banner check, restarting the engine after a hang |
| `apps/desktop/frontend/src/data.js`, `ribbon.js`, `ui/app.css` | the SQL query box |
| tests | Rust: 60+ hostile statements refused before DuckDB, DuckDB's parser alone refuses them too, the allowlist matches DuckDB, a runaway query stops at its limit; e2e: SQL query in `data.spec.mjs` |

## Limits in this part

- **Reads only.** `CREATE TABLE`, `INSERT`, `UPDATE`, `DELETE`, saved SQL
  views and the change log come in part 6b.
- One statement per run, and no `EXPLAIN`.
- Some newer DuckDB syntax is refused because DocuGrid's check can't read
  it yet: list comprehensions, `**`, `TABLESAMPLE` percent, the
  `PIVOT … ON` statement form. The message says so. `PIVOT` inside
  `FROM ( … )` works.
- The SQL box is plain text. The full SQL editor (colours, completion,
  history) is part 7.

## Windows gate checklist (on your PC)

Download the `docugrid-phase4b6a-windows-unsigned` artifact from the pull
request's CI run, unzip it, and start `docugrid.exe` (keep
`docugrid-dataworker.exe`, `duckdb.dll` and `dictionaries/` next to it).

1. **A first query:** in the Data panel, link or paste a table (for
   example "Loans" with Branch and Amount columns). Combine > SQL query.
   The name `loans` shows above the box. Type
   `select Branch, sum(Amount) as total from loans group by Branch` and
   press Ctrl+Enter. The totals show, with the row count and time.
2. **Join two views:** add a second table that shares a column and run a
   `join … using (Branch)` query. Both views read after their Applied
   Steps.
3. **Describe and summarize:** `describe loans` lists the columns;
   `summarize loans` shows counts, lowest and highest.
4. **Big results:** `select * from range(5000)` shows "5,000 rows, first
   1,000 shown".
5. **Time limit:** set the time limit to 5 and run
   `select count(*) from range(100000000000) a, range(100000000000) b`.
   After about 5 seconds it stops with "The query took longer than 5
   seconds and was stopped." Run `select 1` after it: it works.
6. **Refused:** each of these shows a red message and no rows:
   `drop table loans`, `copy loans to 'C:\temp\x.csv'`,
   `select * from read_csv('C:\Windows\win.ini')`,
   `select * from 'C:\Windows\win.ini'`, `attach 'x.db'`,
   `install httpfs`, `set threads = 1`, `select getenv('PATH')`.
   No file appears in `C:\temp`.
7. **Someone else's file:** open a `.dgd` file made on another PC with a
   linked CSV, without approving it in the Trust Banner. A query on that
   view says to approve it in the Trust Banner first.
8. **Fits at 720p:** at 1280×720 the Combine tab shows the SQL group with
   no scroll bar, and the SQL box fits on screen.
