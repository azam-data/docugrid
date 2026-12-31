# Phase 16 notes: sign-back on any PDF

Read this first instead of exploring the code. Keep it short; update it at the end of
each session. How to run the tests: `phase-13-notes.md`. The 10 rules: `CLAUDE.md`.

## How this phase is built

- One branch, `phase-16`, made from `main` on 2026-12-31 (bcca2a9). Each session is a new
  thread: start from the newest commit, read this file, do your part, run quick local tests
  for what you touched, commit, push, add to this file and `phase-16-manual-checks.md`.
- One pull request after session 3, by a small session of its own (full checks, fixes, merge).

## The three sessions

1. **Lining up by content (done):** the engine, the commands, the record; and room in the
   download.
2. **The Review Studio, and other people's PDFs (done):** the window says how a scan was lined up,
   shows the weaker check clearly, and asks for the page when pages look alike; merging into
   files of other programs made safe (list below). Help text.
3. **By hand, and the hard cases:** when a page can't be lined up by itself, the user (or a
   command) gives 3 or 4 matching spots, and the same checks decide whether to accept them;
   real paper scans if the owner has some; speed on long PDFs; guide pages; phase end.

## What session 1 built

- `signback-core/src/content.rs`: points on the page (75 dpi) and on the scan in six sizes,
  described the ORB way; pairs; the map most pairs agree with; then tightened on 15 mm tiles
  at 100 dpi. All plain Rust, no new package. The rest of the check (`analyse.rs`: straighten,
  even out the light, ink, tamper) is shared with the corner marks (`compare`).
- **What it refuses:** too little print; print not found; under 5 tiles or 60 % of the printed
  tiles found; match under 55 %; a map that is mirrored, bent or stretched; pages that can't be
  told apart. Pages that fit about as well are compared only where they differ (`Fit::beats`),
  so one form filled in twice is told apart and two empty ones are asked about.
- `LineUp` (asked for) and `LinedUpBy` (what was done). `signback_add_scan` has an optional
  `line_up` (`marks` or `content`); without it, marks when the PDF has them, else content.
  Answers have `lined_up_by`; `marks_found` is 0 for content. `signback --line-up` is the same.
- The record in the signed PDF has `"lined_up_by":"content"` for such a page, and nothing for
  marks, as before.
- **Notes with every content check:** the check is weaker; ink far (45 mm) from any print; a
  coarse picture (under 130 dpi); fonts left out of the PDF.
- Fixed on the way, also for DocuGrid's own exports: a photo with a page corner outside the
  picture had grey smudges taken for ink; the desk showing along the page's edge was taken for
  ink. Ink on a page with a crop box now lands in the right place.
- hayro's `embed-fonts` is on: PDFs of other programs often leave out the standard fonts, and
  were drawn without that text. About 0.3 MB in each of three programs.
- Tests: `signback-core/tests/content.rs`; samples from LibreOffice and ReportLab in
  `tests/samples` (`make.py` writes them), one page drawn by Poppler;
  `docugrid-cli/tests/signback_any.rs` for the commands.

## Room in the download

- **The limit is 150 MB** (the owner, 2026-12-31: "dont trim anything just to be within 85 mb.
  raise the bar to 150mb"). It was 85. Leave nothing out to save room; the spare layout engine in
  `docugrid.exe` stays.
- The last build was 84.0 MB (201.4 MB unzipped): `docugrid.exe` 62.1,
  `docugrid-renderworker.exe` 44.0, `dgd.exe` 35.4, `duckdb.dll` 35.0, dictionaries 10.7,
  `signback.exe` 5.6, `docugrid-dataworker.exe` 4.5, guide 2.2, notices 1.5.
- `package-portable.ps1` packs with 7-Zip (still a plain Deflate zip): about 4 % smaller with
  everything in it. The real figure is in the Windows release log.

## What session 2 built

- **`signback-core/src/landing.rs`:** `wrap` reads the page's content (`Exported::leftover`), closes
  what it leaves open (`q`, text, layers) and places the ink by the page's rotation, crop box and
  `UserUnit` (`UserSpace::at`). `landed` draws each signed page before and after merging (100 dpi):
  ink that is off by more than 0.5 mm, or any other change, is an error. `merge` always does both, so
  the app, `dgd` and `signback` can't save such a file.
- **`merge::ready`** looks a PDF over when it is opened: refuses encrypted ones (with or without a
  password to open) and ones with something in front of `%PDF-`; counts digital signatures and has the
  warning. At saving: a page shown twice in the page tree, content whose look depends on a lone `Q`
  (`Leftover::tangled`), and pages whose size readers don't agree on are refused.
- `PageBox` is the page as shown and printed, so everything before merging works on turned pages as
  it did. Pages over about A0 are refused (memory).
- **Saving needs a yes for each thing to look at:** `accept_findings` as before, `accept_weaker_check`
  for scans lined up by content, `accept_signature_break` for a PDF with a digital signature.
  Without one, the answer names it. The content tick was the open question: the safer way was taken,
  since only a person can see that the ink sits where it is on the paper. `signback merge` has
  `--allow-weaker-check` and `--allow-signature-break`.
- **A refused scan can be tried again without picking it:** the error has `alike_pages` or `line_up`
  (`ScanHint`), and `signback_add_scan` takes `again`. The window shows them as buttons
  (`signbackmodel.js`). Corner marks that were found but fit no page also offer content: with corners
  cut off, dots in the text were taken for marks, and the scan was only called a wrong page.
- Ticks are taken off when a scan is added.
- The sample PDFs of session 1 were not in the repository (`.gitignore` has `*.pdf`); they were made
  again with `make.py` and `samples/*.pdf` is let through.
- Tests: `signback-core/tests/landing.rs` (odd PDFs; `LANDING_DIR` keeps the files, which pdfium and
  Poppler drew the same way), `signback_any.rs`, `signback_studio.rs`, `signbackmodel.test.mjs`, one
  more e2e test in `signback.spec.mjs` (first runs in CI).

## For session 3

- **By hand:** 3 or 4 matching spots for a page that can't be lined up by itself, as a field of
  `signback_add_scan` (flat, with `again` for the scan that was refused), and picked in the window.
  The checks of `content.rs` decide whether to take them. The answer can offer it through `ScanHint`.
- Real paper scans, if the owner has some. Speed on long PDFs (every page is drawn and compared for a
  content check; merging draws each signed page twice).
- The guide page has the content check, the ticks and what can't be signed; add lining up by hand. Its
  picture still shows a marks check, which is right.
- Phase end: full checks in the small session after it. The Windows sample folder of CI has two more
  files (`other-program*`).

## Known limits

- Fonts that a PDF leaves out are stood in for, so a page printed with other shapes can give a
  small false warning (one of 1.1 mm² on the test form). The note says so.
- Asian text whose font uses a built-in character map (`embed-cmaps`, off) may be drawn without it.
- Very thin lines on a coarse photo are reported as missing print.
- Not tried on real paper: all scans in the tests are made by the tests.
- The check after merging uses DocuGrid's own drawing of the page. What that can't draw (very rare
  fonts, some CJK) is the same before and after, so it can't be compared there.
- Whether Acrobat calls a digital signature broken after ink is added wasn't tried; the warning says
  that readers will say the file was changed.
