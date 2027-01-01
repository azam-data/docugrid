# Open, save and name your reports

Each report is one file whose name ends in **.dgd**. The file holds everything: the words, the pictures, the tables and charts, and a copy of the data they use. You can copy it, email it or keep it in a shared folder like any other file.

![The top bar with the report's name, its protection and the New, Open, Save and Save As buttons](img/files-topbar.jpg)

## Save your work

- **Save** (`Ctrl+S`) keeps your changes in the same file. The first time, Windows asks for a folder and a name.
- **Save As** (`Ctrl+Shift+S`) saves a copy under a new name or in another folder. From then on you are working on the new copy.
- A dot (●) before the name in the top bar means there are changes you have not saved. Hold the mouse over the name to see **Unsaved changes** or **All changes saved**.

**File** › **Autosave** saves a report that has a file by itself, about every two minutes. It is off until you turn it on. If someone else changed the file in the meantime, autosave stops and tells you.

## If DocuGrid closed unexpectedly

DocuGrid keeps a copy of unsaved changes every two minutes or so, even with Autosave off. After a crash or a power cut, start it again: **Recovered reports** lists what was not saved. Click **Open**, look at the report, and save it. A protected report still asks for its passphrase.

## Go back to an earlier version

A report can keep earlier versions of itself in its own file. Click **File** › **Version history**.

- **Keep one now:** type a name, such as *Sent to the board*, and click **Keep this version**. Then save the report.
- **Keep one when you save:** tick the box, and each save keeps a version, up to one an hour. The newest 30 of these stay.
- **See what changed:** click **Compare** beside a version. Words taken out are struck through and new words are underlined. Changed cells in Tables & Calc are listed below. Pick another version in the list at the top to compare the two.
- **Go back:** click **Go back to it**, then save. The report as it was is kept as a version first, so you can return to it. `Ctrl+Z` does not go back past this point.

> **Versions travel with the file.** Anyone you give the .dgd file to can open its versions. Click **Delete all versions** and save before you share it, if they should not see them. PDF and Word copies never have them.

## The size of a report

A report that uses a font from your PC holds a copy of it with only the letters that the report uses, about 30 to 50 KB for each style of most fonts. A report saved by an older DocuGrid gets smaller when you save it again on a PC that has its fonts.

**Layout** › **Fonts in the file** shows how each font is held, and can keep whole fonts for others to write with. See [Fonts, Bangla and Arabic](fonts-languages.md).

Photos are made smaller when you add them, to what the page can show. **Layout** › **Pictures in the file** can keep them in full. See [Add pictures](inserting.md). Pictures in reports that you made before stay as they are. To make such a report smaller, delete a large photo and add it again.

> **Older versions.** A report with **Keep full pictures** ticked does not open in an older DocuGrid either; untick it and save. A report that was saved with a font from your PC by this version does not open in an older DocuGrid, which says that the file has an unknown part. Nothing happens to the file. Reports that use only the Noto fonts open in both.

## Title, author and keywords

**File** › **Document details** sets the title, author, subject and keywords that people see in the properties of the PDF and the Word copy.

## Open a report

1. Click **Open** (`Ctrl+O`).
2. Pick the .dgd file and click **Open**.
3. If the report on screen has unsaved changes, DocuGrid asks first. Click **Cancel** to go back and save them, or **Continue** to open the other file and lose them.

The reports you used last are listed on the empty page that DocuGrid starts with, and under **Recent** beside **Open**. The ✕ beside one takes it off the list and leaves the file where it is.

If the file is protected, DocuGrid asks for its passphrase. See [Lock a report with a passphrase](protect.md).

If the report reads numbers from files on your computer, a yellow bar may appear under the top bar. Nothing is read from those files until you click **Review** and allow them. This keeps you safe when someone sends you a report.

## Start a new report

Click **New** (`Ctrl+N`). You get an empty report called **Untitled report**. It has no file until you save it.

## Undo a change

- **Undo** (`Ctrl+Z`) takes back your last change, whatever it was: text, a cell, a chart, the look, data or a document of the file. Press it again to go further back.
- **Redo** (`Ctrl+Y`) puts back what you undid.
- Hold the mouse over **Undo** to see what it will take back. When that isn't in the text, a message says what was undone.
- A change of font, size or colour is taken back by itself, also right after typing. That goes for the **Document font** too.
- If your last change also changed text in another document of the file, and you typed there since, **Undo** asks you to open that document first.

**Undo** goes back as far as when you opened the file, and up to 100 steps for changes outside the text. It does not take back a passphrase, versions you kept or deleted, or emptying the SQL history. The sign-back studio has its own **Undo stroke**.
