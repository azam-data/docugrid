# Page view part 1: page sheets, headers and footers, column line

This is the first part of the page view phase. The editor now draws each
section as a page sheet, so the report looks like its PDF while you type.

- **Page sheets:** each section is a sheet at its Master Page's paper size
  and orientation (A4 portrait is 210 mm wide, Wide Landscape is 297 mm),
  with its margins around the text. The Master Page's name (and the number of
  columns, when there are any) shows just above each sheet.
- **Headers and footers:** the running header and footer of the Master
  Page are drawn in the top and bottom margins, in three slots (left,
  centre, right), like the PDF: the document title, the section name and
  the page number. They are drawn, not typed into. A watermark is drawn
  across the sheet too.
- **Top of a section:** the Cover shows the document title, and Front
  Matter shows where the Contents and the lists of tables and figures go.
  These are filled in when the PDF is laid out.
- **The PDF's fonts and type:** the editor now uses the fonts the PDF is
  made with (Noto Sans, Noto Sans Bengali, Noto Naskh Arabic), from copies
  inside the app, so no font is loaded from the internet. Body and heading
  sizes, line spacing, text and heading colours and heading numbers follow
  the theme.
- **Line between columns:** the Columns popover (**Layout > Columns**) has
  a **Line between columns** tick box. The line is a thin grey rule down
  the middle of each gap. It is saved in the `.dgd`, drawn in the editor,
  printed on every page of the column run in the PDF (where it is marked
  as decoration, so screen readers skip it), and exported to Word as
  Word's own "line between columns" setting.

## What changed

| Path | Purpose |
|---|---|
| `crates/docugrid-ast/src/model.rs` | `line` on a section's columns (left out of the file when off) |
| `crates/docugrid-typeset/src/compile.rs` | the column line in the PDF: each column run is marked, and the page background draws a line in each gap from the run's top to its end on every page |
| `crates/docugrid-docx/src/lib.rs` | `w:sep="1"` on the section's columns in `.docx` export |
| `crates/docugrid-core/src/ipc.rs`, `session.rs` | the page look of each Master Page and the type look sent to the editor |
| `apps/desktop/frontend/src/sheets.js`, `pagelook.js` | the page sheet drawn for each section |
| `apps/desktop/frontend/src/editor.js`, `ast.js`, `schema.js` | the **Line between columns** tick box |
| `apps/desktop/ui/app.css`, `ui/fonts/` | sheet styles; the PDF's fonts, copied byte for byte (a test checks they match) |
| `apps/desktop/harness/src/main.rs` | the browser test harness serves the fonts |
| tests | AST: line round-trip; typeset: `column_line_is_drawn_on_every_page_of_the_run`; docx: `column_line_becomes_word_separator`; desktop: `editor_fonts_are_the_pdf_fonts`; unit: `pagelook.test.mjs`; e2e: `pageview.spec.mjs` |

## Limits in this part

- A long section is one tall sheet. Page breaks that match the PDF come in
  part 2, so where a page ends in the editor is not yet where it ends in
  the PDF.
- The page number in headers and footers shows a sample ("1", "i" or
  "১") and the page count shows "N", until part 2 knows the real pages.
- Spacing is close to the PDF but not exact.
- The line is for a section's own columns. A Master Page that sets
  columns itself gets no line.
- There is no zoom yet, so the sheet is at real size and a narrow window
  scrolls sideways.
- A file saved with the line on can't be opened in older builds.
- Found while testing, not new in this part: after a long run of columns
  fills a page, a heading that spans the columns starts on the next page,
  because the PDF's columns don't balance their length. This will be
  fixed with the page breaks in part 2.

## Windows gate checklist (on your PC)

Download the `docugrid-pv1-windows-unsigned` artifact from the pull
request's CI run, unzip it, and start `docugrid.exe` (keep
`docugrid-dataworker.exe`, `duckdb.dll` and `dictionaries/` next to it).
The editor's fonts are built into `docugrid.exe`.

1. **A sheet:** start a new report. The text sits on a white A4 sheet with
   margins, and "Report Body" shows just above it.
2. **Header and footer:** type a report title, such as "Quarterly
   Review". The header shows it on the left, and the footer shows a page
   number in the middle. Clicking the header doesn't put the cursor there.
3. **Section name:** in the Outline panel, under **This section**, type a
   section name, such as "Results". It shows on the right of the header.
4. **Other Master Pages:** add a section and set its Master Page to
   **Cover**: the sheet shows the title near the top and no header or
   footer. Set it to **Front Matter**: it shows places for Contents and the
   lists, and the footer shows "i". Set it to **Wide Landscape**: the sheet
   is wider than it is tall.
5. **Fonts:** type a line in Bangla, such as `শক্তিশালী অনুমোদিত`. It
   shows in Noto Sans Bengali, the same as in the PDF.
6. **Line between columns:** click in a paragraph, open **Layout >
   Columns**, pick **2 columns** and tick **Line between columns**. A thin
   grey line shows down the middle of the gap.
7. **PDF:** type or paste enough text to fill more than one page, then
   **Quick Export PDF**. The line shows on every page of the columns, and
   the header and footer match the editor. Copy a paragraph from the PDF in
   Foxit: the line isn't copied.
8. **Word:** export to `.docx` and open it in Word. **Layout > Columns >
   More Columns** shows **Line between** ticked.
9. **Undo, save and open:** press Undo: the line goes. Redo, save, close
   and open the report again: the line is still there.
