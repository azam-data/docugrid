# Phase MD notes (for the next session)

Read this first instead of exploring the code. Keep it short; update it at
the end of each session. Plan and the owner's seven decisions:
`roadmap-v2.md`, Phase MD (several documents in one file, printing and mail
merge, 7 sessions). `phase-12-notes.md` and `phase-tc-notes.md` cover the
phases before; their lines marked **Phase MD** are for this one.

## How this phase is built

- One branch, `phase-md`, made from `main` on 2026-12-27 (f7c7362). Each
  session is a new thread: start from the branch's newest commit, read this
  file, do your part, run quick local tests for what you touched, commit, push,
  and add to this file and `phase-md-manual-checks.md`.
- One pull request for the phase, after session 7, by a session of its own that
  runs the full checks, fixes and merges.
- Packages: the owner said yes on 2026-12-24 to the project's listed npm and
  Rust packages, jsdom and the Rust compiler, on the cloud machine, for the
  later v2 phases too. A package the project doesn't list yet needs a yes of
  its own.
- `CARGO_INCREMENTAL=0`, and start the first build in the background at once
  (about 15 minutes; don't edit the crates while it runs). To build only once,
  run every cargo test with the same packages: `-p docugrid-typeset
  -p docugrid-docx -p docugrid-core -p docugrid-cli -p docugrid-ast
  -p dgd-vault -p docugrid-redteam`.
- Don't run the whole red-team corpus on the cloud machine: without the render
  worker, `workbook-bomb` takes all its memory. `REDTEAM_ONLY=documents` runs
  this phase's cases.

## The seven sessions

1. **MD-1:** the file format. (Done.)
2. **MD-2:** document settings that live values, tables, charts and pivots read. (Done.)
3. **MD-3:** the Documents panel. (Done.)
4. **MD-4:** style changes for each document. (Done.)
5. **MD-5, first half:** a group as one PDF or Word file. (Done.)
6. **MD-5, second half:** printing from the app, for a document and a group. (Done.)
7. **MD-6:** mail merge; the guide pages of the phase. (Done.) A small session of its own then opens the pull request:
   see "Ready for the pull request".

## The file format (session 1)

- **In the package:** `documents.json` (the list) and `documents/<id>.json` for
  each document, in place of `document.json`; the manifest's format version is 2
  (`LISTED_FORMAT_VERSION`). **A file with one document that nobody named, in the
  default group, is still written as before** (version 1), so an older DocuGrid
  opens it. An older one refuses a version 2 file with "unsafe or unknown entry
  documents.json"; from this build on, a file of a later layout says that a newer
  DocuGrid made it (`VaultError::Newer`).
- **The list:** `docugrid-ast/src/documents.rs`. `DocumentList { open, groups }`,
  `DocumentGroup { name, documents }`, `DocumentEntry { id, name }`. No name: the
  title is shown. Group names differ by more than capitals; a document is in one
  group; a group may be empty; 200 documents, 100 groups. The id of a document from
  a file without a list is `main`.
- **`Package`** (`dgd-vault`): `document()` is the open document, as ever, so most
  code didn't change. `documents()` gives all, the open one first; `switch_to`,
  `add_document`, `list`, `open_id`, `document_of`. All documents are read, checked
  and kept in memory as text; only the open one is laid out.
- **The session:** `docugrid-core/src/documents_ops.rs`. Each document has its own
  undo steps, kept while another is open (`Documents::elsewhere`), session only. If the
  theme changed meanwhile, its theme steps are forgotten (they put back whole themes),
  and all its steps if one of them also edited the text.
- **A rename in Calc** (table, sheet, named cell) goes into every document and its undo
  steps (`rename_in_documents`, `History::edit_blocks`), both ways with Calc's undo. A
  Calc step that is also an undo step of a document can only be undone with that
  document open; the message names it.
- **Shared by the file:** tables, views, charts, theme, pictures, fonts, the agent log.
  Each document's own: text, comments, tracked changes, saved texts, sources, details,
  versions.
- **Versions:** `versions.json` says which document each is of (left out for `main`);
  `versions/<time>.zip` is still a package of one document. **Going back in a file with
  a list brings back the text alone**, with its pictures and the charts deleted since:
  the tables and the theme are the other documents' too. A save keeps a version of each
  document edited since the last one.
- **Fonts kept in the file** (`kept_fonts`): the open document and those edited since the
  last save are laid out to see which faces they use; for the others, what is kept of
  their families stays.
- **Agents:** `documents`, `switch_document { id }`, `add_document { title, group? }`; the
  state has `document` (the open id) and `documents` (how many). In the MCP text.

## Document settings (session 2)

- **The values** are `Document::settings` (`docugrid-ast/src/settings.rs`): a name and a
  text, number or date. So they are in the document's undo, versions and file part. The
  edit command `set_settings` puts the whole list; the request `set_document_setting
  { name, value? }` one. A new document starts with those of the open one. Names are one
  matter for the whole file, as views and formulas name them: `missing_settings` in the
  state lists what a view, a formula or another document has and the open one hasn't.
- **Live values and Calc** read `Settings[Period]` (`docugrid-calc/src/settings.rs`). It
  looks like a table but is in no sheet: the rewriter puts the value in the formula IronCalc
  gets. New tables can't be called Settings; in an old file with such a table, the table wins.
- **Steps** read `{"kind":"setting","name":"Period"}` (`Expr::Setting`; `SETTING('Period')`
  in the steps editor) and a pivot filter has `setting` in place of `keep`.
  `DataQueries::with_settings` puts the values in before each run, so the data engine knows
  nothing of settings.
- **Each document's rows** (`docugrid-core/src/settings_ops.rs`): a view that reads a setting,
  itself or through what it is built on (`Session::behind`), is worked out once for each
  document. `SettingRows` keeps the rows by document and view, saved in `setting_rows.json`
  (32 MB at most; the open document first). Calc's tables and the charts hold the open
  document's: `settle_settings`, called by `state()`, puts them there after a switch, a
  changed setting, an undo in Calc or new steps, and runs the engine only for what is
  missing. Refresh works out all documents. Going to another document therefore needs no
  engine and no linked files.
- **Never another document's numbers:** when rows can't be worked out, the view is on the
  state's `broken` list and both exports are refused until it can.
- **The app:** File › Document settings (`settings.js`, `settingsmodel.js`), a list to pick a
  setting in the Filter rows step and in the pivot builder's Filters, and the settings on top
  of the live value picker. After any change of settings or document, `settings.js` tells the
  rest of the app that Calc changed.
- **Templates** may have `document.settings`, with fields in a text, and pivot filters that
  read them (in TEMPLATE-GUIDE.md).

## The Documents panel (session 3)

- **The list's changes** are in `DocumentList` (`rename`, `move_to`, `add_group`, `rename_group`,
  `move_group`, `remove`, `remove_group`, `put_back`): each does all or nothing. `Package::arrange`
  runs those that add or lose no document; `take_document`, `take_group` and `put_back` are the
  rest. The session's side is in `documents_ops.rs`. These answer `documents` (the list, `deleted`
  and the state), or `document` when another one was opened by it.
- **Commands:** `duplicate_document`, `rename_document`, `move_document`, `delete_document`,
  `add_group`, `rename_group`, `move_group`, `delete_group`, `restore_deleted`, and
  `template_create { add_to }`. All in the MCP text. State has `document_name`.
- **Deleting asks nothing, because it can be taken back** (`restore_deleted`, the last one
  first, 20 at most) until the file is closed, also after a save. `Deleted` keeps the text, undo steps
  and versions; Calc's renames go into it too. A Calc step made together with one of its edits
  waits for it to come back. The other changes of the list have no undo.
- **A template into the open file** (`template/fit.rs`): a table with the same columns, a pivot
  with the same layout and a key figure with the same formula are shared; anything else by a taken name
  is renamed (`Deposits_2`) in the template's data and text first. Charts are always the
  document's own. Its page designs join the theme (`join_look`), under a new name if the file has
  another by that name; its own styles only where the file has none by that id; **fonts, sizes and
  colours stay the file's**. The data is one step of Calc's undo.
- **Layouts:** `LiveCall::Update` names the document (`LiveDocument`: a number for the opened file
  and the document's id). `LiveHost` keeps the layout of the one on show and of the last three
  others of the file, 200 pages together at most, and drops those first when memory runs short. An
  update for another document than the last one answers with every page as changed.
- **The app:** `documents.js` (panel, menus, keys, dragging), `documentsmodel.js`. The panel is left of
  the outline; View › Documents or File › Documents in this file shows it, and it opens by itself for a
  file with several documents. A switch goes through `open-answer` like an opened file, with
  the cursor put back where it was. `openTemplates(group, made)` adds to the file.
  Dragging uses mouse events: the web view on Windows gives HTML drag and drop to files dropped
  on the window. **The outline's own drag (`outline.js`) uses the HTML kind and may not work in the
  Windows app; nobody has checked.**

## A document's own look (session 4)

- **The model:** `Document::look` (`docugrid-ast/src/ownlook.rs`): `DocumentLook { type: TypeChange,
  styles: { id: StyleChange } }`, only what differs from the theme, so undo, versions, duplicates and the file
  part follow by themselves. The edit command `set_look` puts the whole of it. A part that the file sets
  and the document has automatic is named (`not_from_file` for words, the format's `not_from_style` for
  the rest). `InParts` is the one place that knows the parts of a look; `ParagraphFormat::over` uses it too.
- **Putting it on top:** `Theme::with_look` (`docugrid-typeset/src/theme/ownlook.rs`), and in the session
  `OpenDoc::theme_of(document)`. **`OpenDoc::theme` is the file's alone: whatever lays out or shows a document
  asks `theme_of`.** The Word copy, the preview and the kept fonts get it that way. Master pages are not in it.
  Headings 4 to 6 follow the document's Heading 3 where the file's follow the file's.
- **Requests:** `scope: "file"` (the usual) or `"document"` on `set_report_look`, `set_document_font`,
  `set_hyphenation` and `save_style`, which take the whole look wanted; the session keeps the difference
  (`changes_from`, `StyleChange::between`). `follow_file_look { style? }` goes back. `set_report_look` now has
  `font` and `hyphenate`. In the state, `type_look` and `styles` are with the changes on top, `own_look` has the
  changes and `file_look` the look without them (both left out when there are none). In the MCP text.
- **The app:** `lookscope.js` (the choice at the top of a window, `scopeChoice`; a menu for the Font and
  Hyphenation buttons, `askScope`) and `lookscopemodel.js`. A file with one document and no changes of its own
  isn't asked. A window starts at the document when that has changes there, else at the file; going to the other
  takes along only what was changed in the window (`carry`, `carryStyle`). Page setup says that other
  documents have the same master page. The Hyphenation button did nothing since Phase 12 (a missing import): mended.
- **Decisions:** a new style, a style's name and deleting one are for the whole file. A new document, also from a
  template, starts with the file's look (the template's own fonts, sizes and colours are still left out).

## A group as one file (session 5)

- **The request:** `group` on `export_pdf` and `export_docx` (`GroupExport`: `name`, `title`, `numbers` `restart` or
  `run_on`, `cover`, `contents`, all optional). In the MCP text. The answers are those of a document.
- **The session's side** is `docugrid-core/src/export_ops.rs`, where both exports of a document now are too. `bundle`
  checks and copies all that is needed (`Bundle`) before asking where to save: for each document it calls `work_out(id,
  false)`, opens it in the package for a moment and takes a `snapshot`, then puts the open one's numbers back. The
  pictures are copied once for all (`Arc<AssetStore>`). Problems name their document. The group's own pages (`front`) are
  a document made on the spot, on the file's `cover` and `front-matter` master pages.
- **The PDF** (`docugrid-typeset/src/group.rs`): each document is a job of its own (`Job::Part`), so one layout at a time is
  in memory; then `Job::Join` joins the PDFs (`merge::join_group`) and adds the layers and sign-back marks. So the group is
  one PDF with one mark and one SHA-256, and the sign-back studio needed no change. `Around` says what a document needs to
  know of the others: the numbers it goes on from, the page count, left or right page, the group's contents. When that
  changes after a later document is laid out, only the documents concerned are laid out again.
- **Shared ids:** nothing is renamed in the documents. The join gives each document's destinations and structure ids an
  ending (`.doc1`); in Word the bookmarks have the document's place in their names (`dg1x5`).
- **Word** (`docugrid-docx/src/group.rs`): one `Writer` a document, each going on in the parts of the one before
  (`next`). Restarts are Word's own (`w:start`, `SEQ … \r 1`, `numRestart`), a document's lists keep to its bookmark
  (`TOC \b`), and "page of pages" is the number of the document's last page. A second look gets a second set of styles,
  "heading 1 (2)" (`looks.rs`).
- **The app:** Publish › What to export (only for a file with several documents), and Export as one file… in a group's
  menu. `exportmodel.js`.
- **Decisions:** with numbers that start again, the group's contents list gives the page in the PDF, and in Word links
  without page numbers; it lists documents only. With numbers that run on it lists their headings of levels 1 and 2 too, and
  "restart page numbers" of the master pages is left out. A document's own contents list always shows that document alone.
  Documents are called as in the panel. Endnotes stay at each document's end and always start again.
- **CI:** the Linux job has veraPDF check four group PDFs (`DOCUGRID_PDF_OUT`). It has not run yet.

## Printing (session 6)

- **The request:** `print { signback_marks?, changes?, group? }` (`Request::Print`), answered by `printed { printer,
  sheets, warnings }`, `cancelled`, `export_blocked` or an error. People only (`policy.rs`); not in the MCP text, as
  other people-only commands aren't.
- **The session's side** is `print_ops.rs`: the same `bundle` as the export (so the same checks and blocks), then the
  dialog, then in `Step::Later` the PDF with the preset `Print` and layers off (`Bundle::pdf`, which the PDF export uses
  too), opened again to draw its pages.
- **What every system shares** is `docugrid_core::print` (`print.rs`, with unit tests): `print_order` (ranges, copies,
  collate; pages past the end are left out with a note), `place` (own size in the middle, smaller only when larger than
  the paper), `is_landscape`, `draw_dpi` (the printer's, at most 300, less for pages over 36 million pixels),
  `PrintPages` (the PDF's pages drawn with hayro, as BGRX rows from the top; `signback_core::Exported::render_rgba` is
  new) and the `Printer` trait.
- **`Host::choose_printer`** has a default that answers `NO_PRINTER`, so the harness, the CLI and the tests' hosts
  needed no change. `tests/session.rs` has a stand-in printer (`PaperTray`) that draws every sheet.
- **Windows** (`apps/desktop/src/printer.rs`, all the unsafe calls): `PrintDlgExW` on a thread of its own with COM
  (STA), owned by the main window (`hwnd()`), with `PD_RETURNDC`, no selection and no current page; copies and collate
  are done by DocuGrid (`nCopies`, `PD_COLLATE`). Printing: `StartDocW`, for each run `ResetDCW` to turn the paper when
  the page's direction differs, `GetDeviceCaps` (physical size, offsets, dpi), `StretchDIBits` of a 32-bit picture,
  `EndPage`; `AbortDoc` on an error. windows-sys features added: Gdi, Storage_Xps, System_Com, System_Memory,
  UI_Controls_Dialogs. It was checked with clippy for `x86_64-pc-windows-gnu` in a scratch crate with the same
  windows-sys 0.61.2 (the app itself can't be built on Linux); it has never run.
- **The app:** Publish › **Print…** (beside the exports, with the same group and choices), **File › Print…** (the open
  document), and **Print…** in a group's menu in the Documents panel (`emit('print', name)`). `printedLine` in
  `exportmodel.js`. Ctrl+P still opens the page preview, as before.

## Mail merge (session 7)

- **The request:** `merge { table, name_by?, one_file? }` (`MailMerge`) on `export_pdf`, `export_docx` and `print`, for the
  open document only. A file for each row answers `exported_files { file_names, warnings }`; one file answers as a document
  does. `mail_merge_table { table, name_by? }` tells which settings the columns fill, a setting for each column to add, and
  the rows' names; `preview` takes `merge_row { table, row }`. In the MCP text.
- **The session's side** is `merge_ops.rs`. `MergeTable` is the table as read once, before anything is filled. A setting
  takes the column of its name, or of its name but for signs that a setting can't have (`Limit (Tk)` is `Limit Tk`). The
  setting's kind decides: text gets what Calc shows, with the cell's format; a number or a date needs one, or the row is
  named as a problem. `with_settings` (`settings_ops.rs`) shows the open document with each row's settings and puts all
  back, also after an error; nothing is kept, marked as changed or undone.
- **The copies are the members of a `Bundle`**, so one file is a group whose numbers start again, with the rows' names as
  bookmarks, and printing needed nothing more. `ExportOf` says what an export is of. `save_each` writes the files beside the
  one asked for (`Letter - Dhaka.pdf`), never over one that is there; no new dialog, and an agent's folder check holds.
- **Smaller joined PDFs:** `share_alike` (`merge.rs` of typeset) keeps pictures, fonts and colour profiles that are alike
  once, for groups too. `ResolvedData` now copies only the tables that the document uses.
- **The app:** `mailmerge.js`, `mailmergemodel.js`; in Publish's **What to export**, which is now there for a file with a
  Calc table too, and **File › Mail merge…**. `publish.js` has one function (`make`) for the PDF, the Word copy and
  printing, and shows only the last of several page drawings asked for. Opening another document resets the choice.
- **The guide:** two new pages (`several-documents.md`, `mail-merge.md`), and `export-pdf.md` is now "Export or print a
  report".

## Ready for the pull request

Session 7 opened none: do it from the newest commit of `phase-md`, into `main`, with the text below. Merge when the 7
checks are green, then set MD to done in `roadmap-v2.md`.

**Tests that always fail on the cloud machine** (they pass in CI): five need the data engine, one is the font test beside
another. Session 7's list is at the end of "Known limits".

**Tested only with a stand-in:**
- Document settings and mail merge with the data engine: `views_read_the_settings_of_the_open_document` (core) runs for
  real only in CI.
- Printing: `printer.rs` was only checked with clippy for Windows in a scratch crate.
- PDF/A and PDF/UA of a group: veraPDF runs in CI only.

**Where a check may fail first:**
1. *Windows lint & tests:* `apps/desktop/src/printer.rs` and `host.rs` (`hwnd()`), never compiled in the app.
2. *Linux render engine tests:* veraPDF on `group-*.pdf`. If only that fails, look at the ids and the outline that
   `join_group` writes, then at `share_alike`.
3. *End-to-end:* `help.spec.mjs` and `guide.spec.mjs` (renamed page, new guide pages), `files.spec.mjs` and
   `tracking.spec.mjs` (Publish), and any that count the File menu or the Publish panel. None ran here. The new panels have
   no e2e test of their own; one that exports a mail merge from the window would be worth adding.
4. *Windows release build:* the portable zip was 81 of 85 MB before this phase.

**Draft of the text:**

> **Phase MD: several documents in one file, printing and mail merge**
>
> Before: a report file held one document. Printing meant exporting a PDF first, and a letter to each branch meant editing
> and exporting it once for each.
>
> After: a file holds several documents in groups, in a Documents panel. They share the tables, charts and look; each has its
> own text, settings (such as the period) and changes to the look, so the same data gives each its own numbers. A group
> exports as one PDF or Word file, or prints, with numbers that start again or run on. Mail merge makes a copy of a document
> for each row of a table, as a file each, one file or a print job.
>
> How: files with several documents have format version 2; one with a single document is still written as before. Only the
> open document is laid out. A group's PDF is each document's PDF joined, with one sign-back mark. Printing draws the PDF's
> pages through the Windows print dialog. Notes: `docs/phase-md-notes.md`; checks on the owner's PC:
> `docs/phase-md-manual-checks.md` (1 to 85).

## Not done, for a later phase

- **A renamed setting** isn't written: it would go through every document, formula and step, as
  `rename_in_documents` does.

### Known limits

- Mail merge: 500 rows at most; all rows of the table (filter them in a view first); one table; no progress or cancel while
  it works. The numbers for all copies are worked out before the export goes to the background, so the window waits for
  that, longest where a view reads the setting. In one PDF, fonts are shared only between copies that use the same letters
  of them. Printed on both sides, the next copy may start on the back of the last one's page. No email.
- Printing (session 6): pages are sent as pictures, at most 300 dpi, so a 600 dpi printer prints text a little less
  sharp than from a PDF reader, and a big job is large in the printer's queue. No "current page" or "selection" in the
  dialog. The paper's size isn't changed for a page: a larger page is made smaller. Every layer prints. No cancel button
  of DocuGrid's own while it prints (the printer's queue can cancel). Sign-back of a page printed this way needs a PDF
  exported with the same choices; whether it is found is item 72.
- A group's PDF has the fonts of each document once for each, so many short documents make a larger file than one long one.
- In the Word file of a group, a contents list is filled when Word updates its fields. LibreOffice shows the first
  footnote of a later document as 0; by the format's rules Word starts at 1 (nobody has looked in Word itself).
- Word hyphenates and mirrors margins for the whole file: when one document of a group needs it, all get it.
- The pages in Publish are the open document's, also with a group chosen.
- The group's cover has the title alone. For a cover of one's own, a document with it can come first in the group.
- A document can't change line spacing of the whole text, table and figure words, or master pages for itself: for
  other pages it takes a copy of the master page.
- A file with a document that has a look of its own can't be opened by an older DocuGrid ("unknown field `look`").
- "No text uses it" in the window that deletes a style counts the open document only.
- "New group…" in the windows makes a group called New group, to rename after.
- A document can't be copied from one file to another.
- Deleting a document leaves the tables and charts that only it used.
- The panel keeps no place of its own between files: it opens for a file with several documents.
- Broken references are listed for the open document only; so are find, spelling and the
  word count.
- Standard texts and sources are each document's own.
- Saved SQL views can't read a setting; a step on top of one can. Text tests (contains and
  the like) can't either.
- A pivot table's columns are those its field had when it was built: with a setting in
  Filters, those of that document.
- Cells typed over in a table that such a view fills are lost when another document is opened.
- Going back to a version works the views out again.
- **Checked on the cloud machine:** ast, vault, core, cli and lib tests (the known failures:
  four need the data engine, one the font test beside another, which passes alone), clippy,
  the red-team corpus but for the hostile workbooks (12 new cases). Not run: the
  Windows app, e2e, memory with several long documents, typing speed (a key does nothing new).
- **Session 2, on the cloud machine:** the same tests, clippy, the red-team cases `settings`
  and `documents`, and the window with jsdom. The rows of each document were tested with a
  stand-in for the data engine (`settings_ops_tests.rs`). The test with the real one,
  `views_read_the_settings_of_the_open_document`, is the fifth that fails on the cloud
  machine for want of it: its first real run is session 7's checks.
- **Session 3, on the cloud machine:** the same tests (the same six failures: five need the data
  engine, one the font test beside another), the render worker's, clippy, the red-team cases `documents`,
  and the panel with jsdom. Not run: the Windows app, e2e, memory with several long
  documents. A pivot that reads a setting, in a template added to a file, needs the engine
  too: item 34 of the manual checks.
- **Session 4, on the cloud machine:** the same tests (the same six failures), typeset's, clippy, the red-team cases
  `documents`, `look` and `settings`, 248 unit tests, the windows with jsdom in both editors, and a Word copy whose
  styles were read (not opened). Not run: the Windows app, e2e, typing speed (a key copies the theme as before, and
  puts the changes on top when there are any). The disk filled up at 60 GB of builds: test programs take 1 GB each, so
  delete those in `target/debug/deps` between packages.
- **Session 5, on the cloud machine:** typeset's group and pieces tests, docx, core and cli (the same six failures),
  the render worker's, clippy, the red-team cases `documents`, 250 unit tests, Publish with jsdom to a PDF and a Word file,
  and the Word file opened in LibreOffice. Not run: the Windows app, e2e, veraPDF, memory with several long documents. The
  template guide's test, which runs only when core is tested together with the cli, had failed since session 4: mended.
- **Session 6, on the cloud machine:** core and cli tests (the same six failures), the new print tests with the stand-in
  printer (one document, a group with a cover, no printer), clippy, 251 unit tests, `npm run check`, Publish and the menus
  with jsdom (the harness answers that there is no printer), and `printer.rs` with clippy for Windows in a scratch crate.
  Not run: the Windows app, a real printer, e2e, typing speed (no key changed). Manual checks 61-72.
- **Session 7, on the cloud machine:** ast, vault, docx, core, cli and typeset tests (the same six failures: five need the data
  engine, one is the font test), the red-team cases `documents`, clippy (typeset, core, cli), 255 unit tests, `npm run check`,
  and mail merge in the window with jsdom: columns made settings, a row's page, a PDF each, one Word file, and printing up to
  the harness's "no printer". 100 one-page letters took 1.3 seconds, with no data engine and no sandbox. A view that reads a
  merged setting ran with the stand-in engine only. Not run: the Windows app, e2e, veraPDF, a real printer, real Word, typing
  speed (a key now copies only the tables the document uses).
