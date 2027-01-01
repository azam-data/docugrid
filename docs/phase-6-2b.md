# Phase 6, part 2b: speed, memory and the portable zip

Part 2b measures DocuGrid on Windows against the blueprint's speed and
memory targets (§8), runs the app as a standard user with no admin
rights, and builds the portable release package: one zip that runs
without installing anything, with every licence notice and the
spellcheck dictionaries.

## What's new

- **Idle memory, as a standard user** (`scripts/measure-idle.ps1`). CI
  makes a temporary standard Windows user (not an administrator), copies
  the unzipped portable folder where that user can read it, starts
  `docugrid.exe` as that user and waits 25 seconds. It then adds up the
  private memory of the app and every process it started (WebView2
  included). It fails when the app stops, runs as anyone else, opens no
  WebView2 window, or uses more than **240 MB** (blueprint: 160–240 MB).
- **500,000-row Data Panel:** the Phase 2 gate (`datacheck.exe`) now also
  checks the data worker's peak against the blueprint's **150 MB**
  target, besides its 512 MB hard cap.
- **Long reports** (`benchcheck.exe`): the Phase 3 sample report (English,
  Bangla and Arabic text, tables, charts, pictures, equations, footnotes)
  at about 200 and about 1,000 pages, each laid out in a fresh sandboxed
  render worker as the app does it: a first preview, then a PDF export
  (PDF/A-2a + PDF/UA-1). It prints the time of each step and the peak
  memory of the app side and the render worker, against the blueprint's
  1,000-page target (300–520 MB). See the limits below: this target is
  not met yet, so the check reports it rather than failing on it.
- **Exports use less memory:** the render worker now drops the layouts it
  kept from earlier previews before and after a PDF export. For a
  200-page report this cut the worker's peak from about 790 MB to about
  500 MB. Previews still keep their cache between edits; only the first
  preview after an export is slower, once.
- **The portable zip** (`scripts/package-portable.ps1`):
  `DocuGrid-0.0.1-portable-win64.zip` with `docugrid.exe`, the two helper
  programs, `duckdb.dll`, `signback.exe`, the dictionaries, `LICENSE.txt`,
  `THIRD-PARTY-NOTICES.txt` and a short `README.txt` (no install needed,
  unsigned, the SmartScreen "More info > Run anyway" step, how to check
  the SHA-256). A `.sha256` file is written next to the zip. CI fails if
  the zip is over **150 MB** (raised by the owner on 2026-12-31; blueprint: 50–85 MB).
- **Licence notices** (`scripts/third-party-notices.mjs`): every Rust
  crate built into the four shipped programs for Windows (about 560),
  with its licence and the licence files it ships, the editor's
  JavaScript libraries, DuckDB (its MIT licence is now kept in
  `packaging/licences`), the patched Typst parts, MiTeX and the fonts.
  It fails if any crate has no licence at all.
- **Dictionaries with their licences:** English (SCOWL, permissive),
  Bangla (**GPL-2.0**, full text in `COPYING_bn_BD.txt`, as you chose)
  and Arabic (GPL/LGPL/MPL, your choice of the three), explained in
  `dictionaries\LICENSES.txt` with the pinned source link.
- **Roadmap:** two v2 file-size items noted (fonts stored as WOFF2 inside
  .dgd, large photos shrunk when added). The .dgd format stays ZIP with
  Deflate for v1.0.

## Results

| Check | Blueprint target | Measured (Windows CI) |
|---|---|---|
| Idle app, blank document | 160–240 MB | see the CI log |
| 500,000-row Data Panel | 40–150 MB | see the CI log |
| 1,000-page report | 300–520 MB | see the CI log |
| Portable zip | at most 150 MB (was 50–85) | see the CI log |

On Linux, a 215-page report peaks at about 560 MB (app side 67 MB, render
worker 495 MB) and a 529-page one at about 1,240 MB: about 2.2 MB a page,
mostly Typst's layout of tables (about 20 KB a table cell). First preview
takes about 5 s for 215 pages and 15 s for 529; the PDF export 6 s and
19 s.

## Limits, written down honestly

- **Long reports use too much memory.** At about 2.2 MB a page, a
  1,000-page report with tables needs about 2.3 GB, more than the 520 MB
  target and more than the render worker's 1.5 GB cap, so the app
  refuses it with "the document needs more memory than the render worker
  may use". Reports up to roughly 600 pages of this kind fit. Plain text
  costs less (about 1.2 MB a page). Fixing this is a choice for you (see
  the pull request).
- **The bundled dictionaries are shipped, not used yet.** The editor's
  red underlines still come from WebView2's own spellchecker (as in
  Phase 4). DocuGrid's Hunspell check with these dictionaries is not
  wired into the editor yet.
- The zip is **not code-signed**, so SmartScreen warns on first run.
- The idle check measures 25 seconds after start with a blank document;
  memory grows with what you open.
- `benchcheck` lets its workers use up to 4 GB so the real peak shows; the
  app itself keeps the 1.5 GB cap.

## Windows test steps (on your PC)

Download two artifacts from the pull request's checks:
**`docugrid-phase6-2b-portable-unsigned`** (the zip) and
**`docugrid-phase6-2b-windows-unsigned`** (the test tools).

1. **Portable zip:** unzip `DocuGrid-0.0.1-portable-win64.zip` to your
   Desktop and double-click `docugrid.exe` inside. If SmartScreen warns,
   click "More info", then "Run anyway". The app should open with a blank
   document. Open `README.txt`, `THIRD-PARTY-NOTICES.txt` and
   `dictionaries\LICENSES.txt` and check they read sensibly.
2. **Idle memory:** with the app open and a blank document, open Task
   Manager > Details, add the "Memory (private working set)" column and
   add up `docugrid.exe`, its `msedgewebview2.exe` processes and any
   `docugrid-*worker.exe`. The target is 160–240 MB. (Or, in an
   administrator PowerShell in the repo folder:
   `./scripts/measure-idle.ps1 -AppDir <unzipped folder>`; it makes and
   removes a temporary standard user.)
3. **Long reports:** in the test tools folder run
   `target\release\examples\benchcheck.exe`. It takes a few minutes and
   prints the time and peak memory for about 200 and about 1,000 pages.
4. **Data panel:** `target\release\examples\datacheck.exe` now also
   prints "within the blueprint target for a 500,000-row Data Panel".
5. The earlier gates still pass: `hostilecheck.exe`, `rendercheck.exe`.
