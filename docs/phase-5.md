# Phase 5, part 1: PDF layers and the Word copy

Blueprint v2.2, Phase 5 is sessions S45–S52. It is built in two parts, each
with its own pull request:

- **Part 1 (this one), S45–S48:** switchable PDF layers in every export,
  and an editable Word (`.docx`) copy of the report.
- **Part 2, S49–S52:** Smart Sign-Back (lining up a scanned, signed page
  with the exported PDF and keeping only the ink), the Sign-Back Review
  Studio, the validation layer it writes into, provenance (SHA-256 in XMP)
  and the tamper-detection tests. See "What part 2 covers" below.

## What is in the repository

| Path | Purpose |
|---|---|
| `crates/docugrid-typeset/src/layers.rs` | The PDF layer pass. After Typst writes the PDF/A-2a + PDF/UA-1 file, every piece of page content is put on one of five optional content groups (OCGs): **Text**, **Tables**, **Charts**, **Images** and **Master Pages** (headers, footers, watermark). A layer with nothing on it (say, a report with no pictures) is left out. Also `read_layers`, which reads the layers back for tests |
| `crates/docugrid-typeset/src/lib.rs` | `DocumentOptions.layers` (on by default, with the layers to start switched off) and `render_preview_layers`, which draws preview pages with chosen layers hidden |
| `crates/docugrid-docx` | The Word copy, written as plain Office Open XML (no Office, no templates) |
| `crates/docugrid-docx/src/omml.rs` | The LaTeX the report's equations use, turned into Office Math so equations stay editable in Word |
| `crates/docugrid-core` | New requests: `export_pdf` takes `layers` and `hidden_layers`, `preview` takes `hidden_layers`, and `export_docx` saves the Word copy |
| `apps/desktop/ui/index.html`, `frontend/src/publish.js` | Publish tab: the layer ticks, the page preview that follows them, and the Export Word copy button |

## How the layers are found

Nothing is guessed from how the page looks. Typst already tags every piece
of content for PDF/UA: each paragraph, heading, table cell and figure is a
tagged marked-content sequence linked to the structure tree, and headers
and footers are marked as pagination artifacts. The layer pass:

1. reads the structure tree and gives each element a layer: tables and
   their captions → Tables; figures → Charts or Images (the compiler lists
   which figure is which, in order); everything else → Text;
2. reads each page's content stream as tokens (never re-encoding it) and
   wraps each top-level sequence in `/OC /DGLayer… BDC … EMC`;
3. puts header, footer and watermark artifacts on Master Pages, and other
   artifacts (table rules, contents-line dots) on the layer of the content
   next to them;
4. adds the `/OCProperties` the PDF/A-2 rules ask for: a named default
   configuration, every layer listed in `/Order`, and no `/AS`.

The structure tree, the tags and the text are untouched, so the file stays
PDF/A-2a and PDF/UA-1. CI checks this with veraPDF on the 200-page gate
report, which now has its layers. If a page has something the pass cannot
read safely (inline images, broken nesting), that page is left without
layers and the export says so, rather than risking a damaged page.

**Preview:** ticking a layer off in Publish redraws the preview without it,
the way Acrobat or Foxit shows the PDF with that layer switched off. The
export then saves the PDF with those layers starting off; the reader can
switch them back on.

## What the Word copy contains

| In the report | In Word |
|---|---|
| Paragraphs, bold, italic, underline, strike, colour, highlight, size, links | The same, as Word formatting; links to `https://` and `mailto:` only |
| Headings 1–3 | Word's Heading 1–3 styles (navigation pane and contents work) |
| Lists, nested | Word bulleted and numbered lists |
| Calculation tables | Word tables with a repeating header row; wide tables get a landscape page, as in the PDF |
| Charts | SVG pictures with a PNG copy for Word 2013 and older |
| Pictures | The picture with its crop applied |
| Equations | Office Math (editable). LaTeX the converter does not know stays as text inside the equation, and the export names that equation |
| Footnotes, cross-references | Word footnotes; cross-references are links to bookmarks with the same text as in the PDF ("Table 3", "(2)") |
| Captions, contents, list of tables and figures | Captions use Word's `SEQ` numbering; the three lists are Word fields that Word fills when you choose Update Field |
| Sections and Master Pages | One Word section each: paper, orientation, margins, columns, header and footer (page number, page count, titles), page-number style and restart |
| Bangla and Arabic | Kept as text with the right language, and right-to-left for Arabic |

Data Pills are written as their current values. The export is refused, as
for the PDF, while any pill, table, chart, picture or cross-reference does
not resolve.

## Decisions and honest notes

- **The PDF stays the record.** The Word copy is for people who need to
  edit or reuse the text; it is not tagged or locked, and Word may wrap
  lines differently, so page breaks will not match the PDF exactly.
- **Not carried into Word:** the diagonal watermark (the export warns), and
  half-width charts are stacked rather than side by side.
- **Fonts:** the Word file names Noto Sans, Noto Sans Bengali and Noto Naskh
  Arabic but does not embed them. If they are not installed, Word uses its
  own fonts (on Windows usually Nirmala UI for Bangla and Arial or Segoe UI
  for Arabic). The text is the same; only the look changes.
- **Bangla page numbers** are shown as 1, 2, 3 in Word (Word has no Bangla
  digit page-number style); Arabic-Indic page numbers carry over.
- **Equations** were checked as well-formed Office Math in tests, but the
  look in Word itself is part of the Windows checklist below.
- **Sign-back's "Signed Validation Overlay" layer** is part 2: it is
  created when a signed scan is merged back, not at export (part 2a,
  [phase-5-2a.md](phase-5-2a.md)).
- **Carried over, unchanged:** the DuckDB sandbox network/file blocking and
  force-stopping a slow render are still Phase 6. The Bangla spellcheck
  dictionary's GPL-2.0 question is still open. Foxit can still add a space
  inside a few Bangla words when copying.

## What part 2 covers (S49–S52)

Split in two: **2a** is the engine and the `signback` command-line tool
([phase-5-2a.md](phase-5-2a.md)); **2b** is the Review Studio in the app
([phase-5-2b.md](phase-5-2b.md)).

- `signback-core` and its command-line tool: find the fiducial marks on a
  scanned or photographed signed page, straighten it (homography), remove
  the printed page so only ink remains (halo suppression, ink isolation).
- Merge the ink back into the original PDF on a `/SignedValidationOverlay`
  layer with `/BM /Multiply`, so the original text stays searchable.
- Provenance: SHA-256 of the exported PDF written into its XMP, and a check
  that the scan belongs to that export; layer lock for the signed copy.
- Tamper detection: tests that show what is and is not caught (changed
  numbers, struck-through or added text in either direction), with the
  limits written down honestly.
- The Smart Sign-Back Review Studio in Publish: three steps (load scan,
  check alignment and ink, approve and save).

## Windows gate checklist (on your PC)

Download the `docugrid-phase5a-windows-unsigned` artifact from the pull
request's CI run, unzip it, and start `docugrid.exe` (keep
`docugrid-dataworker.exe`, `duckdb.dll` and `dictionaries/` next to it).

1. **Layers in the gate report:** open `docugrid-phase3-report.pdf` in
   Acrobat Reader or Foxit and open the Layers panel. It lists Text, Tables,
   Charts, Images and Master Pages (headers, footers, watermark). Switch
   each off and on: only that kind of content disappears.
2. **Text still copies:** with all layers on, copy a Bangla paragraph and
   an Arabic one into Notepad++. They paste as before (the Foxit space in
   শক্তিশালী is the known limit).
3. **Preview follows the ticks:** in the app, write a short report with a
   table and a chart, go to Publish, untick Charts. The preview redraws
   without the chart.
4. **Layers start off:** with Charts still unticked, click Export PDF. Open
   the PDF in Acrobat or Foxit: the chart is hidden and the Charts layer is
   switched off in the Layers panel; switching it on shows the chart.
5. **No layers:** untick "Put content on PDF layers" and export again. The
   PDF has no Layers panel entries.
6. **Word copy:** click Export Word copy (.docx) and open the file in Word.
   Check headings in the navigation pane, the table, the chart (sharp when
   zoomed), Bangla and Arabic text, and page numbers in the footer.
7. **Equation in Word:** add an equation such as
   `\frac{a+b}{\sqrt{c}} = \sum_{i=1}^{n} x_i` before exporting the Word
   copy. In Word it should be an editable equation, not a picture.
8. **Contents in Word:** if the report has a contents list, right-click it
   in Word and choose Update Field; it fills with the headings.

If any step fails, tell me which one and what you saw.
