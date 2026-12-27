# Export or print a report

The PDF is the finished copy of your report: the one you print, email or file. DocuGrid's PDFs meet two standards: **PDF/A**, made for keeping documents for many years, and **PDF/UA**, so that screen readers can read them.

## The quick way

Click **Quick Export PDF** at the top right. DocuGrid opens the **Publish** panel, checks the report and asks where to save the PDF. It uses the settings below as they are.

## The Publish panel

Click **Publish** in the strip on the left (the shield with a tick). The **Export PDF** tab shows your settings on the left and the first pages of the report on the right.

![The Publish panel: the export settings on the left and the report's pages on the right](img/publish.jpg)

### Pick what to export

**What to export** is there when the file has several documents or a Calc table. It starts at **The open document**. You can also pick a group of documents, as in [Keep several documents in one file](several-documents.md), or a copy for each row of a table, as in [Make a letter for each row of a table](mail-merge.md).

### 1. Pick a preset

- **Print / board pack (300 DPI):** sharp pictures for printing. The file is bigger.
- **Digital / email (150 DPI):** a smaller file for email and screens.
- **Print shop:** adds bleed and crop marks. See [Set up and design the page](page-setup.md).

### 2. Check "Before export"

This box lists anything that would make the PDF wrong, such as a value or chart whose table was deleted. Each line says what is wrong. Click **Go to the document** to fix them.

When it says **✓ Every value, table, chart and picture resolves.**, you are ready.

> DocuGrid will not export a report that still has problems on this list. This stops a PDF with missing numbers from going out by mistake.

The top bar also shows **to fix before export** with a count, in every panel, while there are problems.

### 3. Sign-back corner marks

**Add sign-back corner marks** puts four tiny squares near the corners of each page. If the PDF will be printed, signed by hand and scanned back, they let DocuGrid line the scan up with the PDF and check that nothing else was written on it. Leave it ticked unless you have a reason not to.

### 4. PDF layers

**Put content on PDF layers** lets readers switch the text, tables, charts, pictures, and headers and footers on or off in Acrobat or Foxit. Untick a layer below it to have it start switched off. The pages on the right show what readers will see. Click **Redraw** if you want to draw them again.

### 5. Tracked changes

This box is there only while the report has changes to accept or reject. Unless you tick **Show them in the PDF**, the PDF has the final text. See [Comments and track changes](reviewing.md).

### 6. Export

1. Click **Export PDF…**.
2. Pick a folder and a name, and click **Save**.
3. Under the button, DocuGrid says **Saved** with the file name and the number of pages.

If DocuGrid has anything to tell you about the PDF, it is listed under that line.

## Print from DocuGrid

1. Click **File**, then **Print…**, or click **Print…** in the Publish panel.
2. Windows' own print window opens. Pick the printer, the pages and the number of copies, and click **Print**.

The paper has the pages of the PDF, with all its layers. A page larger than the paper is made smaller to fit. You can go on working while it prints.

If the page will be signed and checked later, export the PDF too, with the same settings: the Sign-Back Studio compares the paper with the PDF.

## Headings in the right order

PDF/UA is the standard that lets screen readers read the PDF, and DocuGrid will not break it. Its most common rule is about headings: the first heading must be Heading 1, and a heading may not skip a level (a Heading 3 straight after a Heading 1). If a heading breaks the rule, **Before export** names it and says which heading level to use instead.

Other messages are explained in [Common problems and what the messages mean](problems.md).
