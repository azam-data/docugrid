# Keep several documents in one file

A report file can hold more than one document, the way an Excel file holds sheets: a quarterly report, the monthly ones and a board memo, all made from the same numbers. They share the file's tables, charts, data and look. Each has its own text, comments and settings.

## The Documents panel

Click **Documents** on the **View** tab. The panel opens left of the outline and lists the file's documents, in groups.

- **Open one:** click its name. **Undo** then takes back what you typed in that document, and changes to what all of them share.
- **Add one:** click **+ New**, then **Empty document…** or **From a template…**.
- **Rename it:** press `F2`.
- **Move it:** drag it, or press `Alt+Shift+Up` and `Alt+Shift+Down`.
- **Everything else:** right-click a document or a group for its menu, with **Duplicate**, **Move to group…** and **Delete**.

A document you delete can come back until you close the report: click **Bring it back** at the foot of the panel.

## Give each document its own numbers

A **document setting** is a named value, such as the period. What reads it shows each document's own numbers.

1. Open the document and click **File**, then **Document settings…**.
2. Type a name, such as *Period*, and its value, such as *Q4 2026*. Click **Save settings**.
3. In the text, insert the live value `Settings[Period]`. Formulas in Tables & Calc can read it too.
4. In the Data Panel, add a **Filter rows** step and pick **Setting: Period** in place of a value. Tables and charts made from that view then show the rows of that period.

A new document starts with the settings of the one that was open. Change them there, and the first document keeps its own.

## Give a document its own look

When a file has several documents, **Report look** and the style windows ask where a change goes: the whole file, or only this document. A document keeps only what you changed for it and follows the file in the rest. **Back to the file's look** takes your changes back.

## Export or print a group as one file

1. Right-click the group in the Documents panel and click **Export as one file…**. **Publish** opens with the group chosen.
2. Pick whether page, table and figure numbers start again in each document or run on.
3. Tick a cover or a contents list for the group if you want one.
4. Click **Export PDF…** or **Export Word copy (.docx)…**. **Print…** is there too.

The PDF is one file to sign and check, however many documents are in it.

> A file with several documents can't be opened by an older DocuGrid. It says that a newer version made the file.
