# Phase 4b part 1: Ribbons

Phase 4b adds the screens Human asked for after Phase 4 (ribbons, Calc and
Data tools, a Charts panel, SQL, the block outline and page columns). The
full design, split into seven parts, is in the Phase 4b design doc. This
first part adds the ribbon framework and puts every command the app already
has into it. Later parts add their own buttons to the same ribbon.

## What changed

| Path | Purpose |
|---|---|
| `apps/desktop/frontend/src/ribbon.js` | The ribbon: tabs and command groups per workspace, built from one command list. A command either adopts an existing control (it moves into the ribbon and keeps its id and listeners) or is a new button that clicks an existing control or runs a function. Nothing here talks to Rust directly |
| `apps/desktop/ui/index.html`, `app.css` | One `#ribbon` strip (88 px: 24 px tabs + 64 px commands) above all workspaces. It replaces Document's 36 px format strip, whose controls move into Home and Insert |
| `apps/desktop/frontend/tests/e2e/ribbon.spec.mjs` | Every panel and tab at 1280×720 and 1024×576 with no ribbon, top bar or page scroll; folding at 520 px; Alt key tips; Ctrl+F1; ribbon buttons reach the same commands |

## The tabs

- **Document:** Home (Undo/Redo; Font: style, font, size, bold, italic,
  underline, strike, colour, highlight, clear; Paragraph: align, lists,
  direction, language), Insert (value, table, chart, equation, inline
  equation, image, link, page break, section), Layout (outline, new
  section, page break), Review (refresh all, linked files, security), View
  (page preview, outline, light/dark, fold ribbon).
- **Tables & Calc:** Home (new sheet, chart from selection, refresh all),
  Formulas (edit cell in the formula bar), View.
- **Data Panel:** Home (CSV, Parquet, Excel, paste, chart, send to Calc,
  refresh all), Transform (filter, sort, first rows, unique, keep, remove,
  rename, calculated column, group), View.
- **Publish:** Home (export PDF, Word copy, redraw, go to the document,
  PDF export and Sign-back tabs, security).

The bubble menu on a selection (Layer B) and the `+` on an empty line
(Layer C) stay as they were. The side panels keep their own buttons too.

## How it fits small screens

The ribbon never scrolls. When a tab is wider than the window, its groups
give way one at a time, lowest priority first: large buttons become small
buttons with labels (two to a column), then icons only, then the whole group
folds into one drop-down button that opens the group below it. The Font and
Paragraph groups are already compact, so they only fold. Below 1100 px the
top bar drops the app name and tightens its buttons.

## Keys

- **Alt** (pressed and let go on its own) shows key tips on the tabs. Press
  a tab's letter, then a command's letter. Esc goes back one level. AltGr
  (used for Bangla and Arabic typing) does not trigger key tips.
- **Ctrl+F1**, or a double-click on a tab, folds the ribbon to its tab row.
  Clicking a tab opens it again.
- All earlier shortcuts (Ctrl+S, Ctrl+O, Ctrl+N, Ctrl+P, Ctrl+Z/Y, Ctrl+B,
  Ctrl+I, Ctrl+U, Ctrl+K, Ctrl+Enter) work as before.

## Windows gate checklist (on your PC)

Download the `docugrid-phase4b1-windows-unsigned` artifact from the pull
request's CI run, unzip it, and start `docugrid.exe` (keep
`docugrid-dataworker.exe`, `duckdb.dll` and `dictionaries/` next to it).

1. **Fits at 720p:** set the screen to 1280×720 (or make the window that
   size). Open each workspace from the left rail and click every ribbon tab.
   No tab shows a scroll bar or cut-off buttons, and the top bar fits.
2. **Fits at 125% scaling:** set Windows display scaling to 125% and repeat
   step 1 with the window maximised. Groups may shrink or fold into a
   drop-down; every command is still reachable.
3. **Folded groups work:** make the window narrow (about half the screen).
   On Document Home, click a folded group's button: the group opens below
   it, its buttons work, and Esc or a click elsewhere closes it.
4. **Key tips:** press and let go of Alt. Letters appear on the tabs. Press
   N: Insert opens with letters on its buttons. Press T: the table list
   opens. Esc twice clears the letters.
5. **Fold the ribbon:** press Ctrl+F1. Only the tab names remain. Press
   Ctrl+F1 again (or click a tab) to bring it back.
6. **Bangla typing still works:** in the document, switch to your Bangla
   keyboard and type a sentence with conjuncts (for example শক্তিশালী). Use
   AltGr letters if your layout has them. No key tips appear and the text
   is right.
7. **Formatting from the ribbon:** select a word and click Bold, a colour
   and Centre on Home. The selection stays and the formatting applies.
8. **Other panels:** in Data Panel, Home > Paste adds a table; Transform >
   Sort opens the sort form. In Tables & Calc, Home > New sheet asks for a
   name. In Publish, Home > Export PDF exports as before.
