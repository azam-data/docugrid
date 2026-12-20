# Phase 7 part 4: the keyboard on the pages

The fourth part of Phase 7, typing straight onto the laid-out pages
(WYSIWYG). Part 3 put the pages in the app with a caret where you click
and a selection drawn with the mouse. This part adds the keyboard: the
arrow keys, `Home` and `End` move the caret, `Shift` selects as it moves,
`Ctrl+A` selects the whole report and `Ctrl+C` copies the selection.

## What was built

- **Moving the caret** (`docugrid-typeset/src/live/keys.rs`,
  `LiveLayout::move_caret`). The caret stops only at the edges of the
  letters as laid out, so it never lands inside a letter the font draws as
  one (a Bangla conjunct or vowel sign, joined Arabic letters).
  - Left and right step one letter, on into the next text and the next
    block, across pages. In right-to-left text the right arrow steps back
    in the text, so the caret moves the way the arrow points. Where one
    text ends and the next starts on the same line (a bold word), that
    place counts once.
  - Up and down go to the nearest line below or above in the caret's
    column, at the distance across the app keeps while they are pressed
    in a row; past a page's last line, to the next page's first. On the
    report's first or last line they go to the line's start or end.
  - `Home` and `End` go to the start and end of the line in the caret's
    block; `Ctrl+Home` and `Ctrl+End` to the report's first and last
    letter.
  - The app sends back the box where it drew the caret, so `End` can show
    the caret at a line's end even where the next line starts at the same
    place in the text, and `Home`, `End`, up and down work from that line.
  - Footnotes are kept apart: the keys move through the body's text past
    a footnote's mark, and inside a footnote they stay in that footnote.
- **Copying** (`LiveLayout::text_between`): the text between two places as
  plain text, one line per paragraph, heading, list item or caption,
  straight from the document (so no extra spaces, as a PDF copy of Bangla
  can have). A selection in the body leaves footnotes out.
- **Calls and commands:** `LiveCall::Move` and `LiveCall::Text` in the
  render worker; app commands `live_move` (answers like `live_caret`) and
  `live_text`. Agent policy: read.
- **The page editor** (`frontend/src/pageedit.js`, keys in `pagemath.js`):
  keys wait for the one before them (a held key drops repeats past three
  waiting), `Shift` grows the selection from where it started, a key
  without `Shift` drops it, the window scrolls to keep the caret in view,
  and `Ctrl+C` writes the text to the Windows clipboard. Before any click,
  a key puts the caret at the report's start.

## Tests

| Where | What |
|---|---|
| `docugrid-typeset/tests/caret.rs` | left and right letter by letter and on into the next text and block, footnote skipped; Bangla steps fewer than its characters and always between letters; Arabic right arrow moves right on the page; down line by line through long paragraphs onto the next page, near the same distance across; Home, End, Ctrl+Home, Ctrl+End; copied text |
| `docugrid-typeset/tests/livehost.rs` | `Move` and `Text` through `LocalLive`; the calls survive JSON |
| `frontend/tests/unit/pagemath.test.mjs` | which keys move, select, copy and select all; scrolling a caret into view |
| `frontend/tests/e2e/pageedit.spec.mjs` | `Home`, `Shift+End`, `Ctrl+C` copies the line; `Ctrl+End` to page 2 drops the shading; `Ctrl+Home` back |

## Limits in this part

- No word steps (`Ctrl` with the arrows) and no `Page Up` / `Page Down`
  moves yet (those keys scroll).
- At the bottom of a column, down goes to the next page, not to the top of
  the next column.
- After the right arrow reaches a line that breaks inside a word (no
  space), the caret shows at the next line's start.
- The place between a footnote's mark and the text after it is skipped.
- Typing is still in the classic editor (Phase 9); after every change the
  caret and selection are cleared, as in part 3.

## Next

**7-5** ([phase-7-5.md](phase-7-5.md)): the phase's loose ends, then the full check (all CI and the
Windows list in [phase-7-manual-checks.md](phase-7-manual-checks.md)).

## Windows check

See [phase-7-manual-checks.md](phase-7-manual-checks.md), items 12 to 16.
