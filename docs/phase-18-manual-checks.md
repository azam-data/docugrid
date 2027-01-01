# Phase 18: checks on the owner's PC

Run these on the Windows build from the end of the phase. Use copies of your reports: a report
that uses the new pivot settings does not open in older builds.

For checks 1 to 11, type this into Excel, copy it, and paste it in the Data panel as a source called Sales:

| Region | Branch | Month | Amount |
|---|---|---|---|
| East | Gulshan | Jan | 1000 |
| East | Gulshan | Feb | 3000 |
| East | Banani | Jan | 500 |
| West | Uttara | Jan | 2000 |
| West | Uttara | Feb | 4000 |

## Totals and number formats (session 1)

1. Pick Sales and click **Pivot table**. Put Region and Branch in Rows, Month in Columns, Amount in Values. Below the
   areas are **Total rows** (Grand total row) and **Total column** (ticked). Create it: the last row and
   the last column say Total. The bottom right figure is 10,500.
2. **Edit pivot**, set **Total rows** to **Subtotals and grand total**, and save. Each region has a Total row below its branches:
   East 4,500, West 6,000.
3. **Edit pivot**, tick **Subtotals above their group**, and save. Each region's Total now stands above its branches, and
   the grand total is still last.
4. **Edit pivot**, change the summary to Average, and save. The Total for East is 1,500 (the average of its three amounts), not
   the average of the cells beside it.
5. **Edit pivot**, untick **Total column**, set **Total rows** to **No totals**, and save: no totals are left. Then Ctrl+Z
   brings them back in one step.
6. Set the summary to Sum, and beside it pick the number format **1,234.56**. Add Branch to Values (Count) with no format. Save,
   then **Send to Calc**: the sums show as 1,000.00, the counts as they are, in the Total column too. The Data
   panel still shows plain numbers.
7. Put that table in the report: the page and the PDF show the same formats.
8. Change an amount in the source, or add rows, and **Refresh all**: new rows have the format too.
9. Pick **Own code…** and type `#,##0.0`: after Send to Calc the sum 1000 shows as 1,000.0. Leave the code empty and save: you are told
   which value needs one, and nothing changes.
10. Click **Create pivot chart** with Region in Rows and Month in Columns: the chart has a bar for each month, none for Total.
11. Open **Steps Editor** on the pivot: the text has `TOTAL AS` and `WITH SUBTOTALS ON TOP`. Close it without a change, and **Edit pivot** still works.
12. Open a copy of an old report with a pivot that has a field in Columns. It looks the same, also after **Refresh all**. **Edit pivot**
    shows **No totals** and no tick at **Total column**.
13. Save a report with the new totals and open it in an older build: it is refused with a message, and nothing
    happens to the file. A report without them opens there.
14. Read **Help > Summarise with a pivot table**: does it say what you saw?
