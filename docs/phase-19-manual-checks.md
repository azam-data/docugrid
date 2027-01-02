# Phase 19: checks on a Windows PC

For the owner, after the phase's build. Each takes a minute or less. Use any report with a table of
at least a text column and two number columns; the numbers below use this one, pasted into the report:

| Branch | Month | Sales | Cost |
|---|---|---|---|
| Dhaka | Jan | 100 | 50 |
| Dhaka | Feb | 300 | 90 |
| Sylhet | Jan | 400 | 300 |

## Session 1: calculated fields

1. **Data Panel**, pick the table, **Pivot table**. Put Branch in Rows. Under **Calculated fields** type *Profit* and
   *Sales - Cost*, click **Add**. Profit shows in the list, under **Fields**, and in Values.
2. Add *Margin* with *Profit / Sales*. Use **Put in a field…** for both names: each lands where the cursor is.
3. Create the pivot table with a grand total. Dhaka: 260 and 0.65. Sylhet: 100 and 0.25. Total: 360 and **0.45**
   (not 0.90, and not the average).
4. **Edit pivot**: both formulas are there. Give Margin the format *12.34%*, save, **Send to Calc**: it shows 45.00% in the total.
5. Edit again: in the Margin row click **✎**, change it to *ROUND(Profit / Sales, 1)*, **Add**, save. The total is now 0.5.
   **Undo** brings the old one back in one step.
6. Put Month in Columns with a **Total column**: Sylhet has an empty cell in Feb, no error.
7. Show Profit as **Share of grand total**, then as **Running total in** Branch: both work. Margin as a running total is
   refused in words that say why.
8. Order Branch by Margin, and **Keep only** the top 1 by Margin: Dhaka stays, and the total is still 0.45.
9. Type a wrong name, *Sales - Costs*, **Add**, save: it is refused, and the message lists the columns with numbers. Nothing changed.
10. Leave something typed in the formula box without **Add** and save: you are told to press Add.
11. Remove Profit with **✕** while Margin still names it, and save: refused, with the reason.
12. In **Applied Steps**, open the **Steps Editor** for this pivot: the line has `CALCULATE Profit = Sales - Cost`. Save it
    without a change: nothing breaks.
13. A pivot chart of Profit by Branch draws, and follows when you change the formula.
14. Save the report, close it and open it again: the pivot table, its formulas and its figures are as before.
15. An older report with a pivot table opens, and **Edit pivot** and **Refresh all** work as before.
16. The window at a small size (1366 by 768): the formula row stays readable and its buttons can be reached.

## Session 2: tables further away, and targets

Paste these four in the **Data Panel** (**Paste data**), each with its name:

```text
Deals
Buyer	Amount
p1	10
p1	20
p2	5
p3	40
p9	99
```

```text
People
Id	Person	Office
p1	Asha	b1
p2	Rafi	b1
p3	Mina	b2
```

```text
Offices
Code	Region	Target
b1	East	100
b2	East	50
b3	West	30
```

```text
Visits
Office	Visitors
b1	7
b3	2
b3	1
```

17. **Combine > Relationships**: link Deals.Buyer to People.Id, People.Office to Offices.Code, and Visits.Office to Offices.Code, all One to many.
18. **Pivot table** on Deals: Fields has **From People (linked)** and **From Offices, through People (linked)**. Put Region in Rows, Amount in
    Values: East 75, an empty label with 99 (p9 is nobody), Total 174.
19. Add Target to Values and save: a message says that it is added once for each row, and to make the pivot table on Offices.
20. **Pivot table** on Offices: **From People**, **From Visits** and **From Deals, through People** say *summed up first* and have only
    a **Values** button. Put Region and Code in Rows; Target, Amount and Visitors in Values; subtotals. East: 150, 75, 7.
    Total: **180, 75, 10**. A message says that 1 row of Deals matches no row of People.
21. Add Amount again as **Count**, and a calculated field *Reached* = *Amount / Target*: Count is 4 in the total, Reached 0.5 for East.
22. In that pivot the summary list of Amount has Sum, Count, Min and Max only.
23. **Send to Calc**, change a deal's amount in the source (or paste the data anew), **Refresh all**: the figures follow.
24. Paste the row *b1, East, 1* under Offices a second time and refresh: the pivot is refused in words that name Offices and Code, and the
    table in the report keeps its figures. Take the row out again: it refreshes.
25. Add a column *Seller* to Deals (p3, p3, p1, p1, p1) and link it to People.Id. In a new pivot on Deals the columns of Offices are there
    twice: **through Buyer and Office**, **through Seller and Office**. The pivot of check 18, opened with **Edit pivot**, still says Region and
    keeps its figures when saved.
26. **+ Chart** with Offices as the source: Labels and Values list the linked columns under headings. Region as the labels, Target and Amount as
    values: the preview draws. Insert it: a message names the new Data view **Offices with Amount**. **Undo** takes back both.
27. **Edit chart** on that chart: its columns are ticked as you left them.
28. The **Steps Editor** on the pivot of check 18 shows `RELATED link1 THEN link2 TAKE Region;`. Save without a change: nothing breaks.
29. Removing a link that one of these uses is refused, with the name of the view.
30. Save the report, close it and open it again: links, pivots and the chart are as before. An older report with a linked pivot opens, and
    **Edit pivot** and **Refresh all** give the same figures as before.

## Session 3: the rows behind a figure

Use a pivot table in the report with **Region** and **Branch** in Rows, **Month** in Columns, **Sum of Amount** in Values, subtotals and a
Total column, sent to Calc and put on a page.

31. Double-click a figure on the page: **Rows behind ...** opens with the figure in words, its value and its rows. Add the amounts of the rows up:
    they come to the figure.
32. The same for a subtotal, the grand total and the **Total** column.
33. Double-click the same figures in Tables & Calc: the same window.
34. Double-click a label on the page: the box opens, as before. Double-click a figure of an ordinary table: the box opens too.
35. Click a figure on the page and press F2, then Escape; type a letter, then Escape. Both open the box and change nothing. In Calc, F2 edits.
36. Right-click a figure on the page: **Show the rows behind this figure** is the first choice. On a label it isn't there.
37. Close the window with **Close** and with Escape: you can go on typing where you were.
38. Show the value as **share of grand total** and refresh. The window says that the rows are of the value behind the share, and gives it.
39. **Keep only** the top 1 branch and refresh. The grand total's rows still have the other branches, and the window says so.
40. Put **Date by month** in Rows: a month's figure shows only the rows of that month.
41. A calculated field (**Margin = Profit / Sales**): the window gives the sums that it is made from.
42. The pivot table of check 20 (targets by branch with amounts of the loans): a figure of **Amount** shows the loans. **Rows of** changes to the branches
    and back.
43. A figure with more than 100 rows behind it: **Next** and **Previous** work, and the window says which rows are shown and how many there are.
44. Change an amount in the source, don't refresh, and double-click the figure: the window has the new value and says what the report still shows.
45. Close a group, or use the compact form: a double-click finds the right figure.
46. Open a report from someone else with a linked file that isn't allowed yet: a double-click says that the file isn't trusted, and reads nothing.
