# Phase WP notes (for the next session)

Read this first instead of exploring the code. Keep it short; update it at
the end of each session. Plan: `roadmap-v2.md`, Phase WP (word processor
basics, 12 sessions). `phase-11-notes.md` covers the phase before, and how
to install the tools on a new cloud machine.

## How this phase is built

- One branch, `phase-wp`, made from `main` on 2026-12-24. Each session is a
  new thread: start from the branch's newest commit, read this file, do your
  part, run quick local tests for what you touched, commit, push, and add to
  this file and `phase-wp-manual-checks.md`.
- No pull request until session 12: it opens the one PR, runs the full
  checks, fixes, merges, and brings the guide pages (`docs/guide`) up to
  date.
- Packages: the owner said yes on 2026-12-24 to the project's listed npm and
  Rust packages, jsdom and the Rust compiler, on the cloud machine, for this
  phase and the later v2 ones. A package the project doesn't list yet needs
  a yes of its own.
- A first build of the crates and their tests takes about 15 minutes on a
  new machine: run it in the background while you write. Set
  `CARGO_INCREMENTAL=0`.

## The twelve sessions

1. **WP-1a, Page setup:** margins, binding margin, paper and custom sizes,
   orientation, page number style, contents lists, a new master page made
   from one. (Done.)
2. **WP-1b, headers and footers:** a different first page, odd and even
   pages (and margins that mirror with them), an automatic date, pictures
   (a logo); pictures in the text placed left, centre or right. (Done.)
3. **WP-1c, the page's look:** watermark of text or a picture, page
   background, page borders, bleed and crop marks as a Publish preset. (Done.)
4. **WP-2a, spacing:** space before and after, line spacing, indents, from
   the Home tab. (Done.)
5. **WP-2b, tabs and flow:** tab stops with leaders, the ruler, keep with
   next, keep together, start on a new page, no single lines. (Done.)
6. **WP-2c:** paragraph borders and shading, a divider line, line numbers,
   hyphenation. (Done.)
7. **WP-3a, characters:** superscript, subscript, letter spacing, small
   caps, a large first letter, the symbol picker. (Done.)
8. **WP-3b, notes:** endnotes, and Insert buttons for footnotes, endnotes,
   cross-references and contents lists anywhere. (Done.)
9. **WP-4a, table looks:** border styles, text colour, vertical alignment.
   (Done.)
10. **WP-4b, merged cells:** in Calc, reports, the tagged PDF, Word, `.xlsx`.
    (Done.)
11. **WP-5a, safety:** autosave, recovery copies, document details.
    (Done.)
12. **WP-5b, versions:** version history, comparing two; the phase's end. (Done.)

## Page setup (session 1)

- **In the file** (`theme.json`, `docugrid-typeset/src/theme.rs`): `paper`
  can be `{ "custom": { "width_mm", "height_mm" } }` (upright, 50 to 558 mm;
  the orientation turns it), and a Master Page has `binding: { width_mm,
  side }` (`left`, `right`, `top`; left out when 0). An older DocuGrid
  refuses a report that has either; others open as before.
- `MasterPage::page_margins()` is the margins as laid out, binding added;
  `margins` is what the user set. **Anything that lays out or draws uses
  `page_margins()` and `page_size_mm()`**, never `margins` and `paper`.
  `validate_page` keeps at least 30 mm for text each way.
- With the binding at the top, `header-ascent` is set so that the header
  stays out of it.
- **Word:** the binding is Word's own gutter (`w:gutter`, with
  `<w:rtlGutter/>` for the right); at the top it is added to the margin.
- **Core:** `theme_ops.rs`. Request `set_page_setup { master_page, setup,
  new_name?, section? }` → the document; `setup` is `ipc::PageSetup`, each
  field optional (left out stays as it is), so later sessions can add
  theirs there. `page_looks[key].setup` in the state has all of it.
- **Undo:** changes to the theme (page setup, headers and footers, the
  document font) are now steps of the report's undo. `ThemeHistory` keeps
  the theme before each, placed by `History::position()`; `undo` and `redo`
  ask it first. Change the theme only through `change_theme`, which can take
  a document edit into the same step (a section put on a new page). The
  page editor's own undo for headers is gone (`sideUndo` is for table cells
  only).
- **UI:** `pagesetup.js` (Layout > Page setup), `pagesetupmodel.js` (unit
  tested). It works on the master page of the caret's section
  (`pagesText.section()`, `sectionHere()`). New store event
  `theme-changed`: the pages are laid out again.
- **Agents:** `set_page_setup` (Change; in the MCP instructions). Template
  guide: `paper`, `binding`.
- **Known limits:** a master page can't be deleted (undo takes back a new
  one); a wide table turned on its side keeps the
  page's margins; the text columns of a master page itself are not in the
  window (Layout > Columns sets a section's).
- **Tests:** ast `undo_redo_limit_and_coalescing`, typeset
  `custom_paper_and_a_binding_margin`, docx
  `a_custom_page_with_a_binding_margin`, core `theme_ops.rs` and
  `tests/session.rs` (`page_setup_changes_a_master_page_or_makes_a_new_one`,
  `theme_changes_undo_in_order_with_the_text`), unit
  `pagesetupmodel.test.mjs`, e2e `pagesetup.spec.mjs`.
- **Checked on the cloud machine:** all of those but the e2e test; in jsdom,
  both editors, the whole window, undo and a header changed on the pages
  (`driver.mjs`, `pagesetup.mjs` in the project folder's `.task-notes`); a
  PDF and a Word copy looked at as pictures (custom landscape page bound at
  the top, A4 bound at the right). Not run: e2e, the Windows app, how the
  window looks, the speed test (nothing here runs on a key). The three pivot
  and relationship tests in core need the data engine, as before.

## Headers and footers (session 2)

- **In the file** (`theme.rs`, all left out when not used): a Master Page has
  `first_page` and `even_pages` (`RunningPair { header, footer }`) and
  `mirror_margins`. New parts of a running line: `date { style }`
  (`DateStyle::write`, and `word()` for Word's field) and `picture { asset,
  height_mm }`. Image and chart blocks have `place` (`Placement`: left,
  center, right). An older DocuGrid refuses a report that has any of them.
- **Go through `mp.all_running()`** for anything that looks at every header
  and footer (validation, find, stored pictures, templates), never `header`
  and `footer` alone. `theme_ops::theme_pictures` is what keeps a logo in the
  saved file.
- **Even pages** are the 2nd, 4th … of the PDF, whatever numbers they show, so
  that they match the sheets of a report printed on both sides. With
  mirrored margins `left` is the inside and `right` the outside margin;
  `page_margins()` is an odd page's, `even_page_margins()` an even one's.
  Bound at the right, odd pages have the inside margin at the right.
- **Which page is even**, in the three ways a report is laid out: whole,
  Typst knows; in pieces, `chunks.rs` writes `dg-before` (pages before the
  piece, 0 or 1) in; live, `warm.rs` lays a section that starts on an even
  page out as bound on the other side (`Root::facing`, `starts_on_even`).
  `tests/facing.rs` checks that all three give the same pages. **Session 3:**
  a page border or band that depends on the side needs the same: use
  `calc.even(here().page() + dg-before)`, as `dg-pick` and `dg-col-rules` do.
- `dg-pick` (compile.rs) picks the header of a page; a section with
  `first_page` starts with a `<dg-first>` mark.
- **The date** comes from `DocumentData::today()` (the PC's own day, with
  `chrono`, which was in the build already). Tests give a day of their own.
- **A picture** in a header is at most 70% of its margin tall and as wide as
  the text (`running_picture_width_mm`).
- **Word:** headers of the types `default`, `even`, `first`; `mirrorMargins`
  and `evenAndOddHeaders` are settings of the whole file there, and Word goes
  by the page number shown: `warn_facing_pages` says so when it matters. A
  header part has relations of its own for its pictures. Figure captions now
  stand with their picture (they were always at the left).
- **Core:** `set_running` has `pages` (`other`, `first`, `even`; left out:
  `other`). Page setup has `different_first` (starts empty), `different_even`
  (starts as the others' mirror image) and `mirror_margins`.
- **UI:** `pageedit.js` `openRunningBox` (fields, date list, `{picture 1}`
  with a height box; `pagemath.js` turns them into parts and back),
  `runningPages`/`runningOf` in `pagelook.js`; Left, Centre and Right over a
  selected picture or chart (`placeButtons`), and a list in the classic
  editor's frame.
- **Known limits:** the classic editor draws every page with an odd page's
  margins; turning "Different" off drops those headers (undo brings them
  back); a first page's box can be missed when the page before it has no text
  at all (it opens as the other pages'); a picture has no text beside it
  until Phase 14; a Bangla date in Word is plain text.
- **Checked on the cloud machine:** typeset, docx, core, cli, vault and ast
  tests, unit tests, clippy; both editors in jsdom (`headers.mjs` in the
  project folder's `.task-notes`); a PDF and a Word copy looked at as
  pictures. Not run: e2e, the Windows app, the typing speed (a header does no
  work on a key; the layout still settles in one pass, which `facing.rs`
  checks). `target` grew to 57 GB: delete old test programs in
  `target/debug/deps` when the disk fills.

## The page's look (session 3)

- **In the file** (`theme/look.rs`; all left out when not used): a Master
  Page has `background` (`color`, `picture`, `band`) and `border` (`edges`,
  `style`, `width_pt`, `color`, `distance_mm`); `watermark` can have a
  `picture` in place of `text`, a `size_pt` and `straight`. An older DocuGrid
  refuses a report that has any of them. `edge` `left` is the bound edge with
  mirrored margins: `MasterPage::odd_edge` gives the real edge of an odd page
  and `Edge::facing` the even page's. `unbound_margins()` are the margins
  without the binding.
- **PDF** (`compile/page_look.rs`): all of it goes into the page's
  `background`, with the lines between page columns, as `pdf.artifact(kind:
  "watermark")`, which puts it on the Master Pages layer. What depends on the
  side goes through `by_side`. Pictures are faded by `faded_picture` (typeset)
  and `fade` (media): a photo is mixed with the page colour and stays a JPEG,
  others become PNGs that can be seen through.
- **`MasterPage::look_pictures`** names its pictures; `theme_pictures` in core
  has them, so they stay in the saved file.
- **Print shop** (`ExportPreset::PrintShop`, request value `print_shop`): the
  compiler adds Typst's `bleed` of `BLEED_MM`; Typst sizes `background` with
  the bleed and writes a `/TrimBox`; `on_paper` moves in what is measured from
  the paper's edge. `trim.rs` draws the crop marks on every page that has a
  `/TrimBox`, last of all, and enlarges the `/MediaBox`. No sign-back marks.
- **Word** (`page_look.rs` in docx): borders are `w:pgBorders`; the rest is
  VML shapes in the headers, as Word's own watermark is. A page with any gets
  a header part even when its header is empty.
- **Core:** `set_page_setup` also takes `watermark`, `background` and `border`
  (nothing in it takes it away), and `all_pages`, a second `setup` for every
  Master Page, in the same undo step.
- **UI:** `pagedesign.js` (Layout > Page design), `pagedesignmodel.js`; the
  form fields it shares with Page setup are in `pageform.js`, and
  `sendSetup`/`setupTarget` in `pagesetup.js`. `assets.js` gives stored
  pictures' addresses. `behindBoxes` in `pagelook.js` is the classic editor's
  drawing.
- **Known limits:** the words of a watermark are laid out by Word at a guessed
  width; Word draws one border for odd and even pages and no further than
  11 mm from the paper's edge or the text (a warning says so); the colours
  of the print shop's PDF stay RGB, and links between the pieces of a long
  report land 3 mm off in it; the classic editor draws a section as one long
  sheet, so a photo covers all of it and a bottom band is at its end; the
  design is the same on every page of a Master Page (no first page of its
  own: use another Master Page).
- **Checked on the cloud machine:** typeset (`tests/look.rs`, `facing.rs` with a band and
  a border), docx, core, cli and media tests, unit tests, clippy; both editors
  in jsdom (`design.mjs` in the project folder's `.task-notes`); the PDFs, the
  print shop's too, and a Word copy looked at as pictures (`LOOK_DIR=/tmp/x`
  makes `look.rs` and the docx test write them). Not run: e2e
  (`pagedesign.spec.mjs`), the Windows app, real Word, veraPDF on a print shop
  PDF, typing speed with a photo behind the text (the photo is in each page
  picture that a key redraws). Found on the way: a watermark was on the PDF's
  Text layer, as Typst writes a page's background as one `/Background`
  artifact; `layers.rs` now puts that on the Master Pages layer.
- Running one crate's tests alone (`-p docugrid-typeset`) builds everything
  again with other features: name typeset, media and docx together.

## Spacing and indents (session 4)

- **In the file:** a paragraph, heading or list block has `format`
  (`ParagraphFormat`, `docugrid-ast/src/format.rs`; left out when all is
  automatic): `space_before_pt`, `space_after_pt`, `line_percent` (100 is the
  report's own), `indent_start_tenths_mm`, `indent_end_tenths_mm` (start is
  the right side for right-to-left text) and `first_line_tenths_mm` (negative:
  hanging). An older DocuGrid refuses a report that has one. **Session 5's tab
  stops and page flow, and session 6's borders, belong in the same struct**,
  as do the own styles of Phase 12. `check_format` refuses it on other blocks.
- `Block::is_rtl()` is the one test of a block's direction, and
  `ParagraphFormat::indents()` gives the indents in mm for a column's width,
  made smaller where fewer than 15 mm would be left for the text.
- **Command:** `set_block_format { block, format }` for agents; the editors
  send `replace_block`, as for the rest.
- **PDF** (`compile/spacing.rs`; the top of the file says how the space is
  counted): `gap` writes the space between two blocks as weak `#v`, only where
  one of them sets something; between two, the larger holds, as in Word.
  After a page break and at a section's start the space above holds; at the
  top of a page that the text ran on to, it falls away. A paragraph's own
  settings are arguments of `#par`: justifying was a `#set` that went on into
  the paragraphs after it, which is mended.
- **Word:** `layout_props` adds the indents to what the style or list level
  has (`Own`); `para_props` now writes the properties in the schema's order.
  The copy's normal line spacing was 1.65 lines and is now single, as in the
  PDF (`word_line`).
- **UI:** `paragraph.js` (buttons, menu and window on Home > Paragraph),
  `paragraphmodel.js` (unit tested; `formatCss` is the classic editor's look).
  The node attribute is `format`; `keptAttrs` in `schema.js` is what a block
  keeps when it becomes another kind. The window changes only what was
  touched, so paragraphs that differ stay different in the rest. Enter at a
  paragraph's end, the format painter and copying inside DocuGrid keep it.
- **Agents:** the MCP instructions and the template guide have it.
- **Known limits:** a list is spaced as a whole, not item by item; a paste
  from Word or the web doesn't bring its spacing; Enter keeps the spacing but,
  as before, not the alignment; no space or indents for tables, charts,
  pictures and equations.
- **Checked on the cloud machine:** ast, typeset (`tests/spacing.rs`: whole,
  in pieces and live), media, docx, core and cli tests, unit tests, clippy;
  both editors in jsdom (`paragraph.mjs` in the project folder's
  `.task-notes`); a PDF and a Word copy (in LibreOffice) looked at as
  pictures. Not run: e2e (`paragraph.spec.mjs`), the Windows app, real Word,
  the typing speed (a block with no `format` adds nothing to the markup).
  In core's `tests/session.rs`, the three tests that need the data engine and
  `only_the_font_styles_used_are_kept` fail here, as before.
- `dgd run` exports a PDF from the command line once
  `cargo build -p docugrid-renderworker` has put the worker beside it: a quick
  way to look at pages.

## Tab stops and page flow (session 5)

- **In the file** (`format.rs`, all left out when not used): `tabs`
  (`TabStop { at_tenths_mm, align: start|center|end|decimal, leader:
  none|dots|dashes|line }`, at most 20, in order, from the column's start,
  not the indent; paragraphs only), `keep_with_next`, `keep_together`,
  `page_break_before`, `allow_lone_lines` (Word's widow control off; left
  out, Typst's own costs keep single lines away). `ParagraphFormat` is no
  longer `Copy` (it has a `Vec`): use `.clone()`.
- **PDF** (`compile/spacing.rs`, the doc of `TAB_FN` says how): Typst has no
  tab stops. A paragraph whose text has a tab gets `dg-tab-here` (its
  stops), marks at its start and end, and its text **cut after each tab**
  (and before each `.` with a decimal stop) by `Ctx::tabbed_text`; after a
  tab comes `TAB_MARK`, a `context` that works the room out from the
  previous pass's mark positions. It settles in 2 or 3 passes whatever the
  number of tabs on a line. A paragraph with no tab gets nothing new.
  **Don't use a text show rule for this:** Typst then counts the glyph
  offsets after the cut from the cut, and clicks land wrongly.
- **Text map:** a run now has `from` (where it starts in its text; 0 but
  for those pieces). `TextMap::caret`, `pos` and `stretches` go through it;
  the rest of the live code works in run offsets as before. Where two
  pieces meet, `pos` gives the later one (the caret after a tab's room).
  `runs` in `Ctx` is `(place, len, from)`.
- **Flow:** `Ctx::flow` wraps the block in `#block(sticky:, breakable:)`
  and `text(costs:)`; `gap` writes `#pagebreak(weak: true)` for a page
  break before (not in page columns, where it can't be: a known limit).
- **Word:** `flow_props` and `tab_props` in docx (`para_props` now takes the
  block's `Own`, `None` for the bibliography and index); a list kept
  together has `keepNext` on all but its last paragraph. A tab is
  `<w:tab/>` in the run. The copy's defaults now have `widowControl`, as the
  PDF has.
- **UI:** `ruler.js` (over the caret's page, `pagesRuler.caretPage()` in
  pageedit, redrawn 150 ms after `caret-drawn`; View > Ruler, kept in
  `localStorage`), the Tab key types a tab in a paragraph (both editors),
  the Paragraph window has **Page flow** ticks and a **Tab stops** list
  (`tabEditor` in paragraph.js; model in `paragraphmodel.js`: `cleanTabs`,
  `addTab`, `moveTab`, `removeTab`, `rulerPlace`, `tabsFromRows`).
- **Known limits:** tabs in headings and list items are plain spaces (no
  stops: a heading's text is also copied into the contents list, where the
  marks would be counted twice); the classic editor shows a tab at Word's
  12.7 mm stops only; a page break before is not done in page columns;
  the ruler shows the margins of an odd page or a mirrored even one, not a
  column of a page with columns; RTL tab stops in Word not checked.
- **Checked on the cloud machine:** ast, typeset (`tests/spacing.rs`: tab
  stops of each kind with dots, Word's stops, a click after a tab in the
  live layout, keep together and a new page), docx (`tab_stops_and_page_
  flow_are_words_own`), the other typeset tests, unit tests, clippy; both
  editors in jsdom (`tabs.mjs` in the project folder's `.task-notes`: Tab,
  the window, the ruler's click and View > Ruler; session 4's
  `paragraph.mjs` still passes). In the pages a Tab in a heading types a
  tab too; the classic editor leaves Tab to the browser there. Not
  run: e2e, the Windows app, real Word, the typing speed (a paragraph with
  no tab adds nothing to the markup; one with tabs takes a layout pass more
  when it moves).

## Borders, shading, line numbers and hyphenation (session 6)

- **In the file** (all left out when not used): `ParagraphFormat` has
  `border` (`ParagraphBorder { top, bottom, start, end, style:
  solid|dashed|dotted|double, width_tenths_pt 2-60, color?, padding_tenths_mm
  0-100 }`; `color` left out is the text's), `shading` (`#RRGGBB`),
  `no_line_numbers` and `no_hyphenation`, on paragraphs, headings and lists.
  **A divider line is an empty paragraph whose border is the bottom edge
  alone** (`ParagraphBorder::divider()`, `DIVIDER` in paragraphmodel.js): no
  new block kind. A Master Page has `line_numbers` (`LineNumbers { restart:
  page|section|report, every 1-100 }`); `Typography` has `hyphenate`. An
  older DocuGrid refuses a report that has any of them.
- **PDF:** `Ctx::boxed` (spacing.rs) wraps the block in `#block(stroke,
  fill, inset)`, inside `indented`; double is two blocks. `wrap_lang` adds
  `#set text(hyphenate: false)` and `#set par.line(numbering: none)` for the
  two ticks. Hyphenation on is `#set text(hyphenate: true)` in the
  preamble; off leaves Typst's own (justified text is hyphenated, as
  before). **Line numbers:** `Ctx::line_numbers` writes `#set par.line(...)`
  in each section's head (once any Master Page has them, `numbering: none`
  for the others), so pieces of a long section repeat it; `#show table: set
  par.line(numbering: none)` is in the preamble. Typst only restarts by page,
  so **`vendor/typst-layout` has a second patch** (`has_line_reset` in
  `flow/compose.rs`, described in `DOCUGRID-PATCH.md`): a `<dg-lnr>` mark,
  written after the head of a section that restarts, resets the count at the
  top of its page.
- **Word:** `box_props` (`w:pBdr`, Word's left is the start side; `w:shd`),
  `w:suppressLineNumbers`, `w:suppressAutoHyphens` in `para_props`;
  `w:lnNumType` in `sect_pr`; `w:autoHyphenation` in settings. Word joins
  equal borders of paragraphs in a row (a list's items share one frame).
- **Core:** `set_page_setup`'s setup has `line_numbers` (`every` 0 takes them
  away; `look.setup` gives `every` 0 when there are none).
  `set_hyphenation { on }` is a theme undo step; `type_look.hyphenate` in the
  state.
- **UI:** the Paragraph window has **Border and shading** and **Lines and
  words** (`formFromFormat`/`formatFromForm`, `cleanBorder`, `formatCss` for
  the classic editor); `editorCommands.divider` (Insert > Divider, and in the
  spacing menu); Page setup has **Line numbers** (`LINE_NUMBERS` in
  pagesetupmodel.js); Layout > Hyphenation is `toggleHyphenation` in
  pagesetup.js.
- **Known limits:** with **Run on through the report**, the numbers start
  again in each piece of a long report laid out in pieces (`chunks.rs`) and
  in each section on the screen's live pages (sections are laid out on their
  own); the classic editor shows no line numbers; borders of paragraphs in a
  row are drawn one by one in the PDF (Word joins them); a hanging indent and
  a start border both set the classic editor's start padding (the border
  wins); hyphenation is Typst's patterns, so Bangla words don't break.
- **Checked on the cloud machine:** ast, typeset (`tests/spacing.rs`: a
  double border's room, shading, a divider, line numbers by page and by
  section with every 5 and a paragraph left out, hyphenation on, off and
  per paragraph; laid out whole and live, which match), `facing.rs`,
  `look.rs`, media and docx tests (`borders_shading_line_numbers_and_
  hyphens_are_words_own`), core (`line_numbers_and_hyphenation_are_undo_
  steps`, page setup), cli, unit tests, clippy; both editors in jsdom
  (`boxes.mjs` in the project folder's `.task-notes`; session 4's
  `paragraph.mjs`, updated there for the new menu item, and session 5's
  `tabs.mjs` still pass). Not run: e2e, the Windows app, real Word, PDFs
  looked at as pictures, the typing speed (a block with none of these adds
  nothing to the markup; line numbers and hyphenation add layout work only
  when on).

## Characters, large first letters and symbols (session 7)

- **In the file** (all left out when not used): `Marks` has `script` (`super`,
  `sub`), `small_caps` and `letter_spacing_tenths_pt` (-50 to 200);
  `ParagraphFormat` has `drop_cap_lines` (2 to 6, paragraphs only). An older
  DocuGrid refuses a report that has any of them. `Block::drop_cap()` is the
  one place that says which letter is large: the first grapheme cluster (a
  Bangla conjunct is whole) with an opening quote before it; none when the
  paragraph starts with something other than text.
- **PDF:** `compile/characters.rs`: `marked_text` writes a text with its
  marks. Small capitals are drawn as Word draws them, `upper` at 0.8 em in runs
  of their own, as few PC fonts have real ones; the text map and copying keep
  the text as typed (ß and ı stay small letters: their capitals have another
  length). Letter spacing is left out where a text has Arabic.
- **Large first letter:** Typst has none, so **`vendor/typst-layout` has a
  third patch** (`DOCUGRID-PATCH.md`): a paragraph labelled `<dg-drop-N>` sets
  lines 2 to N in by the width of its first box, stays with them on one page,
  and is at least N lines tall. The box (`marked_text`) is one capital high, so
  the first line keeps its height, and the letter's `top-edge` puts its foot
  on line N whatever the font. A first-line indent is ignored there.
- **Caret keys** (`live/keys.rs`): letters now have a `line`, so arrows, Home
  and End see raised, lowered and smaller letters as on their line (before,
  Right jumped over a word in another size). Of two letters under a click, the
  smaller wins (`nearest` in live.rs): a large letter reaches over the line
  below it.
- **Word:** `w:vertAlign`, `w:smallCaps`, `w:spacing`; the large letter is
  Word's own drop cap, a `w:framePr` paragraph before the text (`drop_cap` in
  docx). `run_props` now writes `w:u` before `w:shd`, as the schema asks.
- **UI:** buttons `fmt-superscript`, `fmt-subscript`; `characters.js` (Home >
  Font, the `Aᴀ` menu), `charactermodel.js`; the Paragraph window has **Large
  first letter** (`DROP_CAPS`); `symbols.js` (Insert > Symbol, a panel that
  stays open) and `symbolmodel.js` (a typeset test checks that the bundled
  fonts have every symbol in it). Paste keeps raised and lowered text, and
  with **Keep formatting** the rest.
- **Keys:** `Ctrl+=` and `Ctrl+Shift+=` are subscript and superscript, so
  zooming in is now `Ctrl` with the number pad's + (or a + key of its own).
- **Settings:** the user's writing settings (`writing.rs`) also hold `ruler`
  (View > Ruler, before in `localStorage`, which `npm run check` refuses) and
  `symbols` (used last, 16 at most). `npm run check` passes again.
- **Known limits:** such a paragraph is broken first-fit, so justified text
  beside a large letter can be a little looser; the letter copied out of a PDF
  may come with a space after it; letter spacing pulls Bangla letters' top line
  apart; in Word a paragraph shorter than its large letter lets the next one
  stand beside it; small capitals can't be told from capitals in a copy from
  the PDF.
- **For session 12's guide pages:** all of the above; `inserting.md` has the
  new zoom key already.
- **Checked on the cloud machine:** ast, typeset (`tests/characters.rs`), media,
  docx, core and cli tests but the three that need the data engine, unit
  tests, `npm run check`, clippy; both editors in jsdom (`characters.mjs` in
  the project folder's `.task-notes`; sessions 5's and 6's still pass); pages
  and a Word copy (in LibreOffice) looked at as pictures. Not run: e2e, the
  Windows app, real Word, the typing speed (text with none of these adds
  nothing to the markup; an arrow key reads one page's letters once more).
  The template guide also lacked session 6's keys, which its test found.

## Notes, cross-references and contents lists (session 8)

- **In the file:** an endnote is a footnote inline with `endnote: true` (one
  kind of inline, so find, proofing and the rest needed nothing);
  `Document::endnotes_at` (`report`, the usual, or `section`; command
  `set_endnote_place`); the block `contents` (`list`: `headings`, `tables`,
  `figures`; `title`: left out is the theme's, empty is none; `levels`: 1 to
  3, headings only). All left out when not used; an older DocuGrid refuses
  a report that has any of them.
- **PDF** (`compile/notes.rs`; the top of the file says how): Typst has no
  endnotes. DocuGrid numbers them (`endnote_number`: i, ii) and writes the
  numbers in, so whole, in pieces and live are the same. Labels `dg-en.N`
  (the note) and `dg-er.N` (its number in the text) go to `chunks.rs` as
  `ElemKind::Anchor`. In a heading or a caption the note links back to the
  block itself, as those are shown again in the contents lists.
- **Contents lists:** `Ctx::contents` writes them for blocks and Master Pages
  alike. `SectionSpan::outlines` is now where each list is, so the piece of a
  long report that holds it gets the headings of the others.
- **Missing references:** the live compile writes **[missing reference]** in
  place of stopping (before, deleting what a reference went to stopped the
  pages); an export still stops and says so.
- **Word:** `endnotes.xml`; the place is a setting of the file
  (`w:endnotePr`), and the parts of a section with columns but its last have
  `w:noEndnote`. A link in a note is now in the notes' own relations (it was
  in the document's, where Word doesn't look).
- **UI:** `notes.js` (windows, classic views), `notesmodel.js` (unit tested:
  `editedNote` keeps the look and live values of what was not changed,
  `crossRefTargets` numbers as the pages do). `editorCommands.note`,
  `crossRef`, `contents`. The state has `endnotes_at`, and `type_look` the
  names of tables and figures. Copy and paste keep notes (`data-note`).
  Backspace and Delete on the pages take out a contents list, index,
  reference list or break beside the text (`removeMadeBeside`).
- **Known limits:** a contents list can't be opened on the pages: change it in
  the classic editor, or take it out and put in another; a note's text is
  typed in its window, plain (bold and the like come from the text round it);
  endnote numbers run on, never again from i in each section; no page number
  or "above/below" in a cross-reference; in Word a reference is a link with
  its text, not a field, so it doesn't renumber there.
- **For session 12's guide pages:** all of the above.
- **Clicks in an endnote:** the live layout counts a run only on its block's
  pages (a heading is shown again in a contents list); `TextMap::in_endnotes`
  leaves the endnotes out of that rule.
- **Checked on the cloud machine:** ast, typeset (`tests/notes.rs`: whole, in
  pieces and live, by report and by section; `chunks.rs`: the links across
  pieces of a PDF), media, docx, core and cli tests but the three that need
  the data engine, unit tests, `npm run check`, clippy; both editors in jsdom
  (`notes.mjs` in the project folder's `.task-notes`); a PDF with Bangla and
  Arabic endnotes and a Word copy (in LibreOffice) looked at as pictures.
  Not run: e2e (`notes.spec.mjs`), the Windows app, real Word, veraPDF, the
  typing speed (a report with no notes gets nothing new in its markup).

## Table looks (session 9)

- **In the file:** borders, text colour and vertical alignment are the cells'
  own styles in `model.xlsx`. The table block has `lines` (`TableLines`:
  `all`, the usual and left out; `rows`, `header`, `none`), the light lines
  the table has of itself; an older DocuGrid refuses a report that sets it.
- **Calc** (`borders.rs`): `CellLook` has `color`, `valign`, `borders`;
  `FormatChange` has `text_color`, `vertical`, `border` (`BorderChange { edges,
  line }`, no line: taken away). A change also clears the touching edge of the
  cells round the range, so an edge has one line, the newest.
- **IronCalc 0.9.1 and `.xlsx`:** it writes style names Excel doesn't know,
  reads back no dashed or dotted line and can't tell "bottom" from "not set".
  In memory dotted is `SlantDashDot`, dashed `MediumDashed`, a chosen bottom
  `Justify`; `to_file` and `from_file` rename them in `xl/styles.xml`, and touch
  the file only when one is there. **Session 10:** the merged cells' part of
  the sheet's XML can go through the same place if IronCalc can't do it.
- **One edge, one line:** `TableData::edges(row, col, lines)` (typeset
  `data.rs`; row 0 is the names) gives the lines round a cell, the heavier of
  its own and its neighbour's. The PDF (`compile/tables.rs`, moved out of
  `compile.rs`) and Word (`tables.rs` in docx, moved out of `lib.rs`) both use
  it; `edgesAt` in `celllook.js` is the same for the screen. Merged cells need
  a look there.
- **Double lines:** Typst has none. The stroke gets `miter-limit: 2.0`, and
  `split_double_lines` in `vendor/typst-layout` (`DOCUGRID-PATCH.md`) draws two
  lines for it. Lines placed from the cell don't do: down a column they ran
  to the page's end.
- **Word:** the copy now has the cells' bold, italic, fill and alignment (it had
  none of them), and the table's lines are those of the PDF.
- **UI:** `celllook.js` (unit tested) for the grid and the classic editor;
  `bordersDialog`, `textColor`, `vertical` in `calc.js`; `editorCommands.tableLook`
  (was `tableLayout`) and `TABLE_LAYOUTS`, `TABLE_LINES` in `editor.js`. A paste
  keeps a cell's borders, text colour and top or middle.
- **Known limits:** a theme colour in someone's `.xlsx` is taken as automatic;
  dash-dot lines become dashed; Excel's medium line pastes as thin (Word
  writes its thin one with the same width).
- Typst closes a table at each page's foot with its last row's bottom line, so
  a total's double line also shows there when the table goes on.
- **For session 12's guide pages:** all of the above; `typing.md` names the looks
  set in Tables & Calc.
- **Checked on the cloud machine:** calc (`borders.rs`), ast, typeset
  (`tests/tables.rs`), media, docx (`table_looks_are_words_own`), core and cli
  tests but the three that need the data engine, unit tests (`celllook`),
  `npm run check`, clippy; both editors in jsdom (`tables.mjs` in the project
  folder's `.task-notes`); the PDF, also right to left, and the Word copy (in
  LibreOffice) looked at as pictures. Not run: e2e, the Windows app, real Word
  and Excel, veraPDF, the typing speed (a table with none of this gets the
  markup it had).

## Merged cells (session 10)

- **In the file:** nothing new of DocuGrid's: merges are the sheet's own in
  `model.xlsx`. IronCalc 0.9.1 keeps them, moves them with rows and columns and
  reads and writes them, so an older DocuGrid opens the report, but shows the
  covered cells as empty ones.
- **Calc** (`merges.rs`; its top says the rules): `merge_range(sheet, range,
  MergeChange)`, `merges(sheet)`. The first cell has the content, the ones it
  covers have none: `write_raw` and `set_cell` refuse anything but emptying one
  (go through them, IronCalc's `update_cell_with_*` don't check).
- **A merge lies wholly in a table's column names, its data, or outside it.**
  `check_place` refuses any other; `tidy_merges` splits those that a new,
  resized or opened table would cut. So a report's table never has a merge from
  the header row into the data.
- **Merged column names** keep all their names in the table (`TableGeometry`),
  so formulas work; the sheet and the report show the first. `write_headings`
  is now the one place that writes names into the sheet.
- **A data refresh** (`set_table_rows`) splits a merge only when a new value
  lands under it (`split_for_rows`). Deleting a merge's first row or column
  moves its content to the part that stays (`keep_merged_content`).
- **Copy and paste:** `CellClip` has the merges wholly in the copied range; they
  come with **Paste** and **Formatting only**, turned with Transpose. In the
  way, others are split. A paste from Excel, Word or the web keeps them too
  (`tableGrid` in paste.js, `PastedTable::merges`); one that can't be (a
  two-row heading) is left out.
- **Report:** `TableData::merges` (`Merges`, `CellSpan`, row 0 the names);
  `span_edges` gives the lines round a merged cell for the PDF and Word, on top
  of `edges`. Where the cells beside a merged one differ, each writes its own
  line (see the top of `compile/tables.rs`). Typst tags `ColSpan`, `RowSpan`
  and each cell's `Headers`; `tests/tables.rs` checks them.
- **Word:** `w:gridSpan`, and `w:vMerge` with a cell in each row.
- **Requests:** `calc_merge { sheet, range, change: merge | center | across |
  unmerge }`; `calc_cells` and `live_cell` answer with `merges`. The first cell
  of a merge that is in a `calc_cells` window has its content, also when the
  merge starts outside it.
- **UI:** Home > Align > **Merge** in Calc (`mergeMenu`); `spansIn` in
  celllook.js places merges in a window (grid and classic editor); `selRange`
  takes merged cells whole. On the pages the cell menu has **Merge with the cell
  on the right**, **below** and **Unmerge cells** (`cellMenuMerges` in
  pagemath.js); Tab and Enter take a merged cell as one step.
- **Known limits:** a table has one row of names, so a two-level heading needs
  its second level as the first data row; formulas that read a covered cell get
  an empty one (as in Excel); typing or pasting plain text over the covered part
  of a merge is refused, not spread.
- **For session 12's guide pages:** all of the above.
- **Checked on the cloud machine:** calc (`merges.rs`), ast, typeset
  (`tests/tables.rs`: tagged as PDF/UA, each cell with its headers), media, docx,
  core (`merged_cells_in_calc_and_on_the_pages`) and cli tests but the three that
  need the data engine, unit tests, `npm run check`, clippy; both editors in jsdom
  (`merges.mjs` in the project folder's `.task-notes`; session 9's `tables.mjs`
  still passes); the PDF, also right to left, and the Word copy (in LibreOffice)
  looked at as pictures. Not run: e2e, the Windows app, real Word and Excel,
  frozen panes with merged cells on a real screen, the typing speed (a table
  with no merged cells gets the markup it had).

## Autosave, recovery copies and document details (session 11)

- **In the file:** `Document::details` (`DocumentDetails { author, subject,
  keywords }`, left out when empty; command `set_details`). An older DocuGrid
  refuses a report that has it. PDF: `#set document(...)` in the preamble, which
  Typst writes to Info and XMP (`description` is the PDF's Subject). Word:
  `details_props`, in `docProps/core.xml`.
- **Core** (`safety_ops.rs`; the top of the file says how): `keep_safe` saves the
  report when autosave is on and it has a file, else writes a recovery copy, and
  answers `kept_safe { how, problem, state }`. `recovery_copies`, `recover { id }`
  (or `needs_unlock`), `drop_recovery { id }`. Agents have none of these; `dgd`
  sets no `recovery_dir`, so it makes no copies.
- **Mark a change only with `doc.changes.mark()`** (it was `dirty = true`): it
  also says that the recovery copy is out of date. `now_saved` is the one place
  that makes a report count as saved.
- **A copy** is `<id>.dgdraft` in the app's data folder, `recovery`
  (`RecoveryStore` in the vault, from Phase 1), with `<id>.json` beside it (name,
  place, time) and `<id>.lock`, which the running program holds
  (`DraftHold`): a copy nobody holds was left by a crash. `Draft` in `OpenDoc`
  deletes the three when dropped, so opening another report, saving, and closing
  the window (`Session::closing`) all clear it.
- **Protected reports:** the copy is encrypted with the report's own key, and the
  note beside it has the file's name but never the title. `protect` deletes a
  copy made before it; after `unprotect` the old key is used until the save
  (`old_master`).
- **A file that changed** since it was opened or saved (`Stamp`: time and size) is
  never written by autosave, nor offered by Save after a recovery, which asks
  where instead. An ordinary Save writes as before.
- **UI:** `safety.js` (2 minutes after a change, in a rest of 3 s in the typing;
  the window of copies, shown at the start when there are some), `details.js`,
  `detailsmodel.js`, and the top bar's **File** menu (`fileMenu` in main.js).
  Autosave is a writing setting of the user, **off until turned on**.
- **Known limits:** text pasted as a data source and undo steps are not in a
  copy; a crash can lose the last 2 minutes or so; a copy is made while the app
  core waits, so a very large report may pause for a moment.
- **For session 12:** version history can keep whole packages with
  `write_parts`; the guide pages need all of the above (`files.md`,
  `protect.md`, `problems.md`).
- **Checked on the cloud machine:** ast, vault, core (four new tests in
  `tests/session.rs`; `crash` there ends a session as a crash does) and cli tests
  but the three that need the data engine, typeset
  (`chunks.rs`: details in the PDF's Info and XMP, whole and in pieces), docx,
  unit tests, `npm run check`, clippy; both editors in jsdom with the app core
  killed (`safety.mjs` in the project folder's `.task-notes`; its `driver.mjs`
  shortens long timers). Not run: e2e (no new one written), the Windows app
  (**its `lib.rs` changed and was not compiled here**: `recovery_dir`, and
  `closing()` when the main window goes), file locks on Windows, the typing
  speed (nothing here runs on a key but a clock being read).

## Version history and comparing (session 12)

- **In the file:** `versions.json` (the list) and `versions/<time>.zip`, each a
  small package of its own (`Package::to_version`, `from_version` in the vault):
  document, theme, workbook, charts, data steps, SQL tables. Pictures and fonts
  are the report's own parts, shared; the list says which a version uses, and
  `write_parts` keeps those (`Versions::needs`). It now answers with the names
  the report itself uses. An older DocuGrid refuses a file with versions.
- **Core** (`versions_ops.rs`; the top of the file says how): `versions`,
  `keep_version { name }`, `restore_version { id }`, `drop_versions { id? }`,
  `compare_versions { from, to? }` → `compared`. Agents have none of them. The
  writing setting `keep_versions` (off until turned on) makes `write_file` keep
  one on a save that changed something: the last save of an hour replaces that
  hour's. At most 30 without a name, 200 in all.
- **Going back** keeps the report as it was first (`before`), then makes a new
  `OpenDoc` with the old one's file, key, recovery copy, versions and agent log.
  Undo steps go.
- **Comparing:** `docugrid-ast/src/compare.rs` (`compare_lists`,
  `compare_texts`: common words, own code, no new package). Blocks are matched
  by their IDs; live values and table cells are compared as shown; `look` is
  everything else about a block. **Phase TC** can use it for its own compare.
- **UI:** `versions.js`, `versionsmodel.js`; **File > Version history**. Store
  event `open-answer` shows an answer of the kind `document`.
- **Known limits:** a paragraph cut and pasted counts as one removed and one
  added; a citation, reference or small chart that changed shows as a changed
  look; the window doesn't jump to a change on the pages; versions make the
  file bigger by about the size of its text and workbook each.
- **Guide:** new pages `paragraphs.md` and `page-setup.md`; the phase's other
  features are in the pages they belong to.
- **Checked on the cloud machine:** vault, ast, core and cli tests but the three
  that need the data engine, unit tests, `npm run check`, clippy; both editors in
  jsdom (`versions.mjs` in the project folder's `.task-notes`; session 11's
  `safety.mjs` still passes). Not tried: how it looks, the Windows app by hand.
- **Speed at the phase's end** (Linux, render worker, 95 in 100 keys): 22, 43 and
  100 ms on 33, 108 and 297 pages (Phase 11: 18, 37 and 90 on another machine;
  not timed side by side).
- `deny.toml` has an exception for `chrono` (unmaintained, needed by IronCalc);
  the owner said yes on 2026-12-25.

## Fixes from testing (branch fix-wp)

- **Empty report:** laid out like any other. Before a click or key, `live.follow` is on
  (`startCaret`), so the caret on the pages is the classic editor's cursor. Keys wait for
  the first report (`live.keys`), and nothing is laid out before it.
- **`h()` and `style`:** give an object. The content policy drops style attributes.
- **Rulers (`ruler.js`):** `ACROSS` and `DOWN` share `layOut` and `dragMargin`; a drag sends
  `set_page_setup` with the margins only. `marginKey` finds the margin on a side when
  facing pages mirror.
- **Units:** the setting `units` (`auto`: cm on rulers, mm in windows). `unitsmodel.js`
  converts; a length box that was not touched gives back its exact mm (`typedMm`).
