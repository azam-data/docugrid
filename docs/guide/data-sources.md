# Bring in data

The **Data Panel** (the cylinder icon on the left) is where rows of data come into the report: a CSV file, an Excel workbook, a Parquet file, rows you paste, or a table from Calc. Each one is a **data source**. You can clean and shape a source, then send it to Calc, where the report uses it.

![The Data Panel: sources on the left, the rows in the middle, and the Applied Steps on the right](img/data.jpg)

## Paste rows

The quickest way to start.

1. Click **+ Paste** in **Sources** on the left.
2. Type a **Name**, such as *Deposits*.
3. Copy rows in Excel or a web page, click in the big box and press `Ctrl+V`. The first row should be the column names.
4. Click **Add**.

The rows show in the middle, with their count at the top.

## Link a file

1. Click **+ CSV**, **+ Excel** or **+ Parquet**, and pick the file.
2. DocuGrid lists the file's columns, each with its type (whole number, number, text…) and a few of its values. Untick the columns you do not need, and change a type if it is wrong. Then click **Add file**.

A linked file is read again each time you click **Refresh All Data** in the top bar, so the report can be updated each month by saving the new file over the old one.

> **When someone sends you a report with linked files**, a yellow bar asks before anything is read from your computer. Click **Review** to see each file, then **Allow** the ones you expect. This stops a report from quietly reading your files.

## Use a Calc table as a source

Click **+ Calc table**, pick the table and click **Use table**. Its rows can then be shaped like any other source.

## Look at the columns

**Summarise columns** lists each column with its type, how many cells are filled or empty, how many different values it has, and its lowest and highest values. It is a quick way to spot problems before you use the data.

## Send the data to Calc

The report uses data through Calc tables.

1. Pick the source on the left.
2. Click **Send to Calc Table →**.
3. Type a table name and click **OK**.

The rows become a Calc table that you can put in the report, chart or quote. A table sent to Calc can hold up to 50,000 rows; for more, shape the data first, for example with **Group and summarise** (see [Clean and shape data with steps](data-steps.md)).
