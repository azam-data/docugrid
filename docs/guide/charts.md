# Make a chart

A chart draws the numbers of a table. It follows the table: when the numbers change, the chart is drawn again.

## Make a chart from a table

1. In **Tables & Calc**, select the columns you want to chart inside a table. Include the column with the labels, such as *Branch*.
2. Click **Create Chart from Selection** at the top right.
3. The chart maker opens on the right. Check it in four steps:
   1. **Data:** the **Source** table, the **Labels (x axis)** column, and the **Values** columns to draw. Every column you selected is ticked, so untick any column that holds words, such as *Month*. If the table has a Total row, leave **Leave out Total rows** ticked.
   2. **Type:** pick a kind of chart.
   3. **Details:** a **Chart name** to find it later, a **Chart title** shown above it, and an optional **Caption** under it. Tick **Show data labels** to print each number on the chart.
   4. **Preview:** shows the chart as it will look.
4. Click **Insert chart**. The chart goes into the report where the cursor was.

![The chart maker: data, type, details and a live preview](img/chart-maker.jpg)

You can also start from the Document panel: **Chart** on the **Insert** tab, or from the **Data Panel**: **Chart this data**.

## Which kind of chart?

- **Bar** or **Horizontal bar:** compare amounts, such as deposits by branch.
- **Stacked bar:** show how parts add up to a whole in each bar.
- **Line:** show a change over time, such as month by month.
- **Bar + line:** amounts as bars with a rate as a line on its own scale.
- **Waterfall:** show how a starting number rises and falls to an end number.
- **Pie** or **Donut:** show shares of one whole, with only a few parts.
- **Heatmap:** colour a grid of numbers, such as branches by month.
- **Scatter:** show how two numbers move together.

## The Charts panel

The **Charts** panel (third icon on the left) lists every chart in the report, whether it is in the document or **Not placed yet**. Pick a chart to see it and where its numbers come from, then:

- **Edit chart:** opens the chart maker again.
- **Rename** or **Duplicate**.
- **Go to in document:** jumps to it in the report.
- **Insert into document:** puts it in the report.
- **Delete:** if the chart is in the report, DocuGrid asks first and removes it from there too.

**+ New chart** makes a chart without placing it yet, and **+ Pivot chart** makes one from a pivot table (see [Summarise with a pivot table](pivots.md)).

`Ctrl+Z` in the Charts panel takes back chart changes.
