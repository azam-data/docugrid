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
