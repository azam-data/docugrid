# Phase 8 part 3: each section laid out as a piece of its own

The third part of Phase 8, fast re-layout while typing on the pages.
After part 2 a key read only its own section's markup again, but the
layout still went over the whole report for every key: Typst sorted out
(realized) the content of every section again (about 12 ms on 108 pages)
before it found that most pages had not changed.

## What was built

- **One piece per section** (`docugrid-typeset/src/live/warm.rs`): each
  section is laid out as a piece of its own, side by side, and the pieces'
  pages are put together into one document. Every section starts a new
  page anyway, so the pages are the same as when the report is laid out as
  one document. Typst keeps each piece's layout and reuses it while the
  piece's markup and every fact it read about the rest of the report (page
  numbers, counters, where headings landed) still hold. A key therefore
  lays out only its own section's pages; a key that moves a later page
  number or counter lays out again only the sections that show it.
- **A root file per section** (`split.rs`): `dg-live-root-N.typ` holds the
  prologue and the one `#include` line of section N, so the report's
  settings apply to each piece as they do to the whole.
- **Every piece sees the whole report**: the pieces are laid out with the
  same facts from the report as last laid out, each with a place of its
  own among the report's elements, so contents lists, references, page
  numbers and footnote numbers work across pieces as in one document.
- **A report laid out from nothing** uses the same pieces, laid out side by
  side, so the first layout also got faster (108 pages: 647 to 497 ms).
- `Update::pieces_laid_out` says how many sections a key laid out again;
  the typing check prints it.

## Results on the build machine (Linux, 4 cores, 60 keys)

Both runs on the same machine, before and after this part.

| Report | Key, 95 in 100 (before) | Key, 95 in 100 (now) | Layout middle (before) | Layout middle (now) | Peak memory (before, now) |
|---|---|---|---|---|---|
| 33 pages | 23.7 ms | 15.5 ms | 10.7 ms | 5.1 ms | 119, 131 MB |
| 108 pages | 58.9 ms | 37.6 ms | 28.5 ms | 15.8 ms | 289, 293 MB |

One section is laid out again a key on average. What is left of the
layout grows slowly with the report's length: the index of the whole
report's pages is built again after every key (about 4.5 ms on 108
pages). Part 4 adds the background check when typing pauses and a memory
limit for the kept layout.

## Known limits

- The page number Typst stores on each page (used only for PDF page
  labels, which the live layout does not make) counts from 1 in each
  piece; the page numbers shown on the pages are right.

## Tests

| Where | What |
|---|---|
| `docugrid-typeset/src/live/split.rs` | each section gets a root file of its own (the prologue and its include line), and the pieces are laid out in page order |
| `docugrid-typeset/tests/live.rs` | a key in the sample report lays out only its own section again; after the keys, every page matches both a fresh live layout and the same markup laid out as one document |

## Windows check

See [phase-8-manual-checks.md](phase-8-manual-checks.md), item 4.
