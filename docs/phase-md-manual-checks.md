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
