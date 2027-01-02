# Summarise with a pivot table

A **pivot table** turns a long list into a short summary, such as total deposits by branch and month. You pick which columns go down the side, across the top, and in the middle.

## Make a pivot table

1. In the **Data Panel**, pick the source.
2. Click **Pivot table**.
3. The builder lists the source's columns. Each has four small buttons that put it in an area:
   - **R** (Rows): the labels down the side, such as *Branch*.
   - **C** (Columns): the labels across the top, such as *Month*.
   - **V** (Values): the numbers in the middle, such as *Amount*. Pick how to work them out next to the field, such as sum or count: see **Ways to summarise** below.
   - **F** (Filters): a column to limit the rows, such as only some branches. Untick the values to leave out.

   Next to a field in Rows or Columns you can also group it and pick its order: see **Group dates and numbers** and **Put the labels in order** below.
4. Below the areas, choose the totals:
   - **Total rows**: none, a grand total at the end, or a subtotal for each group too. **Subtotals above their group** puts each one first, before the rows that it adds up.
   - **Total column**: a last column that adds up the others. It is there when a field is in Columns.
5. With two or more fields in Rows, choose the **Layout in the report**:
   - **Tabular**: a column for each field. This is the usual one.
   - **Outline**: a column for each field, and a row of its own for each group's name.
   - **Compact**: all the labels in one column, each group's rows moved in under its name.
   - **Repeat labels in every row**: untick it to see each group's label only once.
   - **Blank line after each group** sets the groups apart.
6. Click **Create pivot table**.

![The pivot table builder with fields placed in Rows, Columns and Values](img/pivot.jpg)

The pivot table appears as a new source, such as *Pivot of Sales*. Send it to Calc to use it in the report: see [Bring in data](data-sources.md).

Next to each field in Values you can also pick a **number format**, such as *1,234* or *12.34%*, or **Own code…** to type one as in Excel. The table in Calc and the report shows the numbers that way, and keeps it when the data is refreshed. The Data Panel shows them as they are.

To change it later, pick it and click **Edit pivot**, then **Save pivot**.

## Ways to summarise

Next to each field in Values, pick how its numbers become one. Empty cells never count.

- **Sum**, **Average**, **Min**, **Max** and **Median**.
- **Count**: how many cells are filled. **Distinct count**: how many different values there are.
- **Standard deviation** and **Variance**: how far the numbers spread around their average. They treat the rows as a sample, like STDEV.S and VAR.S in Excel, so one number alone gives an empty cell.
- **Product**: the numbers multiplied together.
- **First** and **Last**: the first and the last filled value, such as the closing balance of each month. They work for text and dates too.

**First** and **Last** go by the order of the rows in the source, from top to bottom, before the pivot table sorts anything. To use another order, such as by date, add a **Sort** step to the source: rows with the same date keep the order they had. Where the source itself groups, pivots or removes duplicates, its rows are taken in the order of their columns, from left to right, unless a **Sort** step comes after. A source made with the SQL Editor needs an `ORDER BY`.

Total rows and the Total column are worked out from all their rows, not from the numbers shown. So the total of **Last** is the last value of them all, and the total of a **Standard deviation** is that of all the rows.

## Show values as shares, differences, ranks or running totals

Next to each field in Values, the **Show** list changes what its numbers say. The app works them out from the rows, so a share of an average is of the average of all the rows.

- **Share of grand total**: each number as a part of the total of everything, such as 12% of all deposits.
- **Share of row total** or **Share of column total**: as a part of its row's total, or of its column's.
- **Share of parent total**: as a part of the group it is in, such as a branch's part of its region.
- **Difference from…**: pick a field in Rows or Columns and type an item, such as *Month* and *Jan*. Each number then shows how far it is from Jan's. **% difference from…** shows it as a percentage. Jan itself, and rows where the field is added up, stay empty.
- **Rank, largest first** (or smallest first): each number's place among the rows of its group, 1 for the largest. The grand total has no place.
- **Running total in…**: pick a field in Rows or Columns, such as *Month*. Each number then adds up everything from the first month to its own, in the order in which the table shows them. Rows where that field is added up, and the Total column when the field is in Columns, stay empty. It works for a **Sum** and a **Count**, as averages and the like don't add up.

Shares show as percentages unless you pick another format. To see the amount and its share side by side, put the field in Values twice and pick **Share of grand total** for one of them. Its column is then called, for example, *Sum of Amount as share of grand total*.

## Add fields of your own

Under **Calculated fields** you can add a field that the source doesn't have, such as a profit or a margin.

1. Type a name, such as *Profit*, and a formula, such as *Sales - Cost*. **Put in a field…** writes a field's name for you.
2. Click **Add**. The new field goes in Values, where you can pick its number format and how it is shown, like any other.

A column in a formula stands for its **sum**, as in Excel. So *Margin = (Sales - Cost) / Sales* is the whole profit by the whole sales in each row, and in each total too. It is never the sum or the average of the margins above it.

- A formula can use `+ - * /` and brackets, numbers, and ABS, ROUND, FLOOR, CEIL, COALESCE and IF, such as *IF(Sales > 0, Cost / Sales, 0)*.
- It can name another calculated field: *Margin = Profit / Sales*.
- Names with spaces can stand as they are. Put a name with signs in it in square brackets, such as *[Cost (BDT)]*.
- An empty cell counts as 0 when another column of the formula has a number. Where you divide by 0, or nothing is there to add up, the cell stays empty.
- **Running total** works for a field that adds up, such as *Sales - Cost*, and not for one such as a margin.

To change a formula, click **✎** next to it, type the new one and click **Add**. To work something out for each row first, such as price times quantity, add a calculated column to the source instead.

## Group dates and numbers

Next to a date in Rows or Columns, pick how to put its dates together: **Year**, **Quarter** (*2026 Q1*), **Month** (*Jan 2026*), **Month, all years** (*Jan*, with every January together), **Week** (shown by its first day, a Sunday) or **Day**. To compare the years month by month, put the date in Columns by **Year**, and the same date in Rows by **Month, all years**: add it once in each, and group the first before you add the second.

Next to a number, pick **In ranges of…** and type either:

- The size of each range, such as *100000* or *1 lakh*: the labels are then *0 to 100,000*, *100,000 to 200,000* and so on.
- The numbers between the ranges, such as *0, 100000, 500000*: the labels are then *Below 0*, *0 to 100,000*, *100,000 to 500,000* and *500,000 and above*.

A number is in the range that starts with it, so 100,000 is in *100,000 to 200,000*. Dates that are only text work when they are written as *2026-01-31*.

## Put the labels in order

Labels go by name, numbers by size and dates by time. Names of months, such as *Jan*, *January 2026* or *জানুয়ারি*, go by the calendar when everything in the field is a month. A pivot table made before this version keeps its old order until you save it again with **Edit pivot**.

Next to a field in Rows or Columns, the list **In order** changes that:

- **Last to first** turns the order round.
- For a field in Rows, **Sum of Amount, largest first** (or smallest first) puts the largest branch at the top. With two or more fields in Rows, each goes in order within its group. Every subtotal stays with its group, and the grand total stays last.

A running total follows the order that the table shows.

## Keep only some labels

Under **Keep only**, pick a field and a test, type the number or text, and click **Add**. You can add more than one; a label must pass them all.

- **Top** or **bottom**: such as the 10 branches with the largest **Sum of Amount**. With a field before it in Rows, it is the top 10 of each group. Two with the same amount share a place, so you can get one more.
- **Where a value…**: such as the branches where **Sum of Amount** is more than 1,000,000. A group with nothing left goes too.
- **By its label…**: such as the branches whose name begins with *Dh*, or the dates from *2026-01-01*. It works for every column of the source, also one that isn't in the table.

**Top**, **bottom** and **where a value** leave labels out after everything is added up. So the totals, and the shares of a total, still count what you no longer see. Say so in the report, so that readers don't look for a mistake. **By its label** and **Filters** leave rows out before, so the totals don't count them.

## Close and open groups

A closed group shows only its subtotal. On the page, right-click a row of the pivot table and pick **Close group**, **Open group**, **Close all groups** or **Open all groups**. The table needs two or more fields in Rows, and **Subtotals and grand total**. The PDF and the Word copy show the groups as they are on the page, and **Undo** brings them back.

The layout and closed groups change only what the report shows. The table in Calc keeps every row and every label, so formulas and charts that read it stay right.

## See the rows behind a figure

Double-click a figure of the pivot table, on the page or in Tables & Calc, to see the rows that it was worked out from. On the page you can also right-click it and pick **Show the rows behind this figure**. It works for subtotals, totals and the **Total** column too.

The window shows what the figure is and what the rows come to. You can only look at the rows there. They come 100 at a time, and the figure counts all of them.

- When the figure is shown as a share, a difference, a rank or a running total, the rows are those of the plain value behind it, and the window says so.
- When it adds up a linked table, you see that table's rows, such as the loans of a branch. **Rows of** changes to the other table.
- When the data changed after the last refresh, the window says what the report still shows.

To type over a cell of a pivot table, press `F2` in Tables & Calc, or `F2` or a letter on the page. A refresh puts the pivot table's own figure back.

## A pivot chart

In the builder, click **Create pivot chart** instead of **Create pivot table** to make the pivot table and open the chart maker on it straight away. In the **Charts** panel, **+ Pivot chart** starts the same way.

## Two tables that belong together

If one source has the details (such as loans by branch) and another has more about each branch (such as its region), you can link them once on the **Combine** tab with **Relationships**. After that, pivot tables can use columns from both, and the **Columns from a linked table** step brings them in.

- **Further away:** if Loans is linked to Branches, and Branches to Regions, a pivot table on Loans can use the columns of Regions too. When there are two ways to a table, each column says which way it goes, such as **Region via Seller**.
- **Targets and other figures that are there once for each branch:** make the pivot table on the table of branches, not on the loans. Its **Values** can use the amounts of the loans, which are added up for each branch first, so targets and amounts are both right in every total. These columns go in **Values** only.
- **Charts:** **+ Chart** lists the columns of linked tables under the table's own. Saving such a chart makes a Data view with those columns, which the chart reads.
