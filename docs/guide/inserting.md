# Add pictures, equations and page breaks

The **Insert** tab of the ribbon adds things to the report. Each one goes in after the block the cursor is in.

![The Insert tab of the ribbon](img/insert-ribbon.jpg)

> **The + button on an empty line.** Click into an empty line and a small **+** appears beside it. Click it for a short menu of the things you add most: headings, lists, tables, charts, equations, pictures and page breaks.

## A picture or logo

1. Click where the picture should go.
2. On the **Insert** tab, click **Image**.
3. Pick a PNG, JPEG or SVG file and click **Open**.
4. Click the picture and open the **Picture** tab. Click **Alt text** and type a short description, for example *Bank logo* or *Photo of the new branch*. Screen readers read it aloud, so people who cannot see the picture know what it shows.
5. If you want words under the picture in the PDF, click **Caption** and type them.

A copy of the picture is saved inside the report, so it does not matter if the original file is moved later.

### Make a picture or chart bigger or smaller

1. On the pages, click the picture or chart. A blue frame with small squares (handles) shows round it.
2. Drag a handle. The frame shows the new size and how much of the column it fills. Let go and the pages show the picture at that width, still in the middle of the column.
3. A chart is either half or full width: drag it narrower than three quarters of the column for half width.

With the picture selected, `Delete` removes it, the arrow keys move the cursor past it, and `Escape` lets it go. `Ctrl+Z` undoes a change in size or a delete.

To put a picture or a half-width chart at the side, click it and press **Left**, **Centre** or **Right** above it.

The **Picture** tab has the same choices, and a box for an exact width in percent of the column. **Own size** shows the picture at its own size again. For a chart, the **Chart** tab has **Full**, **Half** or **Landscape** width and **Edit chart**.

## A symbol

Click **Insert** › **Symbol** and click the ones you need, such as ৳ or ©. The panel stays open until you close it, and shows the ones you used last.

## Zoom the pages

Hold `Ctrl` and turn the mouse wheel, or press `Ctrl` and the number pad’s `+` or `-`, to zoom the pages in or out (the other `+` key makes superscript). `Ctrl+0` goes back to 100%. The zoom box beside **Classic editor** shows the zoom; pick a level there, or **Page width** to fit the page across the window. The zoom changes only how the pages look on screen, not the PDF.

## An equation

1. Click where the equation should go.
2. On the **Insert** tab, click **Equation**. A box opens.
3. Press buttons for the parts: **Fraction**, **Root**, **Power**, **Sum**, **Brackets**, **Matrix**, **Greek**, **Signs** and **Words** (upright letters with their spaces, such as *Tier 1 capital*). The equation is drawn above the text as it will look in the report, with a small square for each part that is still empty.
4. Type into the black square, then press `Tab` for the next one. After the last one, `Tab` goes to the end.
5. When the box says **Looks good.**, click **Done** or press `Ctrl+Enter`.

To put something you already typed in a fraction, a root or brackets, select it in the text first, then press the button.

If you know LaTeX, type it in the text yourself, for example `\frac{a}{b} \times 100`. The box says what is wrong when it can’t be drawn. For a number from **Tables & Calc**, type its name in double brackets, for example `{{Loans[Rate]}}`.

For a small equation inside a sentence, type `$$` in the text, or click **Inline eq.** on the **Insert** tab.

To change an equation, double-click it on the pages (or click it in the classic editor).

## A page break

To start the next block on a new page, press `Ctrl+Enter` or click **Page break** on the **Insert** tab.

To start a new part of the report with a different look, such as a landscape page for a wide table, add a section instead. See [Organise with the outline and sections](outline-sections.md).

## Tables, charts and live values

The **Value**, **Table**, **New table** and **Chart** buttons bring numbers from **Tables & Calc** into the report. When the numbers change, the report changes with them. See [Put live numbers in your sentences](live-values.md), [Make tables and put them in the report](calc-tables.md) and [Make a chart](charts.md).
