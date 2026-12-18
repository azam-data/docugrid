# Phase 6, part 2a: booby-trapped files

Part 2a tests DocuGrid against .dgd files built to do harm: about 115
hostile files that try to crash the app, use up all memory, hang it,
read or write files they shouldn't, run scripts, reach the network or
leak private data. Every one must be refused with a clear message, or
open and show nothing harmful. A new gate tool, `hostilecheck.exe`, runs
them all on Windows in CI and on your PC.

## What's new

- **The hostile file set** (new crate `docugrid-redteam`), in 12 groups:
  not a DocuGrid file (7), ZIP tricks (10), escaping the package with
  `..`, drive letters, network paths and links (14), zip bombs (4),
  broken or lying parts (16), pictures and fonts (8), hostile text such
  as Typst code, odd LaTeX and bad links (21), spreadsheet formulas (3),
  charts (4), linked data files (9), SQL views (14) and protected files
  with damaged encryption or extreme key settings (5).
- **What the checker looks at** for each file: the app keeps running, the
  answer is a clear refusal or a safe result, preview pages carry no
  scripts or outside links, exported PDFs carry no JavaScript, launch
  actions, embedded files or non-https links, no file outside the test
  folder is read, changed or created, a private "canary" file's text
  never shows up anywhere, and linked data stays locked until approved.
- **Two holes found and fixed:**
  1. A data pill naming a whole sheet (for example `Sheet1!A1:XFD1048576`)
     made the spreadsheet engine build every cell and use up all memory.
     A pill now checks the range's size first; one bigger than a single
     cell shows as broken.
  2. A spreadsheet inside the file with a formula over a whole sheet, or
     a packed spreadsheet that expands to gigabytes, used up all memory
     when the file was opened. Every file's spreadsheet is now first
     loaded and calculated inside the sandboxed render worker, with its
     1.5 GB cap and a 60-second limit. If it doesn't fit, the file is
     refused with "the spreadsheet needs more memory than the render
     worker may use" or "takes more than 60 seconds to calculate", and
     the app keeps running.
- On Linux (tests and CI only) the render worker now caps its own memory,
  as the Job Object does on Windows.

## Limits, written down honestly

- **Opening a file with a spreadsheet starts one extra render worker for
  a moment,** so opening takes a little longer (well under a second for a
  normal file).
- **A formula you type yourself** over a whole sheet can still make the
  app slow or run out of memory. This is not something a file can do to
  you any more, only typing in Calc.
- A spreadsheet whose size depends on random numbers could pass the
  check on open and grow later. I found no way to do this with the
  current formulas, but it is not proven impossible.
- If the render worker is missing from the app folder, the spreadsheet
  check is skipped (as layout then also runs inside the app).
- Windows speed and RAM checks and the portable zip come in part 2b.

## Windows test steps (on your PC)

Download the **`docugrid-phase6-2a-windows-unsigned`** artifact from the
pull request's checks and unzip it. Keep the folder layout: the `.exe`
files and `duckdb.dll` stay together under `target\release`.

1. **Gate check:** open a Command Prompt in the unzipped folder and run
   `target\release\examples\hostilecheck.exe`. Every file prints one
   line starting with `PASS`, and it ends with "0 got through, 0 skipped"
   and "PASS: every hostile file was refused or kept harmless". It takes
   under a minute.
2. **See a file yourself (optional):** run
   `target\release\examples\hostilecheck.exe --keep C:\redteam`. The
   hostile files stay in `C:\redteam\cases`. Open
   `whole-sheet-formula.dgd` in `docugrid.exe`: it should be refused with
   the "needs more memory" message after a few seconds, and the app keeps
   running. (The protected ones use the passphrase
   `red team passphrase 4417`.)
3. **Run one group:** `hostilecheck.exe --only sql` runs only the files
   whose name contains "sql".
4. The earlier gates still pass: `rendercheck.exe` and `datacheck.exe`.
