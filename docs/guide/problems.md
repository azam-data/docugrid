# Common problems and what the messages mean

This page lists the messages you are most likely to see, what they mean, and what to do. Use the **Search help** box with a word from the message to find it quickly.

## "to fix before export"

The top bar shows this with a count when something in the report does not work out. The PDF cannot be made until each one is fixed. Open **Publish**: **Before export** lists them. Click **Go to the document** to fix them.

- **Data Pill** and a name, such as *Data Pill Capital[Total]*: a live value points at a table, cell or name that is no longer there, or no longer holds one value. With **#REF!** in it, the row or column of its cell was deleted. **Undo** brings it back, or click the shaded value in the text and pick it again. See [Put live numbers in your sentences](live-values.md).
- **table** and a name: the report shows a Calc table that was deleted or renamed outside DocuGrid. Insert the table again, or delete the block.
- **chart** and a name: the chart was deleted. Delete the block, or make the chart again.
- **picture**: a picture's file is missing from the report. Delete it and insert it again.
- **Master Page** and a name: a section uses a master page that is not in this report. Pick another master page for the section (see [Organise with the outline and sections](outline-sections.md)).
- **cross-reference**: a reference to another part of the report points at a block that was deleted. The pages show **[missing reference]** there. Double-click it to pick another.
- **The first heading … is Heading 2. Make it Heading 1**: the report's first heading must be Heading 1. Click in that heading and pick **Heading 1** in the style box.
- **… is Heading 3 straight after a Heading 1. Make it Heading 2**: a heading skips a level. Change it as the message says, or add the missing heading above it.

## "No table called …"

You typed or pasted the name of a table, column, sheet, cell name or font that is not there. The message lists those that are. Nothing was changed: correct the name and try again.

If it shows when you **paste text from another report**, that text has live values or tables which this report does not have. Bring the table over first (see [Make tables and put them in the report](calc-tables.md)), or paste as plain text with `Ctrl+Shift+V`.

## "Undone: …"

This is not an error. **Undo** took back something that you may not see on the page, such as a cell or a chart, and says what. **Redo** puts it back.

## When the export stops

- **typesetting took longer than … seconds and was stopped**: the report took too long to lay out, so DocuGrid stopped it to keep the computer usable. This happens with very long reports or very large tables. Split the report into sections, or move very long tables to an annex.
- **equation …**: an equation could not be drawn. Click it and fix what the equation box says.
- **image …**: a picture could not be used. Insert it again, saved as PNG or JPEG.

## Pictures

- **unsupported image type (only PNG, JPEG and SVG are accepted)**: save the picture in one of these types and insert it again.
- **this picture has too many colours or details to be redrawn as shapes**: **Logo as shapes** is for simple logos. Use **Image** for this one.
- **image is too large**: the file or the picture's size is over DocuGrid's limit. Make it smaller in a photo editor first.

## Files

- **This report is protected**: type its passphrase. If you have lost it, the report cannot be opened; nobody can get it back.
- **That did not unlock the file.**: the passphrase is wrong, or the keyfile is missing. Check **This file also needs its keyfile** if it needs one.
- **Strong enough** never appears when protecting: the passphrase is too easy to guess. Click **Generate**, or use more words.
- **Start a new report? Unsaved changes in this one will be lost.**: click **Cancel** and save first, unless you want to throw the changes away.

- **Autosave stopped: the file was changed by something else.**: another person or program wrote the file. **Save** replaces theirs with yours; **Save As** keeps both.
- **Recovered reports** opens by itself: DocuGrid closed before some changes were saved. Open the report, check it and save it. See [Open, save and name your reports](files.md).
- **unsafe or unknown entry …**: the report was saved by a newer DocuGrid. Open it with that version or a later one. If the name is `sql_history.json`, clearing the SQL history there and saving is enough (see [How DocuGrid keeps your work safe](security.md)).
- **A report holds 200 versions at most.**: delete some in **File** › **Version history**.

## Data

- **Too many rows for a Calc table**: a Calc table can hold up to 50,000 rows. Shape the data first, for example with **Group and summarise** or **Filter rows** (see [Clean and shape data with steps](data-steps.md)).
- **The yellow bar: This report reads … files from your computer**: the report was made on another computer. Click **Review** and allow only what you expect (see [How DocuGrid keeps your work safe](security.md)).
- **Only https:// and mailto: links are allowed.**: links must be web addresses starting with https:// or email addresses. Other links could open programs on your PC.

## The security list shows ! or ✕

See [How DocuGrid keeps your work safe](security.md). A **!** on an older Windows 10 is expected; a **✕** is worth telling your IT team about.

## Still stuck?

Save your report, close DocuGrid and open it again. If the problem stays, note the exact message and what you did just before it, and ask whoever looks after DocuGrid in your organisation.
