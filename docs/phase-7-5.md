# Phase 7 part 5: loose ends, and the phase's full check

The last part of Phase 7, typing straight onto the laid-out pages
(WYSIWYG). It closes three keyboard gaps left by part 4, then runs the
phase's full check (every CI check on `main`, and the Windows list in
[phase-7-manual-checks.md](phase-7-manual-checks.md)).

## What was built

All in `docugrid-typeset/src/live/keys.rs` (`LiveLayout::move_caret`) and
the page editor's keys (`frontend/src/pagemath.js`, `pageedit.js`).

- **Word steps:** `Ctrl+Right` goes to the start of the next word, and
  also stops at the end of a paragraph's text; `Ctrl+Left` goes to the
  start of the word (or the one before). A word starts at a letter after a
  space, or at the first letter of a paragraph, heading, list item or
  caption. A bold word in a sentence is a word of its own; a footnote's
  text is passed over. In right-to-left text (Arabic) the keys move the
  way the arrow points on the screen. New steps: `CaretMove::WordLeft`,
  `CaretMove::WordRight` (`word_left`, `word_right` in the app calls).
- **Page Up and Page Down** now move the caret instead of only scrolling:
  to the line nearest the same height on the page before or after, near
  the same distance across, in the body's text (pages with no text are
  passed over). On the first page `Page Up` goes to the report's start, on
  the last `Page Down` to its end. The window scrolls by as much as the
  caret moved, so the caret stays at the same height on screen. New steps:
  `CaretMove::PageUp`, `CaretMove::PageDown` (`page_up`, `page_down`).
- **Columns:** at the bottom of a column the down arrow now goes to the
  top of the next column (the start of its first line), where the text
  runs on, instead of to the next page; the up arrow at a column's top
  goes back to the end of the last line of the column before. After the
  last column, the down arrow goes on below (a heading across the columns)
  or to the next page as before.

Agent policy for `live_move`: read, as before (the new steps are values of
the same call).

## Tests

| Where | What |
|---|---|
| `docugrid-typeset/tests/caret.rs` | word steps through plain and bold text past a footnote, to a paragraph's end and into the list; back by word; Bangla stops at each word's start; Arabic `Ctrl+Left` goes on in the text. Page Down and Up a page at the same height and across, to the report's ends on the first and last pages. Down from the left column's bottom to the right column's top, Up back, and down from the right column's bottom to the heading across both |
| `frontend/tests/unit/pagemath.test.mjs` | Ctrl+arrows and Page Up / Page Down are caret keys (Shift selects); Ctrl+Up is not; which steps keep the distance across |

## Left for later phases

- Remembering the editor (pages or classic) between runs needs a place
  for app settings; the app keeps none yet (no browser storage is
  allowed). Added to Phase 13c in the roadmap.
- After the right arrow reaches a line that breaks inside a word (no
  space), the caret shows at the next line's start.
- The place between a footnote's mark and the text after it is skipped.
- Down into the next column lands at its first line's start, not at the
  same distance across. A bold word that starts a column's first line
  can make the jump fall back to the old way (next page).
- `Ctrl+Up` and `Ctrl+Down` (paragraph steps) are not on the pages.
- Typing is still in the classic editor until Phase 9.

## Next

**Phase 8:** fast re-layout of only the changed page after each key, with
the PDF engine's layout as the truth (5 sessions). It uses the speed test
numbers from manual items 1 to 5.

## Windows check

See [phase-7-manual-checks.md](phase-7-manual-checks.md), items 17 to 19,
then the whole list.
