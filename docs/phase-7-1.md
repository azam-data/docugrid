# Phase 7 part 1: speed test for typing on the pages

This is the first part of Phase 7, typing straight onto the laid-out pages
(WYSIWYG). Before building the page editor, this part answers one
question: can the PDF's own page layout keep up with typing?

It can, for a report of about 30 pages: about **34 ms a key** on the
build machine (95 keys in 100), against a target of 100 ms, once the
charts and pictures are no longer made again for every key. Reports of
about 100 pages take about **117 ms a key**, which is why Phase 8 lays out
only the page that changed. The real numbers for the owner's PC come from
the Windows check below.

## What was built

- **A live layout** (`LiveLayout`): one document kept laid out between
  keys. Each new version of the markup replaces the old one; only the part
  that changed is read again, and Typst's cache reuses the layout of
  everything the key did not touch. Each update says which pages came out
  different, so only those are drawn again. It uses the same sandbox as the
  PDF export, so it can see nothing the PDF can't.
- **Click to text** (`LiveLayout::hit`): a point on a page gives the piece
  of text under it and the place in that text where the caret goes (before
  the letter, or after it on its far half). Phase 7 part 2 joins this to
  the document's blocks.
- **Charts and pictures kept between keys** (`FigureCache`): turning the
  document into markup used to draw every chart and shrink every picture
  each time, about 440 of the 480 ms a key took in the first run. A cache
  keyed by what each chart or picture is made from now reuses them, and
  drops the ones the document no longer uses.
- **The speed test** (`typingcheck.exe`): types 60 keys (English, then
  Bangla) into the middle of a sample report of about 30 and about 100
  pages, and times each step, clicks on every page, and one layout from
  nothing.

## Results on the build machine (Linux, 4 cores)

| Report | Key, 95 in 100 | Layout | Markup | Draw changed pages | Click | Peak memory |
|---|---|---|---|---|---|---|
| 33 pages | 34 ms | 26 ms | 2 ms | 6 ms | under 0.1 ms | 163 MB |
| 108 pages | 117 ms | 103 ms | 8 ms | 7 ms | under 0.1 ms | 458 MB |

What this shows for the next parts:

- The layout time grows with the length of the report (about 0.9 ms a
  page), even when one letter changes. Phase 8 lays out only the page that
  changed, with the whole-report layout as the check.
- Turning the document into markup is cheap once charts and pictures are
  kept; finding the letter under a click is far below any limit.
- A key changes about two pages on average in the sample, so drawing
  stays small.
- Memory grows with the report while typing, because the layout cache
  keeps each page's work; Phase 8 sets a limit for it.

## What changed

| Path | Purpose |
|---|---|
| `crates/docugrid-typeset/src/live.rs` | `LiveLayout`: kept layout, changed pages, page SVG, click to text |
| `crates/docugrid-typeset/src/figcache.rs` | `FigureCache`: charts and pictures kept between compiles |
| `crates/docugrid-typeset/src/compile.rs` | `compile_live`: the marked compile with the cache |
| `crates/docugrid-typeset/src/lib.rs` | `prepare_live`; `prepare` split so both share one finishing step |
| `crates/docugrid-typeset/src/world.rs` | `edit_main`: replace the markup and parse only what changed |
| `crates/docugrid-renderworker/examples/typingcheck.rs` | the speed test |
| `.github/workflows/ci.yml` | builds `typingcheck.exe` into the Windows test build |
| tests | `tests/live.rs`: an edit changes only its page and matches a fresh layout; clicks find the text and the caret place; Bangla offsets fall between letters; bad markup keeps the last layout; cached charts and pictures compile the same and unused ones go |

## Limits in this part

- Nothing changes in the app yet. The page editor is still the one from
  page view part 3; the WYSIWYG editor arrives over Phases 7 to 10.
- The test runs the layout in its own process, not in the sandboxed render
  worker, so the trip to the worker and back is not counted. Phase 8 moves
  the live layout into the worker and times it again.
- A click finds the text under it, not yet the block or the document
  position. Rotated text is measured as if it were straight.

## Windows check

See [phase-7-manual-checks.md](phase-7-manual-checks.md), items 7-1.
