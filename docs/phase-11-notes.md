# Phase 11 notes (for the next session)

Read this first instead of exploring the code. Keep it short; update it at
the end of each session. Plan: `roadmap-v2.md`, Phase 11 (writing tools,
11 sessions). `phase-10-notes.md` covers the page editor.

## How this phase is built

- One branch, `phase-11`, made from `main` on 2026-12-23. Each session is a
  new thread: start from the branch's newest commit, read this file, do
  your part, run quick local tests for what you touched, commit, push, and
  add to this file and `phase-11-manual-checks.md`.
- No pull request until the last session (the second of 11-8). A push to `phase-11`
  starts no CI. The last session opens the one PR, runs the full checks,
  fixes, merges, and brings the guide pages up to date (`docs/guide`).
- This machine has no Chromium for Playwright (downloads are blocked), so
  e2e tests are written but first run in the last session's CI. Next best
  (11-2): the built `ui/app.js` in jsdom (installed outside the repo), with
  `__TAURI__.core.invoke` posting to a running `docugrid-harness`
  (`cargo build -p docugrid-harness`). It has the real app core and both
  editors, but no layout: clicks on the pages can't be tried, keys can.

- To install on a new cloud machine for the screen part (the owner said yes
  on 2026-12-23, for the rest of Phase 11, cloud machine only): `npm ci` in
  `apps/desktop/frontend` (ProseMirror, esbuild, Playwright; browser
  downloads are blocked, leave it so), and `npm install jsdom` in a folder
  outside the repo. The Rust build fetches the crates in `Cargo.lock`; a
  first build and test run takes about 20 minutes. Then `npm run build`,
  `npm test`, `npm run check`; `ui/app.js` is committed. A jsdom driver and
  11-3's script are in the project folder's `.task-notes` (11-2, 11-3).

## Calc copy, cut and paste (11-1, done)

- Cause: `calc.js` copied `selectionText()` (the shown text of on-screen
  cells only) and cut also cleared the cells at once, so formulas were lost.
- `docugrid-calc/src/moveref.rs`: `move_refs(formula, map)` rewrites each
  A1 reference end (`RefEnd`: row/col, `$` flags; whole columns/rows too);
  `RefEnd::shifted` moves the parts without `$`. Quotes, `[...]`, sheet
  names, functions and names are left alone; off the sheet gives `#REF!`.
- `docugrid-calc/src/clip.rs`: `copy_cells(sheet, range, cut)` →
  `CellClip` (input as written, value, whole IronCalc `Style`, shown text,
  max 10,000 cells); `paste_cells(clip, sheet, top, left, PasteMode,
  transpose)`, modes `all`, `formulas`, `values`, `formats`. Transpose
  swaps the offsets of fully relative refs. A cut re-reads the source at
  paste time, pastes formulas unchanged, empties the source (except where
  it landed), and only pastes as `all`, untransposed.
- Core: requests `calc_copy {sheet, range, cut}` → `calc_clip {text,
  sheet, range, cut}`; `calc_paste {sheet, top, left, mode, transpose}`
  (undo labels "Paste in Calc", "Move cells in Calc"). The clip is
  `OpenDoc.calc_clip` (session only, dropped with the document; a cut
  pastes once). CLI policy: copy Read, paste Change.
- UI `calc.js` "copy and paste" section: the copy event puts the on-screen
  text on the clipboard at once, then `holdCopy` asks Rust and writes the
  full text with `navigator.clipboard.writeText`. Ctrl+V pastes the held
  cells when the clipboard text matches (`sameText`), else plain text as
  before. Dashed mark `cell-copied` / `cell-cut` (`app.css`), Escape drops
  it. **Paste** button (Home > Edit) and `Ctrl+Alt+V` open `pasteMenu`;
  `popMenu` is the shared pop-up menu (the sheet menu uses it too). The
  app can't read the system clipboard (policy), so the button pastes only
  cells copied in Calc and says so otherwise.
- Known limits: a cut doesn't update other formulas that point at the
  moved cells (Excel does); error values paste as text with Values only;
  pasting from Excel into Calc brings text only (11-2 is about the report).
- Tests: `cargo test -p docugrid-calc` (clip, moveref), core
  `tests/session.rs` `calc_copy_and_cut_keep_formulas`, e2e
  `calc.spec.mjs` "copy, cut and paste keep formulas" (not yet run).

## Pasting into the report (11-2, done)

- The app sees the clipboard only in a paste event, so Ctrl+V keeps the
  formatting, the **Paste** button (Home > Edit, `Ctrl+Alt+V`) sets how the
  *next* Ctrl+V comes in (`#paste-next` note), and after a paste with
  formatting **Paste options** (`#paste-options`) changes the one just made.
  Modes: `keep`, `match`, `text` (also Ctrl+Shift+V), `picture`.
- Frontend files: `pasting.js` runs a paste (`readClip`, `takeMode`,
  `preparePaste`, `pasted`, `setPasteRunner` for the pages); `paste.js`
  `cleanHtml` builds clean elements anew from an allowlist (still
  `sanitizeHtml` for drops), Word's `mso-list` paragraphs to lists, tables
  and pictures out as data with a `slot` each; `pastestyle.js` reads
  `<style>` rules and style attributes as text; `pastertf.js` finds Word's
  pictures in the copy's RTF. `editor.js` `reportPaste` (`insert`,
  `takeBack`, `unchanged`) is the only way in to the document, for both
  editors. `popMenu` moved from `calc.js` to `dom.js` (`#pop-menu`).
- The cleaner's own attributes (`data-color`, `data-highlight`,
  `data-font`, `data-size`, `data-align`, `data-style`, `dir`) are read by
  `schema.js`, checked again there and in Rust.
- Core: `edit` takes `tables: [{ name, header, cells: [[{ text, look }]] }]`:
  the edit and its new Calc tables are one undo step
  (`calc_ops.rs` `calc_and_document_change`, `paste_ops.rs`
  `edit_with_tables`). Plain numbers become numbers with the format they
  showed; codes, long numbers and anything starting with `=` stay text.
  `add_image { data_base64 }` imports a picture through `docugrid-media`.
  Both are agent commands too (`dgd`, MCP; policy Change).
  `docugrid-calc` `set_look` sets a cell's look and number format at once.
- An edit with a label (a paste, a picture resize) no longer merges into
  the typing step before it.
- Security, unchanged: nothing is fetched, no clipboard reading, no file
  named in the HTML is opened, pasted text is never a formula.
- Known limits: pictures on the web are left out (with a note); Word's
  pictures come in only when its RTF holds as many as the HTML names, and
  drawings (EMF, WMF) don't; **As a picture** needs the other app to give
  one (Excel does, Word doesn't for text); a table cell keeps bold, italic,
  fill and alignment, not its text colour or font; merged cells are spread
  out; lakh grouping (12,34,567) shows as 1,234,567; copying from the pages
  still gives plain text.
- For find and replace (11-3): text is found in the classic editor's
  ProseMirror document (`editor.js` `view`), which the pages edit too;
  give a replace-all a `label` so that it is an undo step of its own.
- Tests: core `tests/session.rs` (`a_pasted_table_and_its_block_are_one_undo_step`,
  `add_image_takes_picture_bytes_only`, `a_full_size_pasted_table_is_quick`),
  `paste_ops.rs` unit tests, `tests/unit/paste.test.mjs`, e2e
  `paste.spec.mjs` (not yet run; the same steps passed in jsdom).
- For the last session: on this machine two font tests in core
  `tests/session.rs` (`only_the_font_styles_used_are_kept`,
  `pc_fonts_are_listed_used_kept_or_refused`) fail when run side by side
  and pass alone; the same on the branch before 11-2, so not from here.
  The three pivot and relationship tests there need the data engine build.

## Find and replace, word count (11-3, done)

- One search for everything: `docugrid-ast/src/find.rs`. `Finder` searches
  plain strings (folds letters written in two ways, quotes, spaces, unseen
  joiners; without match case also capitals and Arabic vowel marks; a match
  is whole letters, so an accent, a Bangla dot or the rest of a conjunct
  keeps it from matching, a vowel sign does not). `Document::texts` walks
  every text in reading order (`TextRef`: block, slot, footnote);
  `Document::find` and `Document::replace` (makes `ReplaceBlock` commands,
  new text takes the first replaced letter's marks). `WordCount` counts as
  Word does. 13-1's SQL editor can use `Finder` on its text.
- Core `find_ops.rs`: `find { text, match_case, whole_words }` → `found
  { total, matches: [{ at, context }], left }` (first 2,000 matches; `left`
  counts live values, equations, table cells, titles with headers and
  footers that hold the text and are left alone); `replace { .., with, at? }`
  → `replaced { count, state }`, one undo step ("Replace", "Replace all"),
  read the new text with `document`; `count_words { text? }` → `words`.
  `at` (`FindPlace`) counts as the editor does (UTF-16, other inlines 1).
  All are agent commands and MCP tools (find and count Read, replace Change).
- Pages: `live_marks { places }` → `live_marks { marks: [{ mark, at }] }`,
  all boxes in one pass over the pages (`LiveLayout::marks`,
  `LiveCall::Marks`).
- UI: `find.js` (the bar, `#find-bar`: Ctrl+F, Ctrl+H, F3, Home > Find),
  `findmodel.js` (its steps and words, unit tested), `statusbar.js`
  (`.status-bar`), `editor.js` `reportFind` (`spots`, `mark`; decorations
  `.found`), `pageedit.js` `pagesFind` (layer `.live-marks`). New store
  events: `editor-mode`, `selection-changed`, `page-count`. Counts run
  900 ms after the last change, never on a key, so typing speed is as it
  was (speed test not run).
- For 11-4: `page-count` gives the number of pages; `pagesFind.mark` shows
  how to bring a place on the pages on screen (`scrollToShow`), which the
  thumbnails panel and `go-to-block` on the pages can use too.
- Known limits: only the first 2,000 matches are marked and stepped
  through (Replace all does every one); a replacement does not copy the
  capitals of the word it replaces; a match can't run over a live value, a
  line break or two paragraphs; a match in a footnote is marked and
  replaced on the pages, but not selected for typing; charts' own words
  are not searched; characters are counted as Word counts them (a Bangla
  vowel sign is one).
- Tests: ast `find.rs` unit tests, typeset `caret.rs`
  `many_stretches_are_marked_at_once`, core `tests/session.rs`
  (`find_and_replace_across_the_report_is_one_undo_step`,
  `words_are_counted_with_live_values_captions_and_footnotes`), unit
  `findmodel.test.mjs`, e2e `find.spec.mjs` (not yet run; the same steps
  and more passed in jsdom in both editors). Scrolling to a match and how
  the bar looks can't be tried there.

## Page thumbnails, two pages, recent reports (11-4, done)

- There is no start screen or File menu in DocuGrid as such. The recent
  list is on the empty page the app starts with (and any new report not
  saved yet), and in a **Recent** menu beside Open in the top bar.
- Recent reports: core `recent.rs` `RecentFiles` (10, newest first; added
  on open, unlock and save). Kept in `recent-files.json` in the app's local
  data folder (`SessionConfig.recent_list`, set in `apps/desktop/src/lib.rs`;
  `None`, as for `dgd` and the tests, lasts for the session), read again
  before each use, so two windows share it. The file holds paths in plain
  text; the UI gets `{ id, file_name, at }`, never a path (`id` is a hash).
  Requests `recent_files`, `open_recent { id }` (answers like
  `open_document`), `forget_recent { id? }` → `recent { files }`. People
  only for agents: the list names files outside their folders.
- UI: `recent.js` (`startList` on `.live-blank`, `recentMenu`),
  `recentmodel.js` `whenLabel`; event `open-recent` → `main.js`
  `openDocument`, which asks about unsaved changes.
- Thumbnails: `thumbs.js` (`#page-thumbs`; View > Thumbnails). It uses the
  page editor's own pictures through `pageedit.js` `pagesView` (`sizes`,
  `picture`, `want`, `shown`, `go`) and draws 700 ms after the last layout,
  never on a key; `fetchPictures(more)` drops the thumbnails' pages when a
  newer layout is shown. So typing speed is as it was (speed test not run).
  New store event: `page-pictures`.
- Two pages: `pageedit.js` `showTwoPages` (`live.two`, `.live-pages.two` in
  `app.css`, View > Two pages): zooms out until both fit, and back after.
  `pagemath.js` `pageUnder` finds the page under the mouse, across too;
  `bringIntoView` scrolls to the caret across as well.
- Fixed on the way: the zoom box (10-4) was thrown away with
  `#ribbon-parts` when the ribbon was built, so it never showed. It is now
  View > Zoom. Pages zoomed wider than the window could not be scrolled to
  their left edge (`safe center` in `app.css`).
- Agents: `live_layout` then `live_svgs` already draw any page; the MCP
  instructions now say so.
- For 11-5: a panel or list that must not slow typing can wait for a pause
  as `thumbs.js` does (`page-count` comes with every layout).
- Known limits: thumbnails show with the pages, not in the Classic editor;
  a jump scrolls but leaves the caret, so typing goes back to it; two pages
  start 1 | 2 (no cover page alone), left to right in Arabic reports too;
  the panel, two pages and zoom are not kept between runs; two recent
  reports of the same name differ only by time.
- Tests: core `recent.rs` unit tests, `tests/session.rs`
  (`recent_reports_are_listed_opened_and_taken_off`, and the list in
  `protected_documents_need_their_passphrase`), unit `pagemath.test.mjs`,
  `recentmodel.test.mjs`, e2e `thumbs.spec.mjs` (not yet run; most of its
  steps passed in jsdom with a stand-in layout). The Windows shell
  (`apps/desktop/src/lib.rs`) was not built here.

## Spellcheck, and what the grammar check shares (11-5, session 1 of 3, done)

- **Checker** (`docugrid-spell`, there since Phase 3, now in the app): each
  word goes by its script; `set_personal` takes the user's words; left
  alone: numbers, acronyms (`NPLs`, `ALCO's`), addresses, single letters,
  Bangla letters written in two parts, eleven banking words the US
  dictionary lacks (`EXTRA_WORDS`). `default_dir()` is the `dictionaries`
  folder beside the program (`DOCUGRID_DICTIONARIES` for development).
- **Core** `proof_ops.rs`: `proofread { blocks? }` → `{ total, issues: [{ at,
  kind, text }], missing }`, `live_proof { pages }` → the same for the blocks
  on those pages with `marks` (boxes), `spelling_suggestions { word }`,
  `learn_word { word, keep }`, `writing_settings`, `set_writing_settings`.
  `at` is find's `FindPlace`, so `replace` with `at` fixes an issue. All
  checking runs in a `Step::Later` job on copied text (`ProofText`), never
  under the session lock; nothing about issues is kept.
  Agents have the first three (Read); the rest are people only.
- **Settings** `writing.rs`: `writing.json` in the app's data folder
  (`SessionConfig.writing_file`): the user's words, spelling on or off. New
  settings are new fields with a default (`#[serde(default)]`).
  `util.rs` `read_json` / `write_json` are shared with `recent.rs`.
- **Typeset**: `LiveCall::Blocks(pages)` (block ids on pages); `marks` now
  walks only the pages a marked block is on (find gains too).
- **UI** `proofing.js` (checks, menu, F7, settings), `proofmodel.js` (unit
  tested), `editor.js` `reportProof` and `typeIn`, `pageedit.js` `pagesProof`,
  `setTextMenu`, `drawMarks` (layer `.live-proofs`). New store events: `typed`,
  `pages-on-screen`. Review > Spelling group; F7. WebView2's checker is off
  in the classic editor.
- **When it checks:** never on a key. Pages: 150 ms after a layout or a
  scroll, only the pages on screen. Classic: 600 ms after a change, only
  changed blocks. The word being typed waits (`typedAt`).

For the grammar check (session 2):
- Add `IssueKind::Grammar`, a checker field and its issues in
  `Checker::issues` (sorted in reading order with the spelling ones, a
  `message` in `IssueView`), an entry in `proofing.js` `KINDS` (`title`,
  `fixes`, `more`), the colour `.proof-grammar` in `app.css` beside
  `.proof-spelling`, and a setting in `writing.rs`. The toast in `nextIssue`
  ("No spelling mistakes found.") needs new words then.
- Text given to the check has `0` for a live value or equation and U+FFFC
  for a footnote or cross-reference (`ProofText`).
- Library that fits (looked up, not added): `harper-core` 3.2.0,
  Apache-2.0 (already allowed in `deny.toml`), pure Rust, offline, English
  only, 2 MB with its own word list. Check its dependencies with
  `cargo deny`, its size in the zip and its speed on a long paragraph, and
  turn its own spelling rule off. `nlprule` (0.6.4) is no longer kept up.

- Known limits: the English dictionary is US English only, so British
  spellings (organisation, programme) are underlined until added; table
  cells, live values, titles, headers and chart words are not checked; a
  repeated word ("the the") is not noticed; the block's language setting
  plays no part; the first 5,000 issues are listed; F7 checks the whole
  report each time; `dgd` doesn't know the user's own words.
- Tests: spell `tests/spell.rs`, core `writing.rs` and `tests/session.rs`
  (`spelling_is_checked_everywhere_and_fixed_in_place`,
  `words_are_learned_ignored_and_taken_back`,
  `misspellings_on_the_pages_have_boxes`), unit `proofmodel.test.mjs`, e2e
  `proof.spec.mjs` (not yet run). In jsdom, both editors: underlines, F7,
  the menu, fixes in text, footnote and caption, undo, own words, on and
  off. Not tried: how it looks, a right-click in the classic editor. The
  Linux core job in `ci.yml` now fetches the dictionaries.
- Speed test (Linux, render worker): keys 95 in 100 within 19 ms (33 pages),
  41 ms (108), 100 ms (297), against 25, 50 and 119 at 10-5 on another
  machine: no slower. Finding the underlines of four pages takes 1 to 3 ms
  at 297 pages, after the pause.

## AutoCorrect (11-5, session 3 of 3, done; the grammar check, session 2, is not)

- **What it does:** curly quotes (Arabic's the other way round, `”نعم“`, by
  the last letter's script, else the paragraph's language); `a - b` and
  `a -- b` to an en dash, `a--b` to an em dash, `10--20` to an en dash; the
  user's own replacements once the word ends (space, stop, closing mark,
  Enter, Shift+Enter). `bb` also fits `Bb` (then with a capital), not `BB`.
- **UI:** `autocorrectmodel.js` `corrections(text, settings, arabic)` works
  out the changes on plain text (unit tested); `autocorrect.js` listens to
  `typed` and has the dialog (Review > AutoCorrect, `editAutoCorrect`; the
  spelling menu's **AutoCorrect…** opens it with the word filled in);
  `editor.js` `reportTyping` (`before`, `correct`) reads and changes the
  text. Each correction is an undo step ("AutoCorrect"), and undoing the
  last one puts the cursor back where it was (`lastCorrection`). The event
  `typed` now also comes with `'\n'` just before Enter (`wordEnds`).
- **Settings:** `writing.rs` `quotes`, `dashes`, `replacements: [{ typed,
  put }]` (2,000 at most), in `writing_settings` / `set_writing_settings`
  (people only). New `writing.js` `askWriting` sends every settings request
  and passes the answer on as the store event `writing-settings`; the
  grammar setting can use it too.
- **Agents:** nothing new to call: the settings are the user's, and text
  from a command stays as given (the MCP instructions say so). Nothing in
  the template format.
- **Known limits:** captions, footnotes, table cells and titles are not
  corrected (they don't send `typed`); pasted text isn't either; `'90s`
  gets an opening quote; an Arabic paragraph's very first quote goes by the
  paragraph's language, so set that first; letters an input method gives
  several at a time are looked at only at their end.
- **Tests:** unit `autocorrectmodel.test.mjs`, core `writing.rs` and
  `tests/session.rs` (`autocorrect_settings_are_the_users`), e2e
  `autocorrect.spec.mjs` (not yet run; the same steps and more passed in
  jsdom in both editors).
- **Speed test** (Linux, render worker): keys 95 in 100 within 23 ms (33
  pages), 43 ms (108), 102 ms (297), against 19, 41 and 100 in session 1.
  It times the pages' layout, which this session leaves as it was, so the
  difference is most likely the machine's. Working out a correction adds at most
  0.15 ms to a key (2,000 replacements); a corrected key sends two edits
  and is laid out once.
- A jsdom script (`autocorrect.mjs`) with typing in both editors is in the
  project folder's `.task-notes`.
