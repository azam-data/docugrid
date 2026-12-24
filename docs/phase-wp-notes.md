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
   (a logo); pictures in the text placed left, centre or right.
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
  one); a binding margin stays on the same side of every page until
  mirrored margins (session 2); a wide table turned on its side keeps the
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
