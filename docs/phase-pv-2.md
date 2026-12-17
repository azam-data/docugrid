# Page view part 2: PDF page breaks, real page numbers, balanced columns

This is the second part of the page view phase. The editor now breaks the
pages where the PDF does, and shows the PDF's page numbers.

- **Page breaks from the PDF:** after each pause in typing, the app lays
  the report out exactly as the PDF export does (no file is written) and
  notes the page each block starts and ends on. Before the first block of
  each new page, the editor draws a page gap: the footer of the page
  before, a strip of desk, and the header of the next page, across the
  whole sheet. The gap is drawn, not typed into, and is not saved in the
  file.
- **Pages a page tall:** each page in the editor is padded to the height
  of the page's text area, so a gap sits about where the page ends.
- **Real page numbers:** page numbers in headers and footers are the ones
  the PDF prints, in the Master Page's style (1, i, I, Bangla digits or
  Arabic-Indic digits), restarting where the Master Page restarts them. The
  page count shows the real count instead of "N".
- **A block that goes on over a break:** when a paragraph or table starts
  on one page and ends on the next, the gap goes before the next block and
  says that the block above goes on over the break.
- **Columns balance on their last page:** a long run of page columns used
  to fill the first column of its last page to the bottom, so a heading
  that spans the columns moved to a new page and left the rest of the page
  empty. Now the blocks on the last page are shared out evenly between the
  columns, and the heading follows on the same page. Earlier pages fill
  column by column as before. Reading order (copying text, screen readers)
  is unchanged.

## What changed

| Path | Purpose |
|---|---|
| `crates/docugrid-typeset/src/compile.rs` | invisible marks where each section and block starts and ends (page map only); `dg-run`, which balances the last page of a column run |
| `crates/docugrid-typeset/src/lib.rs` | `page_map`: lays the document out like the PDF and reads the page of each mark and each page's printed number |
| `crates/docugrid-core/src/ipc.rs`, `session.rs` | the `page_map` request (same sandbox and time limit as the preview) |
| `apps/desktop/frontend/src/editor.js` | asks for the page map after a pause in editing; draws a page gap before each block that starts a page |
| `apps/desktop/frontend/src/sheets.js`, `pagelook.js` | the page gap, page padding, real page numbers in each numbering style |
| `apps/desktop/ui/app.css` | page gap styles |
| tests | typeset: `page_map_follows_the_pdf_pages` (the marks change nothing on the page), `long_columns_are_balanced_and_the_heading_stays`; core: `page_map` in `calc_cells_pills_and_live_charts`; unit: `pagelook.test.mjs`; e2e: `pageview.spec.mjs` |

## Limits in this part

- The page gaps follow the PDF's pages, but the editor's own line breaks
  are close to the PDF's, not exact. A page that is fuller in the editor
  than in the PDF runs a little past where the page would end.
- The gaps update about a second after you stop typing, so they lag while
  you type.
- A gap can only sit between blocks. A paragraph or table that the PDF
  splits over two pages shows whole above the gap.
- On the balanced last page, columns are shared out by whole blocks, so a
  very long paragraph is not split between columns there, and the columns
  can end at slightly different heights. If whole blocks would not fit,
  the last page fills column by column as before.
- Columns that run right to left (Arabic) are not balanced yet.
- A Master Page that sets columns itself (not the section) is not
  balanced.
- There is still no zoom.

## Windows gate checklist (on your PC)

Download the `docugrid-pv2-windows-unsigned` artifact from the pull
request's CI run, unzip it, and start `docugrid.exe` (keep
`docugrid-dataworker.exe`, `duckdb.dll` and `dictionaries/` next to it).

1. **A page break:** start a new report, type a title, then type or paste
   enough paragraphs to fill more than one page. About a second after you
   stop, a grey page gap shows across the sheet: the footer with "1" above
   it, and the header (with the title) below it.
2. **Same as the PDF:** **Quick Export PDF** and open it. The first block
   under the gap in the editor is the first block on page 2 of the PDF.
3. **Page numbers:** the sheet's last footer shows the number of the last
   page, such as "2" or "3", not "1".
4. **Roman numbers:** add a section before the body and set its Master
   Page to **Front Matter**. Its footer shows "i". Fill it past one page:
   the next page shows "ii", and the body's pages go on in the PDF's
   numbers.
5. **Typing near a gap:** click just above and just below a gap and type.
   The text goes into the paragraph you clicked; the gap itself can't be
   typed into or selected.
6. **Columns and a heading:** in the body, open **Layout > Columns** and
   pick **2 columns**. Fill the columns past one page, then add a
   Heading 1 (it spans the columns by itself) and a paragraph after it.
   Export the PDF: on the last page of the
   columns, the two columns are about the same length and the heading
   follows right under them, on the same page.
7. **Save and open:** save, close and open the report. The page gaps come
   back after a moment, and the file has no gaps in it (they are drawn
   only).
