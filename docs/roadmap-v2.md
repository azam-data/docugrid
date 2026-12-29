# DocuGrid roadmap: v2 and v3

This file is the agreed plan for the work after v1.0. The v1 plan and its
history stay in [roadmap.md](roadmap.md). From Phase 11 on, each phase is
one pull request, built in sessions as [How a phase is built](#how-a-phase-is-built)
says, and each phase starts only on the owner's go.

Last updated: 2026-12-25 (six additions from a comparison with Word's
ribbon, see [below](#added-on-2026-12-25)). On 2026-12-22, the word
processor review added Phase WP and placed its gaps (PR #65). A second and
third pass, on the owner's request, added 12 more word processor gaps,
paste options, a Calc copy fix and page makeup, all in v2; moved the five
v3 items into v2 (Phases TC and DB, and parts of WP and MD); merged similar
work so the phases not yet built take fewer sessions; and moved to one pull
request per phase. Nothing is left in v3.

## How a phase is built

The owner's way of working from Phase 11 on (2026-12-22), to spend less of
each day's usage on pull requests and waiting for checks:

1. **One pull request per phase.** The phase has one branch,
   `phase-N` (for example `phase-11` or `phase-wp`), made from `main` when
   the phase starts.
2. **One thread per session.** Each session is its own new thread, so no
   thread carries the whole phase. It starts from the branch's newest
   commit, reads `docs/phase-N-notes.md` first instead of exploring the
   code, does its part, runs the quick local tests for what it touched
   (the crates and unit tests it changed, not the full Windows checks),
   commits and pushes to the branch, and adds what it did to the notes
   and its manual check items to `docs/phase-N-manual-checks.md`.
3. **No CI while the phase is built.** CI runs on pushes to `main`, on
   version tags and on pull requests only (`.github/workflows/ci.yml`), so a
   push to a phase branch with no pull request starts no checks. The pull
   request is therefore opened by the last session, not earlier.
4. **The last session** opens the pull request, runs the full checks once,
   fixes what they show, and merges it with the 7 checks green. The owner
   then runs the phase's manual list on their PC.
5. **Each session carries its own odds and ends:** the agent commands, MCP
   tools, template format and Help text for what it builds go in the same
   session as the feature, so no phase has a session only for those. The
   guide pages are brought up to date in the phase's last session.

## How the sizes are counted

A **session** is the same unit as the blueprint's 56-session plan for v1,
which was built in about 41 pull requests. Sessions are kept small so that
each fits a day's usage limit. The numbers are estimates; a session that
turns out bigger is split. From Phase 11 on, the counts were cut
(2026-12-22) by merging work that touches the same parts at once (the
document model, the PDF writer, the Word copy and one dialog) and by
dropping the sessions that only added agent commands, Help pages or the
full check. No planned feature was dropped.

## Totals

| | Phases | Sessions |
|---|---|---|
| **v2** | 24 (Phases 7 to 26, and MD, WP, TC and DB) | about 139 |
| **v3** | none planned | none |

| Group, in build order | Phases | Before | Now |
|---|---|---|---|
| Typing straight onto pages (WYSIWYG), done | 4 (7 to 10) | 20 | 20 |
| Writing tools: paste, find, spelling and grammar, references | 1 (11) | 9 | 11 |
| Word processor basics: page, paragraph, notes, tables, versions | 1 (WP) | 8 | 12 |
| Comments and track changes, done | 1 (TC) | 7 (13d, and 6 in v3) | 6 |
| Templates, own styles, list formats and the report's look, done | 1 (12) | 6 | 5 |
| Several documents in one file, printing and mail merge, done | 1 (MD) | 7 | 7 |
| Known limits from v1, and an easier ribbon, done | 1 (13) | 5 (13d moved to TC) | 7 |
| Free-layout pages, text wrap, sidebars and picture tools | 2 (14, 15) | 11 | 10 |
| Sign-back on any PDF | 1 (16) | 4 | 3 |
| Smaller files | 1 (17) | 4 | 3 |
| Pivots: the full review below | 2 (18, 19) | 12 | 10 |
| Charts: the full review below | 2 (20, 21) | 11 | 9 |
| Calc: conditional formatting | 1 (22) | 5 | 3 |
| PAdES digital signatures | 1 (23) | 5 | 4 |
| Encrypted sharing with other people | 1 (24) | 8 | 7 |
| Live database links and data change tracking | 1 (DB) | 9 (v3) | 8 |
| Editable charts in Word, PDF layers, opening Word files | 1 (25) | 9 | 8 |
| Security, check before sending, installer, code signing and guide | 1 (26) | 6 | 6 |
| **All** | **24** | **146** (131 in v2, 15 in v3) | **139** |

"Before" is the plan after PR #65. The work not yet built went from 126
sessions (111 in v2 and 15 in v3) to 113 on 2026-12-22, while about 25 more features
joined it: the 12 more word processor gaps, the paste options, the Calc
copy fix, 8 page makeup features, and line numbers, hyphenation and mail
merge from v3. Some parts moved to the phase where the same code is built:
merged cells (was 22b) to WP-4; pictures in headers and footers and
pictures placed left or right (were 12b) to WP-1; the format painter and
document details (were 25d) to 11-6 and WP-5; comments on the pages (was
13d) to Phase TC.

### Added on 2026-12-25

The owner compared Word's ribbon with the Document panel and added the six
useful things that were in no phase. They take 6 sessions (133 to 139 in
all), placed where the same code is built:

1. The report's look in one window, and
2. an Align right button and centred headings: 12-3.
3. An easier ribbon, command search and go to page: 13-3.
4. Equation buttons: 13-4.
5. Picture tools (crop, rotate, border): 14.
6. A check before sending: 26-3.

## Order

The phases are numbered in the order they are built (the owner's order,
2026-12-19). Typing straight onto pages comes first, so every later feature
is built for the page editor from the start rather than added to it
afterwards.

Phase 11 starts with the Calc copy fix (formulas are lost today when cells
are copied or cut), then the writing tools. Phase WP (word processor
basics) and Phase TC (comments and track changes) come right after it.
Almost every change to the file format from the word processor review sits
in Phases 11, WP and TC (page setup and page makeup, headers, paragraph
spacing, page flow and boxes, line numbers, endnotes, index entries, table
design and merged cells, version history, document details, and tracked
insertions and deletions), so the phases after them are built on the
final format. The templates of Phase 12 then carry all of it. Like Phase
MD, Phases WP, TC and DB have letters instead of a number, so the phases
after them keep their numbers.

Phase MD (several documents in one file) comes right after the templates,
so a new document can start from a template, and before the free-layout
pages and sign-back, so both are built knowing which document is open. The
free-layout pages build on that work. Pivots come before charts, because
many charts read a pivot, and the Word charts come after both. Phase DB
(live database links) comes after encrypted sharing, and its first
session is the security review and the new sandbox design; the
less-privileged sandbox of 26-1 is built for that design. Security, the
installer and code signing come last, just before the v2 release, with
the translated guide.

Charts and pivots made in Phases 18 to 21 join the template format in the
same sessions that build them.

### Phases 7 to 10: Typing straight onto pages, WYSIWYG (20 sessions)

Typing on the laid-out pages, as in Word, built on the same command-driven
document as today.

- **7 (5):** a 1-session speed test first (can the page layout keep up
  with typing on the owner's Windows PC?); then click on a page to place
  the caret in the right block and letter, selection across pages.
  Part 7-1, the speed test, is done: about 34 ms a key on a 33-page report
  on the build machine ([phase-7-1.md](phase-7-1.md)); the owner's PC
  check is in [phase-7-manual-checks.md](phase-7-manual-checks.md).
  Part 7-2, a click to the right block and letter and selection across
  pages, is done in the layout engine ([phase-7-2.md](phase-7-2.md)).
  Part 7-3 puts it in the app: the window opens on the laid-out pages,
  with a blinking caret and selection across pages, and the classic
  editor under View ([phase-7-3.md](phase-7-3.md)). Part 7-4 adds the
  keyboard: arrow keys, Home and End (Ctrl for the report's ends), Shift
  to select, Ctrl+A and Ctrl+C ([phase-7-4.md](phase-7-4.md)). Part 7-5
  closes the phase: Ctrl with the arrows steps a word, Page Up and Page
  Down move the caret a page, and the down arrow goes from a column's
  bottom to the next column's top ([phase-7-5.md](phase-7-5.md)).
- **8 (5):** fast re-layout of only the changed page after each key, with
  the PDF engine's layout as the truth. Typing on a 108-page report took
  about 117 ms a key in Phase 7: the layout ran three times a key (Typst
  starts each layout knowing nothing of the last), the whole report's
  markup was read again, and every page was laid out again. The five
  parts take these in turn:
  - 8-1 (done): each key's layout starts from what the one before found,
    so a key takes one pass instead of three ([phase-8-1.md](phase-8-1.md)).
  - 8-2 (done): only the changed section's markup is read again (each
    section in a file of its own) ([phase-8-2.md](phase-8-2.md)).
  - 8-3 (done): only the key's section is laid out again (each section a
    piece of its own, cut where a page starts anyway); the other sections'
    pages are kept while their page numbers and counters hold
    ([phase-8-3.md](phase-8-3.md)).
  - 8-4 (done): when typing pauses, the report is laid out from nothing in
    the background and swapped in if anything differs; a memory limit for
    the kept layout ([phase-8-4.md](phase-8-4.md)).
  - 8-5: the speed test through the render worker on 100- and 300-page
    reports, and a fix it showed ([phase-8-5.md](phase-8-5.md)), then the
    phase's full check
    ([phase-8-manual-checks.md](phase-8-manual-checks.md)).
- **9 (5):** typing, deleting and formatting on the page, including the
  Bangla and Arabic input methods, right-to-left text and the caret in
  joined letters ([phase-9-notes.md](phase-9-notes.md)):
  - 9-1 (done): letters, Backspace, Delete and typing over a selection in
    paragraphs and headings ([phase-9-1.md](phase-9-1.md)).
  - 9-2 (done): Enter and Shift+Enter, empty lines with a caret, undo
    and redo, cut and paste on the pages ([phase-9-2.md](phase-9-2.md)).
  - 9-3 (done): formatting on the pages (bold, italic, underline, style,
    font, size); typing in list items and captions.
  - 9-4 (done): the Bangla and Arabic input methods; the caret and
    Backspace in joined letters.
  - 9-5 (done): right-to-left and mixed lines (arrows, clicks, the caret
    where directions meet) and the speed test. The phase's full check
    ([phase-9-manual-checks.md](phase-9-manual-checks.md)) runs together
    with Phase 10's, after Phase 10.
- **10 (5):** tables, columns, headers, footers and pictures edited in
  place, and a fallback to today's editor for anything the page view can't
  edit yet ([phase-10-notes.md](phase-10-notes.md)):
  - 10-1 (done): typing in table cells (a box over the cell sets the Calc
    cell; Tab, Enter, Delete, undo) ([phase-10-1.md](phase-10-1.md)).
  - 10-2: table rows and columns from a right-click menu; the Home tab's
    insert buttons at the page caret.
  - 10-3: running headers and footers edited in place.
  - 10-4: pictures and charts selected, resized and deleted on the pages;
    zoom.
  - 10-5: balanced right-to-left columns; a clean fallback for what the
    pages can't edit; speed test; the one full check with Phase 9's and
    Phase 10's manual lists
    ([phase-10-manual-checks.md](phase-10-manual-checks.md)).

Exact line breaks, split paragraphs shown on both pages, zoom, and balanced
right-to-left columns (v1 known limits) close in these phases.

### Phase 11: Writing tools (11 sessions)

Paste, find, spelling and grammar, and references: the tools used while
writing. The blueprint v1 items not yet built (sparklines, citations, the
own spellcheck) are here, with the writing-tool gaps from the word
processor review (2026-12-22). One pull request, branch `phase-11`.
All eleven sessions done on 2026-12-24 (what was built and the known
limits: [phase-11-notes.md](phase-11-notes.md)); the owner's PC checks are
in [phase-11-manual-checks.md](phase-11-manual-checks.md).

- **11-1 (1), done:** the Calc copy fix. Copying or cutting cells today
  puts only the shown text on the clipboard (`selectionText` and the copy
  and cut handlers in `apps/desktop/frontend/src/calc.js`), so pasting
  the cells loses their formulas, and a cut loses them for good. Copy and
  cut keep the formulas (with references moved as Excel moves them) and
  the formatting, and still give other apps the shown text. Then a
  **Paste** button in Calc: formulas, values only, formatting only, and
  transpose.
- **11-2 (1), done:** a **Paste** button in the report: keep the formatting,
  match the report's style, text only, or as a picture. Pasting from Word
  or Excel keeps more: a table becomes a table (a new Calc table shown in
  the report) instead of plain text, pictures come in, and fonts and
  colours are kept as far as the report's formatting allows.
- **11-3 (1), done:** find and replace across the report, on the pages and in
  the classic editor: match case, whole words, next and previous, replace
  one or all (all as one undo), with live values, equations and Calc
  cells left alone and counted. Word, character and page count in the
  status bar, and for a selection.
- **11-4 (1), done:** a page thumbnails panel to see the whole layout and jump
  to a page, and a two-page view; a list of recent files on the start
  screen and the File menu.
- **11-5 (3), done:** DocuGrid's own spellcheck in the page editor with the
  bundled dictionaries, Bangla included, in place of WebView2's checker;
  an offline grammar check for English (no network; its licence is
  checked before it is added; Bangla and Arabic stay spelling only);
  and AutoCorrect: curly quotes, dashes and your own replacements, kept
  for the user. All three share the same typing hook, underline and
  right-click menu.
- **11-6 (1), done:** quicker editing: drag selected text to move it (with
  `Ctrl` to copy), change case (`Shift+F3`), show hidden marks (spaces,
  paragraph ends, line, page and column breaks), the format painter, and
  saved text blocks (standard paragraphs such as a disclaimer) kept in the
  file and in templates and added from the Insert tab.
- **11-7 (1), done:** inline sparklines in sentences (the drawing code exists in
  `docugrid-charts`; the editor node and the picker are missing).
- **11-8 (2), done:** citations and a bibliography, once the `citationberg`
  advisory noted in Phase 0 is cleared, or with a DocuGrid-made reference
  list if it is not; and an index: mark a term, and an index of terms
  with their page numbers at the back, in the PDF and the Word copy. The
  last session of the phase.

### Phase WP: Word processor basics (12 sessions)

The owner's review of what DocuGrid still lacks as a word processor
(2026-12-22), compared with Word and LibreOffice Writer, and the page
makeup features added after it. These are the basics every report needs,
and most of them change the file format, which is why they come early.
What the review found in the code:

- Margins, paper size, orientation, the watermark and the contents lists
  come only from the four built-in master pages; nothing in the app
  changes them. There is no page background, page border, binding margin,
  custom paper size, first-page or odd and even header, or picture in a
  header.
- Line spacing is one setting for the whole report; there is no space
  before or after a paragraph, no indent, no tab stop, no keep with next,
  no paragraph border or shading other than the Callout style, no line
  numbers and no hyphenation.
- Footnotes and cross-references work in the file and the PDF, but no
  button adds them; a contents list comes only with a master page; there
  are no endnotes.
- There is no superscript or subscript, letter spacing, small caps or
  large first letter, and no way to type symbols such as ৳, © or a
  non-breaking space other than from the keyboard.
- Report tables have no border styles, text colour or vertical alignment,
  and no merged cells.
- There is no autosave, recovery after a crash, version history, or
  document details beyond the title.

One pull request, branch `phase-wp`. The plan:

- **WP-1 (3):** the page: a Page setup dialog on the Layout tab that
  changes a master page and can make a new one from it: margins, a binding
  margin, paper size (custom sizes too), orientation, page number style
  and contents lists; a different first page, and odd and even pages, for
  headers and footers, with an automatic date; pictures in headers and
  footers (a logo); a watermark of text or a picture (a logo); a page
  background (a colour, a band or a picture behind the text); page
  borders; and bleed and crop marks for a print shop, as a Publish preset.
  Pictures in the text can be placed left, centre or right. In the PDF,
  the Word copy and agent commands.
- **WP-2 (3):** the paragraph: space before and after, line spacing per
  paragraph, left, right, first-line and hanging indents, and tab stops
  (left, centre, right, decimal) with dot leaders, from the Home tab and a
  ruler on the pages; page flow (keep with the next paragraph, keep lines
  together, start on a new page, no single lines left at a page's top or
  bottom); your own paragraph borders and shading, and a divider line;
  line numbers in the margin (by page, section or report); and
  hyphenation of long words for English. In the PDF and the Word copy.
- **WP-3 (2):** characters and notes: superscript and subscript
  (`Ctrl+Shift+=` and `Ctrl+=`), letter spacing, small caps and a large
  first letter; a symbol picker (currency signs including ৳, ©, ®, ™, §,
  dashes, the non-breaking space and hyphen, arrows, Bangla and Arabic
  digits, recent symbols); endnotes (at the end of a section or of the
  report); and Insert tab buttons for a footnote, an endnote, a
  cross-reference (pick a heading, table, figure or equation), and a
  contents list, list of tables or list of figures anywhere in the report.
- **WP-4 (2):** tables: border styles, text colour and vertical alignment
  in cells, and merged cells (merge, merge across, merge and centre,
  unmerge; moved here from 22b), in Calc and in report tables, on the
  pages, with the PDF tagged so a screen reader still finds the header of
  each cell, in the Word copy, and read from and written to `.xlsx`.
- **WP-5 (2):** the file: autosave, a recovery copy every few minutes
  while there are unsaved changes, offered back after a crash (a protected
  file's copy is protected with the same key, never written in the clear);
  version history (versions saved by hand or by time, kept in the file, to
  go back to) and comparing two versions with the changed text marked;
  document details (author, subject, keywords) written to the PDF and the
  Word copy. The last session of the phase.

All twelve sessions are done (December 2026); `phase-wp-notes.md` has the key
files, decisions and known limits of each.

### Phase TC: Comments and track changes (6 sessions)

Moved from v3 on the owner's request (2026-12-22). It changes the file
format (tracked insertions and deletions in the text), so it comes right
after Phase WP and before the templates and Phase MD. The file already
keeps comments on blocks; no button adds them today. One pull request,
branch `phase-tc`.

- **TC-1 (1):** comments on the pages: add a comment to a selection, see
  it in the margin, reply, resolve and delete, carried to the Word copy as
  Word comments. (Done.)
- **TC-2 (3):** track changes: insertions, deletions and formatting
  changes recorded with their author and time while tracking is on, shown
  in colour on the pages, and kept apart from data refreshes (a live value
  that changes is not an edit). (Done.)
- **TC-3 (2):** a review pane to go through the changes and comments,
  accept or reject one or all, show the report with or without the marks,
  the Word copy with Word's own tracked changes, and a PDF of the final
  text or with the marks. The last session of the phase. (Done.)

All six sessions are done (December 2026); `phase-tc-notes.md` has the key
files, decisions and known limits of each.

### Phase 12: Templates, own styles, list formats and the report's look (5 sessions)

One pull request, branch `phase-12`. (Pictures in headers and footers, and
pictures placed left, centre or right, were 12b; they moved to WP-1.)

- **12-1 (2):** templates that hold tables, charts and live values (with
  sample data that the user replaces), with the chart and pivot options of
  the time (later options join in the sessions of Phases 18 to 21); a
  list of templates to pick from in **From template**, with a small
  preview; fields that take more than one line. (Done.)
- **12-2 (2):** your own styles: make, edit, rename and delete paragraph
  and character styles (font, size, colour, and the spacing, indents,
  borders and page flow of WP-2), Headings 4 to 6, and list formats (1, a,
  i, 1.1, bullets of your choice, start at a number, continue the list
  above); kept in the file and in templates, in the PDF and the Word
  copy. MD-4 builds its per-document changes on these styles. (Done.)
- **12-3 (1):** the report's look, in one window on the Layout tab: body
  text size, heading sizes and colour, text and link colour, and numbered
  headings on or off, with a few ready-made looks to pick from. The file
  already holds these (`Typography` in `theme.rs`), but today only a
  template can set them. Then an **Align right** button (the file has it,
  no button does) with Word's keys for left, centre, right and justify
  where they are free, and headings that can be centred or placed right,
  in the PDF and the Word copy. The last session of the phase. (Done.)

All five sessions are done (December 2026); `phase-12-notes.md` has the key
files, decisions and known limits of each.

### Phase MD: Several documents in one file, printing and mail merge (7 sessions)

The owner's idea (2026-12-21). Like sheets in Calc, a `.dgd` holds several
documents under the Documents panel. They share the file's data (tables,
views, pivots, Calc), but each keeps its own text and formatting. Documents
sit in named groups, such as Quarterly report, Monthly report, Daily report
or Board memo, and a group can be exported or printed as one.

Decisions (owner, 2026-12-21):

1. Each document has its own settings, such as the period ("Q4 2026"), so a
   monthly and a quarterly report made from the same data show different
   numbers.
2. A group's combined export offers both: page numbers and contents that
   restart in each document (the default), or that run on through the
   whole group. An optional cover and contents for the group.
3. A combined export gets one sign-back mark and one hash for the whole
   bundle.
4. One shared house style for the file, with changes per document on top.
5. A document sits in one group, like a file in a folder. To have it in
   two groups, the user duplicates it.
6. A file saved before this phase opens as one document in a default
   group, so nothing breaks.
7. Only the open document is laid out; the others wait until export, so
   Phase 8's typing speed holds.

One pull request, branch `phase-md`. The plan:

- **MD-1 (1):** the file format: a list of documents and groups in the
  package, each document's text in a part of its own (with its comments,
  tracked changes and version history from Phases WP and TC), and old
  files opened as one document in the default group. The package checks
  and the red-team tests learn the new parts.
- **MD-2 (1):** document settings that live values, tables, charts and
  pivots read (for example a period that a view filters on), so the same
  view gives each document its own numbers.
- **MD-3 (1):** the Documents panel: groups, add, rename, duplicate,
  delete, move between groups, and a new document from a template;
  opening a document lays out only that one, and the kept layout of
  Phase 8 is held per document.
- **MD-4 (1):** per-document style changes on top of the house style, in
  the style dialog of 12-2 and the Word copy.
- **MD-5 (2):** export and print a group as one PDF (and Word), with page
  numbers and contents that restart (default) or run on, an optional
  group cover and contents, and one sign-back mark for the bundle.
  Printing straight from the app (today a PDF is exported and printed
  from a PDF reader), for one document and for a group: the Windows print
  dialog, with printer, pages and copies, from the same layout as the PDF.
- **MD-6 (1):** mail merge, moved from v3 (2026-12-22): a document
  repeated for each row of a table, each copy filled with that row's
  values through the document settings of MD-2 (for example one letter
  per branch), exported as one PDF or Word file per row, or as one
  combined PDF. The Help pages, the guide and the phase's full check are
  done in this last session; the agent commands and MCP tools come with
  each part.

All seven sessions are done (December 2026); `phase-md-notes.md` has the key
files, decisions and known limits of each.

Risks found in the code (2026-12-21), which put the estimate for MD-1 to
MD-5 at 6 rather than 4:

- The package today holds exactly one `document.json`, and the red-team
  tests treat a second document part as an attack. MD-1 changes the
  package layout, so it raises the package format version; builds from
  before this phase will refuse the new files with a clear message rather
  than open them wrongly.
- The document has no settings of its own today: a live value reads a
  table straight (`Capital[TierTotal]`), and each view is worked out once
  for the whole file. Per-document settings mean a view that reads a
  setting is worked out once per document, which is why MD-2 is a session
  of its own.
- Comments are kept on the whole document today; they move with each
  document in MD-1.

### Phase 13: Known limits from v1, and an easier ribbon (7 sessions)

One pull request, branch `phase-13`. (Comments on the pages, 13d, moved to
Phase TC.)

- **13-1 (1, done):** the SQL editor: find and replace (built on 11-3's),
  suggestions that match any part of a name, history kept in the file,
  Tidy up that can be undone and that indents nested `CASE`; a popped-out
  editor that sees new sources.
- **13-2 (2, done):** Review Studio keeps its state, more than one sign-back
  round per export, and undo of font changes.
- **13-3 (2, done):** a ribbon that a Word user finds their way in: a
  **References** tab (footnotes, endnotes, cross-references, contents
  lists, citations, sources and the index, moved from the crowded Insert
  tab); a **Table** and a **Picture** tab that show while one is selected,
  with what is only in the right-click menu today; a **Header and footer**
  button on the Insert tab (today a double-click on the page's margin);
  a search box that finds any command by name; and go to a page or a
  heading (`Ctrl+G`).
- **13-4 (1, done):** equation buttons: click to put in a fraction, root, power,
  sum, brackets, matrix or Greek letter, with the equation drawn as it is
  built. Typing LaTeX stays.
- **13-5 (1, done):** MCP: offer a smaller set of tools for AI apps that cap
  tools; a contents page in the PDF guide; the app remembers the editor
  chosen under View (pages or classic) between runs. The last session of
  the phase.

All seven sessions are done (December 2026); `phase-13-notes.md` has the key
files, decisions and known limits of each.

### Phases 14 and 15: Free-layout pages, text wrap, sidebars and picture tools (10 sessions)

A drag-and-drop canvas for brochures and covers (blueprint v2), with an
explicit reading order so the PDF stays PDF/UA. The frames that place
things on the canvas also place pictures and boxes beside the text on
ordinary pages, so text wrap and sidebars are built with them. One pull
request per phase, branches `phase-14` and `phase-15`.

- **14 (6):** (Done.) the canvas page type: frames for text, pictures, charts and
  shapes, snapping, layers, and the reading order list. On ordinary pages:
  text wrap, so a picture or chart placed left or right (WP-1) has the
  paragraphs flow beside it, and sidebars and pull quotes (a key figure or
  a quote in a box beside the text), in the PDF (reading order kept) and
  the Word copy. Picture tools, on the Picture tab of 13-3: crop (the file
  has a place for it, nothing in the app sets it), rotate, and a border.
- **15 (4):** frames that link so text flows from one to the next, export
  to PDF and Word, and templates for covers and one-page flyers, with
  agent commands in each session. (15-1, linked frames in the file, the PDF
  and the agent commands, is done; the split is in `phase-15-notes.md`.)

### Phase 16: Sign-back on any PDF (3 sessions)

Lining up a signed scan of a PDF that DocuGrid did not make (no corner
marks), using the page's own content to line up, with clear warnings that
the check is weaker. One pull request, branch `phase-16`; the session
that only added commands and Help pages is gone (each session adds its
own).

### Phase 17: Smaller files (3 sessions)

One pull request, branch `phase-17`.

- **17-1 (2):** fonts kept in a `.dgd` are stored as WOFF2, and only the
  letters the report uses are kept where the font's licence allows
  subsetting. Today each style's whole font file is kept (0.5 to 2 MB a
  style).
- **17-2 (1):** photos are shrunk when they are added, to the largest size
  the page can show at print quality, through the image pipeline already in
  `docugrid-media` (Lanczos3 and mozjpeg for photos, oxipng for
  screenshots, vtracer for logos when asked). The original is not kept
  unless the user ticks to keep it.

The file stays a ZIP (Deflate for text, stored media, zstd Parquet), so
older builds still read files without fonts.

### Phases 18 and 19: Pivots (10 sessions)

**Review.** DocuGrid's pivot table builder has Filters (keep a list of
values), Rows, Columns and Values, seven summaries (count, count distinct,
sum, average, min, max, median), Group totals when there are no Column
fields, pivot charts, Edit pivot, and links between tables one step deep.
Compared with what Excel and Power BI users expect, these are missing:

1. Totals and subtotals when there are Column fields (row totals, column
   totals, both), and showing a subtotal at the top or bottom.
2. **Show values as:** share of the grand total, of the row, of the column
   or of the parent; difference from and % difference from a chosen item
   (for example last month); running total; rank. Today only steps in
   Applied Steps do some of this.
3. More summaries: standard deviation, variance, product, first and last.
4. Grouping inside the pivot: dates by year, quarter, month, week or day;
   numbers into ranges (for example 0 to 1 lakh, 1 to 5 lakh).
5. Sorting by a value (largest branch first), top or bottom N, and value
   and label filters (greater than, between, begins with, contains), not
   only a list of values to keep.
6. Calculated fields (for example Profit = Sales - Cost) and measures that
   reach through more than one link, both ways.
7. Layout: compact, outline and tabular forms, repeat row labels, a blank
   line after each group, and groups that open and close.
8. Number formats per value field, and double-click a value to see the rows
   behind it.
9. Slicers and a date timeline: buttons that filter several pivots and
   charts at once, in the app (the PDF shows the filtered result and lists
   the filters in the caption).

The plan (one pull request per phase, branches `phase-18` and `phase-19`;
the agent commands, MCP tools and template format come with each session,
so the old 19d is gone):

- **18-1 (2):** totals with Column fields, subtotals at top or bottom, the
  three layout forms, repeat labels and blank lines, number formats per
  value field, and groups that open and close.
- **18-2 (2):** Show values as (all eight kinds), and the new summaries.
- **18-3 (1):** date and number grouping in the builder; sort by value,
  top and bottom N, value and label filters.
- **19-1 (2):** calculated fields, and links more than one step deep and
  both ways (closes the 4b-7d limits), with the chart dialog listing linked
  columns.
- **19-2 (1):** double-click a value to show the rows behind it (as a new
  read-only view).
- **19-3 (2):** slicers and a timeline shared by pivots and charts, with the
  filters saved in the file and shown in the PDF caption; the pivot pages
  of the guide brought up to date.

### Phases 20 and 21: Charts (9 sessions)

**Review.** DocuGrid has bar, horizontal bar, stacked bar, line, bar +
line on two axes, waterfall, pie, donut, heatmap and scatter, with a title,
data labels on or off, theme colours, live updates from tables, views and
pivots, and three widths. Compared with Excel and Power BI, these are
missing:

1. Chart types: area and stacked area, 100% stacked bar and column,
   stacked horizontal bar, line with markers, bubble, radar, histogram,
   Pareto, box plot, treemap, funnel, and a KPI card or gauge.
2. Formatting: axis titles; axis minimum, maximum, step and log scale;
   number formats on axes and labels (thousands, millions, lakh and crore,
   %, currency); legend place or none; gridlines on or off; a colour per
   series and per bar; line style and thickness; label place.
3. Analysis lines: trend line (straight or moving average), target or
   reference lines (for example a 100% ADR line), error bars.
4. Data: sort the bars by value, top N with the rest as "Other", dates on a
   real time axis, gaps shown as gaps or zero, named ranges as a source.
   The chart maker should not tick columns of words as values (a v1 known
   limit), and a chart in a file you have not trusted yet should say it may
   be out of date.
5. Small multiples: the same chart repeated for each branch or region.
6. Accessibility: each chart's numbers also written into the PDF as a
   hidden table that screen readers can read, beside the alt text.

The plan (one pull request per phase, branches `phase-20` and `phase-21`;
the agent commands, MCP tools and template format come with each session,
so the old 21d is gone):

- **20-1 (2):** the formatting list (axis titles and scales, number formats
  including lakh and crore, legend, gridlines, colours per series and per
  bar, line styles, label place), in the chart dialog and the Charts panel;
  and the data list (sort by value, top N and Other, time axis, gaps, named
  ranges, no word columns ticked by default, "may be out of date" mark).
- **20-2 (2):** new types that `charts-rs` can draw: area, stacked area,
  100% stacked, stacked horizontal bar, line with markers, bubble, radar,
  histogram and Pareto.
- **21-1 (3):** new types DocuGrid draws itself, as it does sparklines:
  box plot, treemap, funnel, and a KPI card or gauge, through the same SVG
  checks.
- **21-2 (2):** trend lines, target and reference lines, error bars; small
  multiples; and the hidden data table for screen readers; the chart
  pages of the guide brought up to date.

### Phase 22: Calc, conditional formatting (3 sessions)

Colour rules (greater than, between, equal to, text contains, top or
bottom N, above average, duplicates), colour scales, data bars and icon
sets, managed in a rules list, carried to the PDF and to the Word copy,
and read from and written to `.xlsx`. One pull request, branch
`phase-22`. (Merged cells, 22b, moved to WP-4, where the table format
changes anyway.)

### Phase 23: PAdES digital signatures (4 sessions)

A certificate-based signature that PDF readers check, on exported PDFs and
on sign-back copies, with a timestamp, so the SHA-256 record (a v1 known
limit) becomes tamper-proof. The owner picks the certificate and the
timestamp service before this phase starts; a certificate may cost money.
One pull request, branch `phase-23`.

- **23-1 (3):** sign an export and a sign-back copy (PAdES B-T), keeping
  PDF/A, checked by veraPDF and by a PAdES checker in CI.
- **23-2 (1):** the certificate picker from the Windows certificate store,
  the Publish panel and Review Studio steps, checking a signed PDF, and the
  `dgd` command (signing stays a people-only command).

### Phase 24: Encrypted sharing with other people (7 sessions)

Blueprint Mode B: `.dgd` files encrypted for named people with
`ML-KEM-1024 + X25519`, and signed with `ML-DSA-87 + Ed25519`. Passes the
full Security-First review before any code. One pull request, branch
`phase-24`.

- **24-1 (3):** keys: making, storing (Windows protected storage), exporting
  a public key, and a contacts list, with their tamper and red-team tests.
- **24-2 (3):** encrypt for several people, open as one of them, sign and
  check who signed, with their tamper and red-team tests.
- **24-3 (1):** the Security and trust pages of the guide, and agent rules
  (agents never see keys).

### Phase DB: Live database links and data change tracking (8 sessions)

Moved from v3 on the owner's request (2026-12-22). PostgreSQL and SQLite
sources, and snapshots that show how the numbers changed between two
refreshes. Live database links break today's rule that the data engine has
no network, so they need a full security review and a new design for the
sandbox before any code: DB-1 writes that review and design, and the
owner approves it before DB-2 starts. One pull request, branch `phase-db`.

- **DB-1 (1):** the security review and the new sandbox design (for
  example a separate connector process allowed to reach only the database
  hosts the user names, read-only accounts, credentials kept in Windows
  protected storage and never in the file), written down; no code.
- **DB-2 (3):** PostgreSQL and SQLite sources in the Data panel, built to
  the approved design: connect, pick tables or write a query, refresh, and
  the Trust Banner for files that hold database links.
- **DB-3 (2):** a snapshot kept in the file at each refresh, and a
  comparison of two refreshes that shows which numbers changed, by how
  much, and which rows came or went.
- **DB-4 (2):** the red-team tests for the new process and the links,
  agent rules (agents never see database credentials), the Help and guide
  pages, and the phase's full check.

### Phase 25: Editable charts in Word, PDF layers, opening Word files (8 sessions)

One pull request, branch `phase-25`. (The format painter and document
details, 25d, moved to 11-6 and WP-5.)

- **25-1 (3):** charts in the Word copy as real Word charts that can be
  edited, for every type Word has; the rest stay pictures.
- **25-2 (2):** PDF layers written by the PDF engine itself (patched
  `krilla`) instead of the `lopdf` pass after export.
- **25-3 (3):** open a Word file (`.docx`) as a new report: paragraphs,
  headings, styles, lists, tables (as Calc tables), pictures, footnotes,
  endnotes, comments, tracked changes, headers and footers, with a list of
  what could not be brought in; checked against the booby-trapped file
  tests like a `.dgd`.

### Phase 26: Security, check before sending, installer, code signing and guide (6 sessions)

One pull request, branch `phase-26`.

- **26-1 (2):** the data worker in a "less privileged" AppContainer
  (LPAC), built for the sandbox design of Phase DB.
- **26-2 (2):** an installer (per user, no admin rights) that also removes
  the AppContainer profiles on uninstall; the portable zip stays. Code
  signing in CI (for example Azure Trusted Signing), so SmartScreen and
  company antivirus trust the app; it needs a paid signing account, and the
  owner decides before this part.
- **26-3 (1):** a check before sending, added to **Before export**:
  pictures and charts with no description, comments and tracked changes
  still open, and hidden or personal data that would go out with the file
  (author, older versions, hidden rows, sheets the report does not use),
  each with a button to go to it or remove it. It warns; it does not stop
  the export.
- **26-4 (1):** the guide's pictures in the dark theme too, and the guide
  in Bangla, done last so the pages it translates are final.

## v3

Nothing is planned for v3 now. Its five items (track changes, live
database links and data change tracking, line numbers, hyphenation and
mail merge) moved to v2 on the owner's request (2026-12-22): Phase TC,
Phase DB, WP-2 and MD-6.
