# Phase 4b part 5b: page columns

A section can now have 1 to 4 page columns. Each section keeps its own
setting, so a report can have a one-column cover, a two-column body and a
one-column appendix.

- **Columns** (Layout tab > Columns): pick One, 2, 3 or 4 columns for the
  section the cursor is in, and the gap between them (4 to 20 mm, 6 mm to
  start). The editor lays the section out in columns, and the section label
  says "2 columns" and so on.
- **What spans the columns:** Heading 1, tables and full-width charts run
  across all the columns. Paragraphs, lists, equations, pictures, smaller
  headings and half-width charts flow in the columns. A page break and a
  landscape table or chart always span.
- **Span columns** (Layout tab): turns spanning on or off for the block the
  cursor is in, for example a full-width note in the middle of a two-column
  page, or a Heading 1 that should sit in its column. Hover a spanning block
  to see its "Spans columns" tag.
- **Column break** (Layout tab, or Ctrl+Shift+Enter): the next block starts
  at the top of the next column. It shows in the outline as "Column break".
- **PDF:** text flows down the first column, then the next. A spanning
  block ends the run of columns and sits full width; the columns start again
  under it. The reading order for screen readers (PDF/UA) is the order in
  the document. A run of Arabic blocks fills its columns right to left.
- **Word copy (.docx):** each run of columns becomes a Word section with
  that many columns and the same gap, joined by continuous section breaks,
  so the file stays editable in Word.
- **File:** the setting is saved in the `.dgd` file (`columns` on the
  section, `span` on a block only when you changed it). Older files open as
  one column. Undo works for every change.

## What changed

| Path | Purpose |
|---|---|
| `crates/docugrid-ast` | section `columns` (2 to 4, gap 4 to 20 mm), block `span`, the column break block, the `set_section_columns` command with undo, and the span rule |
| `crates/docugrid-typeset/src/compile.rs` | runs of blocks in Typst `columns()`, spanning blocks between them, `colbreak()` |
| `crates/docugrid-docx/src/lib.rs` | continuous Word sections with `w:cols`, column breaks |
| `crates/docugrid-core` | the column break in data and Calc lookups |
| `apps/desktop/frontend/src/schema.js`, `ast.js` | the editor's section columns, block span and column break, sent as AST commands |
| `apps/desktop/frontend/src/editor.js` | Columns menu, Span columns, Column break, the editor's column layout |
| `apps/desktop/frontend/src/ribbon.js` | Layout tab > Columns group |
| `apps/desktop/ui/index.html`, `ui/app.css` | the Columns menu and the column layout (no inline styles, as the CSP needs) |
| tests | Rust: file checks and undo, PDF reading order, Word columns; unit: editor round trip; e2e: `columns.spec.mjs` |

## Limits in this part

- **No dividing line** between columns yet. Typst 0.15 has no line option
  for columns; it moves to the Page view phase (PV-1), where the editor
  draws real pages.
- **Columns are not balanced** in the PDF: a short run fills the first
  column before the next one starts. Use a column break to even them out.
  The editor and Word balance the columns, so a short run can look
  different there than in the PDF until Page view (PV-2) matches page
  breaks to the PDF.
- A column break in a one-column section does nothing (in a PDF or Word
  file it would start a new page), so the Column break button asks you to
  set columns first.
- Columns are set per section. To change columns part way down a page,
  start a new section (it begins on a new page) or use Span columns.

## Windows gate checklist (on your PC)

Download the `docugrid-phase4b5b-windows-unsigned` artifact from the pull
request's CI run, unzip it, and start `docugrid.exe` (keep
`docugrid-dataworker.exe`, `duckdb.dll` and `dictionaries/` next to it).

1. **Two columns:** write a Heading 1 and six or seven paragraphs. Put the
   cursor in a paragraph, Layout > Columns > 2 columns. The paragraphs sit
   in two columns; the heading stays full width above them.
2. **Gap:** open Columns again, type 12 in Gap and press Tab. The space
   between the columns grows.
3. **Span columns:** click one paragraph, Layout > Span columns. It runs
   across the page and the columns start again under it. Press it again and
   it flows back.
4. **Column break:** click at the end of the second paragraph and press
   Ctrl+Shift+Enter. The next paragraph moves to the top of column 2.
5. **Table and chart:** insert a table and a half-width chart. The table
   spans; the half-width chart sits in a column.
6. **PDF:** Publish > Export PDF. The PDF shows the same columns, the
   spanning blocks full width, and the column break. In Foxit, select all
   the text and copy it: it comes out in document order.
7. **Word copy:** Publish > Word copy, open it in Word. The body is in two
   columns (Layout > Columns shows "Two"), with the same gap.
8. **3 and 4 columns:** set 3, then 4 columns. Text gets narrower; nothing
   is cut off.
9. **Back to one column:** Columns > One. Everything is full width. Undo
   brings the two columns back.
10. **Save and open:** save the file, close it, open it again. The columns,
    the spanning choices and the column break are still there.
11. **Fits at 720p:** at 1280×720 the Layout tab shows the Columns group
    with no scroll bar.
