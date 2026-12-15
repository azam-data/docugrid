# Phase 4b part 5a: block outline and the bigger colour picker

Part 5 is split in two. This part (5a) adds the block outline and the
bigger colour picker. Part 5b adds 1 to 4 page columns per section.

- **Block outline** (left of the document; View > Outline shows or hides
  it): every section and every block in order, with a small mark for its
  kind (H1, H2, ¶ paragraph, • list, ▦ table, ▥ chart, ∑ equation,
  ▣ image, ⤓ page break) and a short label ("Table: Loans", "Chart: …").
  Headings are indented by level.
  - **Click** a row to jump to that block in the document. The row of the
    block under the cursor is highlighted.
  - **Fold:** the ▾ beside a section or a heading hides what is under it,
    in the outline only. "Fold all" folds every heading; "Show all" opens
    everything.
  - **Move up / Move down** (↑ ↓ on the row, Layout tab > Blocks, or
    Alt+Shift+Up / Alt+Shift+Down in the document): a paragraph, table or
    chart moves one block. A heading moves with everything under it, past
    the next heading of the same level. At the top or bottom of a section
    the block moves into the section before or after. Each move is one
    undo step.
  - **Drag** a row onto another row to put it just above that block, or
    onto a section row to put it at the start of that section.
  - **Duplicate** (⧉) puts a copy just below. **Delete** (✕) removes the
    block; on a heading it removes the heading line only.
  - Keyboard in the outline: Up and Down move between rows, Enter goes to
    the block, Left and Right fold and open, Delete removes the block.
- **Bigger colour picker** (text colour, highlight, Calc cell fill and sheet
  tab colour):
  - 60 theme colours: 10 base colours, each with lighter and darker shades
    underneath (names such as "Blue, Lighter 80%" show on hover).
  - 10 standard colours (dark red to purple, like Excel).
  - Recent colours: the last 10 you picked, plus colours already used in
    the file.
  - More colours: a full colour chooser, or type any `#RRGGBB` code and
    press Enter.

It also fixes a file-safety bug found by a random test on `main`: changing
one byte in a `.dgd` file's ZIP directory could rename a part (the local
header kept the old name) and the file still opened. Such files are now
refused, and a new test tries every single-byte change.

## What changed

| Path | Purpose |
|---|---|
| `apps/desktop/frontend/src/outline.js` | the outline tree: rows, fold, drag, keyboard |
| `apps/desktop/frontend/src/outlinemodel.js` | where a block or a heading with its content moves (pure, unit tested) |
| `apps/desktop/frontend/src/editor.js` | block moves as single undo steps, the outline data, Alt+Shift+Up/Down, the new colour popover |
| `apps/desktop/frontend/src/colors.js`, `colorpicker.js` | the colour grid, shades, recent colours and the code box |
| `apps/desktop/frontend/src/calc.js` | Calc colour dialogs use the new picker |
| `apps/desktop/frontend/src/ribbon.js` | Layout tab > Blocks: Move up, Move down |
| `apps/desktop/ui/index.html`, `ui/app.css` | outline panel and picker layout (fits 1280×720) |
| `crates/dgd-vault/src/zipio.rs` | local header name must match the directory name |
| `apps/desktop/frontend/tests/e2e/outline.spec.mjs`, `tests/unit/outline.test.mjs`, `tests/unit/colors.test.mjs` | tests |

## Limits in this part

- Recent colours last until the app closes (no browser storage is used, by
  design). Colours already used in the open file are always offered.
- Charts keep their own colour settings; this picker is for text, cells
  and sheet tabs.
- A section always keeps at least one block. To move a section's last
  block away, add another block to it first.
- Moving blocks is in the document only; the outline does not move whole
  sections yet.

## Windows gate checklist (on your PC)

Download the `docugrid-phase4b5a-windows-unsigned` artifact from the pull
request's CI run, unzip it, and start `docugrid.exe` (keep
`docugrid-dataworker.exe`, `duckdb.dll` and `dictionaries/` next to it).

1. **Outline shows blocks:** open a report with headings, a table and a
   chart. The outline lists every block in order, headings indented, the
   table as "Table: name" and the chart by its name.
2. **Jump:** click a row. The document scrolls to that block and puts the
   cursor there.
3. **Move a paragraph:** hover a paragraph row and press ↑. It swaps with
   the block above. Press Undo once: it goes back.
4. **Move a heading with its content:** press ↓ on a Heading 2 row. The
   heading and everything under it move below the next Heading 2's part.
   One Undo puts it all back.
5. **Keyboard:** put the cursor in a paragraph and press Alt+Shift+Up.
   The paragraph moves up.
6. **Drag:** drag a row onto another row. It lands just above it.
7. **Duplicate and delete:** ⧉ makes a copy below; ✕ removes the block.
8. **Fold:** ▾ on a heading hides its rows in the outline; the document is
   unchanged. Fold all / Show all work.
9. **Colour picker:** select some words, Home > text colour. You see 6
   rows of theme colours, standard colours, and More colours. Pick a
   shade; the words change colour. Open it again: the colour is under
   Recent colours.
10. **Any colour code:** type `#0E7490` in the code box and press Enter.
11. **Calc fill:** in Calc, select cells, Fill colour, pick Yellow. The
    cells fill yellow, and the table in the document shows it too.
12. **Fits at 720p:** at 1280×720 the outline and the colour picker fit
    with no scroll bar.
