# Release checklist (about 40 minutes)

The full test before a release, on a Windows 10 or 11 PC, with the portable
zip from the release pull request's checks (`docugrid-portable-unsigned`).
Each step says what you should see. Note any step that doesn't match, with
its number.

## Start (5 minutes)

1. Check the zip: in PowerShell, `Get-FileHash .\DocuGrid-*-portable-win64.zip`
   prints the same SHA-256 as the `.sha256` file.
2. Unzip it to a new folder. The folder holds `docugrid.exe`, `dgd.exe`,
   `signback.exe`, two worker programs, `duckdb.dll`, the `dictionaries`
   and `templates` folders, `DocuGrid User Guide.pdf`, `README.txt`,
   `RELEASE-NOTES.txt`, `LICENSE.txt` and `THIRD-PARTY-NOTICES.txt`.
3. Start `docugrid.exe`. If SmartScreen warns, **More info**, **Run
   anyway**. The window opens on an empty report; the version at the bottom
   left matches the zip's name.
4. Click the lock at the bottom of the left strip: the security list shows
   the sandbox on, with ✓ marks.

## Writing (8 minutes)

5. Type a title and a paragraph. Type `#` and a space for a Heading 1, then
   `##` for a Heading 2. Make one word bold and one red.
6. Add a paragraph in Bangla and one in Arabic; click the direction button
   on the Arabic one until it says RTL. Both show their own script.
7. **Insert > Equation**: `\frac{a}{b} \times 100`. **Insert > Image**: a
   PNG from your PC.
8. Add a second section (**+ New section after this one**) on **Wide
   Landscape**. Press Ctrl+P: the preview shows the pages, the second
   landscape. Make the window narrow: the page keeps its size and scrolls.

## Numbers, charts and data (10 minutes)

9. **Tables & Calc**: make a table (Branch, Month, Amount, 6 rows) and a
   total with `=SUM(...)`. Change a number: the total follows.
10. **Insert this table in the report**, then a live value with `=` and the
    total's name. Change a number in Calc: both change in the report.
11. Select the table's columns and **Create Chart from Selection**; untick
    Month; insert the chart. It shows in the report and the preview.
12. **Data Panel**: add a CSV file. The yellow bar asks first; allow it.
    Add a step (filter), make a pivot, and send it to Calc.

## Export and protect (7 minutes)

13. **Publish > Export PDF**, Digital. Open the PDF: the pages match the
    preview, Bangla and Arabic text copies out, headings are bookmarks.
14. **Word copy**: opens in Word with the text and headings.
15. **Protect** the report with a passphrase and save it. Close DocuGrid,
    start it again and open the file: it asks for the passphrase and opens.

## Sign-back, agents, templates, help (10 minutes)

16. Print page 1 of the PDF (or use the sample in `signback-sample` from
    the other download), sign it, scan or photograph it, and open it in
    **Publish > Smart Sign-Back Studio**: it finds the page and shows the
    ink.
17. Command Prompt in the folder: `dgd --version` prints the version;
    `dgd template check templates\letterhead\letterhead.json` prints "The
    template is fine."
18. **From template**: pick `templates\quarterly-report\quarterly-report.json`,
    fill in the title and period, **Make document**. Export a PDF: cover,
    contents (page i) and the report (page 1).
19. Press F1: the Help panel opens on the page for where you are. Search
    for "export"; open a picture: it opens bigger.
20. Open `DocuGrid User Guide.pdf`: 30 pages with pictures and bookmarks.

## Finish

21. Type a word and close the window: DocuGrid asks before unsaved
    changes are lost. **Cancel** keeps it open; save, then close: it closes
    without asking.

When every step matches, the release can be tagged.
