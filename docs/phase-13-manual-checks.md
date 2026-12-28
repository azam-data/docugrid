# Phase 13: checks on the owner's PC

Run these on the Windows build at the end of the phase. Items are added by
each session.

## The SQL editor (session 1)

Have a report with two sources in the Data panel, one with a column such as
`Net amount` or `Due date`. Open **Editors** › **SQL Editor**.

1. **Find:** type a query over three or four lines and press Ctrl+F. A small bar opens in the
   editor's corner. Type a word that is there more than once: every match is coloured, the
   current one has a line around it, and the bar says "1 of 3". Enter and Shift+Enter go
   through them, and the editor scrolls to each. Escape closes the bar, not the window.
2. **Replace:** press Ctrl+H, type a new word and press **Replace**, then **Replace all**. Click in
   the text and press Ctrl+Z: Replace all comes back in one step, then the single one. Ctrl+Y
   does them again.
3. **Match case** and **Whole words** change what is found. Look for a Bangla word too.
4. **Suggestions:** type `select amo` with a source that has `Net amount` named after FROM: it is
   offered, though its name starts with something else. Tab puts it in, in double quotes.
   After FROM, type the last part of a source's name: it is offered too.
5. Type three or four letters of a Bangla column name: it is offered.
6. **Tidy up:** paste
   `select Branch, case when Amount > 100 then case when Branch = 'Dhaka' then 'big' else 'other' end else 'small' end as Size from sales`
   and press **Tidy up**. Each WHEN and ELSE has its own line, and the inner CASE is further in.
   It still runs with the same result.
7. Press Ctrl+Z: the text is as you pasted it. Tidy up again with only a part selected, and undo
   that too.
8. Pick a suggestion, click a name above the editor and click a statement in the History: Ctrl+Z
   takes back each of them.
9. **History:** run three queries, one with a mistake in it. **History (3)** lists them, newest first.
   Save, close DocuGrid, open the report and the SQL Editor again: the list is still there.
10. In a saved report, run a query and close DocuGrid. It doesn't ask to save (the query is then
    not kept). Say if you would rather have it ask.
11. **Clear history** empties the list and the title shows the report as changed. Save and open
    it again: the list is empty.
12. Open that report, without a history, in the DocuGrid from before this phase: it opens. One with a history
    is refused there.
13. **Popped out:** press **⧉ Pop out**. In the main window add a source, then look at the editor
    window without clicking in it: the new name is on its list. Type a few letters of it: it is
    suggested. Rename the source and remove it: the list follows.
14. Make a SQL table in the popped-out editor (`create table t as select 1 as a`): the main
    window's Data panel shows it at once.
15. In the popped-out editor, Ctrl+F opens DocuGrid's own bar and not the browser's.
16. Pop out the **Steps Editor**, then add a source in the main window: "Other views" gets its name.
    Ctrl+F, Ctrl+H and undoing **Tidy up** work there too.
17. **Fits the screen:** at 1280 × 720 the SQL Editor shows without a scroll bar, with its row of buttons on
    one or two lines and the find bar open.

## The Review Studio keeps its state (session 2)

Have a PDF exported with **Add sign-back corner marks**, two pages of it printed, signed and scanned (the
scans from the Phase 5 checks will do). Open **Publish** › **Smart Sign-Back Studio**.

18. Open the PDF, add both scans and brush away a speck on one. Under the scans it says **Kept on this PC**.
    Close DocuGrid: it doesn't ask to save the review.
19. **After a restart:** the studio lists the PDF under **Reviews kept on this PC**, with "2 scans" and the time.
    Press **Go on**: both scans are back, with their pictures, warnings and the ink as you left it.
20. **Undo stroke** still takes back the stroke you made before the restart.
21. With a scan that has a warning, the tick **I have looked at the warnings on these pages** is empty again, and
    **Save signed PDF…** waits for it.
22. Save the signed PDF, then open another exported PDF. The first is on the list, with "signed PDF saved". **Go on**
    brings it back. **Check a signed PDF…** says that the saved copy checks out.
23. Move or rename the first PDF in Windows and press **Go on**: DocuGrid says it was moved, and the studio stays as it
    was. Press **Open PDF…** and pick it in its new place: the review comes back.
24. **Delete** on the list asks "Delete for good?" on the button and removes the review on the second press. Taking
    away all scans of the open PDF with ✕ removes its review too: after a restart it isn't listed.
25. Open a report saved in this version, with a review kept on the PC, in the DocuGrid from before this phase: it opens
    (when it has no SQL history).
26. **Fits the screen:** at 1280 × 720, with three reviews on the list, the steps on the left scroll and the names don't
    run over the buttons.

## Further sign-back rounds (session 3)

Real paper is best, as only made-up scans were tried: an export with corner marks, printed and signed by one person,
scanned, then signed by a second person on the same sheet and scanned again. Without a printer, the folder
`signback-sample` in the test build has a PDF and scans, with `signback-scan-p1-second-signer.png` for the second round.

27. Do the first round and save. The result shows **Start the next round**. Press it: the signed PDF is open, with
    "Round 2: page 1 signed before", no scans, and the first signature on the page once a scan is added.
28. Add the second scan. Only the new signature is in the ink box, with no part of the first one, and there are no red warnings.
29. Save. The name offered ends in `-signed-2`. The record says "Signed back in 2 rounds" and lists each page with its round.
30. Open the PDF in Foxit: both signatures are there, and the Layers panel has "Signed Validation Overlay" and "Signed
    Validation Overlay 2", both locked. The text can still be copied.
31. **An older copy:** for the second round, add a scan of a copy that was printed before the first person signed. It is
    accepted, with a note that the last signatures aren't on it.
32. Two scans of the same page in one round: the second is refused, and the message points to the next round.
33. After a restart, **Open PDF…** with the signed PDF starts the next round too.
34. Open a PDF that was signed with an earlier build: it takes a second round and checks out.
35. Add a comment to a signed PDF in Foxit and save it. **Open PDF…** refuses it and says why; **Check a signed PDF…** says that
    it was saved again.
36. **Fits the screen:** at 1280 × 720 the round's line, the result and **Start the next round** can be read by scrolling the steps.

## Undo of font changes (session 3)

Try these on the pages and in the Classic editor.

37. Type a few words, select one at once and give it another font, then another size. Hold the mouse over **Undo**: "Undo Font
    size". Ctrl+Z three times takes back the size, the font, then the typing, one at a time. Ctrl+Y brings them back.
38. The same with bold, text colour and highlight.
39. **Layout** › **Document font**: pick a font, then press Ctrl+Z without clicking elsewhere. The pages and the box go back. In a file
    with two documents, try it for this document only as well.

## The ribbon's new tabs (session 4)

40. **References** stands between Layout and Review, with contents list, footnote, endnote, cross-reference, citation, sources,
    reference list, mark for index and index. **Insert** has none of these any more. Try **Footnote** and **Contents list** from there.
41. Click a cell of a table on the pages: **Table** comes up at the end of the tabs, and the tab that was open stays open. Click in the
    text: **Table** goes. If it was open, the tab from before is back.
42. On the Table tab, add a row above and below and a column left and right, then delete a row and a column. The tab stays open and the cursor
    stays in the table. Ctrl+Z takes back each one.
43. Merge a cell to the right and below, then **Unmerge**. In the column names' row, **Row above**, **Delete row** and **Merge below** are grey.
44. Double-click a cell, type a new number and, without pressing Enter, press **Row below**: the number is kept and the row is added.
45. **Fit on the page** and **Lines**: the choice in use is marked, and follows when you change it by right-click.
46. **Caption**, **Open in Calc** and **Remove** on the Table tab. After **Remove** the table is still in Tables & Calc, and Ctrl+Z brings it back.
47. A table filled by a pipeline: rows, columns and merging are grey, and holding the mouse over one says why.
48. Click a picture: **Picture** comes up. Try **Left**, **Centre**, **Right**, a width of 50 in the box (Enter), **Own size**, **Alt text**
    and **Caption**. The picture stays selected, and dragging a handle changes the number in the box.
49. Click a chart: **Chart** comes up. Try **Full**, **Half**, **Landscape**, **Edit chart**, **Caption** and **Remove**.
50. Click a table, open **Table**, then click a picture: the **Picture** tab opens in its place.
51. **Alt** shows T, J or C on the new tab and S on References; the letter opens it.
52. **Classic editor:** click the strip above a table: the Table tab comes up with the cell buttons grey; the lines, caption and **Remove** work.
53. **Final text** (Review tab): none of the three tabs comes up.
54. **Fits the screen:** at 1280 × 720 and at the window's smallest size, References and the three tabs show every button or fold it, with
    nothing cut off. All the icons show as signs, not as empty boxes (older Windows 10).
55. Typing in a long report feels as fast as before.
56. **First:** double-click a table cell on the pages, type a number and press Enter. The page shows it, and you can go on typing. (In the
    build of Phase MD the page didn't follow and typing stopped.)

## Finding commands and places (session 5)

57. **Insert** › **Header and footer** › **Header of this page**: the box opens in the top margin of the page you are looking at, whole on
    screen. Type something, press Enter: the pages show it. The same for **Footer of this page** on a page further down.
58. The same in a new, empty report, and from the Classic editor (it changes to the pages). **Page setup…** in the menu opens Page setup.
59. Press `Alt+Q`: the cursor is in **Search commands** at the end of the tabs. Type `foot`, press Enter: the References tab opens and the
    footnote window comes up. `Alt` alone still shows the letters on the tabs.
60. Select some words on the pages, `Alt+Q`, `bold`, Enter: the words turn bold and typing goes on in the report.
61. `Alt+Q`, `row below`, with the cursor in the text: the line is grey and says to click in a table first. Click in a table and try again: a
    row is added and the Table tab is open.
62. `Alt+Q`, `symbol`, then `columns`, then `recent`: each menu opens under its own button, also when the window is narrow and the group is
    folded into one button.
63. In the Document panel, `Alt+Q`, `delete rows`, Enter: Tables & Calc opens at the button with a blue line round it, and nothing is deleted.
64. Search for `photo`, `landscape`, `color`, `print` and `password`: Image, Page setup, Text colour, Print and Security are near the top.
    Escape leaves the box empty and goes back to where you typed.
65. `Ctrl+G`, or **Home** › **Go to**: all headings are listed with their numbers and pages. Type a page number and Enter: that page comes up
    with the cursor on it. Part of a heading's name goes to the heading. Bangla digits work too.
66. `Ctrl+G` and a number past the last page: the line is grey and says how many pages there are.
67. A report whose second section starts again at page 1 (Page setup): `Ctrl+G` and `1` lists both pages, and each goes to the right one.
68. `Ctrl+G` in the Classic editor goes to the page's first text and to a heading; in Tables & Calc it goes to the name box.
69. **Fits the screen:** at 1280 × 720 and at the window's smallest size the search box covers no tab, also with the Table tab showing and in
    each panel. When the window is narrow the box is small and widens while you type. Try the dark theme as well.
70. **Older Windows 10:** the signs on **Header and footer** and **Go to** show as signs, not as empty boxes.

## Equation buttons (session 6)

71. **First:** **Insert** › **Equation** › **Fraction**: a fraction with two small squares is drawn, the first one black. Type `a`, `Tab`, `b`: the
    drawing follows within a moment. **Done**: the equation on the page looks like the drawing.
72. Build `Tier 1 capital` over `RWA`, times 100, with **Fraction**, **Words** and **Signs**, without typing any LaTeX.
73. Try every button once: both roots, the powers, sum, product, integral, each kind of bracket, the Greek letters and the signs. Each is drawn, and
    **Done** gives the same on the page and in the PDF.
74. **Matrix**: moving over the squares marks the size; pick 2 × 3 with square brackets, and fill it with `Tab`.
75. Select part of an equation in the text, then press **Fraction**, **Root** or **Brackets**: the selected part goes inside. `Ctrl+Z` in the box
    takes it back in one step.
76. Type `x`, then **Power** › **Power**, `2`: x². On an empty line the same button gives a box for the base as well.
77. Type something wrong, such as `\fraction`: the last drawing fades and the box says what is wrong. Finish it: the drawing is back.
78. **Inline eq.** (or `$$`) in a sentence: the same buttons work, and the drawing is the smaller one of a line of text.
79. Open a report made with an earlier build: its equations look as before. Double-click one: it opens in the new box, drawn. **Done** without a
    change changes nothing.
80. A live value in an equation, such as `{{Loans[Rate]}}` over 2: the drawing shows the number.
81. `Alt+Q`, then `fraction`, `matrix` and `greek`: the equation box opens with that part or its choices. `Ctrl+Enter` finishes, `Escape` leaves.
82. **Fits the screen:** at 1280 × 720 and at the window's smallest size the whole box shows, with **Greek** and **Matrix** open, near the top and
    near the bottom of a page. Try the dark theme: the drawing stays black on white.
83. **Older Windows 10:** the signs on the buttons (ⁿ√, ⋮, α, ∑) show as signs, not as empty boxes.

## The editor kept, fewer tools, the guide (session 7)

84. **First:** **View** › **Classic editor**, close DocuGrid and start it again: it starts in the classic editor, with no error, and you can type.
85. **View** › **Pages**, close and start again: it starts on the pages, with the list of recent reports on the empty page.
86. On the pages, do something that only the classic editor can (change a contents list), so that DocuGrid switches there by itself. Close and
    start again: it still starts on the pages.
87. `DocuGrid User Guide.pdf` in the DocuGrid folder: after the cover comes a **Contents** page with the chapters and their pages. The page numbers
    are right, and a click on a line goes there.
88. **Help** (`F1`): the pages **Clean and shape data with steps** (the two editors), **How DocuGrid keeps your work safe** (What travels inside a
    report), **Let an AI agent use DocuGrid** (few tools) and **Type and format text** (the editor remembered) read well.
89. **If you use an AI app with DocuGrid:** add `"--tools", "few"` after `"mcp"` in its settings and restart it. It shows 30 DocuGrid tools. Ask it to
    make a short report, count its words and export it: counting the words has no tool of its own, and it still works.
90. Take the option out and restart: all the tools are there again.
