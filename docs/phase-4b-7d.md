# Phase 4b part 7d: table relationships, like Power BI

This part adds a relationships model to the Data panel, asked for on
2026-12-16. You link two tables once, and pivots use the link by
themselves, with no Merge step each time.

- **Relationships:** **Combine > Relationships** opens a dialog that
  lists the links and adds new ones. A link names the table with repeating
  values (the "many" side, such as Sales), its matching column, the lookup
  table (the "one" side, such as Customers), its matching column, and how
  rows match (**One to many** or **One to one**). **Check match** says how
  many rows find a match, and whether any value of the lookup column
  repeats. Each link has a ✕ to remove it.
- **Pivot tables:** the pivot builder on a linked table also lists the
  lookup table's columns, under a "From Customers (linked)" heading. Put
  one in Rows, Columns, Filter or Values like any other field. The pivot's
  Applied Steps then start with a **Related columns** step instead of a
  Merge.
- **Pivot charts:** **Create pivot chart** in the pivot builder uses the
  same link, so a chart can be grouped by a column of the lookup table.
- **Related columns step:** **Combine > Related** (or "Columns from a
  linked table" in the step list) adds chosen columns of the linked table
  to any view, for charts, Calc tables and SQL. In the Steps Editor it
  reads `RELATED link1 TAKE Region;`.

## How it works

- The links are saved in the `.dgd` file with the Data panel's steps. A
  file without links is written exactly as before, and older files open
  unchanged.
- A Related columns step names the link, not the tables or columns. Each
  time the view runs, the step reads the link as it stands, so a view
  follows a link when it changes.
- The step is a left join onto the lookup table, grouped by its key. Every
  row of the many table stays, exactly once: rows with no match get empty
  cells, and a key that repeats in the lookup table gives one of its
  values, never a second copy of the row.
- A link can't be removed while a view reads columns through it, and a
  table can't be removed while such a view uses its link. The message
  names the view. Removing a table that no view reads through drops its
  links with it.
- All checks run in Rust: both tables must exist, a table can't link to
  itself, the same pair of columns can't be linked twice, there are at
  most 64 links, and a link can't make a loop of views.

## What changed

| Path | Purpose |
|---|---|
| `crates/docugrid-pipeline/src/ast.rs`, `compile.rs`, `steptext.rs`, `lib.rs` | the link, its checks, the Related columns step, its SQL and its text form |
| `crates/docugrid-core/src/ipc.rs`, `session.rs`, `data_ops.rs` | add, remove and check links; links in the Data panel's state; removing tables safely |
| `apps/desktop/frontend/src/relations.js`, `data.js`, `ribbon.js`, `ui/` | the Relationships dialog, the pivot builder's linked fields, the Related columns step form |
| tests | pipeline: `relationships.rs`; data engine: `related_columns_follow_the_relationship` (real DuckDB); session: `relationships_link_tables_and_feed_views`; unit: `relations.test.mjs`; e2e: "relationships link two tables once, for pivots and the Related step" in `data.spec.mjs` |

## Limits in this part

The first three were closed in Phase 19 (`phase-19-notes.md`, session 2).

- One step only: a pivot on Sales can use Customers' columns, but not the
  columns of a third table linked to Customers.
- The lookup table can also read the other way (Customers taking columns
  of Sales) only for a one-to-one link; for one to many it would need a
  total, which a pivot gives.
- The chart dialog itself doesn't list linked columns. A chart uses a link
  through **Create pivot chart**, or through a view that has a Related
  columns step.
- When a key repeats in the lookup table, each row takes one of its
  values. **Check match** warns about it.

## Windows gate checklist (on your PC)

Download the `docugrid-phase4b7d-windows-unsigned` artifact from the pull
request's CI run, unzip it, and start `docugrid.exe` (keep
`docugrid-dataworker.exe`, `duckdb.dll` and `dictionaries/` next to it).

1. **Two files:** make two CSVs in Notepad and add both in the Data panel.
   `Sales.csv`:
   ```text
   Id,Cust,Amount
   1,C1,10
   2,C2,20
   3,C1,5
   4,C9,7
   ```
   `Customers.csv`:
   ```text
   Id,Name,Region
   C1,Asha,North
   C2,Rafi,South
   ```
2. **Link them:** with Sales chosen, press **Combine > Relationships**. Set
   Sales, Cust, Customers, Id, One to many. Press **Check match**: it says
   3 of 4 rows of Sales find a match in Customers, and each value of Id
   appears once. The dialog fits a 1280 × 720 screen.
3. **Add link:** press **Add link**. The list shows
   `Sales.Cust → Customers.Id · One to many`.
4. **Pivot with a linked field:** with Sales chosen, open the pivot
   builder. Under "From Customers (linked)" put **Region** in Rows and
   **Amount** in Values (Sum). Create it: North shows 15 and South 20. Its
   Applied Steps start with **Related columns**, with no Merge.
5. **Pivot chart:** in the pivot builder, press **Create pivot chart**: the
   chart shows North and South bars.
6. **Related columns step:** choose Sales and press **Combine > Related**.
   Tick Name and Region, and add the step: Sales gains Name and Region
   columns, with empty cells on the C9 row, and still has 4 rows.
7. **Steps Editor:** open it on Sales: the step reads
   `RELATED link1 TAKE Name, Region;`.
8. **Remove is refused while used:** in **Relationships**, press ✕ on the
   link: a message says the pivot reads columns through it, and the link
   stays.
9. **Save and open:** save the report, close it and open it again. The
   link, the pivot and the Related columns step are all still there.
