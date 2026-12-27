# Phase 12 notes (for the next session)

Read this first instead of exploring the code. Keep it short; update it at
the end of each session. Plan: `roadmap-v2.md`, Phase 12 (templates, own
styles, list formats and the report's look, 5 sessions).
`phase-tc-notes.md` and `phase-wp-notes.md` cover the phases before.

## How this phase is built

- One branch, `phase-12`, made from `main` on 2026-12-27 (2035cb3). Each
  session is a new thread: start from the branch's newest commit, read this
  file, do your part, run quick local tests for what you touched, commit, push,
  and add to this file and `phase-12-manual-checks.md`.
- No pull request until session 5: it opens the one PR, runs the full checks,
  fixes, merges, and brings the guide pages (`docs/guide`) up to date.
- Packages: the owner said yes on 2026-12-24 to the project's listed npm and
  Rust packages, jsdom and the Rust compiler, on the cloud machine, for the
  later v2 phases too. A package the project doesn't list yet needs a yes of
  its own.
- `CARGO_INCREMENTAL=0`, and start the first build in the background at once
  (about 15 minutes). To build only once, run every cargo test with the same
  four packages:
  `-p docugrid-typeset -p docugrid-docx -p docugrid-core -p docugrid-cli`.

## The five sessions

1. **12-1a:** templates with tables, key figures, pivot tables, charts, live
   values and sparklines; sample figures. (Done.)
2. **12-1b:** the list of templates with previews; fields of more than one line.
3. **12-2a** and 4. **12-2b:** own styles, Headings 4 to 6, list formats.
5. **12-3:** the report's look; the phase's end.

## Templates with data (session 1)

- **The format** (still version 1; all of it optional): `tables`, `figures`,
  `pivots` and `charts` beside `images` in the template. The reference is
  `templates/TEMPLATE-GUIDE.md`, which a test holds to the format.
- **Where:** `docugrid-core/src/template/data.rs` has the parts as written
  (`TemplateData`) and `build`, which makes the workbook, charts and Data panel
  views (`ReportData`). `template/pivot.rs` makes a pivot table's steps (the same
  as `pivotBuilder` in `data.js`: change both) and works out its first result
  itself, so no data engine is started. `check_data` in `template.rs` builds it
  all with the fields' examples and tries every live value.
- **Each table is on a sheet of its own**, named after it, from A1, so it has
  room to grow. Key figures are named cells on the sheet **Key figures**; a
  live value names them (`total_deposits`). `resolve_references` in
  `docugrid-calc` now shows a named cell with its own number format.
- **Fields in cells:** a cell that is one field alone becomes a number when one
  is filled in, never a formula. Not in column names or formulas.
- **Sample figures:** `Document::sample_data` (left out when empty; an older
  DocuGrid refuses a report that has it) keeps a mark, a hash, of each sample
  table's values. A table that still gives a mark is unchanged, whatever its
  name, and undo works by itself (`docugrid-core/src/samples.rs`). The state has
  `sample_tables` (to type over) and `sample_pivots` (to refresh), exports have a
  note, a save forgets the marks that no table gives, and
  `keep_sample_figures { tables }` drops them. UI: `samplefigures.js`,
  `samplesmodel.js` (unit tested), the bar `samples-banner`.
- **Decisions:** pivot columns come in the order their values first stand in the
  table (months stay in order); the app's builder sorts them. A total belongs in
  a key figure, not in a table's last row.
- **Known limits:** no scatter charts, linked files, saved SQL views or pivot
  tables over two linked tables in a template; changing one figure of a table
  counts as having replaced them all; pivot tables wait for **Refresh All Data**
  after their table changes (as everywhere), and the bar says so while they still
  show the sample's result.
- **For session 2:** a preview can come from `check` + `start_from_template` in a
  session of its own (or `Built` + `report_data`) and a render of page 1: nothing
  in it needs the data engine. `fill` refuses line breaks in a value
  (`char::is_control`); a field of several lines needs `Inline::LineBreak`s in the
  document's texts, and a plain space in titles, headers, cells and charts. The
  dialog is `modal-template` in `index.html`, `templateFields` in `main.js`.
  Shipped templates are in `templates/`, beside the program in the zip.
- **Checked on the cloud machine:** calc, ast, core (but the tests that need the
  data engine, now four, and the font test that fails beside another), cli, typeset and docx
  tests, 216 unit tests, `npm run check`, clippy; the quarterly report made with
  `dgd template new`, as a PDF (looked at) and a Word copy (not opened). Not run:
  `a_refresh_gives_the_pivots_of_a_template_again` past its refresh (it compares
  `pivot.rs` with the real data engine: watch it in the phase's CI), e2e, the
  bar in a browser, the Windows app. Typing does nothing new.
