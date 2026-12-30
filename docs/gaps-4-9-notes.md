# Gaps 4 to 9 notes (for the next session)

Read this first instead of exploring the code. Keep it short; update it at the end
of each session. The gaps come from the check of 2026-12-29 against the owner's 10
rules (`CLAUDE.md`); the owner approved the list and its order that day, and this plan
on 2026-12-30. Gaps 1 to 3 are done (`phase-15-notes.md`, "Gap fixes"). How to run
the tests: `phase-13-notes.md`.

## How this work is built

- One branch, `gaps-4-9`, made from `main` on 2026-12-30 (5c93920). Each session is a
  new thread: start from the branch's newest commit, read this file, do your part,
  run quick local tests for what you touched, commit, push, and add to this file and
  `gaps-4-9-manual-checks.md`.
- One pull request for all, after session 7, by a small session of its own that runs
  the full checks, fixes and merges. Phase 16 comes after that.
- The download is 82.8 of 85 MB: add nothing large. A package the project doesn't list
  yet needs a yes of the owner's.
- **Every command added from now on** gets, in the session that adds it: a description,
  an example (`docugrid-cli/src/examples.rs`), a test without the window, one undo step,
  refusals that list the choices, and a preview in plain words (session 6 makes the way
  for that; a command that only reads needs none).

## The seven sessions

1. **Outline (gap 4, rule 4):** one short read-only answer. (Done.)
2. **Editing, part 1 (gap 5, rule 1):** headings, lists and formatting as commands. (Done.)
3. **Editing, part 2 (gap 5):** pasting and pivots as commands. (Done.)
4. **Fewer commands (gap 6, rule 7):** a small, simple set for small AI models; old names
   keep working, by a written rule.
5. **Typed numbers (gap 7, rule 5):** a warning when an agent types a figure itself.
6. **Previews (gap 8, rule 6):** each command says what it will do first.
7. **Tests and examples (gap 9, rules 8 and 9):** the missing tests, one example for each
   command.

## The outline (session 1, 2026-12-30)

- **Command:** `outline {document, part, table, after}`, all optional and flat; a `Read`
  for agents, and one of the main tools of `--tools few` (now 31). Code:
  `docugrid-core/src/outline_ops.rs`; its answer: `Outline` in `ipc.rs`.
- **Plain `outline`:** the open document's sections, headings and figures (tables, charts
  and pictures in the text); for the whole file the Calc tables with each column's type
  and up to 3 values, named cells, charts, Data views by their SQL names, and the other
  documents. Empty lists are left out.
- **`part: <heading or section ID>`:** every block in it (a heading's part goes to the next
  one of its level or above) with ID, type and first 60 letters. **`table: <name>`:** all
  its columns, 5 values each. **`document: <ID>`:** another document, without opening it.
- **Short:** limits are the constants at the top of the file (40 headings, 40 columns, 20
  of the rest; 60 blocks or columns a page). Of too many headings the deepest levels go
  first. `left_out` says in words what is missing and how to ask for it; `after` goes on
  in a long part or table. 1,000 headings and 30 tables make under 8 KB, where
  `document` is over 800 KB.
- **Live values** are shown as `{Loans[Amount]}`, not as their number (rule 5).
- **Examples:** `examples.rs` has one line for each command that has one; `dgd schema`
  gives it as `example`, and it ends the description of the MCP tool. A test reads each
  as a request. Session 7 fills in the rest and can then ask for all.
- **Sample:** `docs/samples/gaps-4-9-outline.jsonl` makes a small report with two documents
  and two tables, with IDs that can be named (`h-loans`, `t-loans`). The tests of
  `docugrid-core/tests/outline.rs` run on it. Use or extend it for the next commands.

**Checked on the cloud machine:** all tests of calc, core and cli (six fail in
`tests/session.rs`: five need the data engine, and `pc_fonts_are_listed_used_kept_or_refused`
fails only beside the other font test), clippy on those three, `npm test`, `npm run check`,
and the sample run through `dgd`. **Not run:** Windows, a file with real Data views, a real
small AI model, the speed test (typing is untouched).

### Known limits (session 1)

- A column's type is told from its first 1,000 rows, and a date by its number format: a date
  typed as text is `text`.
- Data views are only names: their columns need the data engine (`data_preview` gives them).
- Tables that read a document's settings show the open document's values, also when another
  document is outlined.
- Headers, footers, notes, comments and saved texts aren't in it.
- More than 40 sections: the rest are only counted.

## Headings, lists and formatting (session 2, 2026-12-30)

- **Commands** (all `Change`, answer `text_changed` with the `blocks` they made or changed):
  `add_text {text, kind, after | under}`, `set_text_kind {blocks, kind, ids}`, `format_text
  {blocks, words, every | places, bold, color, …}`, `format_paragraphs {blocks, style, align,
  direction, language, automatic, space_before_pt, …}`, `format_list {block, marker, level,
  start, continues}`, `move_list_item {block, words | item, inwards}`. The first four are main
  tools of `--tools few` (now 35).
- **Code:** `docugrid-ast/src/restyle.rs` works out one block (tracked changes too);
  `docugrid-core/src/text_ops.rs` finds the blocks and words, refuses, and makes the one undo
  step. A command that finds all as it should be makes no step.
- **Text in commands:** `{Loans[Amount]}` is a live value, as the outline shows it, `{{` a brace.
- **The window** shows a change at once, as before, and sends the command in place of the
  blocks: `frontend/src/restyle.js` makes the edit with its command (`ask`), `editor.js`
  (`sendAsked`, `takeBlocks`) sends it and takes the core's blocks where they differ from what
  it shows. It waits for nothing, so typing right after a button is safe. An edit that does
  more than its command (`isAsked`: a free-layout frame changes too, or the line is not in the
  core yet) goes as `edit`, as before.
- **Both sides agree:** `docs/samples/restyle-cases.json` has 45 cases (Bangla, Arabic, tracked
  changes, styles) with the command and the blocks after it. `tests/unit/restyle.test.mjs` runs
  them in the window's code, `docugrid-core/tests/restyle.rs` in the core. A change to one side
  needs the other and a case.
- **Spacing without a field** of its own (tabs, borders, a drop cap, or several blocks that each
  change in another way) goes as `edit` with `set_block_format`, no longer as whole blocks.
- **Different from before:** a heading or list made with a button is an undo step of its own
  (it could join the typing before it); a paragraph with tab stops or a drop cap can become a
  heading or list (the core refused it: they are taken off).
- **Sample:** `docs/samples/gaps-4-9-text.jsonl`, run after the outline's.

**Checked on the cloud machine:** all tests of core, ast and cli (the six known ones in
`tests/session.rs` fail here only), clippy on those three, `npm test`, `npm run check`, both
samples through `dgd`, and the window in jsdom, classic and on the pages (bold, a heading with
typing right after it, a list and back, an indent, undo, a tracked change; script `restyle.mjs`
in the project's `.task-notes`). **Typing speed** (`typingcheck --in-process --keys 90`, 95 keys
in 100): 20 ms at 33 pages, 36 ms at 108; Phase 15 had 23 and 45. **Not run:** Windows, a real
browser (e2e), a real small AI model.

### Known limits (session 2)

- `## `, `- ` and `1. ` typed at the start of a line, Enter and Backspace are typing: they still
  go as whole blocks in `edit`, and undo with the typing.
- In a style of the report's own that is bold, `bold: true` makes words not bold, as in Word;
  the description says so.
- `words` finds text in one paragraph or item, also where a live value is not between them; not
  in captions, notes or table cells.
- `format_text` on a caption and `add_text` into a table cell are refused or not there.
- A paragraph made a list, or a list made paragraphs, isn't a tracked change, as before.
- New text right after a paragraph in the middle of a sidebar cuts the sidebar in two.
- After making a paragraph a list with the button, the cursor goes to the start of the line, as
  before.

## Pasting and pivots (session 3, 2026-12-30)

- **Commands:** `paste {html | text, look, after | under}` (`rtf` and `picture_base64` for Word's
  pictures; `at` and `coalesce` are the editor's), `add_pivot {from, name, rows, columns, values,
  filters, totals}`, `change_pivot {pivot, …}` (what is left out stays) and `pivot_fields {from,
  values_of}`, which only reads. `paste` and `add_pivot` are main tools of `--tools few` (now 37).
- **Pasting, code:** `docugrid-core/src/paste/` reads the copy (`html.rs` a small forgiving HTML
  reader, `look.rs` its CSS, `wordlists.rs` Word's lists, `rtf.rs` its pictures, `read.rs` makes
  blocks, tables and pictures of it); `paste_ops.rs` puts them in, one undo step;
  `docugrid-ast/src/splice.rs` puts blocks into the middle of text, tracked too. Only what the
  reader knows gets through: no scripts, no unsafe links, nothing fetched; the file's own checks
  follow. The window's `paste.js`, `pastestyle.js` and `pastertf.js` are gone.
- **Pasting, window:** `pasting.js` reads the clipboard and `editor.js` (`reportPaste.insert`) sends
  it and shows the blocks that come back. Unlike session 2's commands it waits for the core: letters
  typed meanwhile go in after the paste.
- **138 cases** in `docs/samples/paste-cases.json` (Word, Excel, web pages, Bangla, Arabic, tracked)
  were made with the old window code; `docugrid-core/tests/paste.rs` runs them. 130 come out as
  before. The 8 others are fixes: a list pasted into a paragraph leaves no empty bullet, and several
  blocks pasted into a list while changes are tracked are tracked.
- **Pivots, code:** `docugrid-core/src/pivot.rs` makes the steps, for these commands and for
  templates; `pivot_ops.rs` finds tables and columns by name (linked tables' too), and refuses. A
  Calc table that isn't in the Data panel yet is added in the same undo step. Values are written
  as they show: "Sum of Amount", "Count". The builder in `data.js` only gathers what is in its areas.
- **Also fixed:** a command that is refused part of the way no longer marks the file as changed.
- **Different from before:** tables and pictures dragged in from another program now come in, not
  only their text. The pivot builder also offers "Distinct count".
- **Sample:** `docs/samples/gaps-4-9-paste.jsonl`, run after the outline's.

**Checked on the cloud machine:** all tests of core, ast and cli (the six known ones in
`tests/session.rs` fail here only), clippy, `npm test`, `npm run check`, the sample through `dgd`,
and the window in jsdom (classic: words, blocks, a table, Paste options, a picture, tracked, typing
during a paste, a pivot made and edited; pages: two paragraphs; each with undo). **The real data
engine isn't on that machine:** pivots ran on a small stand-in for it, and the pivot tests that need
it skip there and run on CI. **Not run:** Windows, a real browser (e2e), copies from real Word and
Excel, the speed test (a typed key gained one check, "is a paste on its way?").

### Known limits (session 3)

- Pasting tables over a selection of several paragraphs, or over a selected figure, takes two undos.
- A copy from another report is refused whole when a live value or cross-reference in it names
  something that isn't here, as before.
- `paste` with only `text` keeps tabs as text; a table needs `html`.
- `data_send_to_calc` still takes the pivot's `view` ID, not its name, like the other older data
  commands.
- At most 50 values become columns or are listed to filter by, as before.
- **Still raw blocks from the window** (`insertBlockAfter`, `sidebardoc.js`): page, section and column
  breaks, dividers, sidebars, pictures and captions from Insert; tabs, borders and drop caps go as
  `edit` with `set_block_format`. Agents have `add_sidebar`, `set_figure` and `edit` for these.

### For session 4 (fewer commands)

- The main set is `MAIN_COMMANDS` in `docugrid-cli/src/mcp.rs`: 35 names and the two that find and run
  others. Counts to change with it: `main.rs`, `tests/mcp.rs`, `docs/guide/agents.md`.
- Older names that a new command covers: `data_add_view` and `data_update_view` (pivots), `add_image`
  (pictures in a paste), `edit` with whole blocks. They must keep working.
- Good to make alike: how a Data view is named (`from` and `pivot` take its name, SQL name or ID;
  `pipeline` and `view` only the ID). `find_view` in `pivot_ops.rs` does the finding.
- Decide there whether breaks, dividers and pictures get commands of their own or one `add_…`.
