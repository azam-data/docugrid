# Work with cells in Tables & Calc

**Tables & Calc** is DocuGrid's spreadsheet. It works like Excel: a grid of cells in rows (1, 2, 3…) and columns (A, B, C…). Open it from the second icon on the left strip.

![Tables & Calc: the Table Navigator on the left, the grid in the middle, and Referenced By on the right](img/calc.jpg)

## Type in cells

1. Click a cell. Its address, such as **B3**, shows in the box at the top left (the name box).
2. Type a number or some words. Press `Enter` to go down a row, or `Tab` to go right.
3. To change a cell, click it and type in the long box at the top (the formula bar), then press `Enter`.

To bring in cells from Excel, copy them in Excel, click the top-left cell here and press `Ctrl+V`.

## Copy, cut and paste cells

Copy with `Ctrl+C` or cut with `Ctrl+X`, click the first cell of the new place and press `Ctrl+V`. Formulas come along, and copied ones point at the cells beside their new place, as in Excel. **Paste** on the **Home** tab (`Ctrl+Alt+V`) can paste only the formulas, the values or the look, or turn rows into columns.

## Formulas

A formula starts with `=` and works out a value, like in Excel.

1. Click the cell for the answer and type `=`.
2. Click a cell to add it, type `+`, click another cell, and press `Enter`. The cell shows the answer, for example `=B2+B3`.
3. To add up a column, type `=SUM(` then drag over the cells, type `)` and press `Enter`.

On the **Formulas** tab, **AutoSum** adds up the numbers above or to the left, and **Insert function** (`Shift+F3`) helps you find any function by name or group. The function buttons there list them by kind, as in Excel.

> If a workbook uses a function DocuGrid cannot work out, **Unsupported** on the **Formulas** tab lists it.

## Make numbers look right

Select the cells, then on the **Home** tab pick a number format:

- **1,234.56** two decimals, **1,235** whole thousands, **Percent**, **Taka** (৳), **Accounting** (negatives in brackets, zero as a dash) or **Date**.
- **More decimals** and **Fewer decimals** add or take away one decimal place.
- An exact half is shown rounded away from zero, as in Excel: with one decimal 105.25 shows as 105.3, and -105.25 as -105.3. Only what you see is rounded; formulas use the whole number.
- **Bold**, **Italic**, **Fill** colour and alignment are on the same tab.

## Sheets

A workbook can have many sheets. The **Table Navigator** on the left lists them with their tables.

- **Insert** tab, **Sheet:** add a sheet.
- **Sheet** tab: **Rename**, **Duplicate**, **Move up** or **Move down**.
- **Hidden background sheets** lists sheets kept out of sight. Their tables still work in the report.

## Undo in Calc

`Ctrl+Z` and **Undo** in the top bar step back through the changes to Calc and the charts, newest first, and leave your text alone. Hold the mouse over **Undo** to see what it will take back. In the other panels **Undo** takes back your last change of any kind.

Next, turn your cells into a table that the report can use: [Make tables and put them in the report](calc-tables.md).
