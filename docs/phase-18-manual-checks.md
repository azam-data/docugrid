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

## Layouts, groups and rounding (session 2)

For checks 15 to 23, use the pivot table of check 2 (Region and Branch in Rows, Amount in Values, nothing in Columns,
**Subtotals and grand total**, subtotals below). **Send to Calc**, then put that table in the report.

15. **Edit pivot**: below the totals is **Layout in the report**, set to **Tabular**, with **Repeat labels in every row** ticked. Cancel:
    the table on the page looks as it did in the last build.
16. Set the layout to **Compact** and save. The page shows one label column, "Region / Branch", with each region in bold, its
    branches moved in below it, and "East Total" after them. The table in **Tables & Calc** still has every row with both labels.
17. Set it to **Outline**: two label columns, and a row of its own for each region's name.
18. Set it to **Tabular**, untick **Repeat labels in every row**, and tick **Blank line after each group**: East stands once, and an
    empty line follows its total. No empty line in Calc.
19. Right-click a branch of East on the page and pick **Close group East**: only East's total is left. Right-click it again:
    **Open group East** brings the branches back. Try **Close all groups** and **Open all groups** too.
20. Close East, then press Ctrl+Z once: it is open again. Ctrl+Y closes it.
21. With East closed and the Compact layout, make the PDF and the Word copy: both look like the page. In Word the branches are moved in
    with an indent, not with spaces.
22. Make a pivot chart from the same pivot table, and a formula in Calc that adds up its Amount column. Change the layout and close a
    group: neither changes.
23. Change an amount in the source and **Refresh all**: the layout and the closed group stay, and the figures are new.
24. In the Compact layout, click a branch's amount on the page: the box that opens shows that branch's amount, not another row's.
25. In Calc, type 105.25, -105.25, 2.5 and 1.005, and give them one, one, no and two decimals: they show as 105.3,
    -105.3, 3 and 1.01. Click each: the formula bar still has what you typed.
26. Put the 105.25 cell in the text as a live value, and in a table: the page, the PDF and the Word copy say 105.3.
27. Make a bar chart with data labels of 105.25 and 20.35: the labels say 105.3 and 20.4.
28. Open a copy of an old report and look for figures that end in a 5 in Calc's formula bar: their last shown digit can be one higher
    than in the old PDF. Nothing else differs.
29. Read **Help > Summarise with a pivot table**, "Close and open groups": does it say what you saw?

## Show values as (session 3)

Use the Sales source from checks 1 to 11.

30. Make a pivot table with Region in Rows, Month in Columns, and Amount in Values twice. Beside the second, set **Show** to
    **Share of grand total**. Keep **Grand total row** and **Total column**. Create it and **Send to Calc**. The second set of
    columns is called "... · Sum of Amount as share of grand total" and shows percentages: East Jan 14.29%, East Feb 28.57%,
    East Total 42.86%, West Total 57.14%, and 100.00% at the bottom right.
31. **Edit pivot**, set it to **Share of row total**: East Jan 33.33%, East Feb 66.67%, each Total 100.00%.
32. Set it to **Share of column total**: East Jan 42.86%, West Jan 57.14%, the Total row 100.00% in each column.
33. Set it to **Difference from…**, pick Month, and type Jan (the box lists Feb and Jan). Save: the Feb column says 1500 for
    East, 2000 for West and 3500 in the Total row; the Jan column and the Total column are empty.
34. Set it to **% difference from…** with Month and Jan: Feb says 100.00% for East and West.
35. Type Mar as the item and save: a message says there is no item of Month called Mar and lists Feb and Jan. Nothing changes.
36. Remove Month from Columns, put Branch in Rows after Region, and pick **Subtotals and grand total**. Set the second value to
    **Share of parent total**: Gulshan 88.89%, Banani 11.11%, East Total 42.86%, Uttara 100.00%, West Total 57.14%, the grand
    total 100.00%.
37. Set it to **Rank, largest first**: Gulshan 1, Banani 2, East Total 2, Uttara 1, West Total 1, the grand total empty. **Rank,
    smallest first** turns East's two round.
38. Pick a number format beside a share, such as **1,234.56**: Gulshan shows 0.89, not 88.89%.
39. Press Ctrl+Z: the pivot table is as it was before the last save, in one step.
40. Change an amount in Sales and **Refresh all**: the shares and ranks are worked out again.
41. With shares and the Compact layout, make the PDF and the Word copy: both show the same percentages as the page.
42. Open the pivot's steps in the Steps Editor: the summary says SHOW SHARE OF PARENT TOTAL (or what you picked). Save without a
    change: the figures stay.
43. Open a copy of an older report with a pivot table: it looks as before, and **Edit pivot** shows **Show: as they are**.
44. Read **Help > Summarise with a pivot table**, "Show values as shares, differences or ranks": does it say what you saw?


## Running totals and new summaries (session 4)

Use the Sales source from checks 1 to 11, with its first amounts.

45. Make a pivot table with Region in Rows, Month in Columns, and Amount in Values. Beside it set **Show** to **Running total
    in…**: a second list appears and says Month. Create it. (Since session 5 Jan comes first: East 1500 then
    4500, West 2000 then 6000, the Total row 3500 then 10500.) The Total column is empty.
46. **Edit pivot**, take Month out of Columns, put Branch in Rows after Region, pick **Subtotals and grand total**, and pick
    Branch in the second list. Save: Banani 500, Gulshan 4500, East Total empty, Uttara 6000.
47. Pick Region in the second list and save: East Total 4500 and West Total 10500.
48. Set its summary to Average and save: a message says that it can't be a running total and to use Sum or Count. Nothing
    changes.
49. Make a pivot table with Region in Rows and Amount in Values five times: **First**, **Last**, **Product**, **Variance** and
    **Standard deviation**. East: 1000, 500, 1500000000, 1750000, 1322.88 (with more decimals). West: 2000, 4000, 8000000,
    2000000, 1414.21. The Total row: First 1000, Last 4000.
50. In Excel, type East's three amounts and try STDEV.S and VAR.S on them: the same figures.
51. Put Branch in Rows in place of Region: Banani has one amount, so its Variance and Standard deviation are empty.
52. Put Region back. On Sales, add a **Sort** step by Amount, largest first. The pivot table now says First 3000 and Last 500 for
    East, 4000 and 2000 for West. Remove the step: the figures of check 49 are back.
53. Put Month in Values with **First**: it says Jan for both regions.
54. **Send to Calc** and put the table in the report: the page, the PDF and the Word copy show the same figures.
55. Change an amount in Sales and **Refresh all**: the running totals and the new summaries follow.
56. Open the steps of a running total in the Steps Editor: the summary says SHOW RUNNING TOTAL IN Region. Save without a change:
    the figures stay.
57. Press Ctrl+Z after a **Save pivot**: the pivot table is as it was, in one step.
58. With a larger source (10,000 rows or more, such as a CSV of transactions), make a pivot table with **Last** of a balance.
    Refresh it five times: the figures never change, and they match the last row of each group in the file.
59. Read **Help > Summarise with a pivot table**, "Ways to summarise" and "Running total in…": does it say what you saw?


## Month order, grouping, sorting and conditions (session 5)

Use the Sales source from checks 1 to 11 for 60 to 72. Checks 60, 62, 66, 69 and 73 first. In the checks above, Jan now stands before Feb.

60. Open a copy of an older report with a pivot table that has months written as Jan, Feb. It looks as before. Press **Refresh all**: it still does.
    Now **Edit pivot** and **Save pivot**: the months go Jan, Feb, Mar. Press Ctrl+Z: the old order is back.
61. Make a pivot table with Month in Rows and Amount in Values: Jan comes before Feb. Move Month to Columns: the same.
62. With Month in Columns, set **Show** to **Running total in…** Month: the amounts add up from Jan on.
63. Try names such as January, Feb 2026 and Dec 2025, or জানুয়ারি and ফেব্রুয়ারি, in a small pasted table: they go by the calendar, Dec 2025 first.
64. Paste a table with a column of dates and one of amounts, over two years or more. Put the date in Rows: a list beside it says **Each date**. Pick
    **Month**: the labels say Jan 2026 and so on, in order. Try **Year**, **Quarter**, **Week** and **Day** too. A week is named by its Sunday.
65. Put the date in Rows by **Month, all years**, then add the date to Columns and group it by **Year**: the years stand side by side.
66. Put an amount in Rows and pick **In ranges of…**. Type *1 lakh* and press Tab. Create: the labels say 0 to 100,000, 100,000 to 200,000, in order of
    size. Type *0, 100000, 500000* in its place: Below 0 (if any), 0 to 100,000, 100,000 to 500,000, 500,000 and above.
67. Put a field with numbers such as branch codes 9, 10 and 11 in Rows with a grand total: 9 comes before 10.
68. Put Region and Branch in Rows with **Subtotals and grand total**. Beside each pick **Sum of Amount, largest first**: West before East, and in East
    Gulshan before Banani. Each subtotal is still the last of its group and the grand total the last of all. Try it with **Subtotals above their group**,
    the Compact layout and a closed group too.
69. Under **Keep only** pick Branch, **top**, type 1 and click **Add**. Save: one branch for each region is left. The totals are as before, and a message
    says that they still count everything.
70. Take it off with ✕ and add Branch, **where a value…**, Sum of Amount, **is more than**, 5000. Only Uttara is left; East is gone with its subtotal.
71. Take it off and add Branch, **by its label…**, **begins with**, G. Save: only Gulshan is left, and now the totals count only it.
72. Type a word where a number belongs (top *many*) and save: a message says what to write, and nothing changes.
73. **Send to Calc** and put such a table in the report: the page, the PDF and the Word copy have the same rows in the same order. Change an amount in
    Sales so that another branch is the largest, and **Refresh all**: the order follows.
74. **Edit pivot** again: the groupings, orders and conditions are as you left them. Press Ctrl+Z after a save: one step takes it all back.
75. Open the pivot's steps in the Steps Editor: they say ORDER and KEEP. Save without a change: the figures stay.
76. Is the builder window easy to use on your screen with the new lists, or too crowded?
77. Read **Help > Summarise with a pivot table**, from "Group dates and numbers" to "Keep only some labels": does it say what you saw?
