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
3. **By hand, and the hard cases (done):** when a page can't be lined up by itself, the user (or
   a command) gives 3 or 4 matching spots, and the same checks decide whether to accept them;
   speed on long PDFs; guide page; phase end. No real paper scans were given.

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

## What session 3 built

- **By hand:** `LineUp::Hand(Vec<Spot>)` (`Spot`: `page_x_mm`, `page_y_mm` from the page's top-left
  as shown, `scan_x`, `scan_y` in pixels of the picture as shown upright, before it is made smaller;
  `scan::load_sized` gives that size). `content::place_by_hand`: 3 or 4 spots, on the page and the
  scan, at least 15 mm apart and off the line through two others; a map from them (affine for 3,
  perspective for 4) that `turn_of` must accept; then `tighten` as for content, with a wider first
  search (16 px at 100 dpi, 4 mm), so its refusals (tiles, match, bent map) still decide; last, each
  spot must be within 5 mm of where the tightened map puts it. Refusals are `SignbackError::Spots`,
  each says what to do. The page is needed when the PDF has more than one.
- `Check::spots_by_hand` and the record's `spots_by_hand` (left out when 0, so older builds read the
  record; `lined_up_by` stays `content`). Notes: the content note, then "lined up from the N spots".
- Commands: `signback_add_scan` takes `spots` (not with `line_up`; with `page` and `again`).
  Refusals that may be lined up by hand carry `by_hand: true` in `ScanHint` (marks not found, no
  match, spots refused; not pages alike), and the scan stays for `again`. New read command
  `signback_refused_scan {page}`: the refused scan (1000 px wide) and the page, with their sizes.
  Example, test case (`refused_first` in `commands.jsonl` sets up a refusal), released list,
  reference, MCP text.
- The window: **Line it up by hand** under a refusal opens a picker in the canvas
  (`signback.js` `startHand`/`renderHand`; the rules in `signbackmodel.js` `clickSpot`, `readySpots`,
  `spotStep`, unit tested). The list says "lined up by N spots and its print".
- `signback check|merge --spots "x,y=sx,sy ..."`; verify says "lined up by hand and content".
- **Speed:** pages are looked at side by side (`content::on_cores`, up to 8 threads, plain `std`),
  and so are the scan's six sizes; the closest look-alike search stops as soon as a point is further
  than the best so far. The answers are the same. On the cloud machine (4 cores, test build),
  `signback check` with the page to find: 1 page 3.0 → 2.4 s, 20 pages 7.1 → 3.2 s, 100 pages
  23.5 → 6.8 s; with `--page`, about 2.4 s whatever the length. Merging 1 page of 100 with its page
  given: 2.6 s. About 1.4 s of every check is the comparison at 200 dpi, shared with the corner marks
  (straighten, light, ink, tamper): left as it is.
- Tests: `signback-core/tests/by_hand.rs`, one more in `docugrid-core/tests/signback_studio.rs`,
  `signbackmodel.test.mjs`. The e2e test of the window is not written (no browser here); the picker
  was tried in jsdom (`.task-notes` of this session's thread).

## For the checks-and-merge session

- One pull request from `phase-16` to `main`, full CI, the 7 checks. Nothing was run in CI this phase.
- First CI runs: the e2e test in `signback.spec.mjs` from session 2; the Windows sample folder has two
  more files (`other-program*`).
- PC checks for the owner: `phase-16-manual-checks.md`, 1 to 27.
- First full run: 6 of 7 passed. The Linux render job was cut off at its 45 minutes, with every test
  it had reached passing: it had no saved cache, because the run on `main` after gaps 4 to 9 was cut
  off the same way. Its limit is now 90 minutes, as for Windows; nothing else changed.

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
- By hand: the person picks the page, so of two pages that look alike the wrong one can be taken.
  A page of nothing but a regular grid could be lined up a cell off if every spot is a cell off; the
  weaker-check tick asks the person to compare. Pages with too little print are refused by hand too.
- Synthetic scans that the automatic check refused were not found (grain, dim light, small photos
  all lined up by themselves), so the by-hand tests use scans that also line up by themselves.
