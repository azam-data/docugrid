# Phase MD: checks on the owner's PC

Run these on the Windows build at the end of the phase. Items are added by
each session.

## The file format (session 1)

There is nothing new to see until the Documents panel (session 3). These make
sure that reports made before still work.

1. Open a report saved by an earlier DocuGrid. It opens as before, with its
   comments, tracked changes, tables, charts and pictures.
2. Change a word, save, close and open it again. The change is there.
3. Open that saved file in the earlier DocuGrid. It still opens there.
4. Open a report that has earlier versions. The list shows them all; compare
   one, then go back to it. The report is as it was then, tables too.
5. Turn on keeping a version with each save, change a word and save. One new
   version is on the list.
6. Rename a table in Tables & Calc that the report uses. The report follows.
   Undo, then redo: the report follows both times.
7. Open a protected report with its passphrase, save it, and open it again.

## Document settings (session 2)

Until the Documents panel is there, one document is enough: its numbers change
with its settings.

8. **File** › **Document settings…** offers Period. Type `Q4 2026` as its value and
   save. Undo takes it away, Redo brings it back.
9. In the text, insert a live value: **Settings** is on top of the list. Pick Period:
   the text shows Q4 2026. Change the setting: the text follows.
10. Add a number and a date in the window. The date shows as 31 December 2026 in
    the text. A letter in the number is refused with a message.
11. In Calc, type `=Settings[Period]` in a cell, and a SUMIFS on a table with a Period
    column that uses it. Both follow a change of the setting.
12. In the Data Panel, add a table with a Period column (paste one with Q3 and Q4 rows).
    Add **Filter rows**: Period = **Setting: Period**. The preview shows that period's rows.
13. Send it to Calc, make a chart of it, and put both in the report. Change the setting:
    the table, the chart and the pages show the other period's numbers.
14. Make a pivot table with Period in **Filters** and pick **Setting: Period** there. Edit it
    again: the choice is still there. It follows the setting as well.
15. Remove the setting: the list of problems names the views that read it, and the PDF
    export is refused until it is back. The window shows it as not set in this document.
16. Save, close and open the report: the same numbers, without a refresh.

## The Documents panel (session 3)

17. Open a report with a few pages. **View** › **Documents** shows the panel left of the outline, with one
    group and the report in it. **File** › **Documents in this file** does the same.
18. **+ New** › **Empty document…**: title `October`, group **New group…**. The new document opens, and the top
    bar shows its name after the file's.
19. Right-click **New group** › **Rename…**: `Monthly report`.
20. Type a line in October. Click the first report: it comes back at once, with the cursor where it was.
    Click October: the line is there. Undo works on the open document only.
21. **Duplicate** October. The copy opens, called `October (copy)`. Press `F2` on it in the list and
    call it `November`. Change its text: October stays as it was.
22. Drag November onto the first group, then between two documents: a line shows where it will go. `Esc`
    during a drag stops it. **Alt+Shift+Up** and **Down** move the document that has the focus.
23. Move a group up and down from its menu. Fold it with a click on its name.
24. **Move to group…** offers the groups there are.
25. Delete November: it goes without a question, and the foot of the panel offers **Bring it back**. Press it:
    November is where it was, and its undo still works.
26. Delete a document, save, then bring it back and save again. Close and open the file: it is there.
27. Delete the group with the open document in it: the next document opens. Bring it back.
28. With one document left, **Delete** is greyed.
29. Keep a version of October (**File** › **Version history…**). The other document's list doesn't show it. Delete
    October and bring it back: the version is there.
30. Set Period to `Oct` in October and to `Nov` in November (**Document settings…** in each one's menu). A table
    made from a view that reads it (items 12 and 13) shows each one's own numbers when you go from one to the other.
31. **+ New** › **From a template…** › Quarterly report. It joins the file, with its tables in Tables & Calc and its
    cover, contents and pages; its fonts are your report's.
32. Add the same template again. No second set of tables comes with it; a changed figure in Deposits shows in
    both reports.
33. Add the Formal letter to the same file: its page has its own logo and margins, and the reports
    beside it haven't changed.
34. In Tables & Calc, Undo after item 33 or 31 takes the template's tables away, and Redo brings them back.
    **Refresh** gives the same pivot numbers.
35. Save, close and open the file: the panel opens by itself, with the document that was open last.
36. In a report of 100 pages or more with a short second document, go from one to the other: the second shows
    at once, the long one within a few seconds, and typing in either is as fast as before.
37. Drag a block in the **outline** to another place. If nothing moves, tell me: it is an older feature that may never
    have worked on Windows.

## A look of its own for each document (session 4)

38. In a file with one document, **Layout** › **Report look** asks nothing about where the change goes.
39. Add a second document, October. **Report look** now starts with **Change it for**: the whole file, or only
    this document. Make the text 13 points for October alone: only October changes. The other document stays as it was.
40. Open the window again in October: it starts at **Only this document** and says that the text size is its own.
41. In the other document, change the heading colour for the whole file. October's headings change too, and its text
    stays at 13 points.
42. In October, **Back to the file's look**: the text is as in the other document. **Undo** brings the 13 points back.
43. Home › **Styles…**: make a style called Key, bold, and use it in both documents. In October, **Change…** ›
    **Only this document**, take bold off and make it green. The other document's Key stays bold. The list says
    **changed here** in October.
44. Change Key's space above for the whole file, from the other document. October's Key gets it, and stays green.
45. In that window, change the size, then go from **The whole file** to **Only this document**: the size you typed
    stays, and the rest shows as October has it.
46. Pick another **Document font** in the ribbon: a small menu asks what it is for. `Esc` leaves the font as it was.
    **Layout** › **Hyphenation** asks the same.
47. Export October to PDF and to Word: both have October's sizes, colours and styles. Open the Word copy in Word.
48. Duplicate October: the copy has the same look. Save, close and open the file: all looks are as you left them.
49. **Layout** › **Page setup** says that the change is for the file's other documents too.

## A group as one file (session 5)

50. In a file with one document and no Calc table, **Publish** has no **What to export**. Add a second document with a heading, a table
    and a footnote: the list is there, with the open document chosen.
51. In the Documents panel, open a group's menu and pick **Export as one file…**: Publish opens with that group chosen.
52. Type a title, tick the cover and the contents list, leave the numbers at **Start again in each document** and export
    the PDF. The file has the cover, the list and all the documents in the panel's order. Each document's pages, tables
    and figures start at 1, and "page of pages" counts its own pages.
53. The numbers in the group's contents list are the pages of the PDF as your PDF reader counts them. Click an entry: it
    goes there. The bookmarks have each document, with its headings under it.
54. Export again with **Run on through the group**: page, table, figure and heading numbers go on from one document to the
    next, and the contents list has the headings too, with the numbers printed on the pages.
55. Give the two documents another period (items 12 and 13), and one of them larger text (item 39). In the group's PDF each
    has its own numbers and size. The open document is as it was before the export.
56. Break a reference in the document that isn't open and export the group: it is stopped, and the message names that
    document.
57. Print two pages of the group's PDF from your PDF reader, sign and scan them, and check them in the **Sign-Back
    Studio** with that one PDF: pages from two documents go together, and the signed copy verifies.
58. Export the group as a Word copy, both ways. In Word, answer Yes when it asks to update the fields: the group's list
    has the documents, and each document's own list only its own headings. Page, table, figure and footnote numbers are as
    in the PDF; look at the first footnote of the second document above all.
59. In that file, the second document with its larger text has styles such as "heading 1 (2)". Change one: only that
    document changes.
60. A group of ten or more documents, or two of 100 pages each, exports without an error. Tell me how long it takes.

## Printing from the app (session 6)

Real printing was never tried on the cloud machine: there it went to a stand-in printer that drew the pages. Use a
real printer for these, or **Microsoft Print to PDF** where a line says so.

61. **File › Print…** opens Windows' own print dialog over DocuGrid, with your printers, **All** pages and 1 copy.
    Cancel: nothing is printed and the status line under the buttons is empty.
62. Print the open document on paper. The pages are as in the exported PDF: same size, nothing cut off but what is very
    near the edge, text sharp. The status line says how many pages went to which printer.
63. Choose **Pages** `1, 3-4` with 2 copies and **Collate** ticked: 1 3 4, 1 3 4 come out. Untick **Collate**: 1 1, 3 3, 4 4.
64. Ask for pages past the last one (say `2-99` in a 5-page report): pages 2 to 5 print, and a line says those after the
    last weren't printed.
65. A report with a landscape section: its pages print turned on the paper, the others upright. Try with **Microsoft
    Print to PDF** too and open the file it makes.
66. An A5 report on A4 paper prints at its own size in the middle of the sheet; an A3 report on A4 is made smaller to fit.
67. In a file with two documents, open a group's menu in the Documents panel and pick **Print…**: Publish opens with that
    group chosen and the dialog comes up. The group prints as its one PDF would be (cover, contents and numbering as you
    set them in Publish).
68. In Publish, **Print…** follows the choices there: the group, the sign-back marks and **Show them in the PDF** for
    tracked changes. The layer boxes don't matter: every layer prints.
69. Print 20 pages or more: you can keep typing while they go to the printer, and the printer's own queue shows the job
    with the report's (or group's) title.
70. Turn the printer off (or pause it) and print: DocuGrid says the printer didn't take the document or a page, and
    doesn't hang. Turn it on again: nothing half-printed comes out later.
71. A printer with 600 or 1200 dpi: print a page with small text and a chart, and say if it looks less sharp than
    printing the exported PDF from Foxit.
72. Corner marks: print a page with the sign-back marks on, sign it, scan it, and check it in the **Sign-Back Studio**
    against a PDF you export with the same choices. Tell me whether it is found.

## Mail merge (session 7)

73. **File › Mail merge…** in a report without a Calc table opens Publish and says to make a table first.
74. Make a table `Branches` with the columns Branch, Manager, Limit (Tk) and Due, three rows of figures and an empty row.
    Format Limit with thousands separators and Due as a date. **File › Mail merge…**: Publish has **A copy for each row of
    a table** chosen, with that table.
75. **Add them as settings**: the line says that each copy has its own Branch, Manager, Limit (Tk) and Due. **File ›
    Document settings…** has them with the first row's values: Limit Tk as text with its commas, Due as a date. One
    **Undo** takes them all away; **Redo** brings them back.
76. Write a letter with `Settings[Branch]`, `Settings[Manager]`, `Settings[Limit Tk]` and `Settings[Due]` as live values.
    In Publish, choose another row under **Show the copy for**: the page shows that row's values. The document and its
    settings still have the first row's.
77. Export the PDF with **A file for each row** and the name `Letter`: three files, *Letter - Dhaka.pdf* and so on, each
    with its own values. There is none for the empty row. Export again to the same place: the new ones get (2) in their names.
78. Export **One file with all the copies**: each copy starts at page 1, "page of pages" counts its own pages, and the
    bookmarks have the rows' names. With a logo in the header, the file isn't much larger than one letter's times three.
79. Both ways again as a Word copy. Open them in Word: the values, the logo and the page numbers are right.
80. **Print…** sends all the copies as one job (try **Microsoft Print to PDF** first).
81. With the data engine (this ran only with a stand-in for it): give a Data view a **Filter rows** step on **Setting:
    Branch**, send it to Calc, put its table and a chart of it in the letter, and merge. Each copy has its own branch's rows,
    and the open document's table and chart are as they were afterwards.
82. Clear one Due cell and export: it stops before asking where to save, and names the row and the column.
83. A table of 100 rows or more, as separate files and as one file: tell me how long each takes, and whether you can go on
    typing. A table of more than 500 rows is refused with a message.
84. Name a row `A/B: C?` or in Bangla: the file is made, with `_` for the signs that Windows doesn't allow.
85. **Help** (F1) has two new pages, **Keep several documents in one file** and **Make a letter for each row of a table**,
    and **Export or print a report** has the printing. Follow one of them step by step: is anything unclear?
