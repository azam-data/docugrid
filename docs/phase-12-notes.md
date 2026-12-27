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
   (Done.)
3. **12-2a:** own styles for paragraphs and words. (Done.)
4. **12-2b:** Headings 4 to 6 and list formats, with the styles' last ends (below).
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
- **Checked on the cloud machine:** calc, ast, core (but the tests that need the
  data engine, now four, and the font test that fails beside another), cli, typeset and docx
  tests, 216 unit tests, `npm run check`, clippy; the quarterly report made with
  `dgd template new`, as a PDF (looked at) and a Word copy (not opened). Not run:
  `a_refresh_gives_the_pivots_of_a_template_again` past its refresh (it compares
  `pivot.rs` with the real data engine: watch it in the phase's CI), e2e, the
  bar in a browser, the Windows app. Typing does nothing new.

## The list of templates, fields of several lines (session 2)

- **Where:** `docugrid-core/src/template/library.rs` lists and reads template
  files (the app and `dgd` both use `load`); `template_ops.rs` has the
  session's requests: `templates`, `template_preview { id }`,
  `template_open { id }` (no id: the file dialog, or `file` for an agent) and
  `template_create`. UI: `templates.js` with the window `modal-template`; it
  answers with `open-answer`, which `main.js` handles. `openModal` and
  `closeModal` are now in `dom.js`.
- **The list** is the folder `templates` beside the program
  (`SessionConfig::templates`; `DOCUGRID_TEMPLATES` for development): each
  `.json` there or one folder down. The `id` is its place there, looked up in
  a new listing each time, never joined to a path. A file that isn't valid JSON
  is listed, so its mistake can be seen; JSON of another kind isn't.
- **A preview** is page 1 with the fields' examples filled in
  (`with_examples`), made as a report of its own that takes the open report's
  place only while `snapshot` runs. 10 to 17 ms each here; not kept.
- **Fields of several lines:** `"multiline": true` (optional; an older DocuGrid
  refuses the template). `fill_run` puts line breaks in running text;
  everywhere else `one_line` joins the lines with a space. 2,000 characters.
- **Agents** can now use all four requests, and `dgd template list`;
  `dgd template new` takes `--set` again for each further line.
- **Known limits:** people's own templates go in that same folder, so they have
  to be copied to a new version's folder; no picture beside the fields; going
  back to the list forgets what was typed.
- **Checked on the cloud machine:** core (`template`, `signback_studio`,
  `session` but for the four data engine tests and the font test), cli and lib
  tests, clippy, 216 unit tests, `npm run check`, and the window in jsdom on the
  test server. Not run: e2e (`templates.spec.mjs` has a new test), the Windows
  app; nobody has looked at the list or the pictures on a screen yet.

## Own styles (session 3)

- **The model:** `docugrid-ast/src/style.rs`. `OwnStyle { name, kind, text:
  Marks, align, format: ParagraphFormat }`, kept in the theme (`Theme::styles`,
  by id; left out when empty), so templates carry them. Text names one in
  `ParagraphFormat::style` or `Marks::style`, so all that carries a format or marks
  (edits, tracked changes, the painter, Enter) carries the style too. The id
  stays when the name changes. A name with no style behind it says nothing:
  deleting a style leaves the text alone, and a new style never gets an id that
  text still names.
- **How they add up:** a paragraph takes from its style each `FormatPart` it
  doesn't set itself; `not_from_style` lists parts it keeps apart though they are
  automatic. Bold, italic, underline, strike and small caps turn over (as in
  Word); other marks come over the style's. A link keeps a link's colour.
  `styled_blocks(blocks, &styles)` works it all out. **Phase MD:** it takes the
  styles as a map, so a document can put its own over the file's.
- **PDF and pages:** `Ctx::section` lays out `styled_blocks`; `style_text` gives
  live values and the like the style's look; `spacing.rs` sets lines apart by the
  style's size. **Word:** `docugrid-docx/src/own_styles.rs`: real Word styles
  (`Own-<id>`); headings, lists and paragraphs whose own parts clash with the
  style have the look written out.
- **App:** `ownstylesmodel.js` (the same rules, unit tested; change it with
  `style.rs`), `ownstyles.js` (the window, giving a style, the style box's groups
  `own:` and `word:`), a style sheet made in code for the classic editor.
  `changeFormat` in `paragraph.js` works on the format as it shows and keeps only
  what differs from the style; read `shownFormat`, not `attrs.format`, to show one.
- **Agents:** `save_style { id?, style }`, `remove_style { id }` (theme undo steps),
  `styles` in the state; in the MCP text and `TEMPLATE-GUIDE.md`. A template that
  names a style it doesn't have is refused.
- **Known limits:** a heading's number and a list's numbers and bullets keep
  the report's look in the PDF; built-in styles can't be changed here (session 5's
  window does their fonts and colours); no style builds on another; a style's
  highlight shows in the classic editor on words only; the bundled fonts have no
  italics, so italic shows only with a PC font (as before); saved texts bring
  their style's name, not the style, to another report.
- **Checked on the cloud machine:** ast, typeset, docx, core and cli tests (four
  known failures: the data engine), 223 unit tests, `npm run check`, clippy, the window in
  jsdom in both editors, a sample as a PDF and as a Word copy through LibreOffice
  (the same look). Not run: e2e (`ownstyles.spec.mjs` is new), the Windows app,
  real Word, and the typing speed: a key now copies the section's blocks when it
  uses styles, so measure a long report with styles at the end of the phase.

## For session 4 (Headings 4 to 6, list formats)

- **Headings stop at 3 in:** `docugrid-ast/src/validate.rs` (a heading's level,
  a contents list's levels), `heading_size_pt: [f64; 3]` in `Typography`
  (`docugrid-typeset/src/theme.rs`, and `TypeLook` in `ipc.rs`), `compile.rs`
  (about line 973) and `compile/spacing.rs`, `docugrid-docx/src/lib.rs` (about
  line 2032), and in the UI `pagelook.js`, `schema.js` (a contents block's
  levels), `editor.js` and the style box. A theme with three sizes must still
  load, and `TEMPLATE-GUIDE.md` says three.
- **Lists** are `BlockContent::List { ordered, items }` in
  `docugrid-ast/src/model.rs`; drawn in `compile.rs`, read back in
  `readback.rs`, exported in `docugrid-docx/src/lib.rs`.
- **List formats** (1, a, i, 1.1, bullets of your choice, start at a number,
  continue the list above) must also be in `StyledAs::List` (`track.rs`: the look
  before a tracked change), in the Word copy's `numbering`, in `validate.rs` and in the
  classic editor's lists. If a style is to carry a list format, put it in `ParagraphFormat` as a
  `FormatPart`; else leave it on the list.
- **Heading and list numbers in a style** (the limit above) can go with this.
- Both `Document` and `Theme` refuse keys they don't know, so new ones must be
  optional and left out when unused.
