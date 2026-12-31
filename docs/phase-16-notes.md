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
2. **The Review Studio, and other people's PDFs:** the window says how a scan was lined up,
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

- The last build was 84.0 of 85 MB (201.4 MB unzipped): `docugrid.exe` 62.1,
  `docugrid-renderworker.exe` 44.0, `dgd.exe` 35.4, `duckdb.dll` 35.0, dictionaries 10.7,
  `signback.exe` 5.6, `docugrid-dataworker.exe` 4.5, guide 2.2, notices 1.5. Since PR #74,
  `dgd.exe` grew by 1.3 and `docugrid.exe` by 0.8 (the new commands), 1 MB in the zip.
- **Done:** `package-portable.ps1` packs with 7-Zip (still a plain Deflate zip): 4 % smaller,
  measured on the real `duckdb.dll` and Linux builds of three programs, so about 3.3 MB.
  With the fonts above, the estimate for the phase's end is **81 to 82 MB**. The real figure
  is in the Windows release log.
- **For the owner to choose, not done:** take the spare layout engine out of `docugrid.exe`
  (it is there for when `docugrid-renderworker.exe` is missing or blocked). Estimate 6 to 8 MB
  in the zip. Without it, the app could show no pages then, and would say why.
- Left for when room runs short again, with nothing lost: the editor window's fonts are in
  `docugrid.exe` twice (about 1 MB).

## For session 2

- **Window:** `signback.js` line 119 says "0 of 4 marks" for a content check; say "lined up by
  its print, a weaker check" from `lined_up_by`. The texts in `index.html` (`sb-pdf`) and
  `docs/guide/sign-back.md` still say that only DocuGrid's PDFs work. When the answer lists
  pages that look alike, offer them. Offer `line_up: content` when marks are not found.
- **Merging into other programs' PDFs**, not safe yet:
  - rotated pages (`/Rotate`) are refused at opening; many scanned and landscape PDFs have them;
  - a page whose content leaves a `q` open could move the ink (`merge.rs` wraps the content in
    one `q`/`Q`): count them, and after merging, draw the page and check that the ink is where
    it was put;
  - a PDF that carries a digital signature: adding ink makes readers say it was changed; warn
    before saving;
  - `UserUnit`; encrypted PDFs with an empty password (refused now, at saving: say so at opening).
- Decide whether saving a content check needs the tick that warnings need.

## Known limits

- Fonts that a PDF leaves out are stood in for, so a page printed with other shapes can give a
  small false warning (one of 1.1 mm² on the test form). The note says so.
- Asian text whose font uses a built-in character map (`embed-cmaps`, off) may be drawn without it.
- Very thin lines on a coarse photo are reported as missing print.
- Not tried on real paper: all scans in the tests are made by the tests.
