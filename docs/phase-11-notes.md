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

## Spellcheck (11-5, session 1 of 3, done)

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

- Known limits: table cells, live values, titles, headers and chart words
  are not checked; the block's language setting plays no part; the first
  5,000 issues are listed; `dgd` doesn't know the user's own words.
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

## Grammar check and British English (11-5, session 2 of 3, done last)

- **British English:** `Language::EnGb`, LibreOffice's `en_GB` from the same
  pinned commit (LGPL, used under 2.1; the notice and licence text go in the
  zip's `dictionaries` folder). `docugrid_spell::English` (`Both`, the
  default, `American`, `British`) says which count; `SpellChecker::
  set_english`. A dictionary that is missing is named and the other still
  works.
- **Grammar:** new crate `docugrid-grammar` round `harper-core` 3.2.0 (pinned:
  its rules change with each release). `Checker::check_all(texts, options)`
  → `Issue { start, end, rule, message, fixes }`. `RULES_LEFT_OUT` lists the
  rules that mark good business English or repeat the spellcheck or
  AutoCorrect: add to it when the owner reports a false alarm (PC check 53).
  Bangla and Arabic text never reaches it (`is_english`).
- **Where it runs:** in a render worker of its own (`RenderPool::
  check_grammar`, `Request::CheckGrammar`), so the app's memory stays as it
  was, a layout never waits for it, and a text that breaks it ends that
  worker only (the release build ends the process on a panic). The worker
  starts with the first English text checked and remembers what it found.
- **Core:** `proof_ops.rs` `GrammarCheck`; `IssueView` has `rule`, `message`,
  `fixes` for `kind: "grammar"`; `missing` can hold `grammar`. An issue that
  has or touches a live value, equation, footnote or cross-reference is
  dropped (`touches_a_hole`). New `ignore_grammar { rule, text }`; settings
  `grammar`, `english`, `rules_off` in `writing.rs`. For agents, `proofread`
  gives both kinds; the rest is people only. Nothing in the template format.
- **UI:** `KINDS.grammar` in `proofing.js` (the menu starts with what is
  wrong: a string in `popMenu`'s items is a note), Review > **Checking
  options** (`editChecking`; `dialog` in `calc.js` now takes `select`), blue
  `.proof-grammar`. F7 (`issueAfter`) asks for blocks from the caret on, a
  few and then more (`inOrderOf` puts them in the order asked), in place
  of the whole report.
- **Supply chain:** about 95 more crates are built (a small neural network
  library, `burn`, among them). `cargo deny check` and `cargo audit` pass,
  with two licence exceptions in `deny.toml` (`colored` MPL-2.0;
  `tiny-keccak` CC0, build only) and two empty stand-ins in `vendor`
  (`zip-stub`, `burn-candle-stub`; each has a `DOCUGRID-PATCH.md`) that keep
  `zip` 7 and 8, with open advisories, out. The first build takes some
  minutes longer: look at the 90-minute limit of the Windows CI jobs.
  The size of `docugrid.exe` and `dgd.exe` was not measured; neither calls
  the checker, so it should not be in them.
- **Size and speed** (release build, Linux): the render worker grows by
  about 8 MB, the zip by about 4 MB (dictionary included). The worker that
  checks holds 170 MB, 430 MB after checking 110,000 words at once. It
  starts in about 1.3 s, so until its first answer the UI asks for the
  spelling alone first (`spelling_only`, `grammarRuns`); a changed
  paragraph of 80 words then takes about 10 ms, 28 new paragraphs (900
  words) half a second, 110,000 words 19 s on two threads.
- **Speed test** (Linux, render worker): this machine is about half as fast
  as the ones before it, so the version before this session was built and
  timed here too, in turns: keys 95 in 100 within 41, 77 to 86 and 201 to
  267 ms before (33, 108 and 297 pages), 44 to 47, 64 to 99 and 202 to
  208 ms now. No slower: grammar is never checked on a key.
- **Known limits:** it finds common slips (could of, an loan, the the, it's
  for its), not every wrong verb ("The Division are" passes); words beside a
  live value are left alone; **Ignore** lasts until the app closes and goes
  by the words, wherever they are; issues in captions and footnotes are
  fixed through `replace`, as spelling is.
- **Tests:** grammar `tests/grammar.rs`, spell `either_english_or_only_one`,
  render worker `grammar_is_checked_beside_the_layouts`, core
  `grammar_is_checked_fixed_ignored_and_turned_off`, unit
  `proofmodel.test.mjs`, e2e `proof.spec.mjs` (not yet run;
  the same steps and more passed in jsdom in both editors). A jsdom
  script (`grammar.mjs`) is in the project folder's `.task-notes`.
- For 11-6: `popMenu` takes notes and `dialog` takes lists to pick from; a
  change made to the text that should not be underlined at once can wait for
  `typed` as the checks do.

## AutoCorrect (11-5, session 3 of 3, done)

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

## Quicker editing (11-6, done)

- **Saved texts:** `Document.saved_texts: [{ name, blocks }]` (`SavedText`
  in `model.rs`: 200 texts, 200 blocks each, paragraphs, headings, lists,
  equations), left out of the file when empty, so older reports open and
  are written as before. An older DocuGrid refuses a report that has one
  (unknown field). Edit commands `save_text { text, index? }` and
  `remove_saved_text { name }`, so undo works; a copy gets new ids
  (`SavedText::copy`). A Calc rename changes them too
  (`calcdoc.rs` `rename_saved_text`).
- **Agents:** `saved_texts` (Read), `insert_saved_text { name, after? }`
  (Change, `saved_ops.rs`), and `edit` to save or drop one. Named in the MCP
  instructions.
- **Templates:** `document.saved_texts`, ids and fields filled in, checked
  block by block (`check_parts`, `check_words` in `template.rs`); in
  `TEMPLATE-GUIDE.md` and the quarterly report example.
- **Hidden marks:** `live_hidden { pages }` → `{ kind, page, x, top,
  bottom, rtl }`. `hidden_ops.rs` says where paragraphs and lines end, and
  the breaks; typeset `live/hidden.rs` finds those and the spaces.
  `for_each_glyph` now also visits glyphs without a span (footnote
  numbers). UI `hidden.js`: one SVG a page (`.live-hidden`), 150 ms after a
  layout; in the classic editor `reportHidden` for the blocks on screen and
  CSS for the `¶`. Ctrl+Shift+8, the ¶ button.
- **UI:** `quickmodel.js` (working out, unit tested), `quickdoc.js` (changes
  to the ProseMirror document: `dropSelection`, `changeCase`, `lookHere`,
  `paint`, `blocksToSave`), `quickedit.js` (case menu, painter),
  `savedtext.js` (Insert > Saved text), `editor.js` `insertBlocks`, `dropAt`,
  `formatSelection`, `marksPlugin`; `pageedit.js` "dragging the selected
  text" (`live.carry`), `pagesText.read` (runs a function with the pages'
  selection selected in the classic editor, changing nothing),
  `pagesHidden`. New store event `mouse-selected`.
- **Shift+F3** is still "previous match" while the find bar is open.
- **Known limits:** captions and table cells take no dragging, case or
  painting; in the painter a click formats the whole paragraph, not the
  word; a list is saved by whole items, tables, charts and pictures not at
  all; a paragraph that is only a live value has no `¶`, nor has the second
  of two line breaks in a row its `↵`; the marks are off again at the next
  start; a PC font that only a saved text uses is not kept in the file.
- **Tests:** ast `saved_texts_are_kept_replaced_dropped_and_undone`, typeset
  `what_does_not_print_is_found`, core `hidden_ops.rs`, `session.rs`
  (`saved_texts_are_kept_put_in_and_follow_calc`,
  `hidden_marks_of_the_pages_are_found`), `template.rs`, unit
  `quickmodel.test.mjs`, e2e `quickedit.spec.mjs` (not yet run). In jsdom,
  both editors: all of it but dragging in the classic editor (the
  browser's own drag). Not tried: how it looks. Speed test not run:
  nothing here runs on a key. A jsdom script (`quick.mjs`) is in the project
  folder's `.task-notes`.

## Sparklines (11-7, done)

The ninth session. The owner asked for it on 2026-12-23 and to stop after
it (usage limit). Next: 11-8, citations and the index, two sessions; the second
opens the pull request.

- **In the file:** a new inline, `{ "type": "sparkline", "reference":
  "Loans[Balance]", "style": "bars", "color": "#B91C1C" }` (`Sparkline` in
  `model.rs`). `style` is `line` when left out, `color` DocuGrid's blue. An
  older DocuGrid refuses a report that has one (unknown type).
- **Numbers:** `docugrid-calc/src/series.rs` `CalcWorkbook::series`: a
  table's column, part of one row or column, or a named range; empty cells,
  text and errors are skipped; fewer than two numbers is a broken
  reference. `ResolvedData` holds them beside the pills (`DocumentData::
  series`; an empty list means "show `#REF!`", for the live view).
  `state.broken`, the export block, a Calc rename and "where used" know them.
- **Drawing:** `docugrid-typeset/src/sparkline.rs` `draw_sparkline` gives the
  SVG and the words for a screen reader, for the PDF, Word and the editor.
  0.7 em high, 3.5 em wide, on the baseline, so no line gets taller. Over
  500 numbers, `thin_out` keeps each stretch's lowest and highest.
- **PDF layers:** `layers.rs` counts figures to tell charts from pictures. A
  `Figure` inside a text element (`is_text_role`) is a sparkline: not
  counted, and on the Text layer. Anything else put in a line as a picture
  can rely on this.
- **Requests:** `draw_sparklines { sparklines }` → `sparklines { svgs }`,
  `null` for a broken one (Read, agents too).
- **UI:** `sparklines.js` (the classic editor's pictures, all drawn again in
  one request when Calc changes; the window), `sparklinemodel.js` (file and
  editor forms, unit tested), `columnlist.js` (the list of columns, now
  shared with the live value's window). Insert > Sparkline; a click in the
  classic editor or a double-click on the pages changes one.
- **Known limits:** in Word it has the size of the body text, in a heading
  too; templates can't hold one (they have no data), nor can the UI put one
  in a caption or footnote (the file can); no marks for the lowest, highest
  or last point.
- **Tests:** calc `a_series_is_one_row_or_column_of_numbers`, typeset
  `sparkline.rs` and `tests/document.rs` `sparklines_stand_in_the_line`,
  docx `sparklines_are_pictures_in_the_line`, core `sparklines_follow_calc`,
  unit `sparklinemodel.test.mjs`, e2e `sparklines.spec.mjs` (not yet run).
  In jsdom, both editors: add, refuse, change, undo, and on the pages the
  caret, the double-click and Backspace. A PDF and a Word copy were looked
  at as pictures (the Word copy in LibreOffice). Speed test not run: a
  sparkline is one small picture more in the layout.
  A jsdom script (`spark.mjs`) is in the project folder's `.task-notes`.
- This machine's disk filled up at about 60 GB of build output: set
  `CARGO_INCREMENTAL=0`, or clear `target/debug/incremental`.

## Citations and the reference list (11-8, part 1, done)

- **Why DocuGrid's own:** `citationberg` 0.7.0 (still the latest on
  2026-12-24) keeps the `quick-xml` advisories open (`deny.toml`), so the
  compiler never writes Typst's `bibliography` or `cite`. The two styles are
  written out in `docugrid-ast/src/cite.rs` (`Citations`).
- **In the file:** `Document.sources: [Source]` (`id` the key, `kind`
  book/article/report/web/law/other, `authors` with people as
  "Family, Given", `title`, `year`, `container`, `publisher`, `url`
  https only; 2,000 at most) and `citation_style` (`author_date`, left out,
  or `numbered`). Inline `{ "type": "citation", "source", "pages"? }`
  (pages up to 40 characters); block `{ "type": "bibliography", "all"? }`.
  All left out when empty, so older reports open as before; an older
  DocuGrid refuses one that has any.
- **Edits:** `save_source { source, index? }` (adds, or changes the one
  with its id in place), `remove_source { source }`,
  `set_citation_style { style }`; each undoes.
- **Styles:** author-date "(Bangladesh Bank, 2023a, p. 4)", 2 authors
  "A and B", 3+ "A et al.", no author the title (first five words), no year
  "n.d."; letters a, b by title when names and year are the same. List by
  author, year, letter, hanging indent; titles in italics except an
  article's (its container is). Numbered "[3, pp. 4-6]", numbered by first
  citation (uncited sources after, when `all`).
- **Everywhere:** typeset `compile.rs` writes the label as text and
  `bibliography()` paragraphs (`NO_SOURCES` when empty); docx
  `bibliography()`, hanging indent 567 twips. A citation of a source that
  is gone is a broken reference ("citation of source x"): the layout and
  exports stop as for a broken cross-reference, and `state.broken` lists it.
  Find and the word count skip citations; proofing sees them as a hole.
- **Requests:** `citations` → `{ style, sources: [{ source, short, uses }],
  list, list_all }` (Read, agents too; in the MCP instructions).
- **UI:** `citemodel.js` (unit tested: label, key, form), `citations.js`
  (views, windows; refreshes on `state` only while the editor shows one).
  Insert > References: **Citation**, **Reference list**, **Sources** (list,
  change, delete when not cited, style). A click (classic) or double-click
  (pages, `openItemAtCursor`) on a citation changes it; a click on the list
  in the classic editor sets "every source".
- **Known limits:** one source a citation ("(A, 2020; B, 2021)" not yet);
  a citation is not a link to its entry in the PDF; the pages can't change
  the list's "every source" (classic editor can); Word gets plain
  text, not Word's own citation fields.
- **Tests:** ast `cite.rs`, typeset `citations_and_the_reference_list_are_typeset`,
  docx `citations_and_the_reference_list_are_text`, core
  `sources_are_cited_listed_and_undone`, unit `citemodel.test.mjs`. Not
  run: e2e, jsdom, Windows app, speed test (nothing runs on a key).
- PC checks 73-81.

## The index (11-8, part 2, done)

- **In the file:** a mark on text, `marks.index: { "term": "Ratios", "sub":
  "LCR" }` (`IndexTerm` in `model.rs`; 1 to 100 characters each, `sub`
  optional), and a block `{ "type": "index" }`. A mark, not an unseen item in
  the line, so the caret, typing and find need nothing new, and it goes with
  its words. An older DocuGrid refuses a report that has either.
- **Terms:** `docugrid-ast/src/index.rs` `index_items(doc)`: sorted by small
  letters from the first letter or digit on; "liquidity" and "Liquidity" are
  one term, shown as first written. Marked words in pieces (partly bold) are
  one place (`index_mark_at`). `IndexPlace::label()` names a place:
  `dgix:<block>:<item>:<inline>`, or the block's own label in a heading or a
  caption, as the contents lists show those a second time.
- **Page numbers:** the compiler writes `#metadata(none)<dgix:...>` before
  marked words, only when the report has an index block, and `dg-ix(...)`
  (`INDEX_FN`) looks the pages up, each once, each a link. In a report laid
  out in pieces the places are `ElemKind::Anchor` elements, so `chunks.rs`
  gives their pages through `dg-ph` and `merge.rs` joins the links, as for a
  contents list.
- **Word:** hidden `XE` fields and an `INDEX` field; Word fills it with its
  own page numbers (Update Field), as the contents lists.
- **Requests:** `index_terms` → `{ terms: [{ term, places, subs }] }` (Read,
  agents too; in the MCP instructions).
- **UI:** `indexmodel.js` (unit tested), `indexing.js` (window, classic
  editor's list), `editor.js` `markIndex`; Insert > References: **Mark for
  index**, **Index**. "Wherever the text says" uses the core's `find`. The
  format painter leaves the mark alone; pasting in the report keeps it.
- **Known limits:** one column (put it in a section with columns); pages one
  by one, not as "3-5"; no "see also"; "wherever" skips captions and
  footnotes and the first 2,000 matches are the most; Bangla and Arabic
  terms sort by their letters' code order, after English; on the pages
  marked words have no sign (the classic editor shows one).
- **Tests:** ast `index.rs`, typeset `chunks.rs`
  `the_index_has_the_pages_of_every_piece`, `live.rs`
  `keys_in_the_sample_report_match_a_fresh_layout` (a key still lays out one
  section with an index there), docx `the_index_is_words_own`, core
  `index_terms_are_listed_in_order`, unit `indexmodel.test.mjs`, e2e
  `references.spec.mjs` (citations too). In jsdom, both editors: mark
  everywhere, change, take out, undo, the index, a first citation and the
  reference list (`index.mjs` in the project folder's `.task-notes`).
- `TEMPLATE-GUIDE.md` now has sources, citations, the reference list and the
  index. The user guide has two new pages (`checking.md`, `references.md`)
  and short parts on the rest of Phase 11.
- PC checks 82-90.

## Phase end (11-8, part 2)

- **Speed test** (Linux, render worker, release build): keys 95 in 100
  within 18 ms (33 pages), 37 ms (108) and 90 ms (297), against 25, 50 and
  119 at the end of Phase 10 on another machine: no slower.
- Clippy is clean over the workspace (the desktop shell is built only on
  Windows, in CI).
- **First full checks:** the Linux and Windows tests passed. The browser tests
  (first run of the phase): 87 of 94 passed; five of the seven were the
  tests' own (an empty report hands its first key to the classic editor, so a
  pages test starts with `fillReport`; a chart that isn't there stops the
  layout), two were small faults: a changed sparkline shared the undo step
  before it, and thumbnails missed a scroll in the same frame as a jump.
  `ammonia` (through `harper-core`) needed 4.2.7 (RUSTSEC-2026-0716).
- **Zip size:** 88 MB against the 85 MB limit (83.3 before the phase; the
  grammar check's data is most of it). The layout engine was in three
  programs: the render worker, and `docugrid.exe` and `dgd.exe` for when the
  worker is missing. `dgd` now goes without (`docugrid-core/src/layout.rs`:
  a program carries the engine only when it names `layout_in_app` in its
  `SessionConfig`), and says so when `docugrid-renderworker` is not beside
  it. The same step is left for `docugrid.exe` when room runs short again.
