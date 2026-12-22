# Phase 10 manual checks (Windows PC)

The checks for Phase 10 that only the owner's Windows PC can do. They run
after the phase's last session (10-5), together with Phase 9's
(`phase-9-manual-checks.md`, items 1-25) and every CI check. Each session
adds its items here.

Get the test build: open the `main` branch's latest CI run on GitHub,
download the `docugrid-windows-unsigned` artifact, unzip it and run
`DocuGrid.exe`.

## Table cells on the pages (10-1)

Use a report with a table from Tables & Calc (a few rows, one column of
numbers, one cell with a formula such as `=B2*2`).

1. **Typing in a cell:** on the pages, click in a table cell and type a
   word, then press `Enter`. A small box should open over the cell as you
   type; after `Enter` the table on the page should show the new word, the
   same cell in Tables & Calc should hold it, and the caret should be in
   the cell below.
2. **Formulas:** click the formula cell and press `F2` (or double-click
   it). The box should show the formula with its `=`. Change it and press
   `Enter`: the page should show the new result.
3. **Tab, Escape and Delete:** press `Tab` and `Shift+Tab` in a cell: the
   caret should step right and left, on to the next row at a row's end.
   Type in a cell, then press `Escape`: the cell should stay as it was.
   Press `Delete` in a cell: it should become empty, and you should still
   be able to click it and type into it.
4. **Undo:** right after a cell change, press `Ctrl+Z`: the cell should go
   back to what it was, on the page and in Tables & Calc. `Ctrl+Y` should
   put the change back.
5. **Bangla and column names:** type a Bangla word into a cell with the
   Bangla keyboard: it should go into the box and then the cell. Click a
   column name (the table's top row) and type: a note should say column
   names are changed in Tables & Calc, and nothing should change.

## Table rows and columns, inserts at the caret (10-2)

Use the same table.

6. **The cell menu:** right-click a number cell on the pages. A menu
   should open with Insert row above, Insert row below, Delete row, Insert
   column left, Insert column right, Delete column…, the three table
   layouts (the current one ticked) and Open in Calc. Right-click a
   column name: there should be no Insert row above or Delete row.
7. **Rows:** pick Insert row above, then Insert row below: each time an
   empty row should appear there on the page and in Tables & Calc, with
   the caret in it. Pick Delete row on one of them: it should go. A total
   or formula that adds up the column should stay right throughout.
   `Ctrl+Z` after each should take that change back.
8. **Columns:** pick Insert column right: an empty column named like
   `Column3` should appear right of the cell, on the page and in Tables &
   Calc. Pick Delete column… on it: a box should ask first, then the
   column should go. Insert column left should put one left of the cell.
9. **Tab in the last cell:** click the table's last cell (bottom right)
   and press `Tab`, also once while typing in its box: a new empty row
   should be added each time, with the caret in its first cell.
10. **Layout and Open in Calc:** from the menu pick Landscape when wide,
    then Fit to margins: the page should change to match each. Pick Open
    in Calc: Tables & Calc should show the table.
11. **Inserts at the caret:** click in a paragraph in the middle of the
    report, then use Insert › Page break: the break should come after that
    paragraph (not where the classic editor's cursor was). Do the same with
    Insert › Equation (the box should open at the caret on the page) and
    Insert › Table. Click in a table cell, then Insert › Page break: the
    break should come after the table. Select a word on the page and use
    Link: the link should go on that word.

## Headers and footers (10-3)

Use a report with a cover, a front matter section (contents) and a body.

12. **Open the header:** on a body page, double-click the top margin above
    the text. A box should open over the page titled Header · Report Body,
    with Start holding `{title}`, Centre empty and End `{section}`.
    Double-click the bottom margin: the Footer box should open with
    `{page}` in Centre. Double-click in the text: no box (a table cell
    still opens its own box).
13. **Change it:** in the header's Centre type `Board memo `, then click
    Page number and type ` of `, then Number of pages. Press `Enter`. Every
    body page should show "Board memo 3 of 12" (its own numbers) in the
    middle of the header, the classic editor's sheets too, and the file
    should show as changed.
14. **Undo and Cancel:** press `Ctrl+Z`: the header should go back as it
    was; `Ctrl+Y` brings it back. Open the footer, type something, then
    press `Escape` (or Cancel): nothing should change.
15. **Other master pages and Bangla:** double-click the bottom margin of a
    contents page: the box should say Front Matter, and a change shows on
    the front matter pages only. Type a Bangla word in the footer's End
    with the Bangla keyboard: it should go in and print on the pages.
16. **Saved and exported:** save, close and open the file again: the new
    header should still be there. Export the PDF: it should show the
    header on every body page, as on the pages.

The number of any item that did not behave as described, with what you
saw.
