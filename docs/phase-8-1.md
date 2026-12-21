# Phase 8 part 1: one layout pass a key

The first part of Phase 8, fast re-layout while typing on the pages. The
Phase 7 speed test measured about 117 ms a key on a 108-page report. A
trace of one key showed where the time went:

| Step | Time a key (108 pages) |
|---|---|
| Layout, three passes of about 20 ms each | about 60 ms |
| Reading the markup again (all of it) | about 14 ms |
| The rest (contents and counters, checks) | about 10 ms |

Typst lays a document out in passes. The first pass knows nothing about
the finished document (page numbers, counters, where each heading lands);
each later pass reads what the pass before found, until nothing it read
has changed. From nothing, a report with a contents list and page numbers
takes three passes, so every key cost three whole layouts.

## What was built

- **A layout that starts from the one before**
  (`docugrid-typeset/src/live/warm.rs`): the same steps as Typst's own
  `compile`, except that the first pass reads what the last key's layout
  found. A key seldom moves a heading or a page number, so that first
  pass is already the last. Typst's own test decides when to stop: every
  fact a pass read must hold in the pages it made. When a key does move
  something (a long paste pushes a heading onto the next page), the next
  pass reads the new facts, as Typst's second pass would. If three passes
  do not settle, the report is laid out from nothing with Typst's own
  `compile`, so the pages are never ones Typst would not give.
- `LiveLayout::update` uses it, and its `Update` now says how many passes
  a key took (`passes`, 0 for a layout from nothing).
- **The speed test** (`typingcheck.exe`) prints a new line: layout passes
  a key on average.

## Results on the build machine (Linux, 4 cores, 60 keys)

| Report | Key, 95 in 100 (before) | Key, 95 in 100 (now) | Layout middle (now) | Passes a key |
|---|---|---|---|---|
| 33 pages | 35 ms | 23 ms | 12 ms | 1.0 |
| 108 pages | 121 ms | 83 ms | 52 ms | 1.0 |

Peak memory fell too (33 pages 162 to 138 MB, 108 pages 458 to 439 MB),
since fewer passes are kept in the layout cache. The 108-page report is
now under the 100 ms target on this machine, but its layout still grows
with the report's length; parts 2 and 3 take that on.

## Tests

| Where | What |
|---|---|
| `docugrid-typeset/tests/live.rs` | a key on a report with a contents list and page numbers takes one pass and gives the same pages as a layout from nothing; a long paste that pushes headings onto new pages (so the contents' page numbers change) takes more passes and still matches; and back again. Keys typed into the sample report (charts, tables, footnotes, Bangla and Arabic) take one pass each and match a layout from nothing |

## Left for later parts

- The whole report's markup is still read again for every key (about
  6 to 14 ms on 108 pages): part 2.
- Every page is still laid out again (one pass now, but over the whole
  report): part 3.
- A layout that settles from the last key's facts could in theory settle
  differently from one made from nothing (a document whose contents list
  changes length with its own page numbers). The tests show none in
  DocuGrid's reports; part 4 adds the background check that catches it.

## Windows check

See [phase-8-manual-checks.md](phase-8-manual-checks.md), items 1 and 2.
