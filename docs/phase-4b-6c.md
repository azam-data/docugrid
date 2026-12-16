# Phase 4b part 6c: the data worker's Windows AppContainer

The data worker is the separate program that runs DuckDB, reads your linked
files and runs Data panel SQL. Since Phase 2 it has run at Low integrity in
a Job Object: it could not change your files, start programs or use more
than 512 MB, but it could still **read** files your account can read and
**use the network**. DuckDB's own lockdown stopped DuckDB from doing either;
only a bug inside DuckDB could have got past it.

This part closes both gaps at the operating-system level.

- **AppContainer.** The worker now starts in its own Windows AppContainer,
  `DocuGrid.DataWorker`, with **no capabilities**. Windows itself refuses
  every network connection (the internet, the local network, and even this
  PC) and every file, registry key and app that was not opened to that
  container. An AppContainer is also Low integrity and keeps almost no
  Windows privileges.
- **What the worker may still touch:** its own spill folder under
  `%LOCALAPPDATA%\DocuGrid\dataworker\` (full access, for this container
  only), and read-and-run access to `docugrid-dataworker.exe`, `duckdb.dll`
  and their folder. That last entry is for "ALL APPLICATION PACKAGES", the
  same one Program Files has, so in an install there nothing needs adding;
  elsewhere DocuGrid adds it before each start where it may. These are
  program files, not your data.
- **Your linked files reach it as private copies.** When the worker starts,
  DocuGrid copies each file you approved in the Trust Banner into the
  worker's spill folder (`inputs\000.csv`, `001.parquet`, …) and the worker
  reads the copies. Before every request DocuGrid checks each file's size
  and time and copies it again if it changed, so Refresh and live previews
  still see your latest data. A file that is deleted loses its copy too, so
  it fails as it did before. Error messages show your file's name, never
  the copy's. The copies are deleted with the spill folder when the worker
  stops.
- **Fallback.** If Windows refuses any AppContainer step, the worker starts
  in the Phase 2 sandbox instead (Low integrity, Job Object), so the Data
  panel keeps working. The shield popover then says so.
- **The shield popover** (the shield button on the toolbar) now says which
  sandbox the worker runs in:
  - "✓ Data worker sandboxed: no network, no access to your files"
    (AppContainer)
  - "! Data worker sandboxed, but Windows refused the stronger lockdown: it
    cannot change your files, but can read them" (fallback)
  - "– Data worker not started yet" before the Data panel first runs.

## What changed

| Path | Purpose |
|---|---|
| `crates/dgd-dataworker/src/sandbox/windows.rs` | the AppContainer profile and SID, the three access entries, start-up with `SECURITY_CAPABILITIES`, the fallback, the `TokenIsAppContainer` probe |
| `crates/dgd-dataworker/src/sandbox/mod.rs`, `unix.rs` | `Isolation` (AppContainer, Low integrity fallback, none on Linux) |
| `crates/dgd-dataworker/src/client.rs` | private copies, refreshed when a file changes; copy paths turned back into your paths in messages |
| `crates/dgd-dataworker/src/protocol.rs`, `engine.rs`, `worker.rs` | the copies in the start-up settings (checked: approved files only, inside the spill folder); network and file probes for the tests |
| `crates/docugrid-pipeline/src/source.rs` | a source read from its copy |
| `crates/docugrid-core/src/session.rs`, `ipc.rs`, `apps/desktop/frontend/src/main.js` | the sandbox in the shield popover |
| `crates/dgd-dataworker/examples/datacheck.rs` | the Windows gate also checks the AppContainer, the network and your files |
| tests | `tests/worker.rs`: AppContainer on, connection to `127.0.0.1` refused, a file in your temp folder unreadable, the fallback sandbox, copies refreshed and messages without copy paths |

## Limits in this part

- Linked files take disk space twice while the worker runs (the copy is in
  `%LOCALAPPDATA%`). A very large file also takes a moment to copy when the
  Data panel starts or the file changes.
- Windows Firewall enforces the AppContainer's network block. If the
  firewall is switched off, the worker can reach the network again (DuckDB's
  own lockdown still stops DuckDB itself); `datacheck` says so.
- Excel files are read once, when the worker starts (as before).
- Windows keeps the AppContainer profile (a registry entry and an empty
  folder under `%LOCALAPPDATA%\Packages`). The uninstaller will remove it
  (Phase 6).
- The worker is a normal AppContainer, not a "less privileged" one (LPAC),
  which would also close the parts of Windows that every app may read. LPAC
  needs installer changes and is left for later hardening.

## Windows gate checklist (on your PC)

Download the `docugrid-phase4b6c-windows-unsigned` artifact from the pull
request's CI run and unzip it. Open PowerShell in the `target\release`
folder.

1. **The gate tool:** run `.\examples\datacheck.exe`. Every line says
   `[PASS]`, including "runs in its AppContainer",
   "cannot connect to the network (127.0.0.1)" and "cannot read your files".
   If "runs in its AppContainer" fails, copy the text in brackets after it:
   it is the reason Windows gave.
2. **Shield popover:** start `docugrid.exe` from the same folder, open a report, open the Data panel and link a CSV
   (approve it in the Trust Banner). Click the shield on the toolbar: it
   says "Data worker sandboxed: no network, no access to your files".
3. **Linked files still work:** the CSV's Data view shows its rows. Make a
   chart from it and send it to Calc.
4. **Changes reach the worker:** with DocuGrid open, edit the CSV in
   Notepad or Excel (add a row) and save it. Click Refresh in DocuGrid: the
   new row is there.
5. **Excel and Parquet:** link an `.xlsx` and a `.parquet` file (if you
   have one): both load.
6. **Missing file:** close DocuGrid, rename the CSV, open the report again
   and open its Data view. The error names your CSV's own name and folder,
   not a DocuGrid folder.
7. **SQL still works:** Combine > SQL query, run
   `select count(*) from <your view>`, then
   `create table t as select * from <your view>`.
8. **Process Explorer (optional):** if you have Microsoft's Process
   Explorer, `docugrid-dataworker.exe` shows Integrity "AppContainer" while
   the Data panel is open.
