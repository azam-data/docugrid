# DocuGrid roadmap: v2 and v3

This file is the agreed plan for the work after v1.0. The v1 plan and its
history stay in [roadmap.md](roadmap.md). As in v1, each part is one pull
request, and each part starts only on the owner's go.

Last updated: 2026-12-21 (Phase MD, several documents in one file, added
on the owner's request).

## How the sizes are counted

A **session** is the same unit as the blueprint's 56-session plan for v1,
which was built in about 41 pull requests. Parts are kept small so that each
fits a day's usage limit. The numbers are estimates; a part that turns out
bigger is split, as in v1.

## Totals

| | Phases | Sessions |
|---|---|---|
| **v2** | 21 (Phases 7 to 26, and MD) | about 113 |
| **v3** (planned, not scheduled) | 2 | about 15 |

| Group, in build order | Phases | Sessions |
|---|---|---|
| Typing straight onto pages (WYSIWYG) | 4 (7 to 10) | 20 |
| Blueprint v1 items not yet built | 1 (11) | 8 |
| Templates, second version | 1 (12) | 4 |
| Several documents in one file | 1 (MD) | 6 |
| Known limits from v1 | 1 (13) | 5 |
| Free-layout pages (brochures and covers) | 2 (14, 15) | 10 |
| Sign-back on any PDF | 1 (16) | 4 |
| Smaller files | 1 (17) | 4 |
| Pivots: the full review below | 2 (18, 19) | 12 |
| Charts: the full review below | 2 (20, 21) | 11 |
| Calc: conditional formatting and merged cells | 1 (22) | 5 |
| PAdES digital signatures | 1 (23) | 5 |
| Encrypted sharing with other people | 1 (24) | 8 |
| Editable charts in Word, PDF layers from Typst | 1 (25) | 5 |
| Security, installer, code signing and guide | 1 (26) | 6 |
| **v2 in all** | **21** | **113** |

## Order

The phases are numbered in the order they are built (the owner's order,
2026-12-19). Typing straight onto pages comes first, so every later feature
is built for the page editor from the start rather than added to it
afterwards. Phase MD (several documents in one file) comes right after
the templates, so a new document can start from a template, and before the
free-layout pages and sign-back, so both are built knowing which document
is open. It has a letter instead of a number so the phases after it keep
their numbers. The free-layout pages build on that work. Pivots come before
charts, because many charts read a pivot, and the Word charts come after
both. Security, the installer and code signing come last, just before the
v2 release, with the translated guide.

Two parts reach back to earlier phases: charts and pivots made in phases
18 to 21 also join the template format (parts 19d and 21d), and merged
cells (22b) are made to work in the page editor.

### Phases 7 to 10: Typing straight onto pages, WYSIWYG (20 sessions)

Typing on the laid-out pages, as in Word, built on the same command-driven
document as today.

- **7 (5):** a 1-session speed test first (can the page layout keep up
  with typing on the owner's Windows PC?); then click on a page to place
  the caret in the right block and letter, selection across pages.
  Part 7-1, the speed test, is done: about 34 ms a key on a 33-page report
  on the build machine ([phase-7-1.md](phase-7-1.md)); the owner's PC
  check is in [phase-7-manual-checks.md](phase-7-manual-checks.md).
  Part 7-2, a click to the right block and letter and selection across
  pages, is done in the layout engine ([phase-7-2.md](phase-7-2.md)).
  Part 7-3 puts it in the app: the window opens on the laid-out pages,
  with a blinking caret and selection across pages, and the classic
  editor under View ([phase-7-3.md](phase-7-3.md)). Part 7-4 adds the
  keyboard: arrow keys, Home and End (Ctrl for the report's ends), Shift
  to select, Ctrl+A and Ctrl+C ([phase-7-4.md](phase-7-4.md)). Part 7-5
  closes the phase: Ctrl with the arrows steps a word, Page Up and Page
  Down move the caret a page, and the down arrow goes from a column's
  bottom to the next column's top ([phase-7-5.md](phase-7-5.md)).
- **8 (5):** fast re-layout of only the changed page after each key, with
  the PDF engine's layout as the truth. Typing on a 108-page report took
  about 117 ms a key in Phase 7: the layout ran three times a key (Typst
  starts each layout knowing nothing of the last), the whole report's
  markup was read again, and every page was laid out again. The five
  parts take these in turn:
  - 8-1 (done): each key's layout starts from what the one before found,
    so a key takes one pass instead of three ([phase-8-1.md](phase-8-1.md)).
  - 8-2 (done): only the changed section's markup is read again (each
    section in a file of its own) ([phase-8-2.md](phase-8-2.md)).
  - 8-3 (done): only the key's section is laid out again (each section a
    piece of its own, cut where a page starts anyway); the other sections'
    pages are kept while their page numbers and counters hold
    ([phase-8-3.md](phase-8-3.md)).
  - 8-4 (done): when typing pauses, the report is laid out from nothing in
    the background and swapped in if anything differs; a memory limit for
    the kept layout ([phase-8-4.md](phase-8-4.md)).
  - 8-5: the speed test through the render worker on 100- and 300-page
    reports, and a fix it showed ([phase-8-5.md](phase-8-5.md)), then the
    phase's full check
    ([phase-8-manual-checks.md](phase-8-manual-checks.md)).
- **9 (5):** typing, deleting and formatting on the page, including the
  Bangla and Arabic input methods, right-to-left text and the caret in
  joined letters ([phase-9-notes.md](phase-9-notes.md)):
  - 9-1 (done): letters, Backspace, Delete and typing over a selection in
    paragraphs and headings ([phase-9-1.md](phase-9-1.md)).
  - 9-2 (done): Enter and Shift+Enter, empty lines with a caret, undo
    and redo, cut and paste on the pages ([phase-9-2.md](phase-9-2.md)).
  - 9-3 (done): formatting on the pages (bold, italic, underline, style,
    font, size); typing in list items and captions.
  - 9-4 (done): the Bangla and Arabic input methods; the caret and
    Backspace in joined letters.
  - 9-5 (done): right-to-left and mixed lines (arrows, clicks, the caret
    where directions meet) and the speed test. The phase's full check
    ([phase-9-manual-checks.md](phase-9-manual-checks.md)) runs together
    with Phase 10's, after Phase 10.
- **10 (5):** tables, columns, headers, footers and pictures edited in
  place, and a fallback to today's editor for anything the page view can't
  edit yet ([phase-10-notes.md](phase-10-notes.md)):
  - 10-1 (done): typing in table cells (a box over the cell sets the Calc
    cell; Tab, Enter, Delete, undo) ([phase-10-1.md](phase-10-1.md)).
  - 10-2: table rows and columns from a right-click menu; the Home tab's
    insert buttons at the page caret.
  - 10-3: running headers and footers edited in place.
  - 10-4: pictures and charts selected, resized and deleted on the pages;
    zoom.
  - 10-5: balanced right-to-left columns; a clean fallback for what the
    pages can't edit; speed test; the one full check with Phase 9's and
    Phase 10's manual lists
    ([phase-10-manual-checks.md](phase-10-manual-checks.md)).

Exact line breaks, split paragraphs shown on both pages, zoom, and balanced
right-to-left columns (v1 known limits) close in these phases.

### Phase 11: Blueprint v1 items not yet built (8 sessions)

- **11a (2):** inline sparklines in sentences (the drawing code exists in
  `docugrid-charts`; the editor node and the picker are missing).
- **11b (3):** citations and a bibliography, once the `citationberg`
  advisory noted in Phase 0 is cleared, or with a DocuGrid-made reference
  list if it is not.
- **11c (3):** DocuGrid's own spellcheck in the page editor with the bundled
  dictionaries, Bangla included, in place of WebView2's checker.

### Phase 12: Templates, second version (4 sessions)

- **12a (2):** templates that hold tables, charts and live values (with
  sample data that the user replaces), with the chart and pivot options of
  the time; later options join in 19d and 21d.
- **12b (1):** pictures in headers and footers (a logo in the running
  header), and pictures placed left, centre or right.
- **12c (1):** a list of templates to pick from in **From template**, with
  a small preview; fields that take more than one line.

### Phase MD: Several documents in one file (6 sessions)

The owner's idea (2026-12-21). Like sheets in Calc, a `.dgd` holds several
documents under the Documents panel. They share the file's data (tables,
views, pivots, Calc), but each keeps its own text and formatting. Documents
sit in named groups, such as Quarterly report, Monthly report, Daily report
or Board memo, and a group can be exported or printed as one.

Decisions (owner, 2026-12-21):

1. Each document has its own settings, such as the period ("Q4 2026"), so a
   monthly and a quarterly report made from the same data show different
   numbers.
2. A group's combined export offers both: page numbers and contents that
   restart in each document (the default), or that run on through the
   whole group. An optional cover and contents for the group.
3. A combined export gets one sign-back mark and one hash for the whole
   bundle.
4. One shared house style for the file, with changes per document on top.
5. A document sits in one group, like a file in a folder. To have it in
   two groups, the user duplicates it.
6. A file saved before this phase opens as one document in a default
   group, so nothing breaks.
7. Only the open document is laid out; the others wait until export, so
   Phase 8's typing speed holds.

The plan:

- **MD-1 (1):** the file format: a list of documents and groups in the
  package, each document's text in a part of its own, and old files opened
  as one document in the default group. The package checks and the
  red-team tests learn the new parts.
- **MD-2 (1):** document settings that live values, tables, charts and
  pivots read (for example a period that a view filters on), so the same
  view gives each document its own numbers.
- **MD-3 (1):** the Documents panel: groups, add, rename, duplicate,
  delete, move between groups, and a new document from a template;
  opening a document lays out only that one, and the kept layout of
  Phase 8 is held per document.
- **MD-4 (1):** per-document style changes on top of the house style, in
  the style dialog and the Word copy.
- **MD-5 (1):** export and print a group as one PDF (and Word), with page
  numbers and contents that restart (default) or run on, an optional
  group cover and contents, and one sign-back mark for the bundle.
- **MD-6 (1):** agent commands and MCP tools for documents and groups,
  Help pages, the guide, and the phase's full check.

Risks found in the code (2026-12-21), which put the estimate at 6 rather
than 4:

- The package today holds exactly one `document.json`, and the red-team
  tests treat a second document part as an attack. MD-1 changes the
  package layout, so it raises the package format version; builds from
  before this phase will refuse the new files with a clear message rather
  than open them wrongly.
- The document has no settings of its own today: a live value reads a
  table straight (`Capital[TierTotal]`), and each view is worked out once
  for the whole file. Per-document settings mean a view that reads a
  setting is worked out once per document, which is why MD-2 is a session
  of its own.
- Comments are kept on the whole document today; they move with each
  document in MD-1.

### Phase 13: Known limits from v1 (5 sessions)

- **13a (2):** the SQL editor: find and replace, suggestions that match
  any part of a name, history kept in the file, Tidy up that can be undone
  and that indents nested `CASE`; a popped-out editor that sees new
  sources.
- **13b (2):** Review Studio keeps its state, more than one sign-back
  round per export, and undo of font changes.
- **13c (1):** MCP: offer a smaller set of tools for AI apps that cap
  tools; a contents page in the PDF guide; the app remembers the
  editor chosen under View (pages or classic) between runs.

### Phases 14 and 15: Free-layout pages (10 sessions)

A drag-and-drop canvas for brochures and covers (blueprint v2), with an
explicit reading order so the PDF stays PDF/UA.

- **14 (5):** the canvas page type: frames for text, pictures, charts and
  shapes, snapping, layers, and the reading order list.
- **15 (5):** frames that link so text flows from one to the next, export
  to PDF and Word, templates for covers and one-page flyers, and agent
  commands.

### Phase 16: Sign-back on any PDF (4 sessions)

Lining up a signed scan of a PDF that DocuGrid did not make (no corner
marks), using the page's own content to line up, with clear warnings that
the check is weaker.

### Phase 17: Smaller files (4 sessions)

- **17a (2):** fonts kept in a `.dgd` are stored as WOFF2, and only the
  letters the report uses are kept where the font's licence allows
  subsetting. Today each style's whole font file is kept (0.5 to 2 MB a
  style).
- **17b (2):** photos are shrunk when they are added, to the largest size
  the page can show at print quality, through the image pipeline already in
  `docugrid-media` (Lanczos3 and mozjpeg for photos, oxipng for
  screenshots, vtracer for logos when asked). The original is not kept
  unless the user ticks to keep it.

The file stays a ZIP (Deflate for text, stored media, zstd Parquet), so
older builds still read files without fonts.

### Phases 18 and 19: Pivots (12 sessions)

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

- **18a (2):** totals with Column fields, subtotals at top or bottom, the
  three layout forms, repeat labels and blank lines.
- **18b (2):** Show values as (all eight kinds), and the new summaries.
- **18c (1):** date and number grouping in the builder.
- **18d (1):** sort by value, top and bottom N, value and label filters.
- **19a (2):** calculated fields, and links more than one step deep and
  both ways (closes the 4b-7d limits), with the chart dialog listing linked
  columns.
- **19b (1):** number formats per value field, open and close groups, and
  double-click to show the rows behind a value (as a new read-only view).
- **19c (2):** slicers and a timeline shared by pivots and charts, with the
  filters saved in the file and shown in the PDF caption.
- **19d (1):** agent commands, MCP tools and the template format for all
  of the above, Help
  pages, and the pivot pages of the guide brought up to date.

### Phases 20 and 21: Charts (11 sessions)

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

- **20a (2):** the formatting list (axis titles and scales, number formats
  including lakh and crore, legend, gridlines, colours per series and per
  bar, line styles, label place), in the chart dialog and the Charts panel.
- **20b (1):** the data list (sort by value, top N and Other, time axis,
  gaps, named ranges, no word columns ticked by default, "may be out of
  date" mark).
- **20c (2):** new types that `charts-rs` can draw: area, stacked area,
  100% stacked, stacked horizontal bar, line with markers, bubble, radar,
  histogram and Pareto.
- **21a (3):** new types DocuGrid draws itself, as it does sparklines:
  box plot, treemap, funnel, and a KPI card or gauge, through the same SVG
  checks.
- **21b (1):** trend lines, target and reference lines, error bars.
- **21c (1):** small multiples, and the hidden data table for screen
  readers.
- **21d (1):** agent commands, MCP tools and the template format for all
  of the above, Help
  pages, and the chart pages of the guide brought up to date.

### Phase 22: Calc, conditional formatting and merged cells (5 sessions)

- **22a (3):** conditional formatting: colour rules (greater than, between,
  equal to, text contains, top or bottom N, above average, duplicates),
  colour scales, data bars and icon sets, managed in a rules list, carried
  to the PDF and to the Word copy, and read from and written to `.xlsx`.
- **22b (2):** merged cells (merge, merge across, merge and centre, unmerge)
  in Calc and in report tables (in the page editor too), with the PDF
  tagged so a screen reader
  still finds the header of each cell; `.xlsx` round trip.

### Phase 23: PAdES digital signatures (5 sessions)

A certificate-based signature that PDF readers check, on exported PDFs and
on sign-back copies, with a timestamp, so the SHA-256 record (a v1 known
limit) becomes tamper-proof. The owner picks the certificate and the
timestamp service before this phase starts; a certificate may cost money.

- **23a (3):** sign an export and a sign-back copy (PAdES B-T), keeping
  PDF/A, checked by veraPDF and by a PAdES checker in CI.
- **23b (2):** the certificate picker from the Windows certificate store,
  the Publish panel and Review Studio steps, checking a signed PDF, and the
  `dgd` command (signing stays a people-only command).

### Phase 24: Encrypted sharing with other people (8 sessions)

Blueprint Mode B: `.dgd` files encrypted for named people with
`ML-KEM-1024 + X25519`, and signed with `ML-DSA-87 + Ed25519`. Passes the
full Security-First review before any code.

- **24a (3):** keys: making, storing (Windows protected storage), exporting
  a public key, and a contacts list.
- **24b (3):** encrypt for several people, open as one of them, sign and
  check who signed.
- **24c (2):** tamper and red-team tests, the Security and trust pages of
  the guide, and agent rules (agents never see keys).

### Phase 25: Editable charts in Word, PDF layers from Typst (5 sessions)

- **25a (3):** charts in the Word copy as real Word charts that can be
  edited, for every type Word has; the rest stay pictures.
- **25b (2):** PDF layers written by the PDF engine itself (patched
  `krilla`) instead of the `lopdf` pass after export.

### Phase 26: Security, installer, code signing and guide (6 sessions)

- **26a (2):** the data worker in a "less privileged" AppContainer (LPAC).
- **26b (2):** an installer (per user, no admin rights) that also removes
  the AppContainer profiles on uninstall; the portable zip stays.
- **26c (1):** code signing in CI (for example Azure Trusted Signing), so
  SmartScreen and company antivirus trust the app. Needs a paid signing
  account; the owner decides before this part.
- **26d (1):** the guide's pictures in the dark theme too, and the guide
  in Bangla, done last so the pages it translates are final.

## v3 (planned, not scheduled)

- **Track changes (about 6 sessions):** editorial tracked changes and
  comments that are accepted or rejected, kept apart from data refreshes.
- **Live database links and data change tracking (about 9 sessions):**
  PostgreSQL and SQLite sources, and snapshots that show how the numbers
  changed between two refreshes. Live database links break today's rule
  that the data engine has no network, so they need a full security review
  and a new design for the sandbox before any code.
