# Phase 6 part 5c: the last guide pages, the guide as a PDF, and a heading check

The third and last part of the beginner's guide (see
[phase-6-5a.md](phase-6-5a.md) and [phase-6-5b.md](phase-6-5b.md)).

## What's new

- **4 more pages**, 22 in all:
  - *Check signed paper copies:* the Smart Sign-Back Studio, step by step.
  - *Let an AI agent use DocuGrid:* what an agent can and cannot do, and
    how to add DocuGrid to Claude Desktop.
  - *How DocuGrid keeps your work safe:* the sandbox, the security list
    (✓, !, ✕), and reports from other people (the yellow bar).
  - *Common problems and what the messages mean:* every "to fix before
    export" item, export, picture, file and data messages, and what to do.
- **The guide as a PDF.** `examples/guide_pdf.rs` in docugrid-typeset makes
  "DocuGrid User Guide.pdf" with DocuGrid's own engine from the same pages
  as the Help panel (29 pages, about 1.7 MB). CI checks it with veraPDF
  (PDF/A-2a and PDF/UA-1) and the portable zip ships it. Button symbols the
  bundled fonts lack are written as words in the PDF.
- **Headings out of order, in plain words.** A report whose first heading is
  Heading 2, or that skips a level, used to stop the export with Typst's
  "PDF/UA-1 error". Now **Before export** (and the top bar's count) names
  the heading and the level to use, and the export says the same.
- **Copyable text in the guide** (the agent setup), shown in a box.
- **Pictures:** the sign-back studio, plus the chart maker and the
  languages and preview pictures taken again.

## Known limits

- The PDF guide has no page of contents yet; its bookmarks list every page.
- The other 6-5a and 6-5b limits still hold.

## Test on Windows (about 10 minutes)

1. Unzip the portable build (artifact `docugrid-phase6-5c-portable-unsigned`).
   Open "DocuGrid User Guide.pdf" in the folder: 29 pages with pictures and
   bookmarks.
2. Start `docugrid.exe`. On an empty line type `##` and a space and a
   heading, so the report starts with Heading 2.
3. Open **Publish**. **Before export** says the first heading is Heading 2
   and to make it Heading 1. Do so; the list clears.
4. Press `F1`, search for `sign` and follow *Check signed paper copies* with
   a PDF exported with corner marks and a scan or phone photo of a signed
   page.
5. Open *Let an AI agent use DocuGrid* and check the setup text can be
   selected and copied.
6. The earlier gates still pass.
