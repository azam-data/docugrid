# Phase WP notes (for the next session)

Read this first instead of exploring the code. Keep it short; update it at
the end of each session. Plan: `roadmap-v2.md`, Phase WP (word processor
basics, 12 sessions). `phase-11-notes.md` covers the phase before, and how
to install the tools on a new cloud machine.

## How this phase is built

- One branch, `phase-wp`, made from `main` on 2026-12-24. Each session is a
  new thread: start from the branch's newest commit, read this file, do your
  part, run quick local tests for what you touched, commit, push, and add to
  this file and `phase-wp-manual-checks.md`.
- No pull request until session 12: it opens the one PR, runs the full
  checks, fixes, merges, and brings the guide pages (`docs/guide`) up to
  date.
- Packages: the owner said yes on 2026-12-24 to the project's listed npm and
  Rust packages, jsdom and the Rust compiler, on the cloud machine, for this
  phase and the later v2 ones. A package the project doesn't list yet needs
  a yes of its own.
- A first build of the crates and their tests takes about 15 minutes on a
  new machine: run it in the background while you write. Set
  `CARGO_INCREMENTAL=0`.

## The twelve sessions

1. **WP-1a, Page setup:** margins, binding margin, paper and custom sizes,
   orientation, page number style, contents lists, a new master page made
   from one. (Done.)
2. **WP-1b, headers and footers:** a different first page, odd and even
   pages (and margins that mirror with them), an automatic date, pictures
   (a logo); pictures in the text placed left, centre or right. (Done.)
3. **WP-1c, the page's look:** watermark of text or a picture, page
   background, page borders, bleed and crop marks as a Publish preset.
4. **WP-2a, spacing:** space before and after, line spacing, indents, from
   the Home tab.
5. **WP-2b, tabs and flow:** tab stops with leaders, the ruler, keep with
   next, keep together, start on a new page, no single lines.
6. **WP-2c:** paragraph borders and shading, a divider line, line numbers,
   hyphenation.
7. **WP-3a, characters:** superscript, subscript, letter spacing, small
   caps, a large first letter, the symbol picker.
8. **WP-3b, notes:** endnotes, and Insert buttons for footnotes, endnotes,
   cross-references and contents lists anywhere.
9. **WP-4a, table looks:** border styles, text colour, vertical alignment.
10. **WP-4b, merged cells:** in Calc, reports, the tagged PDF, Word, `.xlsx`.
11. **WP-5a, safety:** autosave, recovery copies, document details.
12. **WP-5b, versions:** version history, comparing two; the phase's end.

## Page setup (session 1)

- **In the file** (`theme.json`, `docugrid-typeset/src/theme.rs`): `paper`
  can be `{ "custom": { "width_mm", "height_mm" } }` (upright, 50 to 558 mm;
  the orientation turns it), and a Master Page has `binding: { width_mm,
  side }` (`left`, `right`, `top`; left out when 0). An older DocuGrid
  refuses a report that has either; others open as before.
- `MasterPage::page_margins()` is the margins as laid out, binding added;
  `margins` is what the user set. **Anything that lays out or draws uses
  `page_margins()` and `page_size_mm()`**, never `margins` and `paper`.
  `validate_page` keeps at least 30 mm for text each way.
- With the binding at the top, `header-ascent` is set so that the header
  stays out of it.
- **Word:** the binding is Word's own gutter (`w:gutter`, with
  `<w:rtlGutter/>` for the right); at the top it is added to the margin.
- **Core:** `theme_ops.rs`. Request `set_page_setup { master_page, setup,
  new_name?, section? }` → the document; `setup` is `ipc::PageSetup`, each
  field optional (left out stays as it is), so sessions 2 and 3 can add
  theirs there. `page_looks[key].setup` in the state has all of it.
- **Undo:** changes to the theme (page setup, headers and footers, the
  document font) are now steps of the report's undo. `ThemeHistory` keeps
  the theme before each, placed by `History::position()`; `undo` and `redo`
  ask it first. Change the theme only through `change_theme`, which can take
  a document edit into the same step (a section put on a new page). The
  page editor's own undo for headers is gone (`sideUndo` is for table cells
  only).
- **UI:** `pagesetup.js` (Layout > Page setup), `pagesetupmodel.js` (unit
  tested). It works on the master page of the caret's section
  (`pagesText.section()`, `sectionHere()`). New store event
  `theme-changed`: the pages are laid out again.
- **Agents:** `set_page_setup` (Change; in the MCP instructions). Template
  guide: `paper`, `binding`.
- **Known limits:** a master page can't be deleted (undo takes back a new
  one); a wide table turned on its side keeps the
  page's margins; the text columns of a master page itself are not in the
  window (Layout > Columns sets a section's).
- **Tests:** ast `undo_redo_limit_and_coalescing`, typeset
  `custom_paper_and_a_binding_margin`, docx
  `a_custom_page_with_a_binding_margin`, core `theme_ops.rs` and
  `tests/session.rs` (`page_setup_changes_a_master_page_or_makes_a_new_one`,
  `theme_changes_undo_in_order_with_the_text`), unit
  `pagesetupmodel.test.mjs`, e2e `pagesetup.spec.mjs`.
- **Checked on the cloud machine:** all of those but the e2e test; in jsdom,
  both editors, the whole window, undo and a header changed on the pages
  (`driver.mjs`, `pagesetup.mjs` in the project folder's `.task-notes`); a
  PDF and a Word copy looked at as pictures (custom landscape page bound at
  the top, A4 bound at the right). Not run: e2e, the Windows app, how the
  window looks, the speed test (nothing here runs on a key). The three pivot
  and relationship tests in core need the data engine, as before.

## Headers and footers (session 2)

- **In the file** (`theme.rs`, all left out when not used): a Master Page has
  `first_page` and `even_pages` (`RunningPair { header, footer }`) and
  `mirror_margins`. New parts of a running line: `date { style }`
  (`DateStyle::write`, and `word()` for Word's field) and `picture { asset,
  height_mm }`. Image and chart blocks have `place` (`Placement`: left,
  center, right). An older DocuGrid refuses a report that has any of them.
- **Go through `mp.all_running()`** for anything that looks at every header
  and footer (validation, find, stored pictures, templates), never `header`
  and `footer` alone. `theme_ops::theme_pictures` is what keeps a logo in the
  saved file.
- **Even pages** are the 2nd, 4th … of the PDF, whatever numbers they show, so
  that they match the sheets of a report printed on both sides. With
  mirrored margins `left` is the inside and `right` the outside margin;
  `page_margins()` is an odd page's, `even_page_margins()` an even one's.
  Bound at the right, odd pages have the inside margin at the right.
- **Which page is even**, in the three ways a report is laid out: whole,
  Typst knows; in pieces, `chunks.rs` writes `dg-before` (pages before the
  piece, 0 or 1) in; live, `warm.rs` lays a section that starts on an even
  page out as bound on the other side (`Root::facing`, `starts_on_even`).
  `tests/facing.rs` checks that all three give the same pages. **Session 3:**
  a page border or band that depends on the side needs the same: use
  `calc.even(here().page() + dg-before)`, as `dg-pick` and `dg-col-rules` do.
- `dg-pick` (compile.rs) picks the header of a page; a section with
  `first_page` starts with a `<dg-first>` mark.
- **The date** comes from `DocumentData::today()` (the PC's own day, with
  `chrono`, which was in the build already). Tests give a day of their own.
- **A picture** in a header is at most 70% of its margin tall and as wide as
  the text (`running_picture_width_mm`).
- **Word:** headers of the types `default`, `even`, `first`; `mirrorMargins`
  and `evenAndOddHeaders` are settings of the whole file there, and Word goes
  by the page number shown: `warn_facing_pages` says so when it matters. A
  header part has relations of its own for its pictures. Figure captions now
  stand with their picture (they were always at the left).
- **Core:** `set_running` has `pages` (`other`, `first`, `even`; left out:
  `other`). Page setup has `different_first` (starts empty), `different_even`
  (starts as the others' mirror image) and `mirror_margins`.
- **UI:** `pageedit.js` `openRunningBox` (fields, date list, `{picture 1}`
  with a height box; `pagemath.js` turns them into parts and back),
  `runningPages`/`runningOf` in `pagelook.js`; Left, Centre and Right over a
  selected picture or chart (`placeButtons`), and a list in the classic
  editor's frame.
- **Known limits:** the classic editor draws every page with an odd page's
  margins; turning "Different" off drops those headers (undo brings them
  back); a first page's box can be missed when the page before it has no text
  at all (it opens as the other pages'); a picture has no text beside it
  until Phase 14; a Bangla date in Word is plain text.
- **Checked on the cloud machine:** typeset, docx, core, cli, vault and ast
  tests, unit tests, clippy; both editors in jsdom (`headers.mjs` in the
  project folder's `.task-notes`); a PDF and a Word copy looked at as
  pictures. Not run: e2e, the Windows app, the typing speed (a header does no
  work on a key; the layout still settles in one pass, which `facing.rs`
  checks). `target` grew to 57 GB: delete old test programs in
  `target/debug/deps` when the disk fills.
