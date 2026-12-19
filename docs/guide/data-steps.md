# Clean and shape data with steps

Data rarely comes ready to use. In the Data Panel you fix it with **Applied Steps**: a list of small changes, such as "keep only Dhaka rows" or "sort by amount", done in order. The original file is never changed. Each time the data is read again, the same steps run again, so next month's file comes out shaped the same way.

## Add a step

1. Pick the source on the left.
2. On the right, open **+ Add a step…** and pick what to do, or use the buttons on the **Transform** and **Combine** tabs of the ribbon.
3. Fill in the small form, for example the column to sort by.
4. Click **Add step**. The rows in the middle change at once.

![Applied Steps on the right, with the rows after the steps in the middle](img/data-steps.jpg)

## The steps you will use most

- **Filter rows:** keep only the rows you want, such as one branch or amounts above a limit.
- **Keep columns** or **Remove columns:** drop columns you do not need.
- **Rename a column:** give a column a clearer name.
- **Sort:** put rows in order; tick **Largest first** in the form to turn it round.
- **Group and summarise:** add up, count or average by a column, such as total deposits per branch. This turns thousands of rows into a short table.
- **Add a calculated column:** work out a new column from others, such as a rate.
- **Remove duplicate rows**, **Fill down** (fill empty cells from the row above) and **Replace values**.
- **Merge with another source:** bring in columns from another source where a column matches, such as a region for each branch. The step says how many rows matched, so you can see at once if some did not.
- **Append another source:** add the rows of another source with the same columns, such as this month after last month.
- **Running total, rank…:** running totals, ranks and each row's share of the total.

## Change, switch off or move a step

Hold the mouse over a step to see its buttons:

- **Edit this step:** opens its form again. Click **Save step** when done.
- **Switch off** and **Switch on:** see the data without the step, without deleting it.
- **Move up** and **Move down:** change the order.
- **✕ Remove this step:** deletes it.

Click a step to see the rows as they were at that point. **Show all steps** goes back to the end.

> The **Steps Editor** on the **Editors** tab shows all the steps as text, for people who like to edit that way. The **SQL Editor** there runs SQL queries over your sources. Neither can read files or change anything outside the report.
