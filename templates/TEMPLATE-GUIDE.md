# Writing DocuGrid templates

A template is a starting point for a document: a letterhead, a letter, a
memo, a report. It holds the page design, the starting text, the pictures
and the **fields**: places like `{{recipient_name}}` that are filled in
each time someone makes a document from it.

This guide is written so that you can give it to an AI model (ChatGPT,
Claude, Gemini and the like) together with your request, and get back a
template that works. It is also the full reference for writing one by hand.

- [How to make a template with an AI model](#how-to-make-a-template-with-an-ai-model)
- [The template file](#the-template-file)
- [Fields](#fields)
- [Pictures](#pictures)
- [The theme: page designs and text styles](#the-theme-page-designs-and-text-styles)
- [The document: sections, blocks and text](#the-document-sections-blocks-and-text)
- [What a template can't hold yet](#what-a-template-cant-hold-yet)
- [Checking a template and making a document](#checking-a-template-and-making-a-document)
- [Rules for the AI model](#rules-for-the-ai-model)
- [The examples](#the-examples)

## How to make a template with an AI model

1. Copy this whole guide into the chat.
2. Ask for what you want, for example: *"Make a DocuGrid template for a
   formal letter on our letterhead. Our logo file is logo.png. Fields:
   date, recipient's name, address and subject. Footer: our address."*
3. Save the answer as a file ending in `.json`, for example
   `letter.json`, in a new folder. Put your logo file in the same folder.
4. Check it (see [Checking a template](#checking-a-template-and-making-a-document)):
   `dgd template check letter.json`
5. If the check lists problems, paste the whole list back to the model and
   ask it to fix all of them. Check again until it says
   *"The template is fine."*
6. In DocuGrid, click **From template** at the top, pick the file, fill in
   the fields and click **Make document**.

## The template file

One JSON file, plus the pictures it uses in the same folder:

```json
{
  "format": "docugrid-template",
  "version": 1,
  "name": "Formal letter",
  "description": "A one-page letter on the company letterhead.",
  "fields": [ ... ],
  "images": { "logo": "logo.png" },
  "theme": { ... },
  "document": { ... }
}
```

| Key | Needed | What it is |
|---|---|---|
| `format` | yes | Always `"docugrid-template"`. |
| `version` | yes | Always `1`. |
| `name` | yes | 1 to 80 characters, shown when picking a template. |
| `description` | no | Up to 300 characters on what it is for. |
| `fields` | no | Places to fill in. See [Fields](#fields). |
| `images` | no | Pictures by key. See [Pictures](#pictures). |
| `theme` | no | Page designs and text styles. Leave it out for DocuGrid's own. |
| `document` | yes | The starting text. See [The document](#the-document-sections-blocks-and-text). |

JSON rules that catch people out: every key and text is in double quotes,
there is no comma after the last item of a list or object, and there are
no comments. Any key DocuGrid doesn't know is an error, so spell keys
exactly as written here.

## Fields

A field is a place filled in when a document is made. Write `{{name}}`
in any text: paragraphs, headings, lists, captions, the document title, and
the theme's headers, footers and watermark.

```json
"fields": [
  { "name": "recipient_name", "label": "Recipient's name", "example": "Ms Farhana Rahman", "required": true },
  { "name": "subject", "label": "Subject", "example": "Renewal of the service agreement" }
]
```

| Key | Needed | What it is |
|---|---|---|
| `name` | yes | Used as `{{name}}`. A lower-case letter, then lower-case letters, digits or `_`; at most 40. Each name once. |
| `label` | yes | What to ask for, 1 to 60 characters. |
| `example` | no | A sample value, shown as a hint. |
| `required` | no | `true`: a document can't be made without it. Default `false`. |

- A field left empty shows its label in square brackets, such as
  `[Recipient's name]`, so the person sees what to type.
- Values are plain text of at most 500 characters, on one line. Use
  separate fields for separate lines, with `line_break` between them.
- A `{{name}}` must sit inside one text item; don't split it across
  items with different formatting.
- Up to 64 fields. Every `{{name}}` must be listed in `fields`; a listed
  field that no text uses is reported as a warning.

## Pictures

```json
"images": { "logo": "logo.png", "signature": "signature.png" }
```

- The key (`logo`) is what image blocks and master pages name in `"asset"`. Keys follow the
  same rule as field names.
- The value is a file name in the template's folder: PNG, JPEG or SVG, at
  most 8 MB. Just the name: no folders, no `..`.
- Up to 16 pictures. A picture that nothing uses is a warning.
- Pictures are centred on the page unless `place` says otherwise, at their own size or the text width,
  whichever is smaller.

## The theme: page designs and text styles

```json
"theme": {
  "typography": { ... },
  "master_pages": { "letter": { ... }, "body": { ... } }
}
```

Leave out `theme` to use DocuGrid's own. Leave out `master_pages` to keep
DocuGrid's four: `cover`, `front-matter` (contents, lists of tables and
figures; page numbers i, ii, iii), `report-body` (page numbers 1, 2, 3)
and `wide-landscape`. If you give `master_pages`, they replace those four.

### typography

Every key is optional; the default is shown.

| Key | Default | Allowed |
|---|---|---|
| `body_size_pt` | `10.5` | 6 to 24 |
| `heading_size_pt` | `[17, 13.5, 11.5]` | three sizes, for Heading 1, 2 and 3; each 6 to 48 |
| `text_color` | `"#1F2328"` | `#RRGGBB` |
| `heading_color` | `"#0B3D6B"` | `#RRGGBB` |
| `link_color` | `"#0B5CAD"` | `#RRGGBB` |
| `callout_fill` | `"#EEF3F8"` | `#RRGGBB`: the background of callout paragraphs |
| `leading_em` | `0.65` | 0.3 to 2.0: space between lines |
| `number_headings` | `true` | `true` numbers headings 1, 1.1, 1.1.1 |
| `number_equations` | `true` | `true` numbers display equations (1), (2) |
| `hyphenate` | `false` | `true` breaks long English words at the end of a line with a hyphen |
| `table_supplement` | `"Table"` | word before table numbers |
| `figure_supplement` | `"Figure"` | word before figure numbers |
| `contents_title` | `"Contents"` | title of the table of contents |
| `tables_title` | `"List of Tables"` | title of the list of tables |
| `figures_title` | `"List of Figures"` | title of the list of figures |
| `font` | Noto Sans | a font name. DocuGrid ships Noto Sans, Noto Sans Bengali and Noto Naskh Arabic; any other font is used only on PCs that have it |

### master_pages

A Master Page is a page design. Each section of the document names one.
Keys of `master_pages` are names of 1 to 64 letters, digits, `_` or `-`,
such as `"letter"` or `"report-body"`; up to 64 Master Pages.

| Key | Needed | Default | Allowed |
|---|---|---|---|
| `label` | yes | | 1 to 200 characters, shown in the app |
| `paper` | no | `"a4"` | `"a4"`, `"a3"`, `"letter"`, `"legal"`, or a size of your own in millimetres, upright: `{"custom": {"width_mm": 176, "height_mm": 250}}`, each 50 to 558 and the width no more than the height |
| `orientation` | no | `"portrait"` | `"portrait"`, `"landscape"` |
| `margins` | no | `{"top": 25, "bottom": 22, "left": 22, "right": 22}` | each 5 to 80, in millimetres; give all four. They must leave at least 30 mm for text each way |
| `binding` | no | none | room for the binding, added to one margin: `{"width_mm": 10, "side": "left"}`; 0 to 50, and `"left"`, `"right"` or `"top"` |
| `mirror_margins` | no | `false` | `true` for printing on both sides: `left` is then the margin at the bound edge and `right` the one at the outer edge, on odd and even pages |
| `columns` | no | `1` | `1` or `2` |
| `header` | no | empty | a running line, see below |
| `footer` | no | empty | a running line, see below |
| `first_page` | no | none | `{"header": ..., "footer": ...}` for the first page of each section on this page; what you leave out is empty |
| `even_pages` | no | none | the same, for the 2nd, 4th, 6th … page of the report |
| `watermark` | no | none | `{"text": "DRAFT", "color": "#9AA4AE", "opacity_percent": 18, "size_pt": 64}`; opacity 0 to 100, size 12 to 300. Or a picture in place of `text`: `{"picture": {"asset": "logo", "width_percent": 50}}`, 5 to 100 percent of the page's width. `"straight": true` leaves it unslanted |
| `background` | no | none | any of a `color`, a `picture` and a `band`, see below |
| `border` | no | none | a line round the page, see below |
| `line_numbers` | no | none | numbers in the margin beside the lines: `{"restart": "page", "every": 1}`. `restart`: `"page"`, `"section"` or `"report"` (counts on); `every` 1 to 100: `5` shows only 5, 10, 15 … |
| `numbering` | no | `"arabic"` | `"none"`, `"arabic"` (1, 2), `"lower_roman"` (i, ii), `"upper_roman"` (I, II), `"bangla"` (১, ২), `"arabic_indic"` (١, ٢) |
| `restart_numbering` | no | `false` | `true` starts page numbers at 1 in this section |
| `show_document_title` | no | `false` | `true` prints the document title at the top of the section (for covers) |
| `generated` | no | `[]` | lists printed at the start of the section: `"table_of_contents"`, `"list_of_tables"`, `"list_of_figures"` |

**Background and border.** The picture covers the whole page, and what does
not fit its shape is cut off. A band is 1 to 300 mm wide, along `"top"`,
`"bottom"`, `"left"` or `"right"` (with `mirror_margins`, `left` is the bound
edge and `right` the outer one):

```json
"background": {
  "color": "#F4F7FA",
  "picture": { "asset": "photo", "opacity_percent": 40 },
  "band": { "edge": "left", "width_mm": 15, "color": "#0B3D6B" }
},
"border": { "edges": ["top", "bottom", "left", "right"], "style": "solid", "width_pt": 1, "color": "#0B3D6B", "distance_mm": 10 }
```

In `border` everything can be left out: these are the usual values. `style`
is `"solid"`, `"dashed"`, `"dotted"` or `"double"`, `width_pt` 0.25 to 6, and
`distance_mm` 3 to 40 from the paper's edge, but no more than the margin.
Keep a background pale: the text has to be easy to read on it.

**Running lines (header and footer)** have three places, each a list of
parts: `start` (left), `center` and `end` (right). At most 24 parts in
one line. A part is one of:

```json
{ "type": "text", "text": "Your Company Ltd" }
{ "type": "page_number" }
{ "type": "page_count" }
{ "type": "document_title" }
{ "type": "section_title" }
{ "type": "date", "style": "long" }
{ "type": "picture", "asset": "logo", "height_mm": 12 }
```

A `date` is the day the PDF is made. Its `style` is `"long"` (24 December
2026, the usual), `"short"` (24 Dec 2026), `"numeric"` (24/12/2026), `"iso"`
(2026-12-24), `"month"` (December 2026) or `"bangla"` (২৪ ডিসেম্বর ২০২৬). A
`picture`'s `asset` is a key of `images`, and its height 3 to 60 mm (10 when
left out); one too tall for the page's margin is shown smaller.

For example, "Page 3 of 10" on the right:

```json
"footer": { "end": [ { "type": "text", "text": "Page " }, { "type": "page_number" }, { "type": "text", "text": " of " }, { "type": "page_count" } ] }
```

Header and footer text is at most 200 characters per part and can hold
fields.

## The document: sections, blocks and text

```json
"document": {
  "title": "Letter: {{subject}}",
  "sections": [
    { "master_page": "letter", "blocks": [ { "content": { ... } }, ... ] }
  ]
}
```

- `title`: the document's title (in the PDF's properties, and in headers
  that show `document_title`). If left out, the template's `name` is used.
- `sections`: at least one. Each section starts on a new page, with its
  Master Page.
- `id`s and `schema_version` may be left out everywhere; they are filled
  in. If you give ids, they are 1 to 64 letters, digits, `_` or `-`, each
  used once.
- `saved_texts`: standard texts to go with the report (see
  [Saved texts](#saved-texts)). May be left out.
- `sources` and `citation_style`: the works the report cites (see
  [Sources and citations](#sources-and-citations)). May be left out.
- `endnotes_at`: where endnotes are printed: `"report"` (at the end of the
  report, the usual) or `"section"` (at the end of the section they are in).
- `details`: `{"author": "", "subject": "", "keywords": ["", ""]}`, written to
  the properties of the PDF and the Word copy, not on the pages. May be left
  out, as may each of the three.

### A section

| Key | Needed | What it is |
|---|---|---|
| `master_page` | yes | the name of a Master Page in the theme |
| `title` | no | the section's name, shown in the outline and by `section_title` in headers |
| `columns` | no | `{"count": 2, "gap_mm": 6, "line": false}`: count 2 to 4, gap 4 to 20 mm |
| `blocks` | yes | the section's blocks, in order (may be empty) |

### A block

```json
{ "content": { "type": "paragraph", "inlines": [ { "type": "text", "text": "Hello" } ] } }
```

Besides `content`, a block may have:

| Key | Allowed | What it is |
|---|---|---|
| `dir` | `"auto"`, `"ltr"`, `"rtl"` | text direction. Use `"rtl"` for Arabic |
| `lang` | `"en"`, `"bn"`, `"ar"` | the block's language, for letter shapes and PDF readers (spelling goes by the letters used) |
| `span` | `true`, `false` | in a section with columns: `true` runs across all columns |
| `format` | an object, see below | a paragraph's, heading's or list's spacing, indents, tab stops and page flow |

`format` holds only what differs from the report's own spacing:

| Key | Allowed | What it is |
|---|---|---|
| `space_before_pt`, `space_after_pt` | 0 to 200 | Space above and below in points. Between two blocks the larger of the two holds. For a list, around the whole list. |
| `line_percent` | 70 to 400 | Line spacing: `100` is single, `150` is 1.5 lines. |
| `indent_start_tenths_mm`, `indent_end_tenths_mm` | 0 to 1000 | Indents in tenths of a mm (`100` is 10 mm): of the side the text starts at (left; right for Arabic), and of the other. |
| `first_line_tenths_mm` | -500 to 500 | How much further in a paragraph's first line starts. Negative: a hanging indent, all lines but the first further in. |
| `tabs` | up to 20 stops, in order | A paragraph's tab stops, such as `[{"at_tenths_mm": 1200, "align": "end", "leader": "dots"}]`: `at_tenths_mm` 1 to 5000 from the column's start (not the indent); `align` `"start"` (the usual; left, or right for Arabic), `"center"`, `"end"` or `"decimal"` (the decimal point at the stop); `leader` `"none"`, `"dots"`, `"dashes"` or `"line"`. A tab in the text (`\t` in JSON) goes to the next stop; past the last, to the next 12.7 mm. |
| `keep_with_next`, `keep_together`, `page_break_before` | `true` | Keep it on the page of the next block; keep all its lines on one page; start it on a new page (not in page columns). |
| `allow_lone_lines` | `true` | Lets a page start or end with a single line of it. Left out, a page keeps at least two lines of a paragraph together. |
| `drop_cap_lines` | 2 to 6 | A paragraph's first letter, this many lines tall, with the lines beside it set in. |
| `border` | an object | Lines round it: `top`, `bottom`, `start`, `end` (`true` for each edge with a line), `style` (`"solid"`, `"dashed"`, `"dotted"`, `"double"`), `width_tenths_pt` 2 to 60, `color`, `padding_tenths_mm` 0 to 100. An empty paragraph with only `bottom` is a divider line. |
| `shading` | `#RRGGBB` | The colour behind it. |
| `no_line_numbers`, `no_hyphenation` | `true` | Leaves its lines out of the line numbers; never breaks its words. |

The kinds of `content`:

| `type` | Keys | Notes |
|---|---|---|
| `paragraph` | `inlines`; `style`: `"normal"`, `"callout"`, `"quote"`; `align`: `"start"`, `"center"`, `"end"`, `"justify"` | `"start"` is left (right for Arabic). An empty `inlines` list is an empty line to type in. |
| `heading` | `level`: 1, 2 or 3; `inlines` | The first heading must be level 1, and a level may not be skipped (2 after 1, 3 after 2). |
| `list` | `ordered`: `true` (1, 2, 3) or `false` (bullets); `items` | Each item is `{"inlines": [...], "children": [...]}`; `children` are sub-items. |
| `equation` | `latex` | A display equation in LaTeX, such as `"\\frac{a}{b} \\times 100"` (backslashes doubled in JSON). |
| `image` | `asset`: a key of `images`; `alt`: what the picture shows (needed); `caption`: inlines; `crop`; `place` | `place`: `"left"`, `"center"` (the usual) or `"right"`. `crop`: `{"left": 0, "top": 0, "right": 0, "bottom": 0}` in thousandths of the picture cut from each edge. |
| `page_break` | none | Starts a new page. |
| `bibliography` | `all`: `true` or `false` | The list of the works cited, made from `sources`; `true` lists every source. |
| `index` | none | The words marked with `index` (see `marks` below), in order, with their page numbers. |
| `contents` | `list`: `"headings"` (the usual), `"tables"` or `"figures"`; `title` (optional; `""` for none); `levels`: 1 to 3, headings only | A contents list with page numbers. The `front-matter` Master Page starts with such lists already. |
| `column_break` | none | Starts the next column (a new page with one column). |

### Text inside a block (inlines)

| `type` | Keys | Notes |
|---|---|---|
| `text` | `text`; `marks` (optional) | The text itself. |
| `line_break` | none | A new line in the same paragraph. |
| `math` | `latex` | Math inside a line. |
| `footnote` | `inlines`; `endnote`: `true` (optional) | A footnote, or with `endnote` a note printed at the end (see `endnotes_at`), numbered i, ii, iii. It can't hold another note. |
| `cross_ref` | `target`: a block `id` | "see Table 3"; the block must have that id. |
| `citation` | `source`: a source's `id`; `pages` (optional), such as `"12"` or `"12-14"` | "(Bangladesh Bank, 2023, p. 12)"; the source must be in `sources`. |

`marks` (all optional) format a text item:

| Key | Allowed |
|---|---|
| `bold`, `italic`, `underline`, `strike` | `true` or `false` |
| `color` | `#RRGGBB` text colour |
| `highlight` | `#RRGGBB` background |
| `font` | a font name (see `typography.font`) |
| `size_half_pt` | size in half-points: 22 is 11 pt; 2 to 1638 |
| `script` | `"super"` or `"sub"`: raised or lowered, as in 10² and H₂O |
| `small_caps` | `true`: small letters as small capitals |
| `letter_spacing_tenths_pt` | -50 to 200: more (or less) room between the letters, in tenths of a point; no effect on Arabic |
| `link` | `"https://..."`, `"mailto:..."` or `"#block-id"` |
| `index` | `{"term": "Ratios", "sub": "LCR"}` lists the words in the index: `term` is what it says, `sub` (optional) goes under it; 1 to 100 characters each |

### Saved texts

Standard paragraphs, such as a disclaimer, that whoever writes the report
can put in from **Insert > Saved text**. They are not on the pages until
then.

```json
"saved_texts": [
  { "name": "Disclaimer", "blocks": [ { "content": { "type": "paragraph", "inlines": [ { "type": "text", "text": "For {{client}} only." } ] } } ] }
]
```

- `name`: 1 to 80 characters, each name once (capitals make no difference).
- `blocks`: 1 to 200 paragraphs, headings, lists and equations, written as
  in a section. Fields are filled in here too.

### Sources and citations

```json
"citation_style": "author_date",
"sources": [
  { "id": "bb2023", "kind": "report", "authors": ["Bangladesh Bank"], "title": "Annual Report", "year": 2023, "url": "https://www.bb.org.bd" }
]
```

- `citation_style`: `"author_date"`, as in "(Bangladesh Bank, 2023)", or
  `"numbered"`, as in "[1]". Author and date if left out.
- `sources`: each has an `id` of its own and a `title`. The rest may be left
  out: `kind` (`"report"`, `"book"`, `"article"`, `"web"`, `"law"` or
  `"other"`), `authors` (people as `"Rahman, Azam"`), `year`, `container` (the
  journal, book or website it is in), `publisher` and `url` (https:// only).

## What a template can't hold yet

- **Tables, charts, live values and sparklines** (`table`, `chart`,
  `data_pill` and `sparkline`): they need data, which comes later in Tables
  & Calc, Charts and the Data Panel. Put a heading or a short note where they go, or use a field.

## Checking a template and making a document

In the DocuGrid folder, open a Command Prompt and run:

- `dgd template check letter.json`: checks everything and lists every
  problem with where it is, such as
  `error: document.sections[0].blocks[2] (paragraf): uses a value DocuGrid doesn't know: "paragraf"`.
  Errors must be fixed; warnings are worth a look. Add `--json` for the
  same as JSON.
- `dgd template new letter.json --out my-letter.dgd --set "recipient_name=Ms Rahman" --set "subject=Renewal"`:
  makes a document. It won't write over a file unless you add `--replace`.
- `dgd template schema`: the format as a JSON Schema, for tools and models
  that use one.

In the app, **From template** at the top does the same as `new`: it checks
the template, asks for the fields and opens the new document.

## Rules for the AI model

Paste these with your request.

> You are writing a DocuGrid template: one JSON object, following the
> guide above exactly.
>
> 1. Answer with the JSON only, in one code block: no comments, no trailing
>    commas, double quotes everywhere.
> 2. Start with `"format": "docugrid-template"` and `"version": 1`.
> 3. Use only the keys and values listed in the guide. Don't invent keys,
>    block types, Master Page options or colours that aren't `#RRGGBB`.
> 4. Every section's `master_page` must be a key of `theme.master_pages`
>    (or one of `cover`, `front-matter`, `report-body`, `wide-landscape`
>    when the theme leaves out `master_pages`).
> 5. Headings: the first is level 1; never skip a level.
> 6. Every image block has an `asset` that is a key of `images`, and an
>    `alt` that says what the picture shows. Ask me for the file names of
>    pictures if I haven't given them.
> 7. Every `{{name}}` you use is listed in `fields`, and every field is
>    used. Field names are lower-case with `_`.
> 8. No tables, charts or `data_pill`s. Where a table or chart belongs,
>    write a heading and a short note saying what goes there.
> 9. Leave out `id`s unless a `cross_ref` or `#link` needs one.
> 10. Keep placeholder text short and helpful, such as "Write the details
>     here."
> 11. If I send you the output of `dgd template check`, fix every error it
>     lists and send the whole corrected template again.

## The examples

Each folder next to this guide holds a template and its pictures. They all
pass the check, so they are a good starting point to copy.

| Folder | What it shows |
|---|---|
| `letterhead` | One Master Page with a footer line, a logo and a contact line, and an empty paragraph to type in. No fields. |
| `formal-letter` | Fields (required and optional), a logo, right-aligned date, line breaks inside a paragraph, a signature block. |
| `internal-memo` | A header and "Page 1 of 2" footer, headings, a numbered list and a callout. |
| `quarterly-report` | Three Master Pages: a cover with the document title, a contents page (lower-case Roman page numbers, `table_of_contents`), and the body with numbered headings, a header and a footer. |
