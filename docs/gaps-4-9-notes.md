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
  and refusals that list the choices. Its preview comes by itself (session 6).

## The seven sessions

1. **Outline (gap 4, rule 4):** one short read-only answer. (Done.)
2. **Editing, part 1 (gap 5, rule 1):** headings, lists and formatting as commands. (Done.)
3. **Editing, part 2 (gap 5):** pasting and pivots as commands. (Done.)
4. **Fewer commands (gap 6, rule 7):** a small, simple set for small AI models; old names
   keep working, by a written rule. (Done.)
5. **Typed numbers (gap 7, rule 5):** a warning when an agent types a figure itself. (Done.)
6. **Previews (gap 8, rule 6):** each command says what it will do first. (Done.)
7. **Tests and examples (gap 9, rules 8 and 9):** the missing tests, one example for each
   command. (Done.)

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
  values_of}`, which only reads. `paste` and `add_pivot` are main tools of `--tools few` (then 37).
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

Done in session 4: see below.

## Fewer, simpler commands (session 4, 2026-12-31)

- **`insert {kind, after | under, …}`** does all of the Insert tab in one command with flat fields:
  `page_break`, `column_break`, `divider`, `picture` (`picture`: an asset of `add_image` or
  `insert_image`; `caption`, `alt`), `table` (`table`, `caption`), `chart` (`chart`: its ID or name;
  `caption`), `equation` (`latex`), `contents` (`list`, `title`, `levels`), `bibliography`, `index`,
  `sidebar`, `pull_quote`, `key_figure` (`text`, each line a paragraph; `color` for the last two).
  A field that the kind doesn't take is refused with the fields it takes; a wrong table or chart with
  the names there. One undo step, tracked when changes are. What isn't text, put after a block in a
  box, goes below the box; a divider there is in the box (as typing is); a box goes after the boxes
  beside its block. `ids` and `line_after` (an empty paragraph after it) are the window's. A main tool
  of `--tools few` (now 38). Code: `docugrid-core/src/insert_ops.rs`.
- **The window:** `insertBlockAfter` and the Sidebar tab's buttons show the block at once and send
  `insert` (`ask`, as in session 2) when `insertmodel.js` (`insertAsk`) finds a command that makes it;
  otherwise `edit`, as before. Covered: page and column breaks, divider, picture, table, chart,
  equation, contents, bibliography, index, sidebar, pull quote, key figure. Still `edit`: a free-layout
  page (frames), a section break (`addSection`), a caption with marks or notes.
- **Both sides agree:** `docs/samples/insert-cases.json`, 16 cases; `tests/unit/insertmodel.test.mjs`
  (block to command) and `docugrid-core/tests/insert.rs` (command to block) run them.
- **`dgd mcp --tools small`:** 15 tools (`SMALL_COMMANDS` in `docugrid-cli/src/mcp.rs`: outline,
  open_document, add_text, insert, set_text_kind, format_text, replace, undo, calc_set_cell, add_pivot,
  refresh_all, save, export_pdf, and the two that find and run the rest) with the first sentence of the
  description and the example, and only flat fields: the window's fields and fields that are objects
  (`add_pivot`'s `filters`, `export_pdf`'s `group`) are left out of the tool, and still work by
  `run_command`. Short instructions of 6 steps. All of it is 13.6 KB; `few` is 111 KB.
  `tests/mcp.rs` holds it under 16 KB and checks that every field is flat.
- **Old names keep working (rule 7), by a written rule:** `docugrid-cli/released-commands.txt` lists
  the 191 commands for agents with their fields; `docugrid-cli/tests/steady.rs` fails when a command or
  field goes, or a field becomes needed, and prints the line for a new command. A rename keeps the old
  name with `#[serde(alias)]` and a line in `RENAMED` (`policy.rs`). The rule is also in `CLAUDE.md`.
- **Views by name:** the older data commands that took only a view's ID (`data_send_to_calc`,
  `data_preview`, `data_set_steps`, `data_steps_text`, `data_set_steps_text`, `data_tidy_steps_text`,
  `data_distinct`, `data_join_summary`, `data_summary`, `data_update_view`, `chart_from_view`) take its
  name or SQL name too; a name that is no view's is refused with the views there
  (`views_by_name` in `pivot_ops.rs`, before every command).
- **Examples** (rule 9) for `insert` and the older commands of `--tools small`. The examples test
  leaves `file` out before reading a line as a request.

**Checked on the cloud machine:** all tests of core, ast and cli (the six known ones in
`tests/session.rs` fail here only), `npm test`, `npm run check`, and the window in jsdom, classic and on
the pages: each kind from the Insert tab is sent as `insert`, window and core hold the same blocks, one
undo takes it out, a line after a page break at the end can be typed in, tracked; sidebar and a pull
quote with the selected words (script `ins.mjs` in the project's `.task-notes`). **Not run:** Windows, a
real browser (e2e), a real small AI model, pictures, charts and equations from their dialogs in jsdom.
**Typing speed** (`typingcheck --in-process --keys 90`, release without link-time optimisation, 95
keys in 100): 20 ms at 33 pages, 40 ms at 108; session 2 had 20 and 36, one run differs from the next
by about that much. Session 3's paste check on each key is in these figures.

### Known limits (session 4)

- Still raw blocks or `edit` from the window: a section break, anything on a free-layout page, tabs,
  borders and drop caps (`set_block_format`). Agents have `edit` and `add_free_layout` for these.
- `insert` has no `width` or `place` for a picture or chart: `set_figure` does those after.
- A picture needs its asset first (`add_image` or `insert_image`): two commands.
- `add_sidebar` (blocks as JSON) stays for agents; `insert` with `text` is the simple form.
- The small set's size is measured without the folder lines, which grow with each `--edit` folder.
- `released-commands.txt` has only the names and fields, not their types or meaning: a field that
  changes its meaning is not caught.
- No preview yet for `insert` (session 6).

### For session 5 (typed numbers)

Done in session 5: see below.

## Typed figures (session 5, 2026-12-31)

- **What an agent sees:** when its command puts a figure in the report by hand, the command runs and the
  answer begins with `warning`: which figures (five at most), and what to do instead (a Calc cell and a
  live value; for a chart, `chart_from_table` and a binding). No new command or field, never a refusal.
- **All commands are covered, new ones too:** `Agent::run` (`docugrid-cli/src/agent.rs`) asks the session
  before and after each `Change` command (`typed_before`, `typed_since` in
  `docugrid-core/src/typed_ops.rs`) and compares: text, captions, notes, titles, alt texts, saved texts,
  headers, footers and watermarks of all documents, chart titles, and the values of charts without a
  binding. Commands that only bring text back are left out by name (`brings_back`: undo, redo,
  `settle_changes`, a template…). A new one of that sort goes in that list.
- **The window is not touched:** it calls the session itself, so a person's typing is never warned of and a
  key does nothing more than before (no speed test needed).
- **What is a figure** (`docugrid-core/src/figures.rs`, with its cases as tests): a number with a
  percentage, currency or scale (`42%`, `Tk 5`, `3 crore`; Bangla and Arabic digits too), and any other
  number above ten. **Ordinary, no warning:** dates, years, times, periods (`90-day`), counts up to ten,
  numbers of tables, sections, rules and lists (`Table 12`, `IFRS 16`, `3.2 Loans`), codes, phone numbers
  and addresses. In doubt it is left out, so that a warning is rare enough to be believed.
- **Also no warning:** a figure that was in the report or its charts before the command (so each is warned
  of once), and one that the file's data has: any Calc cell, a document setting, a chart with a binding.
  Rounded counts from three digits on (`12.4%` for 0.12418); with fewer the cell must show it so.
- **A number typed over a formula** with `calc_set_cell` or `calc_set_cells` is warned of too.
- **The agent log** notes how many figures a command typed ("2 figures typed by hand"), never which.
- **Instructions of `dgd mcp`** say it for all three sets. The small set's told `{Table[Column]}`, which is a
  broken live value for a table of more than one row; it, the text of `add_text` and its example now
  show a cell (`{Data!C2}`, `{TotalLoans}`).

**Checked on the cloud machine:** all tests of calc, core, ast and cli (the six known ones in `tests/session.rs` fail here only), clippy on
those four, `npm test`, `npm run check`; `docugrid-cli/tests/typed.rs` runs each way to put words in on
the outline sample. A command takes about 1 s on a report of 1,500 paragraphs with 50,000 cells in a build
without optimisation, most of it this check. **Not run:** Windows, a real AI model.

### Known limits (session 5)

- A number that an agent works out itself and types into a Calc cell (not over a formula) counts as data.
- Data views that aren't in Calc aren't looked in (that needs the data engine): a right figure from one is
  warned of. Numbers in equations and figures in words ("forty-two") aren't seen.
- A made-up figure that happens to be in some cell, or was in the text, gets no warning.
- Figures that are true but not in the file, such as a rule's 100% minimum, are warned of: the warning says
  to keep a figure that the user gave.

## Previews (session 6, 2026-12-31)

- **`dry_run: true`** on any command that changes, opens, saves or exports: the answer is `dry_run` with
  `would`, a list of plain sentences, and nothing happens. A field beside the command's own, as `file` is:
  `dgd` takes it out of the line (`agent.rs`), and `schema.rs` puts it in the schema of every command whose
  policy isn't "only looks" (`takes_dry_run`). It is in `released-commands.txt` for each.
- **One way for all, new commands too:** `Session::dry_run` (`docugrid-core/src/dry_run.rs`) runs the command
  itself on a copy of the open file, compares the two, and throws the copy away. So a dry run refuses what the
  command refuses, in the same words, and can't drift from it. One preview written for each of 115 commands
  would have to be kept in step with each. **A new command needs nothing**, unless it writes outside the open
  file.
- **Nothing outside the report:** a save stops short of writing (`write_file` looks at `trying`), an export's
  job isn't started, the list of recent files and the sign-back studio are stood in for, and the data engine
  loads its tables again when the dry run changed them. A command to come that writes a file must ask for it
  with `Session::pick_save` and write in a `Step::Later` job, or look at `trying`.
- **The sentences** come from the comparison, not the command: `told.rs` (blocks, words, looks, sheets, tables,
  cells, charts, Data panel, documents) and `difference.rs` (any other field, by its name in the JSON). Five of a
  kind are named, the rest counted. A new block has no ID in them, because it gets another when the command runs.
- **Typed figures:** the `warning` of session 5 comes with the dry run too.
- **Undo steps are shared with the copy** (`Arc<FileStep>` in `timeline.rs`), so a dry run costs a copy of the
  text and the workbook, not of the undo list.
- **Not in the agent log:** a dry run did nothing.
- **Several cells as one live value** (`{Loans[Amount]}` of three rows): `add_text` and `insert` now refuse it,
  with a cell to use (rule 3). `edit` and the window are as before.
- **`--tools small`** has `dry_run` on its tools that do something, and one line about it; still under 16 KB.

**Checked on the cloud machine:** all tests of ast, calc, core, vault and cli (the six known ones in
`tests/session.rs` fail here only), clippy, and `docugrid-cli/tests/dry_run.rs` on the outline sample: the file,
its undo steps, its log and the folder are the same after each dry run, and each example of the command reference
is refused as a dry run only when the command is. On 1,500 paragraphs and 50,000 cells a dry run takes 0.2 to
0.6 s in a build without optimisation. Typing is untouched: no speed test. **Not run:** Windows, the real data engine,
`npm test` (no window code changed), a real AI model.

### Known limits (session 6)

- An export's dry run checks what is checked before the file is made; a fault that only shows while it is made
  (a Word copy of a broken table, a full disk) isn't told ahead.
- Looks of cells, column widths and frozen rows are told only by the name of the step ("In Calc: Column width.").
- Other fields go by their name in the file ("typography body size pt: 10.5 → 12.0"), which is plain but not pretty.
- A live value in the text that would show another number is told as its cell, not as its sentence.
- `chart_from_table` only answers with a chart, so its dry run says that nothing would change; `chart_save` puts it in.
- The window has no button for it: people see a change at once and undo it.

## Tests and examples (session 7, 2026-12-31)

- **Examples:** `docugrid-cli/examples.jsonl`, one line for each of the 189 commands for agents, in the order of
  `COMMANDS`. All use names of the outline sample. `examples.rs` reads it; its test asks for one for each.
- **Tests:** `docugrid-cli/tests/commands.rs` runs each example on the sample, by the lines of `commands.jsonl`
  beside it (the format is at the top of the `.rs`): what is done before it, what must be so after it, that its
  dry run says something and changes nothing, that `undo` (or what `back` says) takes it back, and what 105
  wrong names are told. About 11 s. A command that only looks must change nothing. The lines can later grade
  an AI model: `then` checks the report, however it was reached.
- **Command reference:** `docs/command-reference.md`, made by `dgd reference` (`reference.rs`) from the schemas and
  examples; `tests/reference.rs` fails when it is out of date.
- **What the tests found, and is fixed:**
  - Some 60 commands refused a wrong sheet, table, document, group, chart, picture, style, Master Page, frame,
    saved text, link, source, scan or template without saying which there are (rule 3). They now list them, in one
    place: `Session::check_known` (`known_ops.rs`), before the command runs. Columns of charts and mail merge, SQL
    and the Steps Editor list theirs too.
  - `data_remove_source` did nothing, and said so to nobody, for a name that isn't here or a view straight on a
    source. It refuses both. `calc_referenced_by` refuses an unknown table.
  - `data_add_view`, `data_add_relationship` and `data_check_relationship` take a view's name, as the others do.
  - The dry run of a change to a frame said "1 entries → 1 entries"; it now says what changes (`difference.rs`).

**Checked on the cloud machine:** all tests of calc, pipeline, core and cli (the five of `tests/session.rs` that need
the data engine fail here only), clippy on those four, `npm test` and `npm run check`. **Not run here:** 13 cases that
need the data engine (`chart_from_view`, `add_pivot`, `change_pivot`, `data_preview`, `data_distinct`,
`data_check_relationship`, `data_join_summary`, `data_send_to_calc`, `data_summary`, `data_sql_run`, `_undo`, `_log`,
`_history`) and `spelling_suggestions`, which needs the dictionaries. On CI they must run: there a case that can't is
a failure. Typing is untouched: no speed test.

### Known limits (session 7)

- After an export, a sign-back step or a picture brought in, `undo` takes back the change before it, because these
  change nothing in the report. `commands.jsonl` says so under `back`.
- `data_add_relationship` takes a column that isn't there: the columns are known to the data engine only.
  `data_check_relationship` tells.
- The `live_` commands of the page editor answer with nothing, or with "no longer in the document", for a block that
  isn't there; `resolve_pills` gives no value, and `proofread` finds nothing, for a name that isn't there.

### For the checks and merge

- Open the one pull request of `gaps-4-9` and run the full checks. `tests/commands.rs` may fail there first in the 14
  cases above, which were written from the tests beside them and never ran: the answer is likely a value in
  `commands.jsonl` to put right (a number's form such as `3751.5`, a name in `/columns`), but look whether the
  command is at fault before changing the line.
- `docugrid-cli` has five of our own crates more as dev-dependencies (for the sign-back sample). No new package.
- A full `target` folder fills the cloud machine (59 GB): build with `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`,
  in every shell; without them all is built a second time.

### What the full checks found (2026-12-31, pull request #75)

- The 14 cases ran, here too: `scripts/fetch-duckdb.sh` and `scripts/fetch-dictionaries.sh` work on the cloud machine.
  One line was wrong: `data_sql_undo` is an undo itself, so `redo` takes it back.
- The Paragraph window didn't open: `paragraph.js` had lost its import of `schema` in session 2. Only the browser tests
  see such a slip; `npm test` and the build don't.
- On Windows `dgd` could not add a data file: it hands on the resolved path (`\\?\C:\...`), which the data source refuses as
  a network path. `grants.rs` now gives a data file's plain `C:\...` path after its own checks. The new test found it.
