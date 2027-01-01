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

### How DocuGrid keeps pictures small

A phone photo has far more in it than a page can show. When you add one, DocuGrid makes it smaller, to what fills your report's largest page at 300 dots an inch, which is as sharp as a good printer prints. A message says how large the picture was and is. This is the same for pictures that you insert or paste, and for those of a template. A picture that would not get smaller this way stays as it is.

The place where a photo was taken, the camera's details and comments do not come into the report. A photo that the phone holds on its side is turned upright first, and its colours stay right.

Want everything that the picture has? You may, if you will crop it closely, spread it over a whole page, or move it to a much larger page later.

1. On the **Layout** tab, click **Pictures in the file**.
2. Tick **Keep full pictures in this report** and click **Apply**.
3. Add the picture.

The choice counts for pictures that you add from then on. Those already in the report stay as they are, so add one again to have it in full. The report's file gets much larger, so untick it again when you are done.

### A logo that stays sharp at any size

If you have your logo as an SVG file, insert that. If you have only a PNG or JPEG of it, click **Logo as shapes** on the **Insert** tab and pick the file: DocuGrid redraws it as shapes. It works for simple logos in a few flat colours. Look closely at the result, since small letters and fine lines can change. A photo is refused.

### Make a picture or chart bigger or smaller

1. On the pages, click the picture or chart. A blue frame with small squares (handles) shows round it.
2. Drag a handle. The frame shows the new size and how much of the column it fills. Let go and the pages show the picture at that width, still in the middle of the column.
3. A chart is either half or full width: drag it narrower than three quarters of the column for half width.

With the picture selected, `Delete` removes it, the arrow keys move the cursor past it, and `Escape` lets it go. `Ctrl+Z` undoes a change in size or a delete.

To put a picture or a half-width chart at the side, click it and press **Left**, **Centre** or **Right** above it.

The **Picture** tab has the same choices, and a box for an exact width in percent of the column. **Own size** shows the picture at its own size again. For a chart, the **Chart** tab has **Full**, **Half** or **Landscape** width and **Edit chart**.

### Let the text go around it

1. Click the picture or chart.
2. On its tab, click **Wrap text**. It moves to the right, and the paragraphs after it stand beside it.
3. Click **Left** to have it at the other side. **Centre** ends the wrapping.

Below its foot the text is as wide as the page again. A table, an equation or another picture starts below it too. Text needs some room: a picture wider than about three quarters of the column has none beside it. **Wrap text** does not work in columns or on a free-layout page.

### Crop, turn or frame a picture

The **Picture** tab has these too:

- **Crop:** drag the handles over the picture; what goes is pale. Press `Enter` to crop or `Escape` to leave it. **Left**, **Right**, **Top** and **Bottom** take exact percents. **No crop** brings all of it back.
- **Rotate:** turn it by a quarter with the two buttons, or type an **Angle**.
- **Border:** type a thickness and pick a **Border colour**. 0 takes the border away.

> **A crop hides, it does not delete.** The part you cut away stays in the .dgd file, so anyone you send that file to can bring it back. It is not in the PDF or the Word copy, except for a drawing (SVG): there the hidden part is out of sight but still in the file. If something in a picture must not be seen, cut it out in a picture program before you put it in the report.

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

To draw a cover or a page where you place everything yourself, see [Draw a cover or a free-layout page](free-layout.md).

To start a new part of the report with a different look, such as a landscape page for a wide table, add a section instead. See [Organise with the outline and sections](outline-sections.md).

## Tables, charts and live values

The **Value**, **Table**, **New table** and **Chart** buttons bring numbers from **Tables & Calc** into the report. When the numbers change, the report changes with them. See [Put live numbers in your sentences](live-values.md), [Make tables and put them in the report](calc-tables.md) and [Make a chart](charts.md).
