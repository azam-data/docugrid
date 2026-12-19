# Phase 6 part 6a: the template format and its checker

The first half of release must-have 3 ("a guide for writing templates an AI
model can follow"). This part makes the template format, the checker and
the tool that turns a template into a report. Part 6-6b writes the guide,
with more worked examples and the "rules for the AI model" to paste.

## What's new

- **Templates.** A template is one JSON file (plus its pictures in the same
  folder) holding:
  - `theme`: page designs (Master Pages: paper, margins, header, footer,
    watermark, page numbers) and text styles. Leave it out for DocuGrid's
    own.
  - `document`: the starting report: sections, headings, paragraphs,
    lists, pictures. Ids may be left out; they are filled in.
  - `fields`: places to fill in, written `{{name}}` in any text, including
    headers, footers and the title.
  - `images`: pictures by key, e.g. `{"logo": "logo.svg"}`.
- **`dgd template check FILE`** (also `validate`) finds every problem at
  once and explains each in plain words with where it is, e.g.
  `document.sections[0].blocks[2] (paragraf): uses a value DocuGrid doesn't
  know: "paragraf"`. `--json` gives the same as JSON. Exit code 1 when a
  report can't be made from it. It also checks the heading order, Master
  Page names, alt text on pictures, and fields used but not listed (and the
  other way round, as a warning).
- **`dgd template new FILE --out REPORT.dgd --set name=value ...`** makes a
  new report. A field left out shows its label in square brackets, e.g.
  "[Recipient's job title]"; a required one must be given. It won't write
  over a file unless `--replace` is given.
- **`dgd template schema`** prints the format as a JSON Schema.
- **An example:** `templates/formal-letter` (a one-page letter with a logo,
  date, address, subject and signature block). The portable zip ships the
  `templates` folder.
- **The page no longer gets cut off when the preview opens.** With the
  live preview open, the page used to shrink to the space left and show
  only its middle, with no way to scroll to its edges. Now it keeps its
  width and the editor scrolls sideways. The guide's preview picture step
  checks this.
- **Chart maker picture** with only Amount ticked.

## Known limits

- A template can't hold a table, a chart or a live value yet, because they
  need data; the checker says so and suggests a field or a heading instead.
  (6-6b looks at starter tables.)
- Headers and footers are text only, so a logo goes at the top of the
  first page, not in the running header.
- Pictures are centred; there is no left or right alignment for a picture
  yet.
- There is no "New from template" in the app yet: make the report with
  `dgd template new`, then open it (6-6b).

## Test on Windows (about 5 minutes)

1. Unzip the portable build (artifact `docugrid-phase6-6a-portable-unsigned`)
   and open a Command Prompt in the folder.
2. `dgd template check templates\formal-letter\formal-letter.json`
   prints "The template is fine."
3. `dgd template new templates\formal-letter\formal-letter.json --out letter.dgd --set "date=19 December 2026" --set "recipient_name=Ms Farhana Rahman" --set "subject=Renewal" --set "sender_name=Abul Hasan"`
   prints "Made letter.dgd from the template."
4. Open `letter.dgd` in `docugrid.exe`: the logo, the date on the right,
   the name, "[Recipient's job title]" and the other unfilled fields in
   brackets, and the footer line. Export a PDF: one page.
5. Copy the template, change `"paragraph"` to `"paragraf"` in one block and
   `"letter"` to `"letters"` in `master_page`, and check it again: both
   problems are named, with where they are.
6. With a report open, press Ctrl+P for the preview, then make the window
   narrow: the page keeps its size and a scroll bar shows its edges.
