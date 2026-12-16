# Phase 2: Sandboxed DuckDB & IronCalc

Blueprint v2.2, Phase 2 (sessions S11–S22). This phase builds DocuGrid's data
engine and calculation layer. As in Phase 1 there is no new UI; the Visual
Pipeline Builder, Trust Banner and grid arrive with Phase 4 and will drive the
code below.

## What is in the repository

| Path | Purpose |
|---|---|
| `crates/docugrid-pipeline` | The typed Visual Pipeline JSON (`data_queries.json`): sources, steps, conditions, expressions, limits; the compiler to parameterised SQL CTEs; the External File Trust Gate |
| `crates/dgd-dataworker` | `docugrid-dataworker.exe`: the sandboxed child process that runs DuckDB. Hash-checked DuckDB loader, locked engine, Job Object sandbox, IPC protocol, clipboard/Excel import, client used by the app |
| `crates/dgd-dataworker/examples/datacheck.rs` | The Windows gate as one command (see the checklist below) |
| `crates/docugrid-calc` | IronCalc wrapper: calc tables, the `Table[Column]` rewriter, the 50,000-row guardrail, `model.xlsx` save/open |
| `scripts/fetch-duckdb.ps1`, `scripts/fetch-duckdb.sh` | Download the pinned DuckDB library and check its hashes |

## How it fits together

```
app (trusted)                         docugrid-dataworker.exe (Low IL, Job Object)
  data_queries.json ──typed AST──▶ compile ──▶ SQL text + parameters
  Trust Gate approvals            │                │
                                  └── IPC frames ──┼──▶ DuckDB 1.5.4 (verified DLL)
                                                   │      external access OFF
  calc table (IronCalc) ◀── ≤ 50,000 rows ─────────┘      configuration LOCKED
```

- The app never sends SQL. It sends the typed pipeline; the worker compiles
  it itself with `docugrid-pipeline`. A frame that carries SQL text, or any
  unknown field, makes the worker exit with code 4.
- Every user value (filter text, numbers, dates) travels as a bound
  parameter. Column and source names are quoted identifiers checked against
  the AST rules. There is no string concatenation of user input into SQL.
- Inside the worker a second gate accepts only a single prepared `SELECT`
  statement whose text starts with `SELECT` or `WITH`, with the exact number
  of parameters.

## How the exit gate is met

| Gate | Where it is tested |
|---|---|
| Out-of-process sandbox verified | `dgd-dataworker/tests/worker.rs` `worker_starts_locked_and_sandboxed`: on Windows the worker reports Low integrity, Job membership, `cmd.exe` refused, writing to Documents refused, DuckDB external access off and the configuration locked. `datacheck.exe` repeats this on your PC. |
| 512 MB cap | `job_object_caps_memory_at_512_mb` (Windows): a 64 MB allocation works, 700 MB is refused by the Job Object, the worker survives |
| Raw SQL blocked | `engine.rs` `only_single_select_statements_pass_the_gate`, `hostile_text_stays_data`, `configuration_is_locked_down` (COPY, ATTACH, INSTALL, LOAD of files, `SET` after lock, PRAGMA, multi-statement); `worker.rs` `sql_text_is_a_protocol_violation` |
| 500k-row Parquet under 512 MB | `large_parquet_stays_under_the_cap`: count, group by, median, distinct count and a full sort of 500,000 rows; peak memory checked against the cap (Linux dev run: 122 MiB) |
| DuckDB DLL integrity | `library_hash_is_checked`, `tampered_duckdb_library_is_refused` (one flipped byte, worker exits with code 3) |
| Trust Gate | `untrusted_linked_files_are_refused`, `files_are_not_readable_until_approved` |
| 50,000-row guardrail | `pasted_data_and_the_row_guardrail` (worker refuses to materialise more), `docugrid-calc` `the_row_guardrail_holds` (calc table refuses 50,001 rows) |
| `Table[Column]` rewriting | `docugrid-calc` `structref` tests and `table_references_follow_a_refresh` |

CI runs the Windows tests in `windows-test`, and `datacheck.exe` in
`windows-release`. A separate Linux job runs the data and calc tests against
the Linux DuckDB library (unsandboxed; it checks the engine lockdown and the
compiler).

## Decisions to review

1. **DuckDB 1.5.4, loaded at run time.** The worker calls
   `SetDefaultDllDirectories`, computes the SHA-256 of `duckdb.dll` next to
   its own executable, refuses to start on a mismatch, and only then loads
   that exact path with `LoadLibraryExW`. The hash is pinned in
   `crates/dgd-dataworker/src/duck.rs`. Newer releases' Windows assets were
   not available when this was built. `duckdb.dll` only imports
   `KERNEL32`, `WS2_32` and `RstrtMgr`, so no Visual C++ runtime is needed.
2. **`allowed_paths` is set before the lock, and the worker restarts when
   approvals change.** DuckDB 1.5.4 rejects `allowed_paths` as a start-up
   option, so the worker runs `SET allowed_paths = [...]`, then
   `SET enable_external_access = false`, then
   `SET lock_configuration = true`, and checks that unlocking is refused,
   before it reads any request. Once locked, the list cannot change, so when
   you approve another linked file in the Trust Banner the app starts a fresh
   worker with the new list. This costs about a second and means an approval
   can never be widened from inside the engine. I chose this over streaming
   file bytes from the app into DuckDB, which would have put the CSV and
   Parquet parsers back in the trusted process.
3. **Only approved files, by exact path.** A linked file is untrusted every
   time a document is opened. An approval covers one path; if the document's
   path for that source changes, the approval is dropped. The frontend only
   ever sees the file name.
4. **Clipboard and Excel data never touch a file DuckDB can read.** Pasted
   text is parsed in the worker (delimiter and header detection, number
   formats like `1,234.50` and `(12)`) and loaded through DuckDB's appender.
   Excel files are read with `calamine` inside the worker and loaded the same
   way, because DuckDB's own Excel reader is an extension and extensions are
   disabled.
5. **The sandbox:** restricted token with `DISABLE_MAX_PRIVILEGE`, Low
   integrity, only the three pipe handles inherited, process mitigation
   policies, and a Job Object with 512 MiB process and job memory, one
   process, kill-on-close, a 50% CPU hard cap and UI restrictions (the
   newer IME restriction is added only where Windows accepts it; older
   Windows 10 builds refuse it). DuckDB's
   spill folder is a per-worker folder under `%LOCALAPPDATA%\DocuGrid\dataworker`
   labelled Low so the worker can write there and nowhere else in your
   profile. DuckDB's own memory limit is 320 MiB so it spills before the Job
   Object kills it.
6. **Calc tables keep the formula you wrote.** `=SUM(Loans[Principal])` is
   stored as written; IronCalc gets `=SUM('Data'!$B$2:$B$501)`. After a
   refresh with a different number of rows every formula is rewritten again.
   A reference that no longer resolves shows `#REF!` and is listed, and heals
   when the table returns. IronCalc can parse structured references itself,
   but it fixes them to a range at parse time, so they would not follow a
   refresh.
7. **`model.xlsx` carries DocuGrid's extras in a very hidden sheet**
   (`_DocuGrid`): table layout and the source formulas, as JSON. Excel opens
   the file normally and sees plain A1 formulas.

## What Phase 2 cannot guarantee

- *(Closed in part 4b-6c: the worker now runs in an AppContainer with no
  network and no access to your files; see `phase-4b-6c.md`. The two
  notes below describe the Phase 2 sandbox, which is still the fallback.)*
- **The worker can still use the network.** Low integrity and the Job Object
  do not block sockets. DuckDB's own network access (httpfs, ATTACH of URLs)
  is off and locked, so this only matters if DuckDB itself were exploited.
  An AppContainer profile with no network capability would close this; it is
  a candidate for Phase 6 hardening.
- **The worker can read files your account can read.** Low integrity blocks
  writes to your profile, not reads. DuckDB's `allowed_paths` stops queries
  from reading other files, but code running inside an exploited worker could
  still read them. AppContainer would close this too.
- **Linux and macOS builds are not sandboxed.** They exist for development
  only; `datacheck` says so.
- **`INDIRECT("Loans[Principal]")`** and other references built from text
  are not rewritten; they behave as IronCalc decides.
- **IronCalc coverage.** IronCalc 0.9.1 implements about 490 functions
  (including `XLOOKUP`, `FILTER`, `LET`, `LAMBDA`, `SUMIFS`, `IRR`). Anything
  else calculates as `#NAME?`; `CalcWorkbook::unsupported_functions` lists
  them so the UI can warn. `.xlsx` round trip keeps values, formulas, sheets
  and basic styles; charts, pivot tables, macros, data validation and
  conditional formatting from Excel files are not carried over.

## Licences added

All new crates (`ironcalc`, `ironcalc_base`, `calamine` and their
dependencies) pass `cargo deny check` with the existing policy, no new
exceptions. DuckDB itself is MIT and is downloaded, not built.

## Windows gate checklist (on your PC)

Download the `docugrid-phase2-windows-unsigned` artifact from the pull
request's CI run and unzip it. Open PowerShell in the `target\release`
folder inside it, as your normal (not administrator) user. The files are
unsigned, so SmartScreen may warn.

1. **Gate tool:** run `.\examples\datacheck.exe`. Every line should start
   with `[PASS]` and the last line should say `All Phase 2 checks passed.`
   It takes under a minute.
2. **DLL hash check:** the first line shows `v1.5.4` and the hash
   `16c1ea38…75c6ee`.
3. **Sandbox:** "low integrity level", "inside a Job Object", "cannot start
   programs" and "cannot write to Documents" all pass.
4. **512 MB cap:** "allocate 700 MB: refused", and the 64 MB lines before and
   after it are allowed.
5. **Large data:** the 500,000-row lines pass, and "peak worker memory"
   shows a number below 512.
6. **Task Manager (optional):** while `datacheck` runs, the Details tab shows
   `docugrid-dataworker.exe`; right-click a column header, add "Integrity
   level"; it shows Low.
7. **Tamper test:** copy the folder, open `duckdb.dll` in the copy with a hex
   editor or run
   `$b=[IO.File]::ReadAllBytes("duckdb.dll"); $b[-1]=$b[-1] -bxor 255; [IO.File]::WriteAllBytes("duckdb.dll",$b)`
   in the copy, then run `.\examples\datacheck.exe` there. It fails with
   "DuckDB library hash mismatch".

`docugrid.exe` and `dgd.exe` are unchanged from Phase 1.

## How to run locally

```
./scripts/fetch-duckdb.sh            # or .\scripts\fetch-duckdb.ps1 on Windows
cargo test -p docugrid-pipeline -p dgd-dataworker -p docugrid-calc
cargo run -p dgd-dataworker --example datacheck --features dgd-dataworker/fixtures
```
