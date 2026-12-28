# Make tables and put them in the report

A **table** is a block of cells with a name and a header row, such as *Deposits* with the columns *Branch* and *Amount*. Once cells are a table, the report can show it, chart it and quote its numbers, and it keeps up when the numbers change.

## Make a table from cells

1. In **Tables & Calc**, drag over the cells, including the row of column names at the top.
2. On the **Insert** tab, click **Table**.
3. Type a name, such as *Deposits*, and click **Create**. Names start with an English letter and use only English letters, digits, `_` or `.`, with no spaces.

The table now shows in the **Table Navigator** with its number of rows.

## Make a table from the document

You do not have to leave the page you are writing.

1. In the Document panel, click where the table should go.
2. On the **Insert** tab, click **New table**.
3. Give it a name and a number of columns and rows, or paste cells copied from Excel into the box. Leave **The first pasted row holds the column names** ticked if it does.
4. Click **Create table**.

The table appears in the report. DocuGrid keeps it in Tables & Calc on a sheet called **Document tables**. To change its numbers, click **Open in Calc** on the table in the report; **← Back to document** brings you back.

## Put an existing table in the report

- In the Document panel, click where it should go, then on the **Insert** tab click **Table** and pick it.
- Or, in Tables & Calc, click a cell in the table and click **Insert this table in the report** on the right.

![A table from Calc shown in the report](img/doc-table.jpg)

To give it a caption, click in the table and click **Caption** on the **Table** tab.

## Change a table on the pages

Click a cell of the table in the report. The **Table** tab comes up at the end of the ribbon:

- **Rows and columns:** add a row or column beside the cell, or delete the cell's own.
- **Merge:** join the cell with the one on the right or below, or make it single cells again.
- **Fit on the page:** keep the table inside the margins, turn the page when the table is wide, or repeat the column names on each page.
- **Lines:** lines round every cell, between the rows, at the header and end, or none.
- **Open in Calc:** formulas, colours and column names are changed there.
- **Remove:** takes the table out of the report. It stays in Tables & Calc.

A right-click on the cell has most of these too. `Ctrl+Z` takes back each one.

## See where a table is used

Click a cell in a table. On the right, **Referenced By** lists every place the report uses it. Check it before you change a table, so you know what will move.

## Change a table in Tables & Calc

In **Tables & Calc**, click a cell in the table and open the **Table** tab there:

- **Rename:** gives the table a new name. Every value, table and chart in the report that uses it is renamed too, in one step that one `Ctrl+Z` takes back.
- **Resize:** adds or takes away rows and columns.
- **To range:** keeps the cells but stops them being a table. Anything in the report that used it will need fixing.
- **Delete:** deletes the table.

## Borders, colours and merged cells

Select cells in **Tables & Calc** and use the **Home** tab there. The report, the PDF and the Word copy show the same look.

- **Borders:** pick a line and a colour, then the sides. The window stays open until **Done**. For a total, use **Thin** at the **Top** and **Double** at the **Bottom**.
- **Text colour**, and **Top**, **Middle** or **Bottom** for where text stands in a tall row.
- **Merge:** **Merge and centre**, **Merge across** (each row by itself) or **Unmerge cells**. Only the first cell keeps its content. Column names can be merged with each other, but not with the rows under them.

For the light lines that every table has, click in the table on the pages and pick one under **Lines** on the **Table** tab.
