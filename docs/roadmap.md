# DocuGrid roadmap: what is left before v1.0

This file keeps the agreed plan for the work that is not built yet. Each part
is one pull request, and each part starts only on the owner's go. Test notes
for finished parts are in the `docs/phase-*.md` files.

Last updated: 2026-12-18.

## Order

1. **Phase 4b, the rest** (4b-5a to 4b-7d merged)
   - **4b-5a:** block outline (blocks in order, collapsible, move up and
     down, drag, duplicate, delete) and the bigger colour picker (60 theme
     shades, standard colours, recent colours kept for the session, any
     `#RRGGBB` code).
   - **4b-5b:** 1 to 4 page columns per section (gap, blocks that span
     all columns, column break), in the PDF and `.docx` export, with
     reading order kept for PDF/UA. The dividing line between columns
     moves to PV-1.
   - **4b-6:** SQL engine on Data panel tables, with the data worker
     lockdown (network and file access) moved here from Phase 6. Split in
     three:
     - **4b-6a:** read-only SQL (SELECT, WITH, VALUES, DESCRIBE,
       SUMMARIZE) on views by their SQL names; checked twice before it
       runs (DocuGrid's parser and allowlist, then DuckDB's own parser);
       time limit; a basic SQL box.
     - **4b-6b-1:** tables you make and change with SQL (CREATE, INSERT,
       UPDATE, DELETE, ALTER, DROP), kept in the `.dgd`, the change log,
       undo.
     - **4b-6b-2:** saved read-only SQL views, a "saved here" mark, and the
       Trust Banner for SQL in others' files. Files that hold a view open
       only in this build or later.
     - **4b-6c:** the data worker's Windows AppContainer (no network, no
       file access for the worker process); linked files reach it as
       private copies; the shield popover says which sandbox is on.
   - **4b-7:** SQL editor, plus a Steps Editor like Power Query's
     Advanced Editor (first called the Advanced Editor). Split in four:
     - **4b-7a:** the SQL editor: colours, suggestions (views, columns,
       keywords, allowed functions), run the selected part, the place of a
       syntax error marked, Tidy up, and a history of statements run.
     - **4b-7b:** the Steps Editor: all of a Data view's Applied Steps
       as one block of text in a SQL-like form, each step ending in `;`
       and free to run over several lines (for example
       `FILTER Amount > 100;`, `ADD COLUMN Tax = Amount * 0.15;`,
       `GROUP BY Branch: SUM(Amount) AS Total;`), with a Tidy up button.
       Saving reads the text back into steps in Rust, with conditions and
       formulas checked by the same SQL rules; a step that can't be read is
       refused with its line number and nothing changes. Both editors show
       line numbers, and the SQL editor's help sits behind a "?" button.
     - **4b-7c:** one pull request: a pop-out button on the SQL Editor
       and the Steps Editor that opens it in a window of its own,
       maximised on another monitor; a column picker when a file is
       added in the Data panel (a tick box to include each column,
       Rename, a type list with the detected type chosen, a few sample
       values, Include All and Exclude All); the Advanced Editor renamed
       the Steps Editor; both editors on a new Editors tab of the Data
       ribbon; and the panel order Document, Calc, Charts, Data, Publish.
     - **4b-7d:** a relationships model like Power BI's: set a link
       between two Data panel tables once (which columns match, one to many
       or one to one), and pivots and charts use it by themselves, without
       a join step each time. Today two tables are joined in Applied Steps
       (Combine > Merge) or in the SQL editor.
2. **Page view** (new phase, 3 parts; all merged)
   - **PV-1 (merged):** the editor shows real page sheets at each section's page size
     and margins, with the running header and footer, in the same fonts as
     the PDF, and an optional dividing line between page columns. Typing
     stays in today's editor; typing straight onto laid-out
     pages (full WYSIWYG) is v2.
   - **PV-2 (merged):** page breaks in the editor match the PDF layout,
     headers and footers show the PDF's real page numbers and page count,
     and the last page of a run of columns is balanced, so a heading after
     long columns stays on the same page.
   - **PV-3 (merged):** fonts installed on the PC. The app lists installed font
     families (names only reach the UI), checks the font's embedding
     permission before putting it in a PDF, stores the font name in the
     `.dgd` file (and the font itself only where its licence allows), and
     falls back to Noto with a warning on a PC that lacks it. Bangla text in
     a font without Bangla letters falls back to Noto Sans Bengali.
3. **Phase 5, part 2** (2 parts): Sign-Back (S49 to S52), review
   studio, tamper tests.
   - **5-2a (merged):** the sign-back engine and the `signback`
     command-line tool: corner marks on export, finding the page in a scan
     or photo, keeping only the ink, tamper checks both ways, merging the
     ink onto a locked layer, and a SHA-256 record. See
     [phase-5-2a.md](phase-5-2a.md).
   - **5-2b (merged):** the Review Studio in Publish (load and line up,
     look at the ink and the warnings, dust brush, approve and save with
     the SHA-256 record). See [phase-5-2b.md](phase-5-2b.md).
4. **Phase 6** (about 6 parts)
   - **6-1 (merged):** layout and PDF export move into their own
     sandboxed render worker, which is force-stopped when it runs past its
     time limit; the sandbox moves into its own crate with an older
     Windows 10 fallback for each newer setting, listed in the shield
     popover. See [phase-6-1.md](phase-6-1.md).
   - **6-2a (merged):** about 115 booby-trapped .dgd files that must be
     refused or shown safely, run on Windows in CI; two memory holes found
     and fixed (whole-sheet data pills, and spreadsheets that expand or
     calculate past the memory cap, now tried in the render worker first).
     See [phase-6-2a.md](phase-6-2a.md).
   - **6-2b (merged):** Windows speed and RAM checks against the
     blueprint (idle app as a standard non-admin user, 500,000-row Data
     Panel, 200- and 1,000-page reports), and the portable unsigned zip
     with licence notices and the spellcheck dictionaries, including the
     GPL-2.0 Bangla one with its licence. See
     [phase-6-2b.md](phase-6-2b.md).
   - **6-2c (merged):** long reports laid out in pieces and joined into
     one PDF (numbering, contents, cross-references and tags carried
     across), and Typst's cache patched to give memory back, so a
     1,000-page report fits the 520 MB target; the Windows check now
     enforces it. Known limit: on Windows CI the 1,056-page report peaked
     at 513 MB, only 7 MB under the target; joining the pieces is the
     highest point. See [phase-6-2c.md](phase-6-2c.md).
   - **6-3 (merged):** `dgd`, the command-line tool for agents and
     scripts: every command the window sends, as JSON lines in and out,
     with no window; folder grants (read, edit, export); people-only
     commands refused; an agent log saved in each file and shown under
     the shield. See [phase-6-3.md](phase-6-3.md).
   - **6-4 (merged):** `dgd mcp`, a local tool server (MCP over
     standard input and output, no network port): 102 tools, one per
     command agents may use, each with a JSON Schema generated from the
     app's own request type; `dgd schema` prints them all. Same folder
     limits, refusals and agent log as `dgd run`. Known limit: the tool
     list is about 150 KB, too big for AI apps that cap tools. See
     [phase-6-4.md](phase-6-4.md).
   - **6-5: beginner's guide** (must-have before release, see below), in
     three parts:
     - **6-5a (merged):** the Help panel (F1, offline, searchable,
       beside the work) and the first 11 pages: start here, writing, and
       exporting a PDF. Pictures are taken from the real app by the
       guide's own steps in the end-to-end tests. See
       [phase-6-5a.md](phase-6-5a.md).
     - **6-5b (merged):** 7 more pages: cells and formulas, tables in
       the report, live values, charts, bringing in data, Applied Steps
       and pivot tables; F1 now opens a page in every panel. See
       [phase-6-5b.md](phase-6-5b.md).
     - **6-5c (merged):** 4 more pages (sign-back, security and trust,
       agents, common problems and messages), 22 in all; the guide as a
       PDF made by DocuGrid itself, checked by veraPDF and shipped in the
       portable zip; and **Before export** now names headings out of order
       in plain words. See [phase-6-5c.md](phase-6-5c.md).
   - **6-6: template-writing guide** (must-have before release, see below),
     in 2 parts:
     - **6-6a (merged):** the template format (one JSON file plus its
       pictures, with fields to fill in), `dgd template check`, `new` and
       `schema`, a letter example, and a fix for the page being cut off
       when the preview is open. See [phase-6-6a.md](phase-6-6a.md).
     - **6-6b (merged):** the guide itself (`templates/TEMPLATE-GUIDE.md`),
       with worked examples (letterhead, memo, a report with a cover and
       contents), the rules to paste for an AI model, From template in the
       app, and a Help page. See [phase-6-6b.md](phase-6-6b.md).
   - **Release 0.0.1 (in review):** release notes with every known limit
     (`packaging/RELEASE-NOTES.md`, shipped as `RELEASE-NOTES.txt`), a README
     for users, the full test before release
     ([release-checklist.md](release-checklist.md)), and a CI step that
     makes a draft release when a version tag is pushed. Closing the window
     with unsaved changes now asks first. The programs stay
     unsigned and the download stays a portable zip.

The guides come last so that their screenshots and steps match the finished
app.

## Must-haves before release (v1.0)

### 1. Agents can use the whole app

Every feature a person can use from the UI must also be usable by an AI
agent.

- **6-3, command layer:** a `dgd` command-line tool that drives the same
  command set the UI uses (the IPC requests and the command-driven document
  AST), with JSON in and JSON out, and a headless session that needs no
  window. A parity test fails if a UI action has no matching command.
- **6-4, local tool server:** the same commands offered to agents as tools
  over standard input and output (for example an MCP server), with a
  machine-readable schema for every command. No network port is opened.
- **Security stays as it is for people:**
  - the file trust gate and the Trust Banner apply to agents too; an agent
    can never mark a file as trusted;
  - opening a file someone else made needs the user's approval in the app;
  - agents work only inside folders the user grants, with scoped
    permissions (read only, edit, export);
  - no raw SQL beyond the rules the SQL engine already enforces, no keys or
    passphrases through the agent interface, and no plaintext written
    anywhere new;
  - every agent action is written to the file's change log.

### 2. A guide for complete beginners (6-5)

An extensive user guide for someone with no technical background: plain
words, one task per page, screenshots of every step, and no assumed
knowledge (what a sheet, a table, a data source or a chart source is).
It covers every panel from first launch to a finished, exported PDF, plus
common problems and what each warning means. It ships inside the app as an
offline Help panel and as a PDF.

### 3. A guide for writing templates (6-6)

A guide precise enough that a person can hand it to an LLM, ask for a
template (letterhead, letter, memo, report, and the like), and get a valid
template back.

- The full template format: page setup, master pages, headers and footers,
  styles, placeholders and fields, logos and images, tables and charts.
- A machine-readable schema for the format.
- Worked examples, each complete: a letterhead, a formal letter, an
  internal memo, a multi-section report with a cover page and contents.
- A `dgd template validate` command that checks a template and explains
  each error in plain words, so the LLM (or the person) can fix it.
- A short "rules for the LLM" section to paste with the request.

## After v1.0

The plan for v2 and v3, with every phase, part and session count, is in
[roadmap-v2.md](roadmap-v2.md): 24 phases and about 139 sessions for v2,
including the three items first kept for v2 here (typing straight onto
laid-out pages, fonts stored as WOFF2, and photos shrunk when added).
Nothing is planned for v3 now.
