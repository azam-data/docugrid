# Make a letter for each row of a table

A **mail merge** makes a copy of the open document for each row of a table, each filled with that row's values: a letter to each branch, or a statement for each customer. You write the document once.

## 1. Make the table

In **Tables & Calc**, make a table with a row for each copy and a column for each thing that changes, such as *Branch*, *Manager* and *Limit*. See [Make tables and put them in the report](calc-tables.md). A table filled from the Data Panel works too.

Empty rows are left out. One mail merge makes 500 copies at most.

## 2. Turn the columns into settings

1. Click **File**, then **Mail merge…**. **Publish** opens with **A copy for each row of a table** chosen.
2. Pick the table.
3. Click **Add them as settings**. Each column becomes a setting of the document, holding the first row's value for now.

A setting's name has only letters, digits, spaces, `_` and full stops, so a column called *Limit (Tk)* becomes *Limit Tk*.

## 3. Put them in the text

Go back to the document. Where a value should go, type `=` and pick it under **Settings**, such as `Settings[Branch]`.

Tables and charts can change with each copy as well. In the Data Panel, filter a view by the setting, as in [Keep several documents in one file](several-documents.md).

## 4. Look, then export

1. Go to **Publish** again. Pick a row under **Show the copy for**, and its pages show on the right.
2. Under **Files**, pick **A file for each row** or **One file with all the copies**.
3. Under **Name each by its**, pick the column that names the files.
4. Click **Export PDF…** or **Export Word copy (.docx)…**, and choose a folder and a name.

With the name *Letter*, the files are called *Letter - Dhaka.pdf*, *Letter - Khulna.pdf* and so on. A file that is there already is never replaced: the new one gets a number after its name.

In one file, each copy starts at page 1 and has its own bookmark. **Print…** sends all the copies to the printer as one job.

Your document stays as it was: only the copies have the other rows' values.

## If it stops

DocuGrid checks every row before it asks where to save. A line such as **Khulna: Due is empty, and its setting holds a date** names the row and the column. Put the value in the table, or change the setting's kind to **Text** in **File**, **Document settings…**.

Numbers that Calc shows with commas or a currency sign are kept as text, so the letter shows them the same way. If a view compares such a number with a column, change the setting's kind to **Number**.
