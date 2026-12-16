# Phase 4b part 7c: pop-out editors, the column picker, three changes

This part does five things, all asked for on 2026-12-16:

- **Pop out:** the SQL Editor and the Steps Editor each have a **⧉ Pop
  out** button that opens the editor in a window of its own. With a second
  monitor the window opens there, maximised; with one monitor it opens in
  the middle of the screen. Changes made there (a SQL table made or
  changed, steps saved) show in the main window's Data panel straight
  away.
- **Column picker:** adding a CSV, Parquet or Excel file first shows its
  columns. Each has a tick box to keep it, **Rename** (a text box appears),
  a type list with the type DocuGrid read already chosen, and a few values
  picked at random from its first 200 rows. **Include All** and **Exclude
  All** tick or clear every box. **Add file** turns the choices into the
  view's first Applied Steps (Remove columns, Change type, Rename), so you
  can change them later; **Cancel** adds nothing.
- **Steps Editor:** the Advanced Editor is now called the Steps Editor.
- **Editors tab:** the Data panel ribbon has a new **Editors** tab with
  **SQL Editor** and **Steps Editor**. They are no longer on the Combine
  tab.
- **Panel order:** the left rail now reads Document, Calc, Charts, Data,
  Publish.

## How the pop-out window stays safe

- It loads the same bundled page as the main window, under the same
  Content-Security-Policy and with the same guards: no navigation away, no
  new windows, no downloads, no browser permissions, InPrivate, no
  developer tools.
- The desktop shell lets a pop-out window send **only its editor's data
  requests** (reading views and previews, running SQL, undo and the change
  log, reading and saving steps). Anything else, such as saving or opening
  a file or opening another window, is refused before it reaches the app
  core.
- The only thing passed to the window is which editor it is and, for the
  Steps Editor, the view's ID, checked to be letters, digits, `_` and `-`.
- The editor windows close when the main window closes, and when another
  report is opened or a new one started.

## What changed

| Path | Purpose |
|---|---|
| `apps/desktop/src/editorwin.rs`, `lib.rs`, `capabilities/main.json` | the pop-out windows: which requests they may send, how they open and close, and the main window's refresh |
| `crates/docugrid-core/src/ipc.rs`, `session.rs` | the `open_editor_window` request (only the desktop shell answers it; the app core refuses it) |
| `apps/desktop/frontend/src/main.js`, `data.js`, `ui/app.css` | the editor-only page, the Pop out buttons, the column picker |
| `apps/desktop/frontend/src/pickcols.js` | the column picker's types, sample values and steps |
| `apps/desktop/frontend/src/ribbon.js`, `ui/index.html` | Editors tab, Steps Editor name, rail order |
| tests | Rust: what an editor window may send, the window's start script; session: the core refuses `open_editor_window`; unit: column picker; e2e: "the SQL Editor and the Steps Editor pop out into pages of their own" and "the column picker shapes a file before it is added" in `data.spec.mjs` |

## Limits in this part

- Unsaved changes in the main window's Steps Editor are not carried into
  the pop-out window, so **Pop out** asks you to save first. The SQL
  Editor's pop-out window starts with an empty text box.
- A pop-out SQL Editor lists the views as they were when it opened; after
  adding a source in the main window, open it again to see the new one.
- Pressing **Pop out** in the Steps Editor while one is already popped
  out shows the newly chosen view there, without asking about changes not
  yet saved in it.
- Cancelling the column picker leaves the report marked as changed (●).
- A column whose type DocuGrid cannot change to (a time stamp, for
  example) shows "As read" with its type, and stays as it is unless you
  pick another.

## Windows gate checklist (on your PC)

Download the `docugrid-phase4b7c-windows-unsigned` artifact from the pull
request's CI run, unzip it, and start `docugrid.exe` (keep
`docugrid-dataworker.exe`, `duckdb.dll` and `dictionaries/` next to it).

1. **Panel order:** the left rail reads Document, Calc, Charts, Data,
   Publish, and each button still opens its panel.
2. **Editors tab:** in the Data panel, the ribbon has an **Editors** tab
   with **SQL Editor** and **Steps Editor**; the Combine tab has only
   Combine and Pivot. The button under Applied Steps says **Steps
   Editor**, and its dialog's title too.
3. **Column picker:** make a CSV in Notepad:
   ```text
   Id,Junk,Amount,Branch,Day
   1,x,10.5,Dhaka,2026-01-05
   2,y,20,Sylhet,2026-02-10
   3,z,5,Khulna,2026-03-15
   ```
   In the Data panel add it as a CSV. Before it shows, a dialog lists its
   five columns with types (Whole number, Text, Decimal number, Text, Date)
   and a few values each. It fits a 1280 × 720 screen.
4. **Include and exclude:** press **Exclude All** (0 of 5 kept), then
   **Add file**: it asks you to keep at least one column. Press **Include
   All** (5 of 5).
5. **Shape it:** untick Junk, press **Rename** on Id and type `Code`, and
   set Amount to Whole number. Press **Add file**. Applied Steps shows
   Remove columns, Change type and Rename; the grid has Code, Amount,
   Branch and Day, with Amount as whole numbers.
6. **Cancel:** add the same file again and press **Cancel**: a message
   says the file was not added, and the Sources list is as before.
7. **Pop out with two monitors:** open **Editors > SQL Editor** and press
   **⧉ Pop out**. The dialog closes and the SQL Editor opens maximised on
   your other monitor, with no Cancel button. Run
   `create table totals as select Branch, sum(Amount) as total from <your view> group by Branch`:
   `totals` shows in the main window's Sources list at once.
8. **Pop out the Steps Editor:** pick a view, open **Steps Editor**, and
   press **⧉ Pop out**: it opens on the other monitor, titled with the
   view's name. Add `LIMIT 2;` and press Save: the window stays open and
   the main window's Applied Steps and preview update.
9. **Unsaved changes:** in the main window's Steps Editor, type something
   and press **⧉ Pop out**: it asks you to save first.
10. **One monitor:** with only one monitor, **⧉ Pop out** opens the editor
    in the middle of the screen; you can drag and maximise it.
11. **They close with the report:** with a pop-out window open, press
    **New** (or open another report): the editor window closes. Open one
    again and close the main window: the editor window closes too.
