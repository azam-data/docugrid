# Phase TC notes (for the next session)

Read this first instead of exploring the code. Keep it short; update it at
the end of each session. Plan: `roadmap-v2.md`, Phase TC (comments and track
changes, 6 sessions). `phase-wp-notes.md` covers the phase before.

## How this phase is built

- One branch, `phase-tc`, made from `main` on 2026-12-26 (c53ebd3). Each
  session is a new thread: start from the branch's newest commit, read this
  file, do your part, run quick local tests for what you touched, commit, push,
  and add to this file and `phase-tc-manual-checks.md`.
- No pull request until session 6: it opens the one PR, runs the full checks,
  fixes, merges, and brings the guide pages (`docs/guide`) up to date.
- Packages: the owner said yes on 2026-12-24 to the project's listed npm and
  Rust packages, jsdom and the Rust compiler, on the cloud machine, for this
  phase too. A package the project doesn't list yet needs a yes of its own.
- `CARGO_INCREMENTAL=0`, and start the first build in the background at once.

## The six sessions

1. **TC-1, comments.** (Done.)
2. **TC-2a, track changes in the file and while typing:** insertions and
   deletions with their author and time. (Done.)
3. **TC-2b:** formatting changes, paragraphs split and joined, whole blocks.
   (Done.)
4. **TC-2c:** how they look on the pages; kept apart from data refreshes.
   (Done.)
5. **TC-3a:** the review pane; accept and reject, one or all; the pages without
   the marks. (Done.)
6. **TC-3b:** Word's own tracked changes, a PDF with the marks; the phase's
   end. (Done.)

## Comments (session 1)

- **In the file** (left out when not used; an older DocuGrid refuses a report
  that has them): a text's `marks.comments` lists the ids of the comments on
  it, and a `Comment` has `replies` (`CommentReply`). `Comment::block` was
  there before. **A comment that no text names is on its whole block** (a
  table, a chart, or a paragraph whose words were deleted).
  `docugrid-ast/src/comments.rs`: `commented_runs`, `forget_comments` (a copy
  has none: saved texts, comparing versions), `Document::comment_block`.
- **Blocks that go** take their comments with them, but when the words stand in
  another block by then (two paragraphs joined: the editor sends the removal
  first), `History::apply` brings the comment back there (`follow_words`).
- **Commands** were there: `add_comment`, `replace_comment` (reply, resolve,
  edit), `remove_comment`. New requests: `comments` (the list) and
  `live_blocks { blocks }` (a box for each block on the pages). The state has
  how many `comments` there are. The user's name is the writing setting `name`;
  `username.js` has it in the UI, and `stamp()` in `commentsmodel.js` the time.
- **Word** (`docugrid-docx/src/comments.rs`): `comments.xml` and
  `commentsExtended.xml` (what answers what, resolved). A warning says that the
  copy has comments in it. None in notes (Word can't).
- **UI:** `comments.js` (the margin), `commentsmodel.js` (order, times, where
  the cards go; unit tested), `reportComments` in `editor.js`, `pagesComments`
  in `pageedit.js`. **Review > New comment** (`Ctrl+Alt+M`), **Show comments**.
  A transaction's meta `commands` sends commands on what the editor doesn't
  hold in the same undo step as its text (`sendChanges`).
- **PDF:** nothing changes; a text cut in two by a comment lays out the same.
- **Known limits:** text cut and pasted loses its comment (it stays on the
  block, and goes if the whole paragraph was cut); no comment on part of a
  table, a caption or a note (it goes on the whole table or picture); values and
  equations in the words commented on are not coloured; many comments at the end
  of a report can reach below the last page.
- **Mended on the way:** after a press held still for a moment, a drag on the
  pages selected text that commands then did not see (the ruler had read the
  caret in between): `track()` in `pageedit.js` now clears `live.follow`.
- **Checked on the cloud machine:** ast, typeset (caret, live, notes, spacing,
  characters, chunks, tables, document), docx, cli and core tests but the three
  that need the data engine, unit tests, `npm run check`, clippy; both editors
  in jsdom (`comments.mjs` in the project folder's `.task-notes`); a Word copy
  opened in LibreOffice. Not run: e2e (`comments.spec.mjs`), the Windows app,
  real Word, how the margin looks, the typing speed (a report with no comments
  does nothing new on a key; with some, the margin follows 150 ms after).

## Tracked insertions and deletions (session 2)

- **In the file:** `track { inserted, deleted }`, each a `Change { author, at }`,
  in a text's marks and on every other inline (`Inline::track`); both when one
  person's new words were taken out by another. Deleted words stay in the text.
  `Document::track_changes` is whether tracking is on (command
  `set_track_changes`, state `track_changes`). Commands track nothing by
  themselves: who edits marks it.
- **What reads the text** must leave deleted words out: `docugrid-ast/src/track.rs`
  has `Inline::is_deleted`, `JoinedText` (a text as one string without them, and
  where the editor counts each place), and
  `Document::accepted`. Find, spelling, the word count, versions and the outline
  do. **Only the live pages get the report with its changes**
  (`Session::snapshot`'s `shows_changes`); the PDF, Word and preview get
  `accepted()`, and an export says so.
- **While typing:** every edit goes through `dispatchTransaction` in `editor.js`,
  where `tracked()` in `trackmodel.js` remakes the transaction (pure; unit
  tested). `Kept` moves places from the text as the edit made it to the one that
  still has the deleted words. With tracking off, `untracked()` keeps typed
  letters out of the change around them. Replace makes its own in Rust
  (`replaced_tracked` in `find.rs`). `tracking.js` has the button
  (**Review > Track changes**, `Ctrl+Shift+E`).
- **Known limits:** a copy in the classic editor or on the pages leaves deleted
  words behind, but a copy with some on the pages also leaves equations and
  references out; two people who gave no name are both "Author".
- **Checked on the cloud machine:** ast, core (but the three tests that need the
  data engine), typeset, docx and cli tests, 198 unit tests, `npm run check`,
  clippy; typing and deleting in both editors in jsdom (`track.mjs` in the
  project folder's `.task-notes`, and `comments.mjs` again). Not run: e2e
  (`tracking.spec.mjs`), the Windows app, a Bangla keyboard in the classic
  editor, spelling over deleted letters (no dictionaries here), typing speed.

## Ends, whole blocks and looks (session 3)

- **As in Word, the end of a paragraph is what is put in or taken out.**
  `Enter` puts one in (on the first of the two); a joined paragraph has its end
  taken out and stays apart until that is accepted. A paragraph taken out is all
  of its text and its end.
- **In the file:** `Block::track` (`BlockTrack { inserted, deleted, formatted }`):
  the end of a paragraph or heading, the whole of a block without a text of its
  own (a table, a break). A list has them on its items (`ListItem::track`), and
  only `formatted` itself. How it looked before: `Marks::formatted`
  (`FormatChange`, `was` is the earlier marks) and `BlockTrack::formatted`
  (`LookChange`, `was` is a `BlockLook`; `BlockLook::block` makes an empty block
  that looks so). An older look stays the first one until all is as it was.
- **Accepting** (`docugrid-ast/src/accept.rs`): `accept_blocks` for the blocks of
  a section, `Document::accepted`, `has_changes`. Rejecting (session 5) is the
  same with put in and taken out swapped, and `was` put back: give
  `join_lines` which of the two goes. `Block::is_deleted` is for blocks without
  a text; `Document::texts` leaves those out.
- **While typing:** `trackmodel.js` remakes the steps, `trackblocks.js` has what
  is about ends, blocks and looks. A new end of one's own really goes when it is
  taken out again (`joinNext`, `dropLine`), so `Enter` and Backspace leave
  nothing. `settleEnds` gives each end of a split or joined paragraph its own
  changes, with tracking off too. Node attribute `track` (on `item_text` for an
  item), mark `formatted`. If a step can't be remade, the edit is made
  untracked and a message says so (`withTracking` in `editor.js`).
- **`isGone`** (a block, or a text with nothing left): not in the outline or the
  list for cross-references. `passGone`: Backspace beside a table that is out
  already goes past it.
- **Not tracked:** blocks moved, a paragraph made a list or back, language and
  column span, captions, notes' texts and the settings of tables, charts and
  pictures. A section taken out stays, with all in it taken out.
- **Mended on the way:** the format painter took tracked changes along with the
  look.
- **Checked on the cloud machine:** ast, core (but the three tests that need the
  data engine; `only_the_font_styles_used_are_kept` and
  `pc_fonts_are_listed_used_kept_or_refused` get in each other's way when run
  together, and pass alone), typeset, docx and cli tests, 207 unit tests,
  `npm run check`, clippy; `ends.mjs`, `track.mjs` and `comments.mjs` in jsdom,
  both editors.
- **Typing speed** (`typingcheck --in-process`, on the cloud machine, a report
  with no changes in it): 95 keys in 100 within 13 ms at 33 pages, 33 ms at 108.
  Tracking itself takes under 0.1 ms a key on 5,000 paragraphs. Not measured: a
  report with many changes, and Windows.
- Not run: e2e (`tracking.spec.mjs` has a new test), the Windows app, how the
  signs look.
- To build only once, run every cargo test with the same four packages:
  `-p docugrid-typeset -p docugrid-docx -p docugrid-core -p docugrid-cli`.

## How changes look (session 4)

- **A colour for each author**, not for each kind of change: text put in is
  underlined, text taken out struck through, text that looks different has dots
  under it. `Document::change_authors` gives the authors by their first change
  (so nobody's colour changes when someone new joins in), `change_color` in the
  typeset crate the colour. The state has both as `change_authors`; the classic
  editor sets them as `--by` where `data-by` names an author (`changes.js`).
- **In the text of the pages:** `Ctx::tracked` (`compile/characters.rs`).
- **Over the pages:** `changes.js` draws on `.live-changes`, 150 ms after typing
  stops and only for the pages on screen: a bar beside each block with a change
  (who did what, and when, as its tip; grey for several people), a pilcrow at an
  end put in or taken out, a labelled line at a break, a frame round a table,
  chart, picture or equation. The request is `live_changes { pages }`
  (`change_ops.rs` in core says what to look for, `live/changes.rs` in typeset
  where it is). It moves nothing in the layout.
- **What was taken out no longer counts** on the pages: `Block::is_gone` headings,
  tables, charts and equations have no number and are in no contents list, a note
  taken out is a † without its text, its citation no longer takes a number. A
  reference to something taken out says "missing reference", as after accepting.
- **`Block::each_change`** lists what waits in a block (kind, author, time): the
  review pane can start from it.
- **Data refreshes** are not changes: commands and the calc engine track nothing,
  and a value put in as a change stays that one change
  (`new_data_is_not_a_tracked_change` in core's session tests).
- **Known limits:** the frame round an equation or a contents list goes from
  margin to margin, also in columns; a paragraph with only a live value in it has
  a bar but no ¶; a new list item's look and what a "look" change was before show
  only as the bar; what was in a deleted note is seen only in the classic editor.
- **Checked on the cloud machine:** ast, typeset, docx, cli and core tests (but
  the three that need the data engine and the two font tests that get in each
  other's way), 209 unit tests, `npm run check`, clippy; `looks.mjs` (new, in the
  project folder's `.task-notes`), `ends.mjs`, `track.mjs`, `comments.mjs` in
  jsdom, both editors; the drawn pages as pictures. Not run: e2e, the Windows app,
  the bars and frames on a real screen.
- **Typing speed:** the same as at the end of session 3, both measured on one
  machine (slower than that session's): 95 keys in 100 within 21 to 28 ms at 33
  pages, 47 to 53 ms at 108. A report with many changes is still not measured.

## Accepting, rejecting and the review pane (session 5)

- **One run through the blocks for all of it** (`docugrid-ast/src/accept.rs`):
  `settle_blocks` shows a `Judge` each piece in reading order (an inline, the end
  of a line, a whole block, a look) and does what it says to each of its changes:
  made, undone or left. `accept_blocks` and `Document::accepted` are the judge
  that says yes to all.
- **What one change is** (`review.rs`): what stands together, by one author, of
  one kind, over the ends of paragraphs too; for looks, with the same look.
  `Document::review_changes` lists them, `settle_changes(accept, ids)` gives the
  commands (blocks that go first, so comments follow their words). An id names
  the kind and where it starts (`in:b12:body:4`), so it holds until the text
  before it in its paragraph changes.
- **Requests:** `changes`, `settle_changes { accept, ids }`; agents have both.
  `live_layout { accepted }` lays out the final text.
- **UI:** `review.js` (the pane and the ribbon's buttons), `reviewmodel.js`
  (order, next and previous; unit tested), `pagesReview` and `pagesFinal` in
  `pageedit.js`, `reportFind.go` in `editor.js`. The pane draws 200 cards at a
  time and asks 400 ms after the last edit, only while it is open.
- **Final text** is on the pages only and only to be read, because places on them
  are not those in the report: `onlyRead` keeps clicks and keys away, app.css
  hides what is drawn over the pages, and any change to the report shows the
  marks again.
- **For session 6:** the Word copy can walk the document as it is (its marks and
  `BlockTrack` have all it needs: `w:ins`, `w:del`, `w:rPrChange`, `w:pPrChange`);
  for a PDF with the marks, `snapshot(false, true)` has the colours in the text,
  while bars, signs and frames are drawn by the UI only. The guide pages have
  nothing about tracking or the review pane yet.
- **Known limits:** a paragraph joined to one with a table between them that is
  still waiting to be taken out stays apart when only its end is accepted; the
  Classic editor has no final text of its own (the button goes to the pages);
  changes can't be settled for a selection only, or for one person at a time.
- **Checked on the cloud machine:** ast, typeset, docx, cli and core tests (but
  the three that need the data engine), 214 unit tests, `npm run check`, clippy;
  `review.mjs` (new, in the project folder's `.task-notes`) with `looks.mjs`,
  `ends.mjs`, `track.mjs` and `comments.mjs` in jsdom, both editors. Not run: e2e
  (`tracking.spec.mjs` has a new test), the Windows app, how the pane looks, and
  the typing speed (nothing new happens on a key; the pane, when open, asks once
  typing pauses).
- A new request also goes in `COMMANDS` in `docugrid-cli/src/policy.rs` (the
  parity test says so).

## Word's tracked changes and a PDF with the marks (session 6)

- **Asked for by the export:** `export_pdf`, `export_docx` and `preview` have
  `changes` (default no: the final text). **Publish** shows a **Tracked changes**
  box while the report has some; the Word copy keeps them unless unticked, the
  PDF only when ticked. The final text is checked first, so a report that can't
  be exported without its changes can't be with them either.
- **Word** (`docugrid-docx/src/changes.rs`): `Changes::runs` puts `w:ins` and
  `w:del` round runs and equations, always inside a link; `end` is for the end of
  a paragraph, `look` for `w:rPrChange` and `w:pPrChange`, and `whole` goes over
  the finished XML of a block put in or taken out whole. `text_props` and `list`
  make a paragraph's properties twice when its look changed (`before`). A table
  that was taken out gets no landscape page. `w:trackRevisions` when tracking is
  on in the report.
- **PDF** (`docugrid-typeset/src/compile/changes.rs`): `shows_changes` is any
  compile but the live one of a report with changes. Marks `<dg-cb>` and
  `<dg-ce>` stand round changed blocks, and `dg-changes` draws bars, frames and
  the names at the foot from where they landed, in the page's foreground, so the
  text does not move. A mark at the very end of a paragraph is moved out of it by
  Typst (and then below the space after it): `text_end` puts an empty box last.
- **Known limits:** a new table on a landscape page of its own leaves that page,
  empty, when it is rejected in Word; a large first letter taken away does not
  come back there; a bar that
  goes on over a page in page columns shows at its start and end only; with a
  bottom margin under about 15 mm the names can touch the footer. LibreOffice
  drops the tracked changes that come after a large first letter, tracked or not.
- **Checked on the cloud machine:** the Word copy opened in LibreOffice, all
  accepted and all rejected; the PDF as pictures. Not opened in real Word yet.
- **Typing speed** (`typingcheck --in-process`, on the cloud machine): 95 keys in
  100 within 24 ms at 33 pages, 45 ms at 108.
