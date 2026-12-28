# Phase 13 notes (for the next session)

Read this first instead of exploring the code. Keep it short; update it at
the end of each session. Plan: `roadmap-v2.md`, Phase 13 (known limits from
v1, and an easier ribbon, 7 sessions). `phase-md-notes.md` covers the phase
before.

## How this phase is built

- One branch, `phase-13`, made from `main` on 2026-12-28 (975d3ad). Each
  session is a new thread: start from the branch's newest commit, read this
  file, do your part, run quick local tests for what you touched, commit, push,
  and add to this file and `phase-13-manual-checks.md`.
- One pull request for the phase, after session 7, by a small session of its own
  that runs the full checks, fixes and merges.
- Packages: the owner said yes on 2026-12-24 to the project's listed npm and
  Rust packages, jsdom and the Rust compiler, on the cloud machine, for the
  later v2 phases too. A package the project doesn't list yet needs a yes of
  its own.
- The download is about 82 of 85 MB: add nothing large.

## Running the quick tests

- `CARGO_INCREMENTAL=0`, and start the first build in the background at once (it
  takes 20 minutes or more). To build only once, use the same packages each time:
  `cargo test -p docugrid-typeset -p docugrid-docx -p docugrid-core
  -p docugrid-cli -p docugrid-ast -p dgd-vault -p docugrid-redteam
  -p docugrid-pipeline`. `REDTEAM_ONLY=documents` runs one group of the red-team
  corpus; the whole of it takes all the memory here.
- Six tests always fail here and pass in CI: five need the data engine, one is the
  font test beside another.
- The screen: in `apps/desktop/frontend`, `npm ci`, `npm run build` (commit
  `ui/app.js`), `npm test`, `npm run check`. There is no browser, so the e2e tests
  are written but first run in CI. The window can be tried in jsdom (installed
  outside the repository) with `docugrid-harness`: scripts are in the project
  folder's `.task-notes`.
- The disk fills up: before clippy or another round of builds, delete the test programs
  in `target/debug/deps` (files over 20 MB that can be run).
- The Windows app (`apps/desktop/src`) can't be built here.

## The seven sessions

1. **13-1:** the SQL editor. (Done.)
2. **13-2, first half:** Review Studio keeps its state. (Done.)
3. **13-2, second half:** more than one sign-back round, undo of font changes. (Done.)
4. **13-3, first half:** the References tab, and the Table, Picture and Chart tabs. (Done.)
5. **13-3, second half:** the Header and footer button, the search box for commands, Ctrl+G. (Done.)
6. **13-4:** equation buttons. (Done.)
7. **13-5:** fewer MCP tools, the guide's contents page, the editor chosen under
   View kept between runs; the guide pages of the phase. (Done.)

## The SQL editor (session 1)

- **One editor for two windows:** `sqledit.js` (`sqlEditor`) is the text box of both
  the SQL Editor and the Steps Editor (`data.js`, `sqlQuery` and `stepsEditor`), in
  the main window and popped out. `sqltext.js` has what needs no page, unit tested.
- **Every change the editor makes itself can be undone** with Ctrl+Z, in one step:
  `editor.put(text, start, end)` types it in with `document.execCommand`, the only way
  to change a text box that the web view can undo (`setRangeText` empties its undo
  list). Use `put` for any new button there. jsdom has no `execCommand`, so there it
  falls back on `setRangeText`.
- **Find and replace:** `sqlfind.js`, a bar over the editor's corner (Ctrl+F, Ctrl+H,
  F3, **Find**). The request `find_in_text` runs 11-3's `Finder` on the text, so Bangla,
  quotes and capitals match as in the report; replacing is done in the text box. Not
  for agents, who have their text.
- **Suggestions:** `matchRank` and `suggest`. Tables and columns match on any part, also
  in Bangla; then functions; SQL's own words on their start only. Names come before
  SQL's words only where a table goes (`wantsTable`). A finished word offers only
  longer names of it.
- **Tidy up:** `formatSql`. A CASE goes over several lines when it is nested, longer
  than 60 letters, or holds a query or a `--` note. Tidying twice changes nothing.
  The Steps Editor's Tidy up is Rust's (`steptext.rs`) and leaves a CASE on its line.
- **History in the file:** `docugrid-core/src/sql_history.rs`, the part
  `sql_history.json`: statement and time only, each statement once, 100 of them and
  256 KB at most. `data_sql_run` has `keep` (the editor sends it; agents may);
  `data_sql_history` lists them, `data_sql_clear_history` is for people. Failed
  statements are kept too, as before. It belongs to the file, not to a document or a version.
- **Running a query doesn't mark the report as changed,** so opening a report to look
  something up doesn't ask to be saved. The history goes in with the next save. Clearing
  it does mark it, as the saved file still has it.
- **An older DocuGrid refuses a file that holds a history** ("unsafe or unknown entry
  sql_history.json"), as for all new parts. **Clear history** and a save make it open there
  again. A file with no history is written as before.
- **Windows tell each other:** `Session::data_revision` goes up with every change of
  sources, views or SQL records (`set_queries`); after a request that raised it, the shell
  (`apps/desktop/src/lib.rs`, `refresh_others`) has the other windows read again
  (`__dgRefresh` in the main one, `__dgDataChanged` in an editor's). This replaced a list
  of command names. An editor window also reads the names when it gets the focus, for
  Calc's own edits, which don't raise the number.

**Checked on the cloud machine:** vault, ast, cli and core tests (the six known failures
only), the red-team group `documents`, clippy, the unit tests, and both editors in jsdom
(find, replace, suggestions, Tidy up, history, a new source). **Not run:** the Windows app
(`lib.rs` and `editorwin.rs` were changed and never compiled), Ctrl+Z after the editor's
own changes (jsdom can't), queries with the real data engine, e2e
(`data.spec.mjs` has new steps).

**For the guide, in the last session:** the note on the SQL Editor in `data-steps.md`, and
in `security.md` that a report carries the statements run in it.

### Known limits

- Popping out the SQL Editor still starts with an empty box; the text is in the
  History once it was run.
- The history can be read by whoever gets the file. The History list says so.
- A statement that was open but never run isn't kept.

## The Review Studio keeps its state (session 2)

- **Kept on the PC, never in the `.dgd` file:** `docugrid-core/src/reviews.rs`, the folder
  `signback` beside `recovery` in the app's data folder (`SessionConfig::reviews_dir`). So
  older versions open reports as before, and nobody who gets a report gets a signature.
- **One folder for each exported PDF,** called after its SHA-256: `review.json` (where the PDF
  was, the time, each scan's name, `signback_core::Check` and strokes) and three PNGs for each scan (ink as
  found, straightened scan, page). The PNGs are written once and never change; a stroke
  rewrites only `review.json`. Neither the PDF nor the scan files are copied.
- **`Studio` (`signback_ops.rs`)** calls `changed()` after each change (add, erase, undo, remove),
  which writes the review; `keep()` writes without saying it changed. **Session 3:** call `changed()` for
  anything new in it, and give new fields in `review.json` `#[serde(default)]`; `saved` says a signed PDF
  was written since the last change.
- Opening a PDF, from the list or picked, looks its review up by SHA-256, so a moved PDF works.
  A review without scans is deleted. 20 are kept; the one left alone longest goes first.
- **Requests:** `signback_reviews`, `signback_open_review`, `signback_drop_review` are for people (they are of
  files outside an agent's folders). Agents have the new `signback_state` (what is in the studio) and
  `signback_show_scan` (one scan with its pictures). `dgd` keeps no reviews.
- `signback_open_pdf` answers with `scans` (`ScanInfo`, no pictures); the page asks for a scan's pictures
  when it is first shown.
- The tick for warnings isn't kept: it has to be set again before saving.

**Checked on the cloud machine:** the tests of core, cli and signback, the red-team group `documents`,
clippy, the unit tests, and the studio in jsdom with a restart in between (`review.mjs` in this session's
`.task-notes`). **Not run:** the Windows app (`apps/desktop/src/lib.rs` has one new line, never compiled), and e2e
(`signback.spec.mjs` has new steps; `keepReviews` in `fixtures.mjs` turns keeping on for a test).

### Known limits

- The kept pictures aren't encrypted, like the recovery copy of a report without a passphrase. The
  Help page says so.
- With the same PDF in two DocuGrid windows, the last change wins.
- Which page was selected, the brush and its size aren't kept.

## Further sign-back rounds, and undo of fonts (session 3)

- **A round is one more incremental update** on the signed PDF, with a layer of its own ("Signed Validation
  Overlay", then "... 2") and a new record in the XMP in place of the one before. Its `OriginalSHA256` and
  `OriginalLength` are of the file before that round, which is still the start of the new file, with its own record.
  So nothing new was added to the format: `merge::verify` follows the records back to the export (`Verified::rounds`).
  PDFs signed by earlier builds take a further round, and an earlier build's check passes a PDF of several rounds, but
  lists only the last round's pages and calls the file before it the original.
- **`signback_core::rounds(pdf)`** is the gate: none for an export, the rounds of a signed PDF whose record checks out,
  else an error (saved again by another program, changed, unlocked). `merge` and the studio both ask it. 20 rounds at most.
- **`check_signed`** compares a scan with the signed PDF, and with the page as it was before each round that signed it;
  the best match counts. So the same sheet, a print of the signed PDF and an older copy all give only the new ink. For an
  older copy the scan gets a note, not a warning.
- **Studio:** `StudioPdf.rounds`; `signback_pdf` has `round` and `signed_pages`, the record has `rounds` and each page its
  `round`. New request `signback_next_round` (agents too) opens the PDF saved a moment ago; it isn't known after a
  restart, then the signed PDF is opened like an export. Each round is a kept review of its own (by SHA-256).
  The button is now **Open PDF…**. `signback merge` takes a signed PDF as well; `verify --json` has `rounds`.
- **Undo of fonts:** the document font was a step of its own already (Phase WP; both scopes, both editors, Ctrl+Z in its
  box), and is now tested. The gap was the font of selected words: within 1.5 seconds of typing, or of another font, it
  joined that step and was called "Typing". `steplabel.js` (`markLabel`) now names each change that touches marks alone
  (Font, Font size, Bold, Text colour, ...), and a named change never joins typing.

**Checked on the cloud machine:** the tests of signback-core, core (the six known failures only) and cli, the red-team
group `documents`, clippy, the unit tests, and both parts in jsdom (`round.mjs` in this session's `.task-notes`). **Not
run:** e2e (`signback.spec.mjs` and `pageview.spec.mjs` have new steps), veraPDF on a PDF of two rounds (`ci.yml` makes
one from the sample and checks it), the Windows app, and scans of real paper.

### Known limits

- One scan for each page in a round.
- A signed PDF that another program saved, commented on or digitally signed can't take a further round.
- A paragraph's style, language or direction changed within 1.5 seconds of typing in it is still undone with the typing.
- A file-wide font set in one document can't be undone from another document of the file.

## The ribbon's new tabs (session 4)

- **References** took nine commands out of Insert (`ribbon.js`); their commands and shortcuts are the same.
- **`blocktabs.js`** has the Table, Picture and Chart tabs: their buttons, and `follow()`, which looks 120 ms after the last
  change at what is selected, so typing never waits for it. It sets the buttons and sends the event `context-tab` with the kind
  ('table', 'image', 'chart' or null).
- **`ribbon.js`** knows tabs with `context`: hidden until that event names their kind. One coming up doesn't open by itself, as in
  Word; one that goes while open gives way to the new one, else to the tab from before (`ribbon.before`). An item may have an `id`.
- **What they do is what was there:** `pagesBlock` in `pageedit.js` runs the cell menu's own functions at the caret. `cellMerges` and
  `cellChanges` (`pagemath.js`, unit tested) say what a cell can take, for the menu and the tab. Before a press, an open cell box
  puts its text into Calc.
- **New on the pages:** caption, alt text, exact picture width, own size, a chart's landscape width and removing a table; before,
  these needed the classic editor or a handle. Setting a table's lines or layout, or a caption by the button, is a named step in Undo.
- **In the classic editor** the tabs come up when the table, picture or chart itself is selected (a click on its strip). It has no cells,
  so the buttons for rows, columns and merging are off there; the rest works. In **Final text** no tab comes up.
- **For Phase 14:** picture tools (crop, rotate, border) go in `blocktabs.js`, group Picture.

- **A bug of Phase MD, fixed:** a number typed into a table cell on the pages reached Calc, but the pages didn't follow and took no
  more keys. The answer to `calc_set_cell` is a plain `state`, whose `document` is now the open document's id, and `change()` in `calc.js`
  took it for a whole document. The build of Phase MD has it.

**Checked on the cloud machine:** the unit tests, `npm run check`, and the three tabs on the pages and in the classic editor in jsdom
(`tabs.mjs` and `chart.mjs` in this session's `.task-notes`). **Not run:** e2e (`ribbon.spec.mjs` has a new test, with the Table tab at
1024 and 1280 px), and how the tabs look (no browser here). No Rust was changed.

### Known limits

- `docs/guide/img/insert-ribbon.jpg` still shows the old Insert tab: take the new one from CI's guide-screenshots at the end of the phase.
- A caption with live values or formatting in it is changed by clicking in it, not by the **Caption** button.
- With the cursor in a table's caption, the Table tab doesn't show.

## Finding commands and places (session 5)

- **Header and footer** (Insert › Pages) opens a menu: the header or footer of the page on show, or Page setup. `pagesRunning.open(part)`
  in `pageedit.js` shares `openRunning` with the double-click in a margin. From the classic editor it goes to the pages first; an empty
  report works too.
- **`picker.js`** is a box with a list under it (arrows, Enter, Escape, `why` for a line that can't be taken). Both boxes below use it; use
  it for the next one of the kind.
- **The search for commands** (`commandsearch.js`, Alt+Q) stands at the end of the tabs in every panel. `buildPanel` in `ribbon.js` puts
  every button, box and list into `ribbon.commands` as it builds them, so **a new ribbon command is found with no more work**; `also` on an
  item holds other words for it ("photo"). The top bar, the File menu and the panels come from `shellCommands` in `main.js`.
  `commandmodel.js` ranks (unit tested).
- **Using one** (`useCommand`) opens its tab and clicks its button, so menus come up in their place; a folded ribbon opens and stays open.
  **A command of another panel is only shown there, with a blue line round it, never run:** what is selected in that panel isn't on screen, and
  the command could be Delete rows. `whyNot` gives the reason for a grey line: its tab doesn't show, or the button is off (its title, when
  that isn't the usual tip).
- **Go to** (`goto.js`, Ctrl+G or Home › Go to; in Calc Ctrl+G goes to the name box, as in Excel): `gotomodel.js` reads what is typed (unit
  tested). When sections number their pages anew, the page that prints the number comes first, then that page counted from the start. The
  numbers are from the page map, which comes 0.7 seconds after the last change. On the pages the caret goes along (`goToPage`, `pagesReview.go`).
- The box folds to a small one below 760 px and widens while it is typed in.

**Checked on the cloud machine:** the unit tests, `npm run check`, and all three on the pages and in the classic editor in jsdom (`find.mjs` in
this session's `.task-notes`). **Not run:** e2e (new tests in `ribbon.spec.mjs` and `thumbs.spec.mjs`), and how the boxes look (no browser
here). No Rust was changed.

### Known limits

- `insert-ribbon.jpg`, `home-ribbon.jpg` and the pictures of the whole window are older than the new buttons and the search box: take them from
  CI's guide-screenshots at the end of the phase.
- The search knows the ribbon, the top bar and the File menu, not what is only in a right-click menu or a window.
- Go to finds pages and headings, not tables, figures, footnotes or bookmarks. Page numbers printed in Roman are found by their plain number.
- With **Final text** on, the header and footer can't be opened, and the search still calls a table's commands "Click in a table first".

## The equation buttons (session 6)

- **An equation is still its LaTeX, nothing else:** no change to the file, old equations open and print as before, and the buttons only put LaTeX
  into the text box. Nothing was added to the download.
- **`equationmodel.js`** (unit tested) has the pieces, and all that is worked out on the text: `putIn` (what is selected goes into the first
  box; a power goes on what stands before the cursor), `emptyBoxes` (a `{}`, or the `[]` of a root), `nextStop` (Tab), `withBoxes`. **A new
  button** is one line in a list there, and one in the test in `equation.rs`, which draws each.
- **`equationbox.js`** is the box, for both editors. `openMath` in `editor.js` opens it and puts the result in the report.
- **Never write `{{` by accident:** it begins a live value. `putIn` keeps a space between two such brackets.
- **The drawing** is the report's own: `check_equation` has a new `draw` (`own_line` or `in_text`) and answers with `svg`. `EquationDrawing`
  (`docugrid-typeset/src/equation.rs`) makes a small page of the equation and the render worker lays it out as a preview (`equation_ops.rs`),
  so an equation gets no new powers and typing in the report doesn't wait. The page asks for one drawing at a time.
- **Bug fixed:** `\partial`, `\cap`, `\langle`, `\oplus`, `\otimes`, `\hbar`, `\mho` and signs like them stopped the export: Typst has renamed them and MiTeX
  still writes the old names. `mitex/specs/mod.typ` now adds those names. Rare ones still can't be drawn (`\odot`, `\circledast`, `\llbracket`,
  `\argmax`, dashed arrows); the box now says so.
- With `draw`, an equation that is read but can't be laid out is reported too; before, only the export said so.
- **The search:** an item of the ribbon may have `parts`, commands of their own with a `start` (`equationParts` in `ribbon.js`), for what is
  inside a button's window.
- `typeOver` (typing into a text box so that Ctrl+Z takes it back) moved from `sqledit.js` to `dom.js`.
- The guide's part on equations (`inserting.md`) is up to date.

**Checked on the cloud machine:** the tests of typeset, core (the six known failures only) and cli, the unit tests, `npm run check`, every button's
piece drawn (one looked at as a picture), and the box on the pages and in the classic editor in jsdom (`equation.mjs` in this session's
`.task-notes`). **Not run:** e2e (new `equation.spec.mjs`), Ctrl+Z in the box, how the box itself looks (no browser here), the drawing through the
sandboxed render worker on Windows, and the red-team corpus.

### Known limits

- The buttons don't change a matrix that is there: add a row in the LaTeX (`\\` ends a row, `&` a cell).
- The drawing can't be clicked in; the cursor moves in the text.
- An empty box that is left stays blank in the report. An old equation with an empty `{}` on purpose shows a small square in the box's
  drawing, not in the report.
- A click outside the box closes it without putting the equation in, as before.
- The classic editor still shows an equation as its LaTeX.

## Few tools, the guide, the editor kept (session 7)

- **`dgd mcp --tools few`** (`docugrid-cli/src/mcp.rs`, `ToolSet`): 30 tools in place of 167, and a tool list a quarter of the size. **All stays the
  default.** 28 are commands (`MAIN_COMMANDS`: enough to make a report from data or a template, check it and export it). `more_commands` lists the
  others, or gives the fields of those named; `run_command` runs any of them. Both go through `run`, as every tool does, so the folders, the
  people-only refusals and the agent log are the same. **A new command** needs nothing here: it is listed by itself.
- **The guide as a PDF** (`guide_pdf.rs`) has a contents page after the cover: chapters and pages (levels 1 and 2), as links.
- **The editor picked under View** is a writing setting, `classic_editor`, so it is in `writing.json` on the PC, not in a report. `pickEditor` in
  `pageedit.js` keeps it; `startPicked` goes to it once the settings and the first report are there (parts of the screen that follow the classic
  editor need its document). Only the two buttons under View (and the search for them) pick:
  a hand-over to the classic editor, a jump to a block, or a tool that needs the pages changes nothing.
- **Guide pages changed for the whole phase:** `data-steps.md` (the two editors, the history), `security.md` (what travels inside a report, and how to
  clear the queries), `agents.md`, `typing.md` and `problems.md`; sessions 2 to 6 did their own.

**Checked on the cloud machine:** the tests of cli and core (the six known failures only), clippy, the unit tests, `npm run check`, the guide's PDF (made and
looked at: 46 pages, its page numbers those of the PDF), and the kept editor in jsdom with a new window on the same app core (`editor.mjs` in this session's
`.task-notes`). **Not run:** e2e (a new test in `pageedit.spec.mjs`), a real AI app with few tools, and a real restart on Windows.

### Known limits

- With few tools, an agent needs a step or two more for a rarer command, and its app asks for leave to use `run_command` as one tool, whatever it runs.
- A window that starts in the classic editor doesn't show the recent reports and templates of the empty page; they are in the File menu.
- Another DocuGrid window that is open keeps its editor; the last pick in any of them counts at the next start.

## For the checks session

- **Never compiled for Windows:** `apps/desktop/src/lib.rs` and `editorwin.rs` (session 1), one new line in `lib.rs` (session 2). Look there first when the
  Windows build fails.
- **e2e tests that never ran:** new steps in `data`, `signback`, `pageview`, `ribbon`, `thumbs` and `pageedit.spec.mjs`, and the new `equation.spec.mjs`.
- **Never run here:** the whole red-team corpus since session 3 (equations are drawn in a new way since), veraPDF on a PDF of two sign-back rounds and on the
  guide with its contents page, queries with the data engine, and the drawing of equations through the sandboxed worker on Windows.
- **Old pictures in the guide:** the ribbon has changed since they were taken. They can't be taken on the cloud machine (no browser): the pull request's run
  makes new ones as **guide-screenshots**, to copy into `docs/guide/img` under the same names, then `npm run build`. Old for certain: `home-ribbon`,
  `insert-ribbon`, `screen-overview`, `preview`. Check too: `publish`, `data`, `calc` and `sign-back`, which show the whole window with the search box.
- **Size:** nothing large was added in the phase; the limit is 85 MB, and the build before had about 82.
- **Lists of requests in tests:** `writing_settings` has the new field `classic_editor`.

## The checks (pull request 72)

- **Bug fixed, older than this phase:** a click made while the pages still followed a change to a table (a row added a moment ago) was
  undone by that change's own caret move, so what was typed next went into the new row. A click on the pages now clears `live.cellTarget`
  (`onMouseDown` in `pageedit.js`).
- **Another of the same kind:** a key pressed right after a click, before the app core had found the click's place, went where the caret was
  before. While `live.landing` is set, `onKeyDown` holds plain keys back and sends them once the click has its place. The new e2e test of
  the Table tab found both.
- The Windows app compiled as written.
- **The guide's pictures are still the old ones:** the cloud machine can't download what a run uploads. To replace them, download
  **guide-screenshots** from the pull request's last run, copy the pictures into `docs/guide/img` and run `npm run build`.
