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
4. **12-2b:** Headings 4 to 6 and list formats, with the styles' last ends. (Done.)
5. **12-3:** the report's look and alignment; the phase's end. (Done.)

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
- **Known limits:** built-in styles can't be changed here (session 5's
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

## Headings 4 to 6 and list formats (session 4)

- **Headings:** `BlockContent::MAX_HEADING_LEVEL` is 6. `HeadingSizes` in
  `docugrid-typeset/src/theme.rs` has six sizes; a theme may give three, and is
  written with three while 4 to 6 only follow Heading 3, so an older DocuGrid still
  reads it. A contents list that doesn't say has Headings 1 to 3, as before
  (`USUAL_CONTENTS_LEVELS`), in the PDF and in Word.
- **The list's look:** `docugrid-ast/src/list.rs`. `ListLook { markers, start,
  continues }` on `BlockContent::List` and `StyledAs::List` (left out when
  automatic). A `Marker` is written as its first item: `1.`, `a)`, `(i)`, `1.1` or a
  bullet; one for each level, so a numbered list can have bullets under it.
  `Document::list_starts` works out the first numbers: a list continues the
  nearest one above with the same first marker. **Phase MD:** it counts through the
  whole file, so it must start afresh in each document.
- **Drawn by** `compile/lists.rs` (Typst's `enum` and `list`; an automatic list is
  written as before) and `docugrid-docx/src/lists.rs` (Word's numbering; a list that
  continues one of the same look is the same list to Word). Both take
  `marker_look`, what a paragraph style gives numbers and bullets: bold, italic,
  colour, font and size. `heading_number` does colour, font and size for headings.
- **App:** `listlook.js` (the same rules as `list.rs`: change both),
  `listmodel.js` (what stands before each item, moving an item, the commands),
  `lists.js` (the menu `fmt-list`), `listPlugin` in `editor.js` (the classic
  editor's numbers, `data-marker`). Tab and Shift+Tab at the start of an item move
  it; before, no item could be put under another but by a paste.
- **Decisions:** a list format stays on the list, not in a style. The Word copy now has
  the pages' marks in an automatic list too (it had a., i. and other bullets under the
  first level). Turning a list off keeps the items under others (they were lost).
- **Known limits:** one item moves at a time, not a selection; a list pasted from
  Word itself (not the web) gets automatic marks; a bullet that neither the bundled
  fonts nor the PC's has shows as a box; in Word, numbers of three digits stand
  closer to their text than on the pages; moving an item isn't a tracked change; the
  Word copy still has no heading numbers (it never had).
- **Checked on the cloud machine:** ast, typeset, docx, core and cli tests (the
  known failures: four need the data engine, one the font test), 232 unit tests, `npm
  run check`, clippy, the menu and keys in jsdom in both editors, a sample as a PDF and
  as a Word copy through LibreOffice (the same marks). Not run: e2e
  (`lists.spec.mjs` is new), the Windows app, real Word, typing speed (the list
  plugin looks through the blocks on each key).

## The report's look and alignment (session 5)

- **The look:** `set_report_look { look }` (a theme undo step; `ReportLook` in
  `ipc.rs`: what is left out stays) and `type_look` in the state. UI:
  `reportlook.js` (Layout > Report look), `reportlookmodel.js` (the ready-made
  looks, the form; its `sixSizes` is `HeadingSizes::from_three`: change both).
  `changeTheme` in `themechange.js` sends any change to the theme. A ready-made
  look leaves the font and the heading numbers alone. **Phase MD:** each document
  will want a look of its own over the file's.
- **Alignment:** `BlockContent::Heading` and `StyledAs::Heading` have `align` (left
  out at the start, so a report without one opens in an older DocuGrid);
  `FormatPart::Align` is for headings too. `alignSelected` in `editor.js` does all
  the selected paragraphs and headings (it was the first alone); a heading keeps its
  place when its level changes. Keys: Ctrl+L, E, R and J, in `formatKey`
  (`pagemath.js`) and the classic editor's keymap. Ctrl+R never loads the window again.
- **Known limits:** the Word copy has no heading numbers; the look has no line
  spacing (a template can set `leading_em`); lists and captions can't be aligned.
- **Typing speed** (`typingcheck --in-process`, on the cloud machine): 95 keys in 100
  within 16 ms at 33 pages and 33 ms at 108; with every paragraph in a style of its
  own and a list of 40 items in each section (`--styled`, new), 20 ms at 43 pages and
  42 ms at 138. The target is 100 ms.
- **Checked on the cloud machine:** ast, typeset, docx, core and cli tests (the known
  failures: four need the data engine, one the font test), 236 unit tests, `npm run
  check`, clippy, the window and the keys in jsdom in both editors, a sample as a PDF
  and as a Word copy through LibreOffice. The rest (e2e, Windows) is in the pull
  request's checks.
- **Memory of long reports:** the Windows check of a 1,056-page report came to 521 MB
  against its limit of 520 (it had crept from 513 to 520 over the phases before). The
  app's side is about 10 MB lower now: a picture is no longer copied three times while
  it is made smaller (`docugrid-media`), the markup is freed once the worker has it
  (`run_once` in `client.rs`), and the check's own JSON tree, which the app never has,
  is freed before the report is read (`tests/support/report.rs`; about 5 of the 10). To
  measure it on Linux, set `MALLOC_MMAP_THRESHOLD_=524288` for `benchcheck`. The render
  worker, about 447 MB, is most of it: joining the pieces is its highest point.
