# Command reference

Made by `dgd reference` from the code; don't change it by hand. To bring it up to date:
`dgd reference > docs/command-reference.md`.

Each command has a description, its fields and an example, which is a line for `dgd run`. As a tool
of `dgd mcp` it takes the same fields without `cmd`. The examples run on the sample report of
`docs/samples/gaps-4-9-outline.jsonl`; `crates/docugrid-cli/tests/commands.jsonl` says what comes
before each and what it must do.

- Fields in **bold** are needed.
- A command that changes, opens, saves or exports also takes `dry_run`: with `true` it only says what
  it would do.
- Names and IDs come from `outline`. A name that isn't here is refused, with those that are.
- `dgd schema` gives the same as JSON Schema, with the parts of nested fields.

## Commands that only look

### app_info

App name and version.

```json
{"cmd":"app_info"}
```

### state

Everything the chrome shows: title, file name, protection, Trust Banner, undo labels, broken references.

```json
{"cmd":"state"}
```

### outline

What the file holds, in one short answer: read this first, not `document`. It gives the open document's sections, headings and figures, and what all documents share: tables with each column's type and some values, named cells, charts and Data views (by their SQL names), each with the name or ID that other commands take. `left_out` says what a long file has more, and how to ask for it. Values are those the open document shows; a live value in a text is shown as what it reads, such as {Loans[Amount]}. Changes nothing.

- `after` (text): With `part` the ID of a block, with `table` a column's name: goes on after it.
- `document` (text): The ID of another document of the file, from `other_documents`. It is not opened.
- `part` (text): The ID of a heading or section: lists every block in it, with its ID, kind and first words.
- `table` (text): A table's name: gives all its columns, with more values.

```json
{"cmd":"outline","table":"Loans"}
```

### document

The whole document (after open, undo and redo).

```json
{"cmd":"document"}
```

### documents

The documents in the open file and their groups (Phase MD). They share its tables, charts and look.

```json
{"cmd":"documents"}
```

### templates

The templates to pick from: those in the folder `templates` beside the program, each with an `id` for the commands below.

```json
{"cmd":"templates"}
```

### template_preview

The first page of a listed template with its fields' examples filled in, as an SVG picture. Answers `preview`, or `template_problems`.

- **`id`** (text)

```json
{"cmd":"template_preview","id":"internal-memo/internal-memo.json"}
```

### cancel_unlock

Forget a protected file waiting to be unlocked.

```json
{"cmd":"cancel_unlock"}
```

### seal_step

End the current typing step (the next edit starts a new one).

```json
{"cmd":"seal_step"}
```

### comments

The report's comments, resolved ones too (Phase TC). They are made and changed by edits (`add_comment`, `replace_comment`, `remove_comment`), and words name theirs in `marks.comments`.

```json
{"cmd":"comments"}
```

### saved_texts

The texts saved with the report (standard paragraphs such as a disclaimer), to put in again. `edit` keeps one (`save_text`) and drops one (`remove_saved_text`).

```json
{"cmd":"saved_texts"}
```

### citations

The works the report cites, how each is cited and the reference list (Phase 11). `edit` adds or changes one (`save_source`), drops one (`remove_source`) and sets `set_citation_style`; a citation is the inline `{ "type": "citation", "source": id, "pages": "12" }`, the list the block `{ "type": "bibliography" }`.

```json
{"cmd":"citations"}
```

### index_terms

The terms of the index, in its order, with how many places each is marked at (Phase 11). Words are marked by `marks.index` of their text, `{ "term": "Ratios", "sub": "LCR" }`; the block `{ "type": "index" }` lists the terms with their page numbers.

```json
{"cmd":"index_terms"}
```

### frames

The free-layout sections with their pages, frames (from the back to the front, page by page), what each frame shows and when it is read (Phase 14).

```json
{"cmd":"frames"}
```

### changes

The tracked changes that wait to be accepted or rejected, in reading order. What stands together and was done by one person is one.

```json
{"cmd":"changes"}
```

### find

Find `text` in the report: paragraphs, headings, lists, captions and footnotes, in reading order, whatever the formatting. Works for English, Bangla and Arabic. Live values, equations, table cells and titles are not searched, but `left` counts those that hold it.

- **`text`** (text)
- `match_case` (true or false): Tell capital and small letters (and Arabic vowel marks) apart.
- `whole_words` (true or false): Not as part of a longer word.

```json
{"cmd":"find","text":"two"}
```

### count_words

Count the words and characters of the report (with its live values, captions and footnotes; not table cells, equations or titles), or of `text`.

- `text` (text)

```json
{"cmd":"count_words"}
```

### proofread

Check the spelling and the English grammar of the report's text (paragraphs, headings, lists, captions and footnotes), or only of these `blocks`. Spelling goes by the English (American and British), Bangla and Arabic dictionaries that come with DocuGrid, each word by its script; Bangla and Arabic grammar is not checked. Numbers, acronyms, addresses and the user's own words are left alone, and live values, table cells and titles are not checked. Fix an issue with `replace`: its `text`, `match_case` true, its `at`, and `with` one of its `fixes` (grammar) or of `spelling_suggestions` (spelling). A grammar rule can be wrong about a sentence: read it before a change.

- `blocks` (list of text)
- `spelling_only` (true or false): Leave the grammar out, which takes longer.

```json
{"cmd":"proofread","blocks":["p-dhaka"]}
```

### spelling_suggestions

Up to 8 spellings to use instead of `word`, the likeliest first.

- **`word`** (text)

```json
{"cmd":"spelling_suggestions","word":"recieve"}
```

### preview

Live split preview: the first pages as SVG.

- `changes` (true or false): Show the tracked changes, as `export_pdf` does with `changes`.
- `hidden_layers` (list of PdfLayer): Layers to leave out of the preview (as a PDF viewer would).
- `max_pages` (whole number)
- `merge_row` (MergeRow): Show the copy that a mail merge makes for one row of a table.

```json
{"cmd":"preview","max_pages":1}
```

### page_map

Page view part 2: where each section and block lands in the PDF, and the page numbers it prints. Laid out like the PDF (no file).

```json
{"cmd":"page_map"}
```

### live_layout

The page editor (Phase 7): lay the document out on its pages again. Answers the pages' sizes and which pages changed since the last layout; their pictures come from `live_svgs`.

- `accepted` (true or false): Lay out the text as it is with all tracked changes accepted, only to be looked at: places on these pages are not those in the report.

```json
{"cmd":"live_layout"}
```

### live_recheck

The page editor, when typing pauses: start laying the document out again from nothing in the background. Answers `live_checking` while that runs (ask again); then like `live_layout` (with no warnings), with that layout shown if any page differed (`changed` is usually empty).

```json
{"cmd":"live_recheck"}
```

### live_svgs

The page editor: these pages (0-based, at most 20) as SVG.

- **`pages`** (list of whole number)

```json
{"cmd":"live_svgs","pages":[1]}
```

### live_caret

The page editor: where a click at (`x`, `y`) points from the top left of `page` (0-based) puts the caret. With `blocks`, by the text of those alone: a click in a frame stays in the frame (Phase 14); with an `area`, what is in it: one of several linked frames (Phase 15).

- **`page`** (whole number)
- **`x`** (number)
- **`y`** (number)
- `area` (LiveArea)
- `blocks` (list of BlockId)

```json
{"cmd":"live_caret","page":1,"x":100,"y":100}
```

### live_select

The page editor: the boxes to shade between two places that `live_caret` gave.

- **`from`** (LivePos)
- **`to`** (LivePos)

```json
{"cmd":"live_select","from":{"run":1,"offset":0},"to":{"run":1,"offset":5}}
```

### live_move

The page editor: where a key moves the caret from `pos` (a place `live_caret` or `live_move` gave), drawn at `at` (the box they gave). `goal` is the distance across the page that Up and Down aim for while pressed in a row.

- **`pos`** (LivePos)
- **`step`** (`left`, `right`, `up`, `down`, `line_start`, `line_end`, `doc_start`, `doc_end`, `page_up`, `page_down`, `word_left`, `word_right`)
- `at` (CaretBox)
- `goal` (number)

```json
{"cmd":"live_move","pos":{"run":1,"offset":0},"step":"right"}
```

### live_text

The page editor: the document's text between two places, as plain text (to copy).

- **`from`** (LivePos)
- **`to`** (LivePos)

```json
{"cmd":"live_text","from":{"run":1,"offset":0},"to":{"run":1,"offset":5}}
```

### live_figures

The page editor: the pictures and charts on these pages (0-based), to select and resize them (Phase 10 part 4).

- **`pages`** (list of whole number)

```json
{"cmd":"live_figures","pages":[0,1]}
```

### live_blocks

The page editor (Phase TC): where these blocks are on the pages, for the comments on a whole block. Answers `live_figures`, a box for each that is laid out: its picture, chart or equation, else its text on the first page it is on. With an `area`, what of them is in it.

- **`blocks`** (list of BlockId)
- `area` (LiveArea)

```json
{"cmd":"live_blocks","blocks":["p-loans"]}
```

### live_marks

The page editor (Phase 11): the boxes of these matches of `find` on the pages, to mark them. At most 2,000.

- **`places`** (list of FindPlace)

```json
{"cmd":"live_marks","places":[{"block":"p-dhaka","start":0,"end":5}]}
```

### live_hidden

The page editor (Phase 11): what does not print on these pages (0-based): spaces, the ends of paragraphs and lines, breaks.

- **`pages`** (list of whole number)

```json
{"cmd":"live_hidden","pages":[1]}
```

### live_changes

The page editor (Phase TC): the tracked changes on these pages (0-based) that the text itself can't show: beside what something changed, blocks put in or taken out whole, ends of paragraphs and breaks.

- **`pages`** (list of whole number)

```json
{"cmd":"live_changes","pages":[1]}
```

### live_proof

The page editor (Phase 11): check the text on these pages (0-based), as `proofread` does, and where to underline it.

- **`pages`** (list of whole number)
- `spelling_only` (true or false)

```json
{"cmd":"live_proof","pages":[1]}
```

### live_edit_place

The page editor: where a place on the pages is in the old editor (to carry on typing there).

- **`block`** (text)
- **`inlines`** (list of whole number)
- **`offset`** (whole number)
- **`slot`** (LiveSlot)

```json
{"cmd":"live_edit_place","block":"p-dhaka","inlines":[0],"offset":3,"slot":"body"}
```

### live_place

The page editor (Phase 9 part 1): where `offset` in a paragraph's or heading's text, counted as the old editor counts it (UTF-16 units, each non-text inline 1), is on the pages. Answers like `live_caret`, with no caret when that text is not laid out. Part 3: `slot` picks a list item's text or a caption instead.

- **`block`** (text)
- **`offset`** (whole number)
- `slot` (LiveSlot)

```json
{"cmd":"live_place","block":"p-dhaka","offset":5}
```

### live_cell

The page editor (Phase 10 part 1): the Calc cell behind a table cell on the pages (`row` 0 the header row, data rows from 1; `col` from 0), with what it holds as it would be typed.

- **`block`** (text)
- **`col`** (whole number)
- **`row`** (whole number)

```json
{"cmd":"live_cell","block":"t-loans","row":1,"col":2}
```

### live_end

The page editor was closed: give back its layout.

```json
{"cmd":"live_end"}
```

### mail_merge_table

What a mail merge would take from a Calc table: its columns, which settings of the open document they fill, and a name for each row.

- **`table`** (text)
- `name_by` (text): The column that names the rows (default: the first).

```json
{"cmd":"mail_merge_table","table":"Loans","name_by":"Branch"}
```

### signback_state

The PDF and the scans in the studio now, without their pictures.

```json
{"cmd":"signback_state"}
```

### signback_show_scan

One scan in the studio with its pictures, as `signback_add_scan` gave it, and its ink as it is now.

- **`scan`** (whole number)

```json
{"cmd":"signback_show_scan","scan":1}
```

### signback_refused_scan

The scan refused last and a page of the PDF, as pictures with their sizes, to find the same places on both for lining up by hand. `page` (1-based) is needed when the PDF has more than one.

- `page` (whole number)

```json
{"cmd":"signback_refused_scan","page":1}
```

### resolve_pills

Current values of Data Pill references.

- **`references`** (list of text)

```json
{"cmd":"resolve_pills","references":["FirstLoan","Data!C3"]}
```

### draw_sparklines

Inline sparklines drawn from what Calc holds now, as SVG.

- **`sparklines`** (list of Sparkline)

```json
{"cmd":"draw_sparklines","sparklines":[{"reference":"Loans[Amount]","style":"bars"}]}
```

### check_equation

Check a LaTeX equation (and its `{{pill}}` placeholders). With `draw`, also draw it as it looks in that place of the report.

- **`latex`** (text)
- `draw` (`own_line`, `in_text`)

```json
{"cmd":"check_equation","latex":"\\frac{a}{b}"}
```

### fonts

Fonts the typesetter has: bundled, and installed on this PC; and how the file holds those that the report uses.

```json
{"cmd":"fonts"}
```

### asset

A picture already in the document.

- **`name`** (text)

```json
{"cmd":"asset","name":"a94243c46403d2cf9d40a7460086ac9f5e6d76be190f5ed61d645b1195cbb865.svg"}
```

### calc_overview

Sheets and tables for the Calc navigator and the pill picker.

```json
{"cmd":"calc_overview"}
```

### calc_cells

A window of cells.

- **`cols`** (whole number)
- **`left`** (whole number)
- **`rows`** (whole number)
- **`sheet`** (text)
- **`top`** (whole number)

```json
{"cmd":"calc_cells","sheet":"Data","top":1,"left":1,"rows":4,"cols":3}
```

### calc_referenced_by

Blocks and charts that use a table.

- **`table`** (text)

```json
{"cmd":"calc_referenced_by","table":"Loans"}
```

### calc_copy

Copy (or, with `cut`, mark for moving) a range of cells for `calc_paste`: formulas, values and formatting. Nothing changes yet. Answers the shown text for the system clipboard. At most 10,000 cells.

- **`range`** (CellRange)
- **`sheet`** (text)
- `cut` (true or false)

```json
{"cmd":"calc_copy","sheet":"Data","range":{"top":1,"left":1,"bottom":2,"right":3}}
```

### calc_impact

Where a sheet, table or named cell is used.

- **`target`** (CalcTarget)

```json
{"cmd":"calc_impact","target":{"type":"table","name":"Loans"}}
```

### calc_locate

Find what was typed in the name box.

- **`sheet`** (text)
- **`text`** (text)

```json
{"cmd":"calc_locate","sheet":"Data","text":"Loans"}
```

### calc_unsupported

Functions used in formulas that the engine does not have.

```json
{"cmd":"calc_unsupported"}
```

### chart_render

Draw a chart spec (Chart Creator live preview).

- **`spec`** (ChartSpec)

```json
{"cmd":"chart_render","spec":{"kind":"bar","title":"Loans by branch","categories":["Dhaka","Khulna"],"series":[{"name":"Amount","values":[1250.5,980]}]}}
```

### chart_svg

Draw a chart stored in the document.

- **`id`** (text)

```json
{"cmd":"chart_svg","id":"chart1"}
```

### chart_get

A stored chart's spec and binding (for Edit chart).

- **`id`** (text)

```json
{"cmd":"chart_get","id":"chart1"}
```

### chart_list

Every chart in the file, for the Charts panel.

```json
{"cmd":"chart_list"}
```

### data_state

Sources, pipelines and Trust Gate state.

```json
{"cmd":"data_state"}
```

### pivot_fields

The columns that a pivot table on a table or view can use: its own, and those of the tables linked to it.

- **`from`** (text): A Calc table or Data view, by name.
- `pivot` (text): The pivot table on it that is to be changed: columns of linked tables keep the names that they have there.
- `values_of` (text): Also list the values in this column, 50 at most, to filter by.

```json
{"cmd":"pivot_fields","from":"Loans"}
```

### pivot_rows

The rows behind one figure of a pivot table: those that it was worked out from. Nothing changes. `row` has the figure's row labels, the outermost first: all of them for a row, fewer for a subtotal, none for the grand total. `column` is its column, as `add_pivot` names them. The answer's `value` counts all `total` rows, however few are given.

- **`pivot`** (text): The pivot table, by name.
- `column` (text): Its column: "Sum of Amount", or "Jan". It can be left out when there is only one.
- `limit` (whole number): How many to give: 100 unless this says otherwise, 200 at most.
- `offset` (whole number): How many rows to pass over.
- `row` (list of text): The labels of its row: `["East", "Jan"]`.
- `table` (text): Which table's rows to show, when the figure sums up a linked table: one of `tables` in the answer.

```json
{"cmd":"pivot_rows","pivot":"By branch","row":["Dhaka"],"column":"Sum of Amount"}
```

### data_steps_text

A pipeline's Applied Steps as text, each step ending in `;`, for the Steps Editor (part 4b-7b).

- **`pipeline`** (text)

```json
{"cmd":"data_steps_text","pipeline":"view1"}
```

### data_tidy_steps_text

The Steps Editor's Tidy button: reads the text and writes it back laid out tidily. Nothing is saved; text that cannot be read is refused with its line number.

- **`pipeline`** (text)
- **`text`** (text)

```json
{"cmd":"data_tidy_steps_text","pipeline":"view1","text":"limit   2;"}
```

### data_preview

One page of a pipeline's output.

- **`pipeline`** (text)
- `limit` (whole number)
- `offset` (whole number)
- `upto` (whole number): Run only the first `upto` steps (preview up to a step).

```json
{"cmd":"data_preview","pipeline":"view1","limit":2}
```

### data_distinct

Distinct values of a column (for Pivot's Find values), after the first `upto` steps; at most 50.

- **`column`** (text)
- **`pipeline`** (text)
- `steps` (list of Step): Steps run after those before listing (a joined pivot key, say).
- `upto` (whole number)

```json
{"cmd":"data_distinct","pipeline":"view1","column":"Branch"}
```

### data_check_relationship

How well two columns match, before they are linked: rows of `many`, how many find a match, and how many values of `one` repeat.

- **`many`** (text)
- **`many_column`** (text)
- **`one`** (text)
- **`one_column`** (text)

```json
{"cmd":"data_check_relationship","many":"view1","many_column":"Branch","one":"view2","one_column":"Branch"}
```

### data_join_summary

How many rows a Join step matches: the join is step `step`.

- **`pipeline`** (text)
- **`step`** (whole number)

```json
{"cmd":"data_join_summary","pipeline":"view1","step":0}
```

### data_sql_tables

The names Data views have in SQL (part 4b-6a).

```json
{"cmd":"data_sql_tables"}
```

### data_sql_functions

The function names SQL may call, for the SQL editor's completion list (part 4b-7).

```json
{"cmd":"data_sql_functions"}
```

### data_sql_log

The SQL change log.

```json
{"cmd":"data_sql_log"}
```

### data_sql_history

The statements kept in the file's SQL history, newest first, without their results.

```json
{"cmd":"data_sql_history"}
```

### data_summary

Summarise every column (filled, empty, distinct, lowest, highest) after the first `upto` steps.

- **`pipeline`** (text)
- `upto` (whole number)

```json
{"cmd":"data_summary","pipeline":"view1"}
```

### security

Security posture for the rail's shield.

```json
{"cmd":"security"}
```

### agent_log

What agents did to the open file through `dgd` (part 6-3).

```json
{"cmd":"agent_log"}
```

## Commands that check a file

### template_open

Check a template: its fields when it is fine, or every problem when not. `id` is a listed one; without it, a template file is picked. The checked template waits for `template_create`.

- `file` (text): Full path of the file to open, inside a folder this agent was given.
- `id` (text)

```json
{"cmd":"template_open","id":"internal-memo/internal-memo.json"}
```

### signback_verify

Pick a signed PDF and check its sign-back record.

- `file` (text): Full path of the file to open, inside a folder this agent was given.

```json
{"cmd":"signback_verify","file":"C:\\Reports\\loans-signed.pdf"}
```

## Commands that change the open report

### new_document

Start a new untitled document. Refused while the open one has changes that aren't saved, unless `discard_unsaved` is true: they are lost then, and undo doesn't bring them back.

- `discard_unsaved` (true or false)

```json
{"cmd":"new_document","discard_unsaved":true}
```

### switch_document

Open another of `documents`, by its `id`. Edits, previews and exports are of the open one. Answers like `document`.

- **`id`** (text)

```json
{"cmd":"switch_document","id":"main"}
```

### add_document

Add an empty document to the file and open it: to the group named `group` (made if there is none), else to that of the open document. Answers like `document`.

- **`title`** (text)
- `group` (text)

```json
{"cmd":"add_document","title":"Deposit report","group":"Monthly"}
```

### duplicate_document

Add a copy of a document after it, and open the copy: its text, comments, settings and details. Answers like `document`.

- **`id`** (text)

```json
{"cmd":"duplicate_document","id":"main"}
```

### rename_document

Call a document `name` in the list; without one it goes by its title. This and the commands below answer like `documents`.

- **`id`** (text)
- `name` (text)

```json
{"cmd":"rename_document","id":"main","name":"Cover letter"}
```

### move_document

Move a document to the group named `group` (made if there is none): to place `at` in it, 0 first and counted without the document, or to its end.

- **`group`** (text)
- **`id`** (text)
- `at` (whole number)

```json
{"cmd":"move_document","id":"main","group":"Monthly","at":0}
```

### delete_document

Delete a document, with its undo steps and versions. `restore_deleted` brings it back until the file is closed. When it was the open one, the next is opened and the answer is like `document`. The last document can't be deleted.

- **`id`** (text)

```json
{"cmd":"delete_document","id":"main"}
```

### add_group

Add an empty group of documents.

- **`name`** (text)

```json
{"cmd":"add_group","name":"Quarterly"}
```

### rename_group

Rename a group.

- **`name`** (text)
- **`to`** (text)

```json
{"cmd":"rename_group","name":"Monthly","to":"Every month"}
```

### move_group

Move a group to place `at` in the list, 0 first and counted without it.

- **`at`** (whole number)
- **`name`** (text)

```json
{"cmd":"move_group","name":"Monthly","at":0}
```

### delete_group

Delete a group with the documents in it, as `delete_document` does one.

- **`name`** (text)

```json
{"cmd":"delete_group","name":"Documents"}
```

### restore_deleted

Bring back what the last `delete_document` or `delete_group` deleted, where it was; the one before it with the next.

```json
{"cmd":"restore_deleted"}
```

### set_document_setting

Set a setting of the open document, or take it away without a `value` (Phase MD). Settings are named values, such as the period, that give each document of the file its own numbers: a live value and a Calc formula read one as `Settings[Period]`, a step of a Data view as `{"kind": "setting", "name": "Period"}`. The tables and charts of those views follow at once. `state` has the settings. Answers like `document`.

- **`name`** (text)
- `value` (SettingValue)

```json
{"cmd":"set_document_setting","name":"Period","value":{"type":"text","value":"June 2026"}}
```

### template_create

Make a new, unsaved report from the template `template_open` checked, filling in its fields by name. A field with `multiline` takes several lines, with a line feed between them. With `add_to`, a group's name, it becomes a document of the open file in that group instead (made if there is none): its tables, key figures, charts and pages join the file's, or are shared where the file has the same; under another name where it has others by that name. Without it, the call is refused while the open report has changes that aren't saved, unless `discard_unsaved` is true.

- `add_to` (text)
- `discard_unsaved` (true or false)
- `values` (fields)

```json
{"cmd":"template_create","discard_unsaved":true,"values":{"to":"All branches","from":"Treasury","date":"31 December 2026","subject":"Loans in June"}}
```

### keep_sample_figures

The figures in these tables, which came with a template as samples, are to stay: they are no longer in the state's `sample_tables` and `sample_pivots`.

- **`tables`** (list of text)

```json
{"cmd":"keep_sample_figures","tables":["Deposits"]}
```

### edit

Apply edits as one undo step.

- **`commands`** (list of Command)
- **`label`** (text)
- `coalesce` (text): Consecutive edits with the same key merge into one undo step.
- `tables` (list of PastedTable): New Calc tables that the commands show (a table pasted into the report), made on the "Document tables" sheet in the same undo step. With tables, `coalesce` is not used.

```json
{"cmd":"edit","label":"Take out the list","commands":[{"op":"remove_block","block":"l-deposits"}]}
```

### add_text

Put new text in the open document: a paragraph, a heading or a list. Give `after` or `under`, or neither for the end of the document. Each line of `text` is a paragraph or a list item of its own; a heading is one line. A cell in braces is a live value: `{Data!C2}`, or the name of a named cell, `{TotalLoans}`. Never type a figure that the app can work out. `{{` is a brace. Answers with the new `blocks` and their IDs.

- **`text`** (text)
- `after` (text): The ID of the block it comes after.
- `kind` (`paragraph`, `callout`, `quote`, `heading_1`, `heading_2`, `heading_3`, `heading_4`, `heading_5`, `heading_6`, `bullets`, `numbers`)
- `under` (text): The ID of a heading or section: at the end of that part, after the smaller headings in it and their text.

```json
{"cmd":"add_text","under":"h-loans","text":"Loans are {TotalLoans} taka."}
```

### paste

Put in what was copied in Word, Excel, a web page or a report: `html`, or plain `text`. Tables become Calc tables with names of their own, and pictures come in, in one undo step. It is cleaned first: no scripts, no unsafe links, and nothing is fetched. Give `after` or `under` (or neither: the end of the document). For text of your own use `add_text`.

- `after` (text): The ID of the block it comes after.
- `at` (FindPlace): The editor: into the text here, in place of the words from `start` to `end`. Not with `after` or `under`.
- `coalesce` (text): As in `edit`; not used when there are tables.
- `html` (text)
- `look` (`keep`, `match`, `text`, `picture`)
- `picture_base64` (text): A PNG or JPEG picture of it, or the picture that was copied.
- `rtf` (text): The same copy as RTF: Word's pictures are only in there.
- `text` (text)
- `under` (text): The ID of a heading or section: at the end of that part.

```json
{"cmd":"paste","under":"h-loans","html":"<p>Up <b>12%</b></p><table><tr><th>Branch<th>Loans<tr><td>Dhaka<td>1,250</table>"}
```

### insert

Put in a page break, column break, divider line, picture, Calc table, chart, equation, contents list, bibliography, index, sidebar, pull quote or key figure, as the Insert tab does, in one undo step. Give `after` (a block's ID) or `under` (a heading's or section's ID: at the end of its part), or neither for the end of the document. Only the fields that `kind` takes: a picture needs `picture`, a table `table`, a chart `chart`, an equation `latex`; a sidebar, pull quote or key figure takes `text` (each line a paragraph). Answers with the new `blocks` and their IDs.

- **`kind`** (`page_break`, `bibliography`, `index`, `pull_quote`, `key_figure`, `column_break`, `divider`, `picture`, `table`, `chart`, `equation`, `contents`, `sidebar`)
- `after` (text): The ID of the block it comes after.
- `alt` (text): For a picture: what it shows, for readers who can't see it.
- `caption` (text): For a picture, table or chart: the words under it.
- `chart` (text): For a chart: its ID or name.
- `color` (text): For a pull quote or key figure: the colour of its line, `#RRGGBB`; left out, that of headings.
- `ids` (list of BlockId): The editor's IDs for the new blocks, in order; left out, the app makes them.
- `latex` (text): For an equation: LaTeX, such as `\frac{a}{b}`.
- `levels` (whole number): For a contents list of headings: the lowest level listed, 1 to 3.
- `line_after` (true or false): The editor's: an empty paragraph after it too, to type in.
- `list` (`headings`, `tables`, `figures`): For a contents list: headings (the default), tables or figures.
- `picture` (text): For a picture: its asset, from `add_image` or `insert_image`.
- `table` (text): For a table: the Calc table's name.
- `text` (text): For a sidebar, pull quote or key figure: its words.
- `title` (text): For a contents list: its title; left out, the report's own for that list, and empty for none.
- `under` (text): The ID of a heading or section: at the end of that part.

```json
{"cmd":"insert","kind":"table","table":"Loans","after":"p-loans","caption":"Loans by branch"}
```

### set_text_kind

Make text a paragraph, callout, quote, heading or list; its words stay. Paragraphs that follow each other become one list together. A list becomes a paragraph for each item, never a heading at once.

- **`blocks`** (list of text): The IDs of the blocks.
- **`kind`** (`paragraph`, `callout`, `quote`, `heading_1`, `heading_2`, `heading_3`, `heading_4`, `heading_5`, `heading_6`, `bullets`, `numbers`)
- `ids` (list of BlockId): IDs, made up by you, for the paragraphs that a list becomes, from the second one on; left out, the app makes them.

```json
{"cmd":"set_text_kind","blocks":["p-loans"],"kind":"heading_2"}
```

### format_text

Change how words look; what is left out stays as it is. Name `blocks` for all their words, and `words` for only these in them. In a style of the report's own that is bold, `bold` true makes words not bold, as in Word; so do `italic`, `underline`, `strike` and `small_caps`.

- `blocks` (list of text): The IDs of paragraphs, headings or lists.
- `bold` (true or false)
- `clear` (true or false): First takes all of what is below off the words, but a link.
- `color` (text): `#RRGGBB`, or `none`.
- `every` (true or false): Every place where `words` are, not only one.
- `font` (text): A font's name, or `none`.
- `highlight` (text): The colour behind them: `#RRGGBB`, or `none`.
- `italic` (true or false)
- `letter_spacing_tenths_pt` (whole number): Room between the letters in tenths of a point, -50 to 200; 0 for none.
- `link` (text): `https://`, `mailto:` or `#` and a block's ID, or `none`.
- `places` (list of FindPlace): In place of `blocks`: exact places, as `find` gives them.
- `script` (text): `super`, `sub` or `none`.
- `size_half_pt` (whole number): In half points: 22 is 11 pt. 0 for the text's own size.
- `small_caps` (true or false)
- `strike` (true or false)
- `style` (text): The name of a style for words of the report's own, or `none`.
- `underline` (true or false)
- `words` (text): The words, as they are written there. They must be there once.

```json
{"cmd":"format_text","blocks":["p-loans"],"words":"first loan","bold":true}
```

### format_paragraphs

Change how paragraphs, headings and lists stand; what is left out stays as it is.

- **`blocks`** (list of text): The IDs of the blocks.
- `align` (`start`, `center`, `end`, `justify`): Not for lists.
- `automatic` (list of FormatPart): Parts to make automatic again, or as the style has them.
- `direction` (`auto`, `ltr`, `rtl`)
- `first_line_tenths_mm` (whole number): How much further in the first line starts, -500 to 500.
- `indent_end_tenths_mm` (whole number): At the other side, 0 to 1000.
- `indent_start_tenths_mm` (whole number): At the side the text starts at: 100 is 1 cm, 0 to 1000.
- `keep_together` (true or false): All its lines on one page.
- `keep_with_next` (true or false): On the same page as the block after it.
- `language` (text): `en`, `bn`, `ar` or `none`.
- `line_percent` (whole number): Line spacing: 100 is single, 150 is 1.5 lines; 70 to 400.
- `page_break_before` (true or false): Starts on a new page.
- `shading` (text): The colour behind it, `#RRGGBB`.
- `space_after_pt` (whole number): 0 to 200.
- `space_before_pt` (whole number): 0 to 200.
- `style` (text): The name of a paragraph style of the report's own, or `none`. A heading becomes a paragraph in it.

```json
{"cmd":"format_paragraphs","blocks":["p-loans"],"align":"justify","space_after_pt":6}
```

### format_list

Change the numbers or bullets of a list. A paragraph becomes a list first.

- **`block`** (text): The list's ID.
- `continues` (true or false): Goes on from the numbers of the list above.
- `level` (whole number): Which items `marker` is for: 1 the list's own, 2 those under them, to 8.
- `marker` (text): What the first item has before it: `1.`, `a)`, `(i)`, `1.1`, or one sign as a bullet, such as `–`.
- `start` (whole number): The first number, 1 to 9999.

```json
{"cmd":"format_list","block":"l-deposits","marker":"a)"}
```

### move_list_item

Move an item of a list a level in, under the item above it, or out again, with the items under it. Name it by `words` or by `item`.

- **`block`** (text): The list's ID.
- **`inwards`** (true or false): `true`: a level in. `false`: a level out.
- `item` (list of whole number): Its path, as in the `slot` of `find`.
- `words` (text): Words that only this item has.

```json
{"cmd":"move_list_item","block":"l-deposits","words":"Term deposits","inwards":true}
```

### add_free_layout

Add a section of one empty free-layout page, on the master page of the section it stands beside (Phase 14). `add_frame` then fills it.

- **`id`** (SectionId): The new section's id, made up by you.
- `before` (true or false): Before that section, as for a cover, and not after it.
- `section` (SectionId): The section it stands beside; without it, the last one, or with `before` the first one.
- `title` (text)

```json
{"cmd":"add_free_layout","id":"flyer","title":"Flyer"}
```

### add_frame

Put a frame on a free-layout page (Phase 14): a box with text, a picture, a chart, a table or an equation, or a drawn shape. What doesn't fit its height is cut off, or runs on to the frame that `continues` it, so look at it with `preview`.

- **`frame`** (NewFrame)

```json
{"cmd":"add_frame","frame":{"id":"f-note","section":"flyer","page":1,"rect":{"x":2000,"y":3000,"w":8000,"h":4000},"blocks":[{"id":"p-note","content":{"type":"paragraph","inlines":[{"type":"text","text":"Open until six."}]}}]}}
```

### change_frame

Move, resize or restyle a frame, change its layer, its place in the reading order or what it holds (Phase 14). What is left out stays.

- **`change`** (FrameChange)
- **`frame`** (FrameId)

```json
{"cmd":"change_frame","frame":"f-note","change":{"rect":{"x":2000,"y":3000,"w":12000,"h":5000}}}
```

### link_frames

Let the text of one frame run on to another (Phase 15). What `to` holds is read after it. For a new, empty frame use `add_frame`'s `continues`.

- **`from`** (FrameId): A frame with blocks, or the last of the frames its text runs through.
- **`to`** (FrameId): On the same page or a later one.

```json
{"cmd":"link_frames","from":"f-note","to":"f-next"}
```

### delete_frame

Take a frame out with what it shows (Phase 14). Text that runs through other frames too stays in those.

- **`frame`** (FrameId)

```json
{"cmd":"delete_frame","frame":"f-note"}
```

### delete_frame_page

Take a free-layout page out with all that is on it; its section goes with its last page (Phase 14).

- **`page`** (whole number): From 1.
- **`section`** (SectionId)

```json
{"cmd":"delete_frame_page","section":"flyer","page":1}
```

### set_figure

Crop, turn, border, size or place a picture, let the text go around a picture or chart, or size a chart (Phase 14). What is left out stays.

- **`block`** (BlockId)
- **`change`** (FigureChange)

```json
{"cmd":"set_figure","block":"c-loans","change":{"chart_width":"half","place":"right","wrap":true}}
```

### add_sidebar

Put a sidebar, pull quote or key figure beside the text of an ordinary page, level with the block `after`, and read after it (Phase 14).

- **`after`** (BlockId): The paragraph, heading or list it stands beside.
- **`blocks`** (list of Block): Paragraphs, headings and lists. Of a key figure, the first paragraph is the figure and the next ones say what it is.
- `look` (Sidebar): A look of your own in place of that one, `text` included.
- `text` (`normal`, `quote`, `key_figure`): Which kind, with the look that the app's button gives it.

```json
{"cmd":"add_sidebar","after":"p-loans","blocks":[{"id":"p-side","content":{"type":"paragraph","inlines":[{"type":"text","text":"Two branches lend."}]}}],"text":"quote"}
```

### set_sidebar

Change the look of a sidebar, or put blocks that stand together in one (Phase 14). For a block that is in a sidebar, all of it changes.

- **`blocks`** (list of BlockId)
- `look` (Sidebar): Its whole look; without it the blocks are ordinary text again.

```json
{"cmd":"set_sidebar","blocks":["p-side"],"look":{"width":600,"side":"left"}}
```

### insert_saved_text

Put a copy of the saved text called `name` in the report, after the block `after` or at the end. One undo step.

- **`name`** (text)
- `after` (text): A block's id; without it, the end of the last section.

```json
{"cmd":"insert_saved_text","name":"Disclaimer","after":"p-dhaka"}
```

### settle_changes

Accept the tracked changes (or, with `accept` false, reject them): all of them, or only those whose `id` in `changes` is in `ids`. One undo step.

- **`accept`** (true or false)
- `ids` (list of text)

```json
{"cmd":"settle_changes","accept":true}
```

### replace

Replace what `find` finds with `with` (one line of plain text, may be empty): every match, or only the one at `at`. One undo step. The new text takes the formatting of the first letter it replaces. Table cells are changed with `calc_set_cell`.

- **`text`** (text)
- **`with`** (text)
- `at` (FindPlace): A match's `at` from `find`; none when it is no longer there.
- `match_case` (true or false)
- `whole_words` (true or false)

```json
{"cmd":"replace","text":"two loans","with":"a branch"}
```

### undo

Undo the last change to the file, whatever it changed: the open document's text, Calc, charts, look, data or the list of documents. What was typed in another document is undone with that one open. Answers like `document`, with what was undone in `undone`.

```json
{"cmd":"undo"}
```

### redo

Redo the last undone change. A new change means that nothing can be redone.

```json
{"cmd":"redo"}
```

### signback_erase

Step 2: clear specks from a scan's ink with brush strokes.

- **`scan`** (whole number)
- **`strokes`** (list of BrushStroke)

```json
{"cmd":"signback_erase","scan":1,"strokes":[{"points":[[30,200],[40,200]],"radius_mm":3}]}
```

### signback_undo_erase

Step 2: take back the last brush stroke.

- **`scan`** (whole number)

```json
{"cmd":"signback_undo_erase","scan":1}
```

### signback_remove_scan

Drop a scan from the studio.

- **`scan`** (whole number)

```json
{"cmd":"signback_remove_scan","scan":1}
```

### signback_next_round

Open the signed PDF that `signback_save` just wrote, for the next sign-back round; answers like `signback_open_pdf`.

```json
{"cmd":"signback_next_round"}
```

### set_document_font

Set the document font for body text and headings (`None` or empty: Noto Sans).

- `font` (text)
- `scope` (`file`, `document`)

```json
{"cmd":"set_document_font","font":"Noto Sans Bengali"}
```

### set_whole_fonts

Keep the PC's fonts whole in the report's file (`true`), for others to go on writing with them on a PC that lacks them, or only the letters that the report uses (`false`, as for a new report), which makes a much smaller file. It is done at the next save, as far as this PC has the fonts: `notes` say what comes of it, font by font.

- **`on`** (true or false)

```json
{"cmd":"set_whole_fonts","on":true}
```

### set_full_pictures

Keep all the pixels of pictures added from now on (`true`), or only as many as the report's largest page can show at 300 dots an inch (`false`, as for a new report), which makes a much smaller file. Pictures already in the report stay as they are.

- **`on`** (true or false)

```json
{"cmd":"set_full_pictures","on":true}
```

### set_hyphenation

Break long English words at the end of a line with a hyphen, in the whole report (Phase WP), or only in justified text (`false`).

- **`on`** (true or false)
- `scope` (`file`, `document`)

```json
{"cmd":"set_hyphenation","on":true}
```

### set_report_look

Change the report's look: the font, sizes and colours of its text and headings, and whether headings are numbered (Phase 12). What is left out stays as it is. `type_look` in the state has them.

- **`look`** (ReportLook)
- `scope` (`file`, `document`)

```json
{"cmd":"set_report_look","look":{"body_size_pt":12,"number_headings":true}}
```

### save_style

Change the report's own style `id`, name included, or without `id` add a new one (Phase 12). The text that uses it follows. The styles are in the state, by the ids that the text names them by. For the open document alone, `style` is how the file's style `id` looks in it; its name and kind are the file's.

- **`style`** (OwnStyle)
- `id` (StyleId)
- `scope` (`file`, `document`)

```json
{"cmd":"save_style","style":{"name":"Remark","text":{"italic":true}}}
```

### remove_style

Take a style away; text that uses it looks as without it.

- **`id`** (StyleId)

```json
{"cmd":"remove_style","id":"remark"}
```

### follow_file_look

Take back what the open document changes of the file's look (Phase MD): of the style `style`, or without it of the report's look.

- `style` (StyleId)

```json
{"cmd":"follow_file_look"}
```

### set_running

Replace a Master Page's running header or footer (Phase 10 part 3: edited in place on the pages). Every section on that Master Page shows it. `pages` says which of its pages (Phase WP): the first page and even pages take one only when page setup gives them their own.

- **`master_page`** (text)
- **`part`** (`header`, `footer`)
- **`running`** (Running)
- `pages` (`other`, `first`, `even`)

```json
{"cmd":"set_running","master_page":"report-body","part":"footer","running":{"center":[{"type":"text","text":"Page "},{"type":"page_number"}]}}
```

### set_page_setup

Page setup (Phase WP): change a Master Page, so every section on it, or make a copy of it called `new_name` with the changes. `section` puts that section on the page. `all_pages` changes the others too. One undo step.

- **`master_page`** (text)
- `all_pages` (PageSetup): What to set on every Master Page of the report as well, such as a watermark on all pages; without a `label`.
- `new_name` (text)
- `section` (text)
- `setup` (PageSetup)

```json
{"cmd":"set_page_setup","master_page":"report-body","setup":{"paper":"letter","orientation":"landscape"}}
```

### add_image

Import a picture given as bytes (one pasted into the report) into the document and return it: PNG, JPEG or SVG, as base64. An `image` block then shows it. It is made smaller as with `insert_image`, and `as_shapes` does the same.

- **`data_base64`** (text)
- `as_shapes` (true or false)

```json
{"cmd":"add_image","data_base64":"PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSI0MCIgaGVpZ2h0PSIyMCI+PHJlY3Qgd2lkdGg9IjQwIiBoZWlnaHQ9IjIwIiBmaWxsPSIjMDA1YTljIi8+PC9zdmc+"}
```

### calc_set_cell

Set one cell from what the user typed (`=` starts a formula).

- **`col`** (whole number)
- **`input`** (text)
- **`row`** (whole number)
- **`sheet`** (text)

```json
{"cmd":"calc_set_cell","sheet":"Data","row":2,"col":3,"input":"=B2*2"}
```

### calc_add_sheet

Add a sheet.

- **`name`** (text)

```json
{"cmd":"calc_add_sheet","name":"Rates"}
```

### calc_set_sheet_hidden

Show or hide a sheet in the navigator.

- **`hidden`** (true or false)
- **`sheet`** (text)

```json
{"cmd":"calc_set_sheet_hidden","sheet":"Sheet1","hidden":true}
```

### calc_set_cells

Write a block of cells from what was typed or pasted (tab-separated text split by the UI; `=` starts a formula). At most 10,000 cells.

- **`left`** (whole number)
- **`rows`** (list of list of text)
- **`sheet`** (text)
- **`top`** (whole number)

```json
{"cmd":"calc_set_cells","sheet":"Sheet1","top":1,"left":1,"rows":[["Month","Rate"],["June","0.09"]]}
```

### calc_clear

Clear values and formulas in a range.

- **`range`** (CellRange)
- **`sheet`** (text)

```json
{"cmd":"calc_clear","sheet":"Data","range":{"top":4,"left":1,"bottom":4,"right":6}}
```

### calc_paste

Paste the cells of the last `calc_copy` with their top-left corner at (`top`, `left`). Formulas' A1 references move as in Excel; a cut moves the cells and empties where they were, and can be pasted once.

- **`left`** (whole number)
- **`sheet`** (text)
- **`top`** (whole number)
- `mode` (`all`, `formulas`, `values`, `formats`)
- `transpose` (true or false)

```json
{"cmd":"calc_paste","sheet":"Sheet1","top":1,"left":1,"mode":"values"}
```

### calc_undo

Undo the last change to Calc or a chart, with all else that it changed. Refused when a later step changed one of those things too; `undo` takes the steps in order.

```json
{"cmd":"calc_undo"}
```

### calc_redo

Redo the last undone change to Calc or a chart.

```json
{"cmd":"calc_redo"}
```

### calc_create_table

Make a table from a range, or a blank one at the range's corner.

- **`name`** (text)
- **`range`** (CellRange)
- **`sheet`** (text)
- `blank` (BlankTable): Make a blank table of this size instead.
- `header` (true or false): The first row holds the column names.

```json
{"cmd":"calc_create_table","sheet":"Sheet1","name":"Rates","range":{"top":1,"left":1,"bottom":2,"right":2},"header":true}
```

### calc_rename_sheet

Rename a sheet (formulas that use it follow).

- **`name`** (text)
- **`sheet`** (text)

```json
{"cmd":"calc_rename_sheet","sheet":"Data","name":"Numbers"}
```

### calc_delete_sheet

Delete a sheet.

- **`sheet`** (text)

```json
{"cmd":"calc_delete_sheet","sheet":"Sheet1"}
```

### calc_duplicate_sheet

Copy a sheet, placed after it.

- **`sheet`** (text)

```json
{"cmd":"calc_duplicate_sheet","sheet":"Data"}
```

### calc_move_sheet

Move one place left (`-1`) or right (`1`).

- **`by`** (whole number)
- **`sheet`** (text)

```json
{"cmd":"calc_move_sheet","sheet":"Data","by":-1}
```

### calc_set_sheet_color

Tab colour `#RRGGBB`, or none.

- **`sheet`** (text)
- `color` (text)

```json
{"cmd":"calc_set_sheet_color","sheet":"Data","color":"#005A9C"}
```

### calc_rename_table

Rename a table (formulas that use it follow).

- **`name`** (text)
- **`table`** (text)

```json
{"cmd":"calc_rename_table","table":"Deposit_Summary","name":"Deposits"}
```

### calc_delete_table

Delete a table; `keep_cells` leaves its cells in the sheet.

- **`table`** (text)
- `keep_cells` (true or false)

```json
{"cmd":"calc_delete_table","table":"Deposit_Summary","keep_cells":true}
```

### calc_convert_table

Keep the cells, drop the table (formulas are fixed to their cells).

- **`table`** (text)

```json
{"cmd":"calc_convert_table","table":"Deposit_Summary"}
```

### calc_resize_table

Change a table's size: data rows and columns.

- **`columns`** (whole number)
- **`rows`** (whole number)
- **`table`** (text)

```json
{"cmd":"calc_resize_table","table":"Loans","rows":5,"columns":6}
```

### calc_table_edit

Add or delete a table's data row or column from the pages, as one Calc step. `row` is the data row (1-based; 0, the column names, takes column edits and a row below them) and `col` the column (0-based) of the cell it is made from.

- **`col`** (whole number)
- **`edit`** (`row_above`, `row_below`, `delete_row`, `column_left`, `column_right`, `delete_column`)
- **`row`** (whole number)
- **`table`** (text)

```json
{"cmd":"calc_table_edit","table":"Loans","row":1,"col":0,"edit":"row_below"}
```

### calc_define_name

Name a cell or range (`scope` limits it to one sheet).

- **`name`** (text)
- **`refers_to`** (text)
- `scope` (text)

```json
{"cmd":"calc_define_name","name":"TotalLoans","refers_to":"Data!J3"}
```

### calc_update_name

Rename a named cell and change what it points at.

- **`name`** (text)
- **`new_name`** (text)
- **`refers_to`** (text)

```json
{"cmd":"calc_update_name","name":"FirstLoan","new_name":"SecondLoan","refers_to":"Data!C3"}
```

### calc_delete_name

Delete a named cell.

- **`name`** (text)

```json
{"cmd":"calc_delete_name","name":"FirstLoan"}
```

### calc_insert_rows

Insert (`count` > 0) rows above `at`.

- **`at`** (whole number)
- **`count`** (whole number)
- **`sheet`** (text)

```json
{"cmd":"calc_insert_rows","sheet":"Data","at":3,"count":1}
```

### calc_delete_rows

Delete `count` rows starting at `at`.

- **`at`** (whole number)
- **`count`** (whole number)
- **`sheet`** (text)

```json
{"cmd":"calc_delete_rows","sheet":"Data","at":3,"count":1}
```

### calc_insert_columns

Insert (`count` > 0) columns left of `at`.

- **`at`** (whole number)
- **`count`** (whole number)
- **`sheet`** (text)

```json
{"cmd":"calc_insert_columns","sheet":"Data","at":8,"count":1}
```

### calc_delete_columns

Delete `count` columns starting at `at`.

- **`at`** (whole number)
- **`count`** (whole number)
- **`sheet`** (text)

```json
{"cmd":"calc_delete_columns","sheet":"Data","at":7,"count":1}
```

### calc_set_size

Column width or row height in pixels.

- **`columns`** (true or false)
- **`from`** (whole number)
- **`sheet`** (text)
- **`size`** (number)
- **`to`** (whole number)

```json
{"cmd":"calc_set_size","sheet":"Data","columns":true,"from":1,"to":2,"size":120}
```

### calc_set_hidden

Hide or show columns (or rows when `columns` is false) `from` to `to`.

- **`columns`** (true or false)
- **`from`** (whole number)
- **`hidden`** (true or false)
- **`sheet`** (text)
- **`to`** (whole number)

```json
{"cmd":"calc_set_hidden","sheet":"Data","columns":true,"from":5,"to":6,"hidden":true}
```

### calc_freeze

Freeze the top rows and left columns (0 to unfreeze).

- **`columns`** (whole number)
- **`rows`** (whole number)
- **`sheet`** (text)

```json
{"cmd":"calc_freeze","sheet":"Data","rows":1,"columns":1}
```

### calc_format

Number format, bold, italic, colours, borders or alignment for a range.

- **`change`** (FormatChange2)
- **`range`** (CellRange)
- **`sheet`** (text)

```json
{"cmd":"calc_format","sheet":"Data","range":{"top":2,"left":3,"bottom":4,"right":3},"change":{"type":"decimals","value":1}}
```

### calc_merge

Merge the cells of a range (all in one, or each row) or split them. The first content among them stays. A merge can't cross the edge of a table or its row of column names.

- **`change`** (`merge`, `center`, `across`, `unmerge`)
- **`range`** (CellRange)
- **`sheet`** (text)

```json
{"cmd":"calc_merge","sheet":"Sheet1","range":{"top":1,"left":1,"bottom":1,"right":3},"change":"center"}
```

### chart_from_table

A chart spec built from calculation table columns.

- **`kind`** (`bar`, `horizontal_bar`, `stacked_bar`, `line`, `dual_axis_combo`, `waterfall`, `pie`, `donut`, `heatmap`, `scatter`)
- **`series_columns`** (list of SeriesColumn)
- **`table`** (text)
- `category_column` (text)
- `skip_totals` (true or false): Leave out "Total" rows made by a Group step's totals.

```json
{"cmd":"chart_from_table","table":"Loans","kind":"bar","category_column":"Branch","series_columns":[{"column":"Amount"}]}
```

### chart_from_view

A chart spec built from a Data Panel view's columns (the view is run, up to the chart's point limit).

- **`kind`** (`bar`, `horizontal_bar`, `stacked_bar`, `line`, `dual_axis_combo`, `waterfall`, `pie`, `donut`, `heatmap`, `scatter`)
- **`series_columns`** (list of SeriesColumn)
- **`view`** (text)
- `category_column` (text)
- `skip_totals` (true or false): Leave out "Total" rows made by a Group step's totals.

```json
{"cmd":"chart_from_view","view":"view1","kind":"bar","category_column":"Branch","series_columns":[{"column":"Amount"}]}
```

### chart_save

Store a chart (new when `id` is absent); returns its ID for a Chart block. With a binding the chart stays live.

- **`spec`** (ChartSpec)
- `binding` (ChartBinding)
- `id` (text)

```json
{"cmd":"chart_save","spec":{"kind":"bar","title":"Loans by branch","categories":["Dhaka","Khulna"],"series":[{"name":"Amount","values":[1250.5,980]}]},"binding":{"table":"Loans","category_column":"Branch","series_columns":["Amount"]}}
```

### chart_rename

Give a chart a name (empty clears it).

- **`id`** (text)
- **`name`** (text)

```json
{"cmd":"chart_rename","id":"chart1","name":"Branches"}
```

### chart_duplicate

Copy a chart (spec and live link); answers with the new ID.

- **`id`** (text)

```json
{"cmd":"chart_duplicate","id":"chart1"}
```

### chart_delete

Delete a chart. A chart placed in the document is deleted only with `remove_from_document`, which removes its blocks in the same undo step.

- **`id`** (text)
- `remove_from_document` (true or false)

```json
{"cmd":"chart_delete","id":"chart1","remove_from_document":true}
```

### doc_new_table

Make a Calc table for the document on the "Document tables" sheet: blank (`columns` x `rows`) or from pasted cells.

- **`name`** (text)
- `cells` (list of list of text): Pasted cells, tab-separated text already split by the UI.
- `columns` (whole number)
- `header` (true or false): The first pasted row holds the column names.
- `rows` (whole number)

```json
{"cmd":"doc_new_table","name":"Rates","cells":[["Month","Rate"],["June","0.09"]],"header":true}
```

### data_paste

Add pasted text as a source (kept for this session only until it is sent to a Calc table).

- **`name`** (text)
- **`text`** (text)

```json
{"cmd":"data_paste","name":"Branches","text":"Branch\tCity\nDhaka\tDhaka\nKhulna\tKhulna\n"}
```

### data_remove_source

Remove a source and the pipelines reading it, or (given a view's pipeline ID) that view; views built on what goes are removed too.

- **`source`** (text)

```json
{"cmd":"data_remove_source","source":"src1"}
```

### data_add_view

A new view on another pipeline's output, with its own name and steps (the pivot table builder makes these).

- **`input`** (text)
- **`name`** (text)
- `pivot` (PivotLayout): The pivot table builder's layout, kept for Edit pivot.
- `steps` (list of Step)

```json
{"cmd":"data_add_view","input":"view1","name":"Large loans","steps":[{"op":"filter","condition":{"kind":"compare","op":"gt","left":{"kind":"column","name":"Amount"},"right":{"kind":"literal","value":1000}}}]}
```

### add_pivot

Make a pivot table: a Data view that sums up a table or view. `values` say what to work out: "Sum of Amount", "Count". Then `data_send_to_calc`, with its `view`, makes a table for the report.

- **`from`** (text): A table or view, by name.
- `blank_lines` (true or false): A blank line after each group, in the report.
- `calculated_fields` (list of text): Fields worked out from sums: "Profit = Sales - Cost". Then put "Profit" in `values`.
- `columns` (list of text): The same, for columns.
- `conditions` (list of text): Keep: "Branch top 10 by Count" (or bottom), "Branch where Count > 5", "Branch contains Dhaka" (or begins with), "Date >= 2026-01-01", "Amount between 1 and 5".
- `filters` (list of PivotFilter): Rows that count: a column and the values to `keep`, or the document `setting` whose value to keep.
- `form` (`tabular`, `outline`, `compact`): The look in the report: `tabular`, a column for each of `rows`; `outline`, with a row for each group's name too; or `compact`, all in one column. The Calc table always keeps every row and label.
- `formats` (list of text): Number formats: "Count: thousands" (or number, percent, taka, accounting, #,##0.0).
- `name` (text): Its name.
- `repeat_labels` (true or false): False: a group's label stands only in its first row.
- `rows` (list of text): Columns whose values become the rows. Groups: "Date by month" (or year, quarter, month name, week, day), "Amount by 1000", "Amount by 0, 1000, 5000".
- `sort` (list of text): The order: "Branch by Sum of Amount" (largest first), "Branch by Count, smallest first", "Month descending".
- `subtotals_on_top` (true or false): With `subtotals`: each stands above its group, not below it.
- `total_column` (true or false): With `columns`: a Total column too.
- `totals` (`none`, `grand`, `subtotals`): Total rows: `grand` (at the end) or `subtotals` (in each group too).
- `values` (list of text): Sum, Average, Count, Distinct count, Min, Max, Median, Standard deviation, Variance, Product, First or Last, "of" and a column. After "as", how it is shown: share of grand total (or row, column, parent total), difference (or % difference) from Month = Jan, rank, rank smallest first, running total in Month.

```json
{"cmd":"add_pivot","from":"Loans","name":"By branch","rows":["Branch"],"values":["Sum of Amount"],"totals":"grand","sort":["Branch by Sum of Amount"]}
```

### change_pivot

Change a pivot table; what is left out stays as it is. Charts that read it follow; a Calc table made from it does with `refresh_all`.

- **`pivot`** (text): The pivot table's name.
- `blank_lines` (true or false)
- `calculated_fields` (list of text): All its calculated fields, as in `add_pivot`.
- `closed` (list of text): All the groups that are closed in the report, by name: `East`, or `East > Gulshan` for a group in a group. They show only their subtotal. An empty list opens all.
- `columns` (list of text)
- `conditions` (list of text)
- `filters` (list of PivotFilter)
- `form` (`tabular`, `outline`, `compact`)
- `formats` (list of text)
- `from` (text): Another table or view to read.
- `name` (text): A new name.
- `repeat_labels` (true or false)
- `rows` (list of text): All its rows, columns, values, filters or formats, as in `add_pivot`.
- `sort` (list of text): The whole order or all conditions, as in `add_pivot`; an empty list takes them off.
- `subtotals_on_top` (true or false)
- `total_column` (true or false)
- `totals` (`none`, `grand`, `subtotals`)
- `values` (list of text)

```json
{"cmd":"change_pivot","pivot":"By branch","values":["Sum of Amount","Count","Sum of Amount as share of grand total","Sum of Amount as running total in Branch","Tax"],"formats":["Sum of Amount: thousands"],"form":"compact","conditions":["Branch top 2 by Sum of Amount"],"calculated_fields":["Tax = Amount * 0.15"]}
```

### data_update_view

Replace a view's name, steps and pivot layout (Edit pivot). Charts that read the view are refreshed.

- **`name`** (text)
- **`view`** (text)
- `pivot` (PivotLayout)
- `steps` (list of Step)

```json
{"cmd":"data_update_view","view":"view2","name":"First loans","steps":[{"op":"limit","count":2}]}
```

### data_set_steps

Replace a pipeline's Applied Steps.

- **`pipeline`** (text)
- **`steps`** (list of Step)
- `off` (list of whole number): Steps switched off, by position.

```json
{"cmd":"data_set_steps","pipeline":"view1","steps":[{"op":"sort","by":[{"column":"Amount","descending":true}]}]}
```

### data_set_steps_text

Replace a pipeline's Applied Steps with steps read from text. A line that cannot be read is refused with its number, and nothing changes.

- **`pipeline`** (text)
- **`text`** (text)

```json
{"cmd":"data_set_steps_text","pipeline":"view1","text":"limit 2;"}
```

### data_add_calc_source

Use a Calc table as a data source.

- **`table`** (text)

```json
{"cmd":"data_add_calc_source","table":"Loans"}
```

### data_add_relationship

Link two tables (part 4b-7d): `many_column` of `many` matches `one_column` of `one`, whose values should each appear once.

- **`many`** (text)
- **`many_column`** (text)
- **`one`** (text)
- **`one_column`** (text)
- `kind` (`one_to_many`, `one_to_one`)

```json
{"cmd":"data_add_relationship","many":"view1","many_column":"Branch","one":"view2","one_column":"Branch"}
```

### data_remove_relationship

Remove a link (refused while a table reads columns through it).

- **`relationship`** (text)

```json
{"cmd":"data_remove_relationship","relationship":"link1"}
```

### data_sql_undo

Undo the last SQL change to a SQL table (part 4b-6b). Refused when a later step changed the data too; `undo` takes the steps in order.

```json
{"cmd":"data_sql_undo"}
```

### data_sql_run

Check and run one SQL statement: a read of the Data views, or a change to a SQL table (part 4b-6b).

- **`sql`** (text)
- `keep` (true or false): Keep the statement in the file's SQL history, where people find it again. Anyone who gets the file can read it.
- `limit` (whole number)
- `timeout_secs` (whole number): Time limit in seconds (5 to 300; 30 when absent).

```json
{"cmd":"data_sql_run","sql":"SELECT Branch, sum(Amount) AS Total FROM calc_loans GROUP BY Branch ORDER BY Branch"}
```

### data_rename_source

Rename a source (its display name).

- **`name`** (text)
- **`source`** (text)

```json
{"cmd":"data_rename_source","source":"src1","name":"Loan book"}
```

### data_send_to_calc

Copy a pipeline's output into a calculation table.

- **`pipeline`** (text): The Data view: its ID, name or SQL name.
- **`table`** (text)

```json
{"cmd":"data_send_to_calc","pipeline":"view1","table":"Loan_List"}
```

### refresh_all

Re-run every pipeline that feeds a table (refused while any linked file waits for approval).

```json
{"cmd":"refresh_all"}
```

## Commands that open a file

### open_document

Pick a `.dgd` file and open it. Refused while the open one has changes that aren't saved, unless `discard_unsaved` is true.

- `discard_unsaved` (true or false)
- `file` (text): Full path of the file to open, inside a folder this agent was given.

```json
{"cmd":"open_document","file":"C:\\Reports\\loans.dgd"}
```

### signback_open_pdf

Sign-back Review Studio, step 1: pick the exported PDF that was printed and signed, or a signed PDF that was printed and signed again: its next sign-back round. The scans of an earlier PDF leave the studio; in the app, a review of this PDF kept from before comes back.

- `file` (text): Full path of the file to open, inside a folder this agent was given.

```json
{"cmd":"signback_open_pdf","file":"C:\\Reports\\loans.pdf"}
```

### signback_add_scan

Step 1: pick a scan or photo of a signed page and check it against the PDF. `page` (1-based) skips the search for the page. The scan is lined up by the corner marks of a DocuGrid export, and by the print on the page for any other PDF, which is a weaker check (`lined_up_by` and `notes` say so). `line_up`: `marks` or `content` picks one. When the answer is an error with `alike_pages`, ask the person which of them it is; with `line_up`, the scan can be tried that way. `again` tries the scan that was refused last, with no file to pick. With `by_hand` in the error, the scan can be lined up by hand: `spots` gives 3 or 4 places found on both the page and the scan (`signback_refused_scan` shows them), with `page` and `again`; the print still has to agree with them, and it is a weaker check.

- `again` (true or false)
- `file` (text): Full path of the file to open, inside a folder this agent was given.
- `line_up` (`marks`, `content`)
- `page` (whole number)
- `spots` (list of ScanSpot)

```json
{"cmd":"signback_add_scan","file":"C:\\Reports\\page1.png"}
```

### insert_image

Pick a picture, import it into the document and return it. One with more pixels than the page can show is made smaller (see `set_full_pictures`), and `note` says so. `as_shapes` redraws a simple logo as shapes, which stay sharp at any size.

- `as_shapes` (true or false)
- `file` (text): Full path of the file to open, inside a folder this agent was given.

```json
{"cmd":"insert_image","file":"C:\\Reports\\logo.png"}
```

### data_add_file

Pick a file and link it as a source (with a pipeline for it).

- **`format`** (`csv`, `parquet`, `excel`)
- `file` (text): Full path of the file to open, inside a folder this agent was given.

```json
{"cmd":"data_add_file","format":"csv","file":"C:\\Reports\\branches.csv"}
```

## Commands that save the report

### save

Save (asks where the first time).

- `file` (text): Full path of the .dgd file to save to, inside a folder this agent may edit. Needed only when the document has never been saved; leave it out to save in place.

```json
{"cmd":"save"}
```

### save_as

Save under a new name.

- `file` (text): Full path of the .dgd file to save to, inside a folder this agent may edit. Needed only when the document has never been saved; leave it out to save in place.

```json
{"cmd":"save_as","file":"C:\\Reports\\loans.dgd"}
```

## Commands that export a file

### export_pdf

Export to PDF (asks where).

- **`preset`** (`print`, `digital`, `print_shop`)
- `changes` (true or false): Show the tracked changes, each in its author's colour (default: the final text, with all of them made).
- `file` (text): Full path of the file to write, inside a folder this agent may export to.
- `group` (GroupExport): Export the documents of a group as one PDF, with one sign-back mark and one hash (default: the open document).
- `hidden_layers` (list of PdfLayer): Layers that start switched off when the PDF is opened.
- `layers` (true or false): Put content on switchable PDF layers (default on).
- `merge` (MailMerge): Mail merge: export the open document once for each row of a table.
- `signback_marks` (true or false): Draw the 1 mm sign-back corner marks (default on).

```json
{"cmd":"export_pdf","preset":"digital","file":"C:\\Reports\\loans.pdf"}
```

### export_docx

Export an editable Word copy (asks where).

- `changes` (true or false): Keep the tracked changes, as Word's own (default: the final text, with all of them made).
- `file` (text): Full path of the file to write, inside a folder this agent may export to.
- `group` (GroupExport): Export the documents of a group as one Word file (default: the open document).
- `merge` (MailMerge): Mail merge: export the open document once for each row of a table.

```json
{"cmd":"export_docx","file":"C:\\Reports\\loans.docx"}
```

### signback_save

Step 3: merge the ink and save the signed PDF (asks where). Say yes only for what a person looked at: `accept_findings` for pages with tamper warnings, `accept_weaker_check` for scans lined up by content, `accept_signature_break` for a PDF with `digital_signatures`. Without one that is needed, nothing is saved and the answer names it.

- `accept_findings` (true or false)
- `accept_signature_break` (true or false)
- `accept_weaker_check` (true or false)
- `file` (text): Full path of the file to write, inside a folder this agent may export to.

```json
{"cmd":"signback_save","file":"C:\\Reports\\loans-signed.pdf"}
```

## Commands for people only

An agent or script that sends one is refused.

- `recent_files`: the list of recent reports is for people; agents open files with open_document.
- `open_recent`: the list of recent reports is for people; agents open files with open_document.
- `forget_recent`: the list of recent reports is for people; agents open files with open_document.
- `keep_safe`: recovery copies are for people working in DocuGrid; agents save with save.
- `recovery_copies`: recovery copies are for people working in DocuGrid; agents save with save.
- `recover`: recovery copies are for people working in DocuGrid; agents save with save.
- `drop_recovery`: recovery copies are for people working in DocuGrid; agents save with save.
- `versions`: the versions kept in a report are for people working in DocuGrid.
- `keep_version`: the versions kept in a report are for people working in DocuGrid.
- `restore_version`: the versions kept in a report are for people working in DocuGrid.
- `drop_versions`: the versions kept in a report are for people working in DocuGrid.
- `compare_versions`: the versions kept in a report are for people working in DocuGrid.
- `unlock`: passphrases and keyfiles are for people.
- `find_in_text`: it searches the text in the app's SQL Editor and Steps Editor; agents have the text they write themselves.
- `learn_word`: the writing settings and the user's own dictionary are for people.
- `ignore_grammar`: the writing settings and the user's own dictionary are for people.
- `writing_settings`: the writing settings and the user's own dictionary are for people.
- `set_writing_settings`: the writing settings and the user's own dictionary are for people.
- `print`: printing is for people at the Windows app; agents can export a PDF.
- `signback_reviews`: the sign-back reviews kept on this PC are for people; agents open the PDF with signback_open_pdf and see what is in the studio with signback_state.
- `signback_open_review`: the sign-back reviews kept on this PC are for people; agents open the PDF with signback_open_pdf and see what is in the studio with signback_state.
- `signback_drop_review`: the sign-back reviews kept on this PC are for people; agents open the PDF with signback_open_pdf and see what is in the studio with signback_state.
- `open_link`: agents can't open links outside DocuGrid.
- `pivot_figure`: it says what a click on a cell of a pivot table is at; agents name the figure to pivot_rows.
- `close_window`: agents have no windows.
- `open_editor_window`: agents have no windows.
- `data_sql_clear_log`: only a person can clear the SQL change log.
- `data_sql_clear_history`: only a person can clear the SQL history.
- `trust_approve`: only a person can trust linked files and saved SQL views.
- `trust_approve_all`: only a person can trust linked files and saved SQL views.
- `passphrase_strength`: passphrases and keyfiles are for people.
- `generate_passphrase`: passphrases and keyfiles are for people.
- `protect`: passphrases and keyfiles are for people.
- `unprotect`: passphrases and keyfiles are for people.
