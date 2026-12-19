# DocuGrid roadmap: v2 and v3

This file is the agreed plan for the work after v1.0. The v1 plan and its
history stay in [roadmap.md](roadmap.md). As in v1, each part is one pull
request, and each part starts only on the owner's go.

Last updated: 2026-12-19.

## How the sizes are counted

A **session** is the same unit as the blueprint's 56-session plan for v1,
which was built in about 41 pull requests. Parts are kept small so that each
fits a day's usage limit. The numbers are estimates; a part that turns out
bigger is split, as in v1.

## Totals

| | Phases | Sessions |
|---|---|---|
| **v2** | 20 (Phases 7 to 26) | about 107 |
| **v3** (planned, not scheduled) | 2 | about 15 |

| Group | Phases | Sessions |
|---|---|---|
| Smaller files | 1 | 4 |
| Calc: conditional formatting and merged cells | 1 | 5 |
| Pivots: the full review below | 2 | 12 |
| Charts: the full review below | 2 | 11 |
| Typing straight onto pages (WYSIWYG) | 4 | 20 |
| PAdES digital signatures | 1 | 5 |
| Blueprint v1 items not yet built | 1 | 8 |
| Templates, second version | 1 | 4 |
| Known limits from v1 | 1 | 6 |
| Free-layout pages (brochures and covers) | 2 | 10 |
| Encrypted sharing with other people | 1 | 8 |
| Editable charts in Word, PDF layers from Typst | 1 | 5 |
| Sign-back on any PDF | 1 | 4 |
| Security, installer and code signing | 1 | 5 |
| **v2 in all** | **20** | **107** |

## Order

The phases are listed in the suggested order. Pivots come before charts,
because many charts read a pivot. Charts come before the templates and the
Word charts, which use them. The free-layout pages build on the WYSIWYG
work. Security, the installer and code signing come last, just before the
v2 release.

### Phase 7: Smaller files (4 sessions)

- **7a (2):** fonts kept in a `.dgd` are stored as WOFF2, and only the
  letters the report uses are kept where the font's licence allows
  subsetting. Today each style's whole font file is kept (0.5 to 2 MB a
  style).
- **7b (2):** photos are shrunk when they are added, to the largest size
  the page can show at print quality, through the image pipeline already in
  `docugrid-media` (Lanczos3 and mozjpeg for photos, oxipng for
  screenshots, vtracer for logos when asked). The original is not kept
  unless the user ticks to keep it.

The file stays a ZIP (Deflate for text, stored media, zstd Parquet), so
older builds still read files without fonts.

### Phase 8: Calc, conditional formatting and merged cells (5 sessions)

- **8a (3):** conditional formatting: colour rules (greater than, between,
  equal to, text contains, top or bottom N, above average, duplicates),
  colour scales, data bars and icon sets, managed in a rules list, carried
  to the PDF and to the Word copy, and read from and written to `.xlsx`.
- **8b (2):** merged cells (merge, merge across, merge and centre, unmerge)
  in Calc and in report tables, with the PDF tagged so a screen reader
  still finds the header of each cell; `.xlsx` round trip.

### Phases 9 and 10: Pivots (12 sessions)

**Review.** DocuGrid's pivot table builder has Filters (keep a list of
values), Rows, Columns and Values, seven summaries (count, count distinct,
sum, average, min, max, median), Group totals when there are no Column
fields, pivot charts, Edit pivot, and links between tables one step deep.
Compared with what Excel and Power BI users expect, these are missing:

1. Totals and subtotals when there are Column fields (row totals, column
   totals, both), and showing a subtotal at the top or bottom.
2. **Show values as:** share of the grand total, of the row, of the column
   or of the parent; difference from and % difference from a chosen item
   (for example last month); running total; rank. Today only steps in
   Applied Steps do some of this.
3. More summaries: standard deviation, variance, product, first and last.
4. Grouping inside the pivot: dates by year, quarter, month, week or day;
   numbers into ranges (for example 0 to 1 lakh, 1 to 5 lakh).
5. Sorting by a value (largest branch first), top or bottom N, and value
   and label filters (greater than, between, begins with, contains), not
   only a list of values to keep.
6. Calculated fields (for example Profit = Sales - Cost) and measures that
   reach through more than one link, both ways.
7. Layout: compact, outline and tabular forms, repeat row labels, a blank
   line after each group, and groups that open and close.
8. Number formats per value field, and double-click a value to see the rows
   behind it.
9. Slicers and a date timeline: buttons that filter several pivots and
   charts at once, in the app (the PDF shows the filtered result and lists
   the filters in the caption).

The plan:

- **9a (2):** totals with Column fields, subtotals at top or bottom, the
  three layout forms, repeat labels and blank lines.
- **9b (2):** Show values as (all eight kinds), and the new summaries.
- **9c (1):** date and number grouping in the builder.
- **9d (1):** sort by value, top and bottom N, value and label filters.
- **10a (2):** calculated fields, and links more than one step deep and
  both ways (closes the 4b-7d limits), with the chart dialog listing linked
  columns.
- **10b (1):** number formats per value field, open and close groups, and
  double-click to show the rows behind a value (as a new read-only view).
- **10c (2):** slicers and a timeline shared by pivots and charts, with the
  filters saved in the file and shown in the PDF caption.
- **10d (1):** agent commands and MCP tools for all of the above, Help
  pages, and the pivot pages of the guide brought up to date.

### Phases 11 and 12: Charts (11 sessions)

**Review.** DocuGrid has bar, horizontal bar, stacked bar, line, bar +
line on two axes, waterfall, pie, donut, heatmap and scatter, with a title,
data labels on or off, theme colours, live updates from tables, views and
pivots, and three widths. Compared with Excel and Power BI, these are
missing:

1. Chart types: area and stacked area, 100% stacked bar and column,
   stacked horizontal bar, line with markers, bubble, radar, histogram,
   Pareto, box plot, treemap, funnel, and a KPI card or gauge.
2. Formatting: axis titles; axis minimum, maximum, step and log scale;
   number formats on axes and labels (thousands, millions, lakh and crore,
   %, currency); legend place or none; gridlines on or off; a colour per
   series and per bar; line style and thickness; label place.
3. Analysis lines: trend line (straight or moving average), target or
   reference lines (for example a 100% ADR line), error bars.
4. Data: sort the bars by value, top N with the rest as "Other", dates on a
   real time axis, gaps shown as gaps or zero, named ranges as a source.
   The chart maker should not tick columns of words as values (a v1 known
   limit), and a chart in a file you have not trusted yet should say it may
   be out of date.
5. Small multiples: the same chart repeated for each branch or region.
6. Accessibility: each chart's numbers also written into the PDF as a
   hidden table that screen readers can read, beside the alt text.

The plan:

- **11a (2):** the formatting list (axis titles and scales, number formats
  including lakh and crore, legend, gridlines, colours per series and per
  bar, line styles, label place), in the chart dialog and the Charts panel.
- **11b (1):** the data list (sort by value, top N and Other, time axis,
  gaps, named ranges, no word columns ticked by default, "may be out of
  date" mark).
- **11c (2):** new types that `charts-rs` can draw: area, stacked area,
  100% stacked, stacked horizontal bar, line with markers, bubble, radar,
  histogram and Pareto.
- **12a (3):** new types DocuGrid draws itself, as it does sparklines:
  box plot, treemap, funnel, and a KPI card or gauge, through the same SVG
  checks.
- **12b (1):** trend lines, target and reference lines, error bars.
- **12c (1):** small multiples, and the hidden data table for screen
  readers.
- **12d (1):** agent commands and MCP tools for all of the above, Help
  pages, and the chart pages of the guide brought up to date.

### Phases 13 to 16: Typing straight onto pages, WYSIWYG (20 sessions)

Typing on the laid-out pages, as in Word, built on the same command-driven
document as today.

- **13 (5):** a 1-session speed test first (can the page layout keep up with
  typing on the owner's Windows PC?); then click on a page to place the caret in the
  right block and letter, selection across pages.
- **14 (5):** fast re-layout of only the changed page after each key, with
  the PDF engine's layout as the truth.
- **15 (5):** typing, deleting and formatting on the page, including the
  Bangla and Arabic input methods, right-to-left text and the caret in
  joined letters.
- **16 (5):** tables, columns, headers, footers and pictures edited in
  place, and a fallback to today's editor for anything the page view can't
  edit yet.

Exact line breaks, split paragraphs shown on both pages, zoom, and balanced
right-to-left columns (v1 known limits) close in these phases.

### Phase 17: PAdES digital signatures (5 sessions)

A certificate-based signature that PDF readers check, on exported PDFs and
on sign-back copies, with a timestamp, so the SHA-256 record (a v1 known
limit) becomes tamper-proof. The owner picks the certificate and the
timestamp service before this phase starts; a certificate may cost money.

- **17a (3):** sign an export and a sign-back copy (PAdES B-T), keeping
  PDF/A, checked by veraPDF and by a PAdES checker in CI.
- **17b (2):** the certificate picker from the Windows certificate store,
  the Publish panel and Review Studio steps, checking a signed PDF, and the
  `dgd` command (signing stays a people-only command).

### Phase 18: Blueprint v1 items not yet built (8 sessions)

- **18a (2):** inline sparklines in sentences (the drawing code exists in
  `docugrid-charts`; the editor node and the picker are missing).
- **18b (3):** citations and a bibliography, once the `citationberg`
  advisory noted in Phase 0 is cleared, or with a DocuGrid-made reference
  list if it is not.
- **18c (3):** DocuGrid's own spellcheck in the editor with the bundled
  dictionaries, Bangla included, in place of WebView2's checker.

### Phase 19: Templates, second version (4 sessions)

- **19a (2):** templates that hold tables, charts and live values (with
  sample data that the user replaces).
- **19b (1):** pictures in headers and footers (a logo in the running
  header), and pictures placed left, centre or right.
- **19c (1):** a list of templates to pick from in **From template**, with
  a small preview; fields that take more than one line.

### Phase 20: Known limits from v1 (6 sessions)

- **20a (2):** the SQL editor: find and replace, suggestions that match
  any part of a name, history kept in the file, Tidy up that can be undone
  and that indents nested `CASE`; a popped-out editor that sees new
  sources.
- **20b (2):** Review Studio keeps its state, more than one sign-back
  round per export, and undo of font changes.
- **20c (1):** MCP: offer a smaller set of tools for AI apps that cap
  tools; a contents page in the PDF guide.
- **20d (1):** the guide's pictures in the dark theme too, and the guide in
  Bangla.

### Phases 21 and 22: Free-layout pages (10 sessions)

A drag-and-drop canvas for brochures and covers (blueprint v2), with an
explicit reading order so the PDF stays PDF/UA.

- **21 (5):** the canvas page type: frames for text, pictures, charts and
  shapes, snapping, layers, and the reading order list.
- **22 (5):** frames that link so text flows from one to the next, export
  to PDF and Word, templates for covers and one-page flyers, and agent
  commands.

### Phase 23: Encrypted sharing with other people (8 sessions)

Blueprint Mode B: `.dgd` files encrypted for named people with
`ML-KEM-1024 + X25519`, and signed with `ML-DSA-87 + Ed25519`. Passes the
full Security-First review before any code.

- **23a (3):** keys: making, storing (Windows protected storage), exporting
  a public key, and a contacts list.
- **23b (3):** encrypt for several people, open as one of them, sign and
  check who signed.
- **23c (2):** tamper and red-team tests, the Security and trust pages of
  the guide, and agent rules (agents never see keys).

### Phase 24: Editable charts in Word, PDF layers from Typst (5 sessions)

- **24a (3):** charts in the Word copy as real Word charts that can be
  edited, for every type Word has; the rest stay pictures.
- **24b (2):** PDF layers written by the PDF engine itself (patched
  `krilla`) instead of the `lopdf` pass after export.

### Phase 25: Sign-back on any PDF (4 sessions)

Lining up a signed scan of a PDF that DocuGrid did not make (no corner
marks), using the page's own content to line up, with clear warnings that
the check is weaker.

### Phase 26: Security, installer and code signing (5 sessions)

- **26a (2):** the data worker in a "less privileged" AppContainer (LPAC).
- **26b (2):** an installer (per user, no admin rights) that also removes
  the AppContainer profiles on uninstall; the portable zip stays.
- **26c (1):** code signing in CI (for example Azure Trusted Signing), so
  SmartScreen and company antivirus trust the app. Needs a paid signing
  account; the owner decides before this part.

## v3 (planned, not scheduled)

- **Track changes (about 6 sessions):** editorial tracked changes and
  comments that are accepted or rejected, kept apart from data refreshes.
- **Live database links and data change tracking (about 9 sessions):**
  PostgreSQL and SQLite sources, and snapshots that show how the numbers
  changed between two refreshes. Live database links break today's rule
  that the data engine has no network, so they need a full security review
  and a new design for the sandbox before any code.
