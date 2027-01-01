# Summarise with a pivot table

A **pivot table** turns a long list into a short summary, such as total deposits by branch and month. You pick which columns go down the side, across the top, and in the middle.

## Make a pivot table

1. In the **Data Panel**, pick the source.
2. Click **Pivot table**.
3. The builder lists the source's columns. Each has four small buttons that put it in an area:
   - **R** (Rows): the labels down the side, such as *Branch*.
   - **C** (Columns): the labels across the top, such as *Month*.
   - **V** (Values): the numbers in the middle, such as *Amount*. Pick how to work them out next to the field, such as sum or count.
   - **F** (Filters): a column to limit the rows, such as only some branches. Untick the values to leave out.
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

## Close and open groups

A closed group shows only its subtotal. On the page, right-click a row of the pivot table and pick **Close group**, **Open group**, **Close all groups** or **Open all groups**. The table needs two or more fields in Rows, and **Subtotals and grand total**. The PDF and the Word copy show the groups as they are on the page, and **Undo** brings them back.

The layout and closed groups change only what the report shows. The table in Calc keeps every row and every label, so formulas and charts that read it stay right.

## A pivot chart

In the builder, click **Create pivot chart** instead of **Create pivot table** to make the pivot table and open the chart maker on it straight away. In the **Charts** panel, **+ Pivot chart** starts the same way.

## Two tables that belong together

If one source has the details (such as loans by branch) and another has more about each branch (such as its region), you can link them once on the **Combine** tab with **Relationships**. After that, pivot tables can use columns from both, and the **Columns from a linked table** step brings them in.
