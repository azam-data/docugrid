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
