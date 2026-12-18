# Phase 6, part 2c: long reports laid out in pieces

Part 2b measured a 1,000-page report at about 2.3 GB, far over the
blueprint's 520 MB target (§8) and over the render worker's 1.5 GB cap.
Part 2c lays long reports out in pieces and joins the pieces into one PDF,
so memory no longer grows with the length of the report.

## What's new

- **Pieces** (`crates/docugrid-typeset/src/chunks.rs`). A report whose
  markup is over about 400 KB (roughly 100 pages) is split into pieces of
  about 320 KB. A piece ends at the start of a section or at a page break
  where it can; otherwise just before a level 1 (or level 2) heading. The
  title page and contents get a piece of their own, because the contents
  cost the most to lay out.
- **Each piece is laid out alone**, then Typst's cache is emptied before
  the next one. What one piece needs from the others is carried across:
  page, heading, table, figure, equation and footnote numbers; the page
  numbers in the contents and the lists of tables and figures;
  cross-references and links to other pieces; and "page X of Y" totals.
  Pieces are laid out again (at most four rounds) until these settle,
  usually in two.
- **Pieces joined into one PDF** (`src/merge.rs`): pages, bookmarks,
  page labels, named destinations, links between pieces, and the tagged
  structure (PDF/UA) are joined, then the PDF layers and the compact save
  run once on the whole file, as before. The preview, the page map and the
  font list use the same pieces.
- **Typst's cache gives memory back** (`vendor/comemo`, a small patch to
  Typst's cache crate, explained in its `DOCUGRID-PATCH.md`). Emptying the
  cache used to keep its largest size allocated (about 130 MB held to the
  end of a 1,000-page run).
- **Typst's PDF writer** (`vendor/typst-pdf`, explained in its
  `DOCUGRID-PATCH.md`): a piece may start below a level 1 heading, which
  PDF/UA's heading-order check now allows by carrying the last heading
  level over from the piece before.
- **The Windows check is now a gate**: `benchcheck.exe` fails if the
  1,000-page report's peak memory (app side plus render worker) is over
  520 MB.
- **Test**: `tests/chunks.rs` lays out the same 3-chapter report whole and
  in at least three pieces, and checks they match: the same text, the same
  bookmarks, no broken links between pieces, the same tagged structure
  and the same layer contents.

## Results (Linux, 1,000 pages, 13 pieces)

| Step | Before (2b) | Now |
|---|---|---|
| Peak data in the render worker | about 2.6 GB | 376 MB |
| Whole process (one heap) | over 2.6 GB | about 450 MB |
| PDF size | | 15.6 MB |
| Time (PDF export) | | about 15 s |

Windows figures: see the "Phase 6 part 2c check" in the Windows CI log.
The highest point is now joining the pieces into one PDF.

## Limits, written down honestly

- **A piece that starts at a heading starts a new page.** When a report
  has no section start or page break near the cut, the cut falls before a
  heading, and that heading then begins a new page. A 1,000-page report
  may come out a few pages longer than laid out whole.
- **One very long section with no page breaks and no headings** is not
  split, so it can still use a lot of memory.
- **Contents entries are plain text**: bold, italics or inline maths in a
  heading show as plain text in the contents of a long report.
- **Fonts are embedded once per piece**, so a long report's PDF is a little
  larger than one laid out whole.
- **The preview and page map lay out the whole report** (usually two
  rounds) even when only the first pages are shown.
- Reports under about 100 pages are laid out whole, as before.

## Windows test steps (on your PC)

Download **`docugrid-phase6-2c-windows-unsigned`** (the test tools) and
**`docugrid-phase6-2c-portable-unsigned`** (the zip) from the pull
request's checks.

1. **Long reports:** in the test tools folder run
   `target\release\examples\benchcheck.exe`. It takes a few minutes and
   prints the time and peak memory for about 200 and about 1,000 pages.
   It ends with "PASS: long reports laid out, the 1,000-page one within
   520 MB".
2. **Look at a long PDF:** open the portable app, open or build a long
   report (or open `docugrid-phase3-report.pdf` from the test tools, which
   is now laid out in pieces) and check the contents page numbers,
   bookmarks, and that clicking a cross-reference jumps to the right page.
3. The earlier gates still pass: `hostilecheck.exe`, `rendercheck.exe`,
   `datacheck.exe`.
