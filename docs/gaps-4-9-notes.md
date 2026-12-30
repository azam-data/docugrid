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
2. **Editing, part 1 (gap 5, rule 1):** headings, lists and formatting as commands. Now
   the window works them out (`frontend/src/ast.js`, `editor.js`) and sends raw blocks.
3. **Editing, part 2 (gap 5):** pasting and pivots as commands (`paste.js`, `data.js`).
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

### For session 2

- `insert_block` still wants a section and a **position**, which the outline doesn't give on
  purpose (rule 2). The new editing commands should take "after the block with this ID"
  or "at the end of this heading's part"; `part` in `outline_ops.rs` finds that range.
- `item` there gives a block's words in short, for previews and answers too.
