# Export a PDF

The PDF is the finished copy of your report: the one you print, email or file. DocuGrid's PDFs meet two standards: **PDF/A**, made for keeping documents for many years, and **PDF/UA**, so that screen readers can read them.

## The quick way

Click **Quick Export PDF** at the top right. DocuGrid opens the **Publish** panel, checks the report and asks where to save the PDF. It uses the settings below as they are.

## The Publish panel

Click **Publish** in the strip on the left (the shield with a tick). The **Export PDF** tab shows your settings on the left and the first pages of the report on the right.

![The Publish panel: the export settings on the left and the report's pages on the right](img/publish.jpg)

### 1. Pick a preset

- **Print / board pack (300 DPI):** sharp pictures for printing. The file is bigger.
- **Digital / email (150 DPI):** a smaller file for email and screens.

### 2. Check "Before export"

This box lists anything that would make the PDF wrong, such as a value or chart whose table was deleted. Each line says what is wrong. Click **Go to the document** to fix them.

When it says **✓ Every value, table, chart and picture resolves.**, you are ready.

> DocuGrid will not export a report that still has problems on this list. This stops a PDF with missing numbers from going out by mistake.

The top bar also shows **to fix before export** with a count, in every panel, while there are problems.

### 3. Sign-back corner marks

**Add sign-back corner marks** puts four tiny squares near the corners of each page. If the PDF will be printed, signed by hand and scanned back, they let DocuGrid line the scan up with the PDF and check that nothing else was written on it. Leave it ticked unless you have a reason not to.

### 4. PDF layers

**Put content on PDF layers** lets readers switch the text, tables, charts, pictures, and headers and footers on or off in Acrobat or Foxit. Untick a layer below it to have it start switched off. The pages on the right show what readers will see. Click **Redraw** if you want to draw them again.

### 5. Export

1. Click **Export PDF…**.
2. Pick a folder and a name, and click **Save**.
3. Under the button, DocuGrid says **Saved** with the file name and the number of pages.

If DocuGrid has anything to tell you about the PDF, it is listed under that line.

### If the export stops with a PDF/UA error

PDF/UA is the standard that lets screen readers read the PDF, and DocuGrid will not break it. The most common message is **the first heading must be of level 1**: the report's first heading is a Heading 2 or Heading 3. Click in that heading, pick **Heading 1** in the style box on the **Home** tab, and export again.

The other common one is **skipped from heading level 1 to 3**: a Heading 3 comes straight after a Heading 1. Make it a Heading 2, or add a Heading 2 above it.

## A Word copy

**Export Word copy (.docx)…** makes a copy someone can edit in Microsoft Word. Keep the PDF as the official record: the Word copy may look a little different.
