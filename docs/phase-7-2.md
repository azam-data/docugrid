# Phase 7 part 2: caret and selection on the pages

The second part of Phase 7, typing straight onto the laid-out pages
(WYSIWYG). Part 1 showed that the PDF's own page layout keeps up with
typing. This part joins that layout back to the document, so a click on a
page says which block, which piece of text and which letter it landed on,
and a selection can run from one page to another.

Nothing changes in the app yet: the page editor that uses this arrives in
the next parts (see the plan below).

## What was built

- **The text map** (`TextMap`, `textmap.rs`): the live compile records,
  for every piece of the document's own text, where its string literal
  sits in the markup and where it came from: the block, which of the
  block's texts (a paragraph's or heading's text, a list item by its path,
  or a caption), and the inline (with the footnote's index first for text
  inside a footnote). The compile writes a short mark before each literal
  and takes the marks out again before the markup is used, so the markup
  and the pages are exactly as before (a test checks the markup against
  the page-map compile).
- **Two kinds of place.** `Caret` is a place in terms of the document
  (block, text, inline and byte offset) and survives edits elsewhere.
  `TextPos` is a place in one layout (the run, in reading order, and the
  offset); two of them compare in reading order, which makes a selection
  any span between two places, whatever the pages.
- **Click to caret** (`LiveLayout::caret_at`): the nearest letter of the
  document's own text, so clicks on page numbers, running headers, list
  bullets or table figures go to the nearest real text instead. A
  heading's entry in the contents list is a copy, not its text: only the
  copy on the heading's own pages (from the page-map marks) counts. The far
  half of a letter puts the caret after it, and for Arabic the far half is
  the left one.
- **Where to draw the caret** (`LiveLayout::caret_box`): the page and the
  line for a place, at the letter's leading edge (its right edge in
  Arabic), or after the last letter at the end of a line or text. Joined
  letters (Bangla conjuncts) count as one letter.
- **Selection across pages** (`LiveLayout::selection`): the boxes to shade
  for the text between two places, in page and line order, with the boxes
  of one line joined, from the first page of the selection to the last.
- **The speed test** (`typingcheck.exe`) now places the caret and draws it
  for every click, and times selections from the start of the report to
  20 places spread over it (target 50 ms).

## Results on the build machine (Linux, 4 cores)

| Report | Click: caret placed and drawn, 95 in 100 | Selection from the start, 95 in 100 | Clicks that placed the caret |
|---|---|---|---|
| 33 pages | 0.4 ms (target 10) | 1.7 ms (target 50) | 928 of 1,056 |
| 108 pages | 1.3 ms | 7.5 ms | 3,104 of 3,456 |

The first try took 13 ms a click on 33 pages and 108 ms on 108 pages,
because each glyph's place in the markup was looked up by searching the
markup. The layout now finds every text literal's span once, on the first
click or selection after a key, by opening only the parts of the markup
that hold one, and then looks glyphs up by span. Clicks that place no
caret are on pages with none of the document's own text (the contents
and list pages, blank or picture-only pages). Typing speed is as in part 1.

## What changed

| Path | Purpose |
|---|---|
| `crates/docugrid-typeset/src/textmap.rs` | `TextMap`, `Caret`, `TextPos`, `TextPlace`, `Slot`; the run marks and their removal |
| `crates/docugrid-typeset/src/compile.rs` | the live compile records each text's run (block, slot, inline path) |
| `crates/docugrid-typeset/src/live.rs` | `caret_at`, `caret_box`, `selection`; `update` takes the text map; one glyph walk shared by all |
| `crates/docugrid-typeset/src/lib.rs` | `prepare_live` returns `LivePrepared` (markup, text map, warnings) |
| `crates/docugrid-renderworker/examples/typingcheck.rs` | times caret placing and selections |
| tests | `tests/caret.rs`: every text becomes a run (lists, footnotes); clicks land on the right block and letter; clicks on page furniture land on text; the contents page's copy of a heading places no caret; Bangla carets fall between letters and Arabic runs from the right; a selection runs over every page in order, starts and ends at the carets, and is the same either way round. `textmap.rs` unit tests: marks removed, runs in markup order, offsets moved. |

## Limits in this part

- A running header that repeats a heading on the heading's own page
  counts as the heading's text there. Copies on other pages (the contents
  list, the list of figures, running headers further on) are left out:
  clicks on them place no caret and selections don't shade them.
- Only the document's own text gets a caret: data pills, numbers in
  tables, cross-reference labels and equations are skipped (part of Phase
  10, editing tables and figures in place).
- A caret inside one piece of text more than 64 KB long can't be found
  past that point (Typst counts offsets to 65,535).
- Rotated text is still measured as if it were straight.

## The rest of Phase 7

- **7-3:** the laid-out pages become the default editor in the app: the
  pages drawn from the live layout, the caret blinking where you click,
  and mouse selection shaded across pages; the old editor stays under the
  View menu.
- **7-4:** moving the caret with the keyboard (arrows, Home and End, up
  and down a line and across pages, Shift to select) and copying a
  selection.
- **7-5:** the phase's loose ends, then the full check (all CI and the
  Windows list in [phase-7-manual-checks.md](phase-7-manual-checks.md)).

## Windows check

See [phase-7-manual-checks.md](phase-7-manual-checks.md), items 7-2.
