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
3. **MD-3:** the Documents panel.
4. **MD-4:** style changes for each document.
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
  state has `document` (the open id) and `documents` (how many). In the MCP text. The app
  itself doesn't send them yet, so there is no Help text: it comes with the panel.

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

### For the next sessions

- **MD-3, settings:** the panel can open the window with `openSettings()` or take its list
  over (`settingRows`, `settingsFrom`); it is of the open document. A deleted document's kept
  rows are left out at the next save (only listed documents are written). A duplicate needs
  nothing: `SettingRows::of` takes the rows of a document with the same settings.
  Renaming a setting isn't written: it would go through every document, formula and step, as
  `rename_in_documents` does.
- **MD-5 and MD-6:** `work_out(id, false)` puts a document's numbers in Calc and the charts
  without opening it; end with the open one. For mail merge, set the settings from the row's
  cells and call it for each row, but don't keep the rows. A number is shown plain (`1250000`):
  mail merge may want the cell's own format, for example by filling a text.
- **MD-3:** rename, move, duplicate and delete are not written; add them to `DocumentList`
  and `Package` beside `add`. Decide whether they can be undone (adding can't). Deleting
  must drop the document's versions (`Versions::read` does so on opening), its entry in
  `Documents::elsewhere` and `edited`, and Calc steps linked to it. A duplicate can keep
  its block ids: they are unique within a document only. `chart_list` has the blocks of the
  open document; `chart_delete` refuses a chart that another one shows.
- **MD-5:** a combined export must give block ids that two documents share new names, and
  start list numbers and citations afresh in each document.

### Known limits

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
