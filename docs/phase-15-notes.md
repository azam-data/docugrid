# Phase 15 notes (for the next session)

Read this first instead of exploring the code. Keep it short; update it at
the end of each session. Plan: `roadmap-v2.md`, "Phases 14 and 15".
`phase-14-notes.md` has the free-layout model, its screen, the sidebars and
the agent commands this phase builds on, and `phase-13-notes.md` how to run the
tests. The rules are those of Phase 14 ("How this phase is built"): branch
`phase-15`, made from `main` on 2026-12-29 (01542a2); no pull request until a
small session after the last one; add nothing large (the download is 82.7 of
85 MB); packages the project doesn't list yet need a yes of their own.

## The four sessions

1. **15-1:** linked frames in the model, its checks, the PDF and the agent
   commands. (Done.)
2. **15-2:** linked frames on the screen: a Link button on the Frame tab (then
   click the next frame, or draw a new one), Unlink, the chain shown on the
   pages and in the Frames list, the caret and the arrow keys from frame to
   frame, which frame's text is cut off (only the last of a chain's can be), Fit
   height for it. (Done.)
3. **15-3:** free-layout pages in the Word copy: each frame placed where it is
   on the page (text boxes, linked ones as Word's own linked text boxes, shapes
   and pictures), in reading order. (Done.)
4. **15-4:** cover and flyer templates, the guide's pages, e2e tests, tidy up,
   notes for the checks session. (Done.)

## Linked frames (session 1)

- **Model** (`docugrid-ast/src/canvas.rs`): `FrameContent::Linked { from }`. Only
  the first frame of a chain (its **head**) names blocks, all of them; a later one
  names the frame before it. So the rules on blocks are as before, a chain is read
  as one run in its head's place, and where the text breaks is never in the
  file. `check_links`: no forks or rings, from a shape or backwards over pages.
  Files without links are written as before; builds before this one refuse a file
  that has them.
- **Helpers:** `Canvas::head`, `chain`, `next`, `frame`, and `without_frame`, which
  gives the text to the next frame when its own goes, so text is only lost with
  the last frame of its chain. `keeping` drops a chain whose blocks are gone.
  `draw_plan` is now a method of `Canvas` (a chain's frames need each other).
- **PDF** (`compile/linked.rs`; `typst-layout`'s seventh change, `flow/linked.rs`):
  the text is written once (`#let dg-linked-0 = [..]`), and each frame is a block
  with that variable and `<dg-link:N:W:H.H.H:ID>`, which our Typst fills with part
  N. All parts have the head's `#place(..) <dg-chain:ID>` as their parent, so a
  paragraph cut between frames is one paragraph in the tags.
- **Width:** the text is set as wide as the narrowest frame of the chain
  (`text_width`), as Typst sets a paragraph in one width. Heights may differ. The
  screen keeps linked frames equally wide; an agent's may differ, and a wider
  one then has room left at its right.
- **Agents:** `add_frame` with `continues: <frame>`, and `link_frames {from, to}`, which
  puts the blocks of `to` after those of `from`'s chain. `delete_frame` and
  `delete_frame_page` keep text that has another frame. There is no unlink command:
  delete the later frame.
- `Canvas::head` walks all frames for each frame; fine for the hundreds a page has.

**Checked on the cloud machine:** the unit tests of `canvas.rs`, `canvasmodel.js` and
`canvasdoc.js`, `tests/canvas.rs` (a PDF/UA export of a text through three frames on
two pages, every paragraph once, whole and in reading order; the caret in the
later frames), `tests/agent.rs`, the usual packages' tests (the six known
failures only), `npm test`, `npm run check`, clippy on ast, typeset, core and cli,
and the picture of a PDF looked at. **Not run:** veraPDF
(`canvas-linked.pdf` is written for it in CI), Windows, a real browser or jsdom, the
speed test (typing in a chain lays the whole text of the chain out again).

### Known limits (session 1)

- Frames of different widths: see **Width** above.
- Text that doesn't fit the last frame of a chain is cut off there, as in a frame
  without links; nothing tells an agent so but `preview`.
- A picture's or chart's size goes by the narrowest frame's width; one too tall for
  what is left of a frame goes to the next.
- Text links forwards only: to the same page or a later one of its section.


## Linked frames on the screen (session 2)

- **Sums** (`canvasmodel.js`): `chainOf` (the frames a text runs through, `{ page,
  frame }`), `nearestInChain`, `evenChain` (same width and inset).
- **Changes** (`canvasdoc.js`): `linkFrames` (from any frame of a chain it goes on after
  the last; the blocks of the frame linked to come after the text, an empty line
  goes), `addLinked` (a new frame), `unlinkFrame` (all the text stays before the cut;
  the frame after it gets an empty paragraph), `linkProblem` (why not, in words).
  `changeFrame` keeps a chain equally wide. A frame of a chain is always `kindOf`
  'text'.
- **Link button:** a tool, `'link'`, beside the ones that draw (`ui.tool`, `ui.link` in
  `canvasedit.js`); a click links, a drag makes a new frame. `edit` there refuses
  a new width while another frame of the chain is locked.
- **Which part a frame shows:** all frames of a chain name the same blocks, so
  `live_caret` and `live_blocks` take an `area` (`LiveArea`: the frame's box; the last
  one's has no bottom). `textOf(section, frame)` gives the page editor `{ blocks,
  tries(point) }`, where to look for a caret; `beside` and `press` answer with it now,
  not with a list of blocks. In a frame that the text doesn't reach, the caret goes
  to the text's end.
- **Up and Down** (`onward`, asked by `moveCaret`): from a frame's last line to the next
  frame of the chain, at the same distance from its left edge. Left and Right needed
  nothing.
- **Cut off and Fit height:** only for the frame that shows the end of its text
  (`showsEnd`).
- **Shown:** numbers and a dashed line for the chain in use (`chainMarks`); "2 of 3" in
  Layers, one row with its pages ("p. 1–2") in Reading order.

**Checked on the cloud machine:** `npm test`, `npm run check`, `tests/canvas.rs`,
`livehost.rs`, `caret.rs` and `wrap.rs` of typeset, clippy on typeset and core, and in
jsdom with the real app core: `links.mjs`, `links2.mjs` (link by a click and a drag,
marks, lists, caret, arrows over two pages, cut off, fit, widths, unlink, undo,
selecting) and Phase 14's `frames.mjs`, in the project folder's `.task-notes`. **Not
run:** a real browser or Windows, the core, cli and docx tests, the speed test.

### Known limits (session 2)

- A frame is linked after the last one of a chain only: to put one in between, unlink
  and link again.
- Only the page in use shows the chain's marks; those on other pages show when a
  frame there is in use.
- Two frames of one chain above each other, the last one on top: text without room
  in the last one runs over the other's place, and the cut-off warning may then be
  wrong.
- With changes tracked, linking and unlinking themselves are not tracked.
- Page Up and Page Down go by the page, not by the chain.

## Free-layout pages in the Word copy (session 3, 2026-12-30)

All in `docugrid-docx/src/canvas.rs`; no command, file format or screen changed.

- **A page** is one paragraph of no height that holds all its frames, each placed from
  the paper's corner (`wp:anchor`, `relativeFrom="page"`), so nothing moves when text is
  edited. They are written in the order of `Canvas::draw_plan`, as in the PDF: the
  reading order, later ones on top. The pages have the page's background, watermark
  and border, but no header, footer or line numbers (`bare`).
- **Text** is a text box. **A chain:** all its text is in the first box
  (`wps:txbx id`), the others are `wps:linkedTxbx`, also on later pages; `Writer::chains`
  numbers them through the whole file, groups too.
- **How high a box is:** Word cuts off what a box has no room for, and its letters may
  take more room than ours. So a box without fill and outline grows with its text
  (`spAutoFit`), one with them keeps its size unless the text is likely too long for it
  (`block_height_mm`, a guess); then it is made higher, with a warning. Linked boxes can't
  grow in Word; a warning says when the text may be too long for the chain.
- **A picture or chart by itself,** without a caption, comment or tracked change, is a
  picture on the page, with the frame's fill and outline as a rectangle behind it; one
  too high for its frame is cropped at its foot, a chart gets smaller, as in the PDF.
  Any other goes in a text box, in its line. `drawn_image` and `drawn_chart` give the size
  for both ways, `graphic` the XML.
- **Shapes** are Word's own, marked as decoration for screen readers. Alt text is kept.
- **Not possible in a Word text box:** notes are in brackets and a large first letter is
  an ordinary one, each with a warning; a wide table stays in its frame (no landscape
  page).
- Endnotes of a report that ends with free-layout pages start a page of their own.
- **An older fault, put right:** two parts of `settings.xml` were in the wrong order for
  Word's rules (`w:compat`, `m:mathPr`), in every Word copy.

**Checked on the cloud machine:** all docx tests (not run since session 2; all pass), six
new ones in `docugrid-docx/tests/canvas.rs`, clippy on docx; the test files against Word's
published schemas (all valid; `DOCUGRID_DOCX_OUT=<folder>` writes them), and four of them
looked at in LibreOffice. **Not run:** real Word, Windows, the core and cli tests (their
code didn't change).

### Known limits (session 3)

- Nobody has opened such a file in real Word yet (hand checks 40 to 45).
- Line breaks can differ from the PDF, so in linked frames the text may break at another
  place.
- Linked frames of different widths: Word fills each one's own width, the PDF goes by the
  narrowest.
- A picture without a caption has no number in Word, but counts here: after updating all
  fields in Word, the numbers of later figures may be lower.
- Programs that know no Word 2010 shapes (Word 2007, some viewers) show no text boxes or
  shapes, as with sidebars.
- A picture's fill and outline are a shape of their own: to move both in Word, select
  both.

## Gap fixes 1 and 3 (session A, 2026-12-30)

From the check against the owner's 10 rules (`CLAUDE.md`), approved 2026-12-29.
Gap 2 (undo) is the next session's.

- **Gap 1, live values follow their cells (rule 2):** `moveref::shift_refs` moves the
  A1 references to one sheet as inserted or deleted rows or columns move the cells
  (`$` doesn't hold them, as in Excel); a reference whose cells are all deleted
  becomes `#REF!`, a range loses only the deleted part, a reference without a sheet
  is left alone. Used for:
  - **the documents:** Data Pills, sparklines and `{{...}}` in equations, in every
    document and saved text. `calc_rename` became `calc_follow` with a `Follow`
    (`Rename` or `Shift`, `documents_ops.rs`), so a shift is one joint undo step with
    Calc, as a rename is; `CalcStep.shifted` takes the other documents back on Calc
    undo. Used by `calc_insert_rows`, `calc_delete_rows`, `calc_insert_columns`,
    `calc_delete_columns` and `calc_table_edit`.
  - **named cells:** `after_shift` in `edit.rs` (IronCalc left them in place).
  - Charts and table blocks go by table and column names, so they needed nothing.
  - `#` is now allowed in a data reference (`validate.rs`), for `#REF!`. Builds before
    this refuse a file holding one.
- **Gap 3, wrong names are refused (rule 3):** `structref::used_names` lists the
  tables (with columns), sheets and named cells a formula or reference names, and
  `CalcWorkbook::name_problem` says the first that isn't there, with what is:
  "No table called Deposits. Tables here: Loans." (at most 20 listed). Used by:
  - `calc_set_cell` and `calc_set_cells` (so also Calc's own paste).
  - every `edit` (`names_ops.rs`, called from `apply_edit`): Data Pills, sparklines,
    equations, table blocks, cross-references and `#` links, and the font of text.
    Only names the document doesn't use already are checked, so a file that holds a
    broken name opens and its paragraphs can still be typed in and split. Typing costs
    one look at the block it replaces.
  - `set_document_font` and Report look: a font must be bundled, on this PC or used in
    the file already (`check_font`).

### Known limits (gap fixes)

- Pasting text from another file whose live values name a table that isn't here is
  refused as a whole, with the reason.
- Cut and paste of cells in Calc doesn't move the live values to them (Calc's own
  formulas don't follow a cut either). Sorting doesn't either.
- Not checked: frames of free-layout pages, `Settings[...]` names, and words inside
  `LET` or `LAMBDA`, which may be the formula's own.
- `edit_with_tables` (a pasted table) is not checked, as it makes its tables itself.
- Fonts in own styles are not checked yet.

**Checked on the cloud machine:** the tests of ast, calc, core and cli (the six known
failures only), clippy on ast, calc and core; new tests `live_values_follow_inserted_and_deleted_rows`
and `wrong_names_are_refused_with_the_choices` (core), and three in calc. Four older
tests that put in a missing table or a font not here were changed to make it first.
**Not run:** the Windows app, the screen (no UI code changed), the speed test (typing
not changed but for one look at the block).

## Gap fix 2: undo (session B, 2026-12-30)

One list of undo steps for the whole file, in `docugrid-core/src/timeline.rs`; it took
the place of Calc's, the theme's and SQL's own lists.

- **Design:** typing and other changes to a document's text stay in its `History`. All
  else is a `FileStep`: `Session::file_step(label, copies, change)` runs a change,
  compares the file with how it was and keeps only the parts that differ (Calc,
  charts, look, data, rows of setting views, list of documents, sample marks). After
  an error all is put back. A step inside another is part of that one.
- **Order:** every step has a stamp (`docugrid_ast::next_stamp`), so both lists read as
  one. A step that also changed text has the same stamp in the document's `History`;
  the two halves only go together (`forget_until` when the old half is dropped).
- **`undo`** takes back the newest step of any kind and says in `undone` what it was
  (`label`, `changed`). Text typed in another document is left for when that is open.
  **`calc_undo`** and **`data_sql_undo`** take their own kind, and refuse when a later step
  changed the same parts. Any new change ends redo.
- **Undoable now, not before:** data steps, views, links and sources, saving a chart,
  Refresh All (one step), sending to Calc, adding, copying, deleting, naming and
  arranging documents and groups, a document from a template, sample marks, going
  back to a version. Undone sources are as trusted as they were. The SQL log says
  UNDO and REDO.
- **Deleted rows:** their live values come back in every document, not only the open
  one (`Followed::lost`).
- **Every new command must do this too:** in debug builds `Session::handle` stops when a
  request changed the file without a step, so any test of the command shows it.
  `no_undo_step` lists the exceptions, each with its reason.
- **Unsaved work:** `new_document`, `open_document`, `open_recent`, `recover` and
  `template_create` (without `add_to`) refuse while there are unsaved changes, unless
  `discard_unsaved: true`. The screen asks first and then sends it.
- **Screen:** the Undo button and Ctrl+Z run `undo` on the pages, in Data and in Publish,
  and `calc_undo` in Calc and Charts, as before. A step that isn't in the text says
  "Undone: ..." in a message. The pages' own list of table cells (`sideUndo`) is gone.
- **Memory:** 100 steps and 256 MB at most. A copy of the workbook is kept only for steps
  that change Calc; SQL tables and pasted text are shared, not copied.

**Checked on the cloud machine:** `timeline_tests.rs` (27 commands of every kind undone
and redone twice, the whole file compared each time; order, refusals, failures,
limits, versions, SQL log), an agent test, the tests of ast, calc, core and cli (the
six known failures only), clippy on those four, `npm test`, `npm run check`, and the window
in jsdom, both editors (`undo.mjs` in the project folder's `.task-notes`). **Not run:** the
SQL and Refresh All tests with the real data engine (CI runs them; one was extended),
Windows, a real browser, the speed test (a key press does nothing new but look at the
top of the list).

### Known limits (gap fix 2)

- Not undone, on purpose: a passphrase set or taken off (each is the other's undo),
  keeping or deleting versions, emptying the SQL log or history, trusting a file, and
  the sign-back studio (its brush has its own undo).
- `add_image` alone is no step: the picture is in the file once an edit shows it.
- A step that also changed another document's text waits until later edits there are
  undone; the message names the document. So does adding a document that was typed in since.
  `undo` goes on with the open document's text meanwhile.
- Undo steps last while the file is open: a new `dgd` run starts with none.
- After undoing data steps, Calc tables keep their numbers until the next refresh, as
  after making the steps.

### Left for later gaps

- Previews (gap 8), and gaps 4 to 7 and 9, as listed in the check of 2026-12-29.

## Covers, flyers, guide and tests (session 4, 2026-12-30)

- **Four templates** in `templates/`: `cover-bold`, `cover-picture` (each a cover, a contents
  page and numbered sections), `flyer-event`, `flyer-service` (its **How it works** runs through
  two linked frames). 32 KB together; the pictures are small drawings of our own. No new
  command: people, `dgd` and agents list, open and make them as the others.
- **A cover stands on shapes:** the colour is a shape of its own and the text frames over it
  have no fill, so that in Word they grow with their text. `heading` is only used where
  the title belongs in the outline (the flyers); a report's cover title is a paragraph.
- **Test:** `the_covers_and_flyers_fit_their_frames_and_export` (core, `tests/template.rs`)
  fills in the examples and checks that nothing is cut off and that both exports say
  nothing. With `DOCUGRID_PDF_OUT` it leaves `template-*.pdf` there. A new template on
  free-layout pages goes in its list.
- **A fault put right** (`compile.rs`, `canvas`): letters taller than a capital (Bangla signs,
  accents, brackets) lost their tops in the first line of a frame without inset, on the
  pages and in the PDF. A frame without fill and outline now shows what reaches up to 10 mm
  over its top.
- **Guide:** `free-layout.md` (linked frames, the Word copy), `templates.md`, `live-values.md`
  (values follow their cells), `files.md` and `calc-basics.md` (undo), `problems.md` ("No table
  called", "Undone"), `agents.md`. No new pictures.
- **e2e:** new `undo.spec.mjs`; new tests in `pagelayout.spec.mjs` (linked frames) and
  `templates.spec.mjs` (a flyer; the list now has 8). Their steps were tried in jsdom.
- **CI:** one step more in the Linux job, for `template-*.pdf`.

### Typing speed

`typingcheck --in-process --keys 90` on the cloud machine (release, without link-time
optimisation), 95 keys in 100. The target is 100 ms.

| Report | As before | `--linked` (new: typing in a text through eight linked frames on four pages) |
|---|---|---|
| 8 chapters | 23 ms at 33 pages | 27 ms at 37 pages |
| 28 chapters | 45 ms at 108 pages | 62 ms at 112 pages |

Phase 14 had 17 and 40 ms on another machine of the same kind; one run differs from the
next by about that much. A key in a chain takes two layout passes instead of one. The
app core's own part of a key (`edit`, a report of 1,200 paragraphs) is 1.3 ms, with 100
undo steps in the list as without any. Not measured: through the worker, on Windows, or with
1,056 pages.

### Known limits (session 4)

- A title too long for its frame is cut off, as in any frame: roughly 100 letters fit on the
  bold cover, 85 on the picture cover, 60 on the flyers. The Frames list warns on the
  screen; an agent sees it only in `preview`.
- A field left empty shows its name in square brackets on the cover.
- There is no command to put a cover from a template in front of an open report: make the
  report from the template, or add the cover as a document of its own to the group.
- In a frame with a fill or an outline and no inset, tall letters are still cut off at the top.
- The Word copy guesses a frame's height without the letters' own sizes, so a large text in a
  frame with a fill may get no warning. The templates have no such frame.

## For the checks session

- **The Windows app's own code (`apps/desktop/src`) is untouched** in this phase, so a build that
  fails there fails in the crates. All crates were compiled on Linux only.
- **Never run:** anything on Windows, veraPDF, the whole red-team corpus, the 1,056-page memory
  check, the tests that need the real data engine, a real browser.
- **PDFs for veraPDF** (written and named in `ci.yml`): `canvas-linked.pdf` (linked frames; the
  tags' parents in `vendor/typst-layout` are new) and `template-*.pdf` (four). The first is
  the likelier to need work.
- **e2e likely to need fixing:** `pagelayout.spec.mjs`, "text runs on in a linked frame" (places in
  pixels, a long text typed key by key); `undo.spec.mjs` (it clicks Redo to have the window
  read the file again); tests elsewhere that relied on Calc's or a panel's own undo.
- **`ribbon.spec.mjs`:** the Frame tab has two more buttons (Link, Unlink); every tab must fit
  the window.
- **The tests that fail on the cloud machine only:** five that need the data engine (in
  `session.rs`), and `only_the_font_styles_used_are_kept`.
- **Size:** nothing large was added in the phase; the last measured zip was 82.7 of 85 MB.

### What the checks found (2026-12-30, PR #74)

- **veraPDF** accepted linked frames and the four templates at the first run; the Windows
  tests and the data engine's passed too.
- **e2e:** 30 of 131 failed, all from one cause. With nothing to undo or redo, the window no
  longer took the report from the core's answer (gap fix 2), and `fillReport` in
  `fixtures.mjs` relies on that. `undoOrRedo` in `editor.js` takes it again, as before the
  phase; no test was changed.
