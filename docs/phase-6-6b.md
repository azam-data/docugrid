# Phase 6 part 6b: the template guide and New from template

The second half of release must-have 3, after the template format and its
checker ([phase-6-6a.md](phase-6-6a.md)). With it, all three v1.0
must-haves are in.

## What's new

- **The template guide**, `templates/TEMPLATE-GUIDE.md` (shipped in the
  portable zip's `templates` folder). It is written to be pasted to an AI
  model with a request, and is the full reference for writing one by hand:
  the file, fields, pictures, every theme and Master Page setting with its
  default and allowed values, every block and text kind, what a template
  can't hold yet, how to check one, and the **rules for the AI model** to
  paste. A test fails if the format gains a key or value the guide doesn't
  name.
- **Three more examples**, each passing the check: `letterhead`,
  `internal-memo` (header, "Page 1 of 2" footer, a numbered list, a
  callout) and `quarterly-report` (a cover, a contents page with Roman page
  numbers, and numbered sections with a header and footer).
- **From template** at the top of the app: pick a template's `.json`
  file, fill in its fields in a dialog (needed ones marked *), and click
  **Make document**. The new report opens, unsaved. A template with
  problems shows every one, so the list can be pasted back to the AI
  model. Agents keep using `dgd template new`.
- **A Help page**, "Start from a template", under Writing (23 pages; the
  PDF guide has it too).
- **The preview picture** in the guide, taken after the 6-6a fix, shows the
  page's left edge.

## Known limits

- The 6-6a limits hold: no tables, charts or live values in templates;
  headers and footers are text only; pictures are centred.
- From template has no list of templates to pick from; you pick the
  `.json` file.
- A field's value is one line of plain text.

## Test on Windows (about 10 minutes)

1. Unzip the portable build (artifact `docugrid-phase6-6b-portable-unsigned`).
   Open `templates\TEMPLATE-GUIDE.md` in Notepad: the guide, with the
   rules for the AI model near the end.
2. Start `docugrid.exe` and click **From template**. Pick
   `templates\internal-memo\internal-memo.json`. The dialog shows 5 fields,
   4 marked *.
3. Fill in only **To** and click **Make document**: it says "From" is
   needed. Fill in From, Date and Subject and click **Make document**: the
   memo opens with "[Copy to]" where Copy to was left empty.
4. Press Ctrl+P: the preview shows the header "Internal memo" and the
   footer "Page 1 of 1".
5. Click **From template** again and pick
   `templates\quarterly-report\quarterly-report.json`. Fill in the title and
   period and make it. Export a PDF: a cover, a contents page (page i) and
   the report (page 1).
6. Optional: paste `TEMPLATE-GUIDE.md` into Claude or ChatGPT and ask for a
   letter template; save the answer as a `.json` file and pick it with
   **From template**. If it lists problems, paste them back to the model.
7. Press F1 and open **Start from a template** under Writing.
