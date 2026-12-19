# DocuGrid 0.0.1

The first release of DocuGrid: a Windows desktop app for building corporate
reports, from data to a finished, accessible PDF. It is portable: unzip it
and run `docugrid.exe`; nothing is installed.

## What you need

- Windows 10 or 11, 64-bit.
- Microsoft Edge WebView2 Runtime (already on Windows 11 and on most
  Windows 10 PCs; free from Microsoft if not).
- About 200 MB of free disk space for the unzipped folder.

## Before you run it

- **Check the download.** The release lists a `.sha256` file next to the
  zip. In PowerShell, `Get-FileHash .\DocuGrid-0.0.1-portable-win64.zip`
  must print the same SHA-256.
- **The programs are not code-signed.** The first time you start
  `docugrid.exe`, Windows SmartScreen may say "Windows protected your PC"
  and name an unknown publisher. Click **More info**, then **Run anyway**.

## What's in it

- **Writing:** reports in English, Bangla and Arabic, with sections, Master
  Pages (paper, margins, headers, footers, watermarks, page numbers),
  columns, lists, equations, pictures, footnotes and cross-references, laid
  out on pages as they will print, with a live preview of the real PDF.
- **Numbers:** Tables & Calc with about 490 Excel-style functions, tables in
  the report that follow their data, and live values in the text.
- **Charts:** bar, horizontal and stacked bar, line, bar + line, waterfall,
  pie, donut, heatmap and scatter, drawn from tables and redrawn when the numbers change.
- **Data:** CSV, Excel and Parquet files, cleaning steps, pivots, joins
  between tables and read-only SQL, in a sandboxed engine with no network.
- **PDF export:** PDF/A-2a and PDF/UA-1 (archival and accessible), with
  switchable layers, and an editable Word copy.
- **Protection:** passphrase (and optional keyfile) encryption of `.dgd`
  files, a Trust Banner for linked files and saved SQL views from other
  people, and a sandbox for the data and layout engines.
- **Smart Sign-Back:** check a scanned, signed paper copy against the PDF it
  came from, and merge the ink back.
- **Agents:** `dgd.exe` lets AI agents and scripts use DocuGrid without a
  window, as commands or as a local tool server (MCP), only in the folders
  you give it, with every change noted in the file.
- **Help:** a 23-page guide inside the app (F1) and as
  `DocuGrid User Guide.pdf`.
- **Templates:** four examples (letterhead, letter, memo, quarterly report),
  **From template** in the app, and `templates\TEMPLATE-GUIDE.md` for
  writing your own, by hand or with an AI model.

## Known limits

**Saving**
- Closing the window doesn't ask about unsaved changes: save first. (New,
  Open and From template do ask.)

**Writing and pages**
- You type in a flowing editor drawn as pages; typing straight onto the
  laid-out pages comes in a later version. Line breaks on the pages are
  close to the PDF's but not always exact, and a paragraph or table split
  over two pages shows whole above the break.
- Text columns in right-to-left sections are not balanced; there is no
  zoom.
- Arabic paragraphs on automatic direction start at the left: click the
  direction button until it says RTL.
- Copying Bangla text from the PDF in Foxit Reader can add a space inside
  some words; Bangla and Arabic labels in charts are drawn as shapes, not
  text.

**Numbers, charts and data**
- **Tidy up** can't be undone, and the History list is lost when the file
  closes.
- Formula suggestions match the start of a name only.
- The chart maker ticks every selected column as a value, including
  columns of words: untick those.
- Joins between tables go one link deep; many-to-one joins only look values
  up; the chart dialog doesn't list linked columns.
- A popped-out SQL editor doesn't see data sources added after it opened.

**Sign-back**
- The SHA-256 written in the PDF shows a change but can't prove who made
  it; digital signatures (PAdES) come later.
- Very faint pencil and marks smaller than about 1 mm² can be missed; a
  signature over printed text can give a false warning; one sign-back per
  export, and the studio forgets its state when the file closes.

**Size and speed**
- At most 2 previews or exports are laid out at once; the first preview
  after start-up is slower.
- Very long reports work (a 1,056-page test report used about 513 MB of
  memory), but leave other large programs closed for reports of 1,000
  pages or more.

**Templates**
- Templates can't hold tables, charts or live values yet; headers and
  footers are text only; pictures are centred; you pick the template's
  `.json` file (there is no list).

**Help**
- The guide is in English only, and its pictures show the light theme.

## Licences

DocuGrid is under the MIT licence (`LICENSE.txt`). The software it is built
with is listed in `THIRD-PARTY-NOTICES.txt`. The spellcheck dictionaries
have their own licences, including GPL-2.0 for Bangla
(`dictionaries\LICENSES.txt`).
