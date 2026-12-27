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
- No pull request until session 7: it opens the one PR, runs the full checks,
  fixes, merges, and brings the guide pages (`docs/guide`) up to date.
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
5. and 6. **MD-5:** export and print a group; printing from the app.
7. **MD-6:** mail merge; the phase's end.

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

### For the next sessions

- **MD-5 and MD-6:** `work_out(id, false)` puts a document's numbers in Calc and the charts
  without opening it; end with the open one. For mail merge, set the settings from the row's
  cells and call it for each row, but don't keep the rows. A number is shown plain (`1250000`):
  mail merge may want the cell's own format, for example by filling a text.
- **MD-5:** a combined export must give block ids that two documents share new names, and
  start list numbers and citations afresh in each document.
- **MD-5, looks:** each document of the group has its own `theme_of(document)`. The typesetter and the Word export
  take one theme for all they are given. For a PDF, lay out each document with its own and join them. In Word,
  styles are by name for the whole file: a style or heading that two documents show differently needs an id and name
  of its own for each look (`own_styles.rs`), or its look written out. `snapshot` reads the open document; `used_faces`
  shows how to take another one's (switch the package for a moment).

- **A renamed setting** isn't written: it would go through every document, formula and step, as
  `rename_in_documents` does.

### Known limits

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
