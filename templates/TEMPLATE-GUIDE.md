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
- [Tables, key figures, pivot tables and charts](#tables-key-figures-pivot-tables-and-charts)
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
6. In DocuGrid, click **From template** at the top, then **Open a template
   file…**, pick the file, fill in the fields and click **Make document**.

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
  "tables": { ... },
  "figures": { ... },
  "pivots": { ... },
  "charts": { ... },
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
| `tables`, `figures`, `pivots`, `charts` | no | Tables with sample figures, what is worked out from them, and charts of them. See [Tables, key figures, pivot tables and charts](#tables-key-figures-pivot-tables-and-charts). |
| `theme` | no | Page designs and text styles. Leave it out for DocuGrid's own. |
| `document` | yes | The starting text. See [The document](#the-document-sections-blocks-and-text). |

JSON rules that catch people out: every key and text is in double quotes,
there is no comma after the last item of a list or object, and there are
no comments. Any key DocuGrid doesn't know is an error, so spell keys
exactly as written here.

## Fields

A field is a place filled in when a document is made. Write `{{name}}`
in any text: paragraphs, headings, lists, captions, the document title, the
theme's headers, footers and watermark, the cells of a table (not its column
names or formulas) and a chart's `title` and `name`.

```json
"fields": [
  { "name": "recipient_name", "label": "Recipient's name", "example": "Ms Farhana Rahman", "required": true },
  { "name": "address", "label": "Address", "example": "House 12, Road 5\nDhaka 1212", "multiline": true }
]
```

| Key | Needed | What it is |
|---|---|---|
| `name` | yes | Used as `{{name}}`. A lower-case letter, then lower-case letters, digits or `_`; at most 40. Each name once. |
| `label` | yes | What to ask for, 1 to 60 characters. |
| `example` | no | A sample value, shown as a hint. |
| `required` | no | `true`: a document can't be made without it. Default `false`. |
| `multiline` | no | `true`: it can hold several lines, such as an address. Default `false`. |

- A field left empty shows its label in square brackets, such as
  `[Recipient's name]`, so the person sees what to type.
- Values are plain text of at most 500 characters, on one line.
- A `multiline` field takes several lines, 2,000 characters in all. Each new
  line becomes a line break in paragraphs, headings, lists and captions. Where
  only one line fits (the document and section titles, headers and footers,
  table cells and charts) its lines follow each other with a space between
  them. In its `example`, write a new line as `\n`.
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
  "styles": { "key-message": { ... } },
  "master_pages": { "letter": { ... }, "body": { ... } }
}
```

Leave out `theme` to use DocuGrid's own. Leave out `master_pages` to keep
DocuGrid's four: `cover`, `front-matter` (contents, lists of tables and
figures; page numbers i, ii, iii), `report-body` (page numbers 1, 2, 3)
and `wide-landscape`. If you give `master_pages`, they replace those four.

Two more keys are for the report's file, both `false` when left out. Leave
them out unless you are asked for them, since they make the file much larger:

- `keep_full_pictures`: `true` keeps all of every picture. Otherwise a
  picture with more in it than the page can show is made smaller.
- `keep_whole_fonts`: `true` keeps fonts from the PC whole in the file.
  Otherwise only the letters that the report uses are kept.

### typography

Every key is optional; the default is shown.

| Key | Default | Allowed |
|---|---|---|
| `body_size_pt` | `10.5` | 6 to 24 |
| `heading_size_pt` | `[17, 13.5, 11.5]` | three sizes, for Heading 1, 2 and 3, or six, for Heading 1 to 6; each 6 to 48. With three, Headings 4 to 6 are 11, 10.5 and 10, but no larger than Heading 3 |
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

### styles

Named looks of the report's own, optional, at most 100: people pick them from
the style box, and text that uses one follows it when it is changed. Each has
an id (its key: 1 to 64 letters, digits, `_` or `-`) and:

| Key | Allowed | What it is |
|---|---|---|
| `name` | 1 to 80 characters | What people see. No two styles may have the same name. |
| `kind` | `"paragraph"` (the usual), `"character"` | For whole paragraphs, headings and lists, or for words. |
| `text` | an object: the keys of `marks` below, without `style`, `link` and `index` | How its words look. |
| `align` | `"start"`, `"center"`, `"end"`, `"justify"` | Paragraph styles only. |
| `format` | an object: the keys of a block's `format` below, without `style` and `not_from_style` | Spacing, indents, borders, shading and page flow. Paragraph styles only. |

```json
"styles": {
  "key-message": {
    "name": "Key message",
    "text": {"bold": true, "size_half_pt": 26, "color": "#0B3D6B"},
    "format": {"space_before_pt": 12, "keep_together": true,
               "border": {"start": true, "width_tenths_pt": 30, "color": "#0B3D6B", "padding_tenths_mm": 30}}
  },
  "term": {"name": "Term", "kind": "character", "text": {"italic": true, "color": "#7A1F3D"}}
}
```

A paragraph uses one with `"format": {"style": "key-message"}`, words with
`"marks": {"style": "term"}`. What the paragraph or the words set themselves
goes over the style. `bold`, `italic`, `underline`, `strike` and `small_caps`
turn it over: `"bold": true` on words in a bold style makes them not bold.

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
- `settings`: named values, such as the period, that the data reads (see
  [Document settings](#document-settings)). May be left out.
- `look`: what this one document of a file changes of the theme for itself. A
  template has a theme of its own, so leave it out and put the look there.

### A section

| Key | Needed | What it is |
|---|---|---|
| `master_page` | yes | the name of a Master Page in the theme |
| `title` | no | the section's name, shown in the outline and by `section_title` in headers |
| `columns` | no | `{"count": 2, "gap_mm": 6, "line": false}`: count 2 to 4, gap 4 to 20 mm |
| `canvas` | no | makes the section a free-layout page, as for a cover or a flyer: see below |
| `blocks` | yes | the section's blocks, in order (may be empty) |

#### A free-layout section

With `canvas`, the section's pages are drawn from frames placed by hand
instead of text flowing down the page. Its `blocks` are what the frames show,
**in reading order** (the order a screen reader reads them): give each block an
`id`, and put every block in one frame. A frame's blocks stand together in the
list.

```json
"canvas": { "pages": [ { "frames": [
  { "id": "band", "rect": { "x": 0, "y": 0, "w": 2100, "h": 900 }, "fill": "#1F4E79",
    "content": { "type": "shape", "shape": "rectangle" } },
  { "id": "title-frame", "rect": { "x": 200, "y": 300, "w": 1700, "h": 500 }, "inset": 30,
    "content": { "type": "blocks", "blocks": ["title", "subtitle"] } }
] } ] }
```

| Key | What it is |
|---|---|
| `pages` | 1 to 100 pages, each with its `frames`, from the back to the front (a later frame is drawn over an earlier one) |
| `id` | the frame's name: letters, digits, `_` or `-`, each once in the document |
| `rect` | where the frame stands and its size, in **tenths of a millimetre** from the paper's top left corner: `x`, `y`, `w` (width) and `h` (height); `w` and `h` 20 to 20000 (one may be 0 for a line) |
| `content` | `{"type": "blocks", "blocks": [ids]}`: text, a picture, a chart, a table or an equation; or `{"type": "shape", "shape": …}`: `rectangle`, `rounded_rectangle`, `ellipse` or `line` (from the top left corner to the bottom right one). Shapes are decoration and are not read aloud. Or `{"type": "linked", "from": "title-frame"}`: the text that didn't fit in that frame, see below |
| `fill` | the background colour, `#RRGGBB` |
| `line` | the outline: `{"color": "#RRGGBB", "width": 5}`, the width in tenths of a millimetre (1 to 50) |
| `inset` | the space inside the outline, in tenths of a millimetre (0 to 200) |
| `locked` | `true`: it can't be moved on the screen until it is unlocked |

**Linked frames.** Text that doesn't fit its frame is cut off, unless another
frame goes on with it: that one has `"content": {"type": "linked", "from": …}`
with the id of the frame before it, which holds blocks or is linked itself. So
only the first frame of such a chain names blocks, all of them, and a frame has
one frame after it at most, on the same page or a later one. The text is set as
wide as the narrowest of them, so make them equally wide.

A free-layout section has no `columns`, and can't hold a contents list, an
index, a reference list or breaks.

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
| `sidebar` | an object, see below | a paragraph, heading or list: the box beside the text that it is in |

`format` holds only what differs from the report's own spacing:

| Key | Allowed | What it is |
|---|---|---|
| `style` | an id of the theme's `styles` | The paragraph style it follows: what is left out below comes from it. |
| `not_from_style` | a list of `"align"`, `"space_before"`, `"space_after"`, `"line_spacing"`, `"indents"`, `"tabs"`, `"page_flow"`, `"border"`, `"shading"`, `"line_numbers"`, `"hyphenation"`, `"drop_cap"` | Parts that stay as given here though the style sets them. Rarely needed. |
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

`sidebar` puts text in a box beside the text: a sidebar, a pull quote or a key
figure. Blocks one after another with the same `sidebar` are one box. It stands
beside the block above it, level with its top, and is read after it; the text
goes around it. With less than 35 mm of the text's width left beside it, in
columns or on a free-layout page, it stands among the text instead.

```json
{ "sidebar": { "side": "right", "width": 600, "text": "quote", "line": { "color": "#1F4E79", "width": 5 }, "inset": 20 },
  "content": { "type": "paragraph", "inlines": [ { "type": "text", "text": "Liquidity stayed well above the limit." } ] } }
```

| Key | Allowed | What it is |
|---|---|---|
| `side` | `"right"` (the usual), `"left"` | The side of the text it stands at. |
| `width` | 250 to 1500, needed | Its width in tenths of a mm. |
| `text` | `"normal"` (the usual), `"quote"`, `"key_figure"` | `"quote"`: larger, in the colour of headings, and slanted when the font has italics (the built-in ones have none). `"key_figure"`: the first paragraph very large (the figure), the next ones as usual (what it is). |
| `fill`, `line`, `inset` | as for a free-layout frame | Its background, outline and the space inside. A quote or key figure has its line above and below only. |

The kinds of `content`:

| `type` | Keys | Notes |
|---|---|---|
| `paragraph` | `inlines`; `style`: `"normal"`, `"callout"`, `"quote"`; `align`: `"start"`, `"center"`, `"end"`, `"justify"` | `"start"` is left (right for Arabic). An empty `inlines` list is an empty line to type in. |
| `heading` | `level`: 1 to 6; `align`: as in a paragraph; `inlines` | The first heading must be level 1, and a level may not be skipped (2 after 1, 3 after 2). |
| `list` | `ordered`: `true` (1, 2, 3) or `false` (bullets); `items`; `look` (optional) | Each item is `{"inlines": [...], "children": [...]}`; `children` are sub-items, 8 levels at most. `look` is below. |
| `equation` | `latex` | A display equation in LaTeX, such as `"\\frac{a}{b} \\times 100"` (backslashes doubled in JSON). |
| `image` | `asset`: a key of `images`; `alt`: what the picture shows (needed); `caption`: inlines; `crop`; `rotate`; `border`; `width`; `place`; `wrap` | `place`: `"left"`, `"center"` (the usual) or `"right"`. `"wrap": true`, with `place` left or right: the paragraphs, headings and lists after it go around it, down to its foot; it must leave 35 mm of the text's width, and it does nothing in columns or on a free-layout page. `crop`: `{"left": 0, "top": 0, "right": 0, "bottom": 0}` in thousandths of the picture cut from each edge. `rotate`: 0 to 359, degrees clockwise, once cropped. `border`: a line round it, `{"color": "#RRGGBB", "width": 5}`, the width in tenths of a millimetre (1 to 50). `width`: 10 to 100, percent of the text's width, for the cropped picture before it is turned; in a free-layout frame, use 100. |
| `table` | `table`: a key of `tables` or `pivots`; `caption`: inlines; `lines`: `"all"` (the usual), `"rows"`, `"header"` or `"none"`; `layout`: `"fit_margin"` (the usual), `"auto_landscape"` or `"repeat_header"` | Shows a table. `lines` are its own light lines: round every cell, between the rows, or only above and below the column names. `"auto_landscape"` turns the page for a wide table; `"repeat_header"` repeats the column names on each page. |
| `chart` | `chart`: a key of `charts`; `caption`: inlines; `width`: `"full_margin"` (the usual), `"half"` or `"auto_landscape"`; `place` and `wrap`, as for `image` (`wrap` needs `"half"`) | Shows a chart. |
| `page_break` | none | Starts a new page. |
| `bibliography` | `all`: `true` or `false` | The list of the works cited, made from `sources`; `true` lists every source. |
| `index` | none | The words marked with `index` (see `marks` below), in order, with their page numbers. |
| `contents` | `list`: `"headings"` (the usual), `"tables"` or `"figures"`; `title` (optional; `""` for none); `levels`: 1 to 6 (3 when left out), headings only | A contents list with page numbers. The `front-matter` Master Page starts with such lists already. |
| `column_break` | none | Starts the next column (a new page with one column). |

A list's `look` says how its items are marked. All of it is optional:

| Key | Value | What it does |
|---|---|---|
| `markers` | such as `["1.", "a)", "i."]` | What stands before the items of each level, the list's own first, written as the first item's: `1`, `a`, `A`, `i` or `I` with a full stop or brackets (`1.`, `a)`, `(i)`), `1.1` for numbers with those of the levels above, or any one sign as a bullet (`–`, `▪`). The first must be a number when `ordered` is `true`, a bullet when it is `false`; the levels below can be either. A level left out is automatic; below `1.1` it is `1.1` too. |
| `start` | 1 to 9999 | The first item's number, in a numbered list. |
| `continues` | `true` | The numbers go on from the nearest list above with the same kind of numbers. Not together with `start`. |

### Text inside a block (inlines)

| `type` | Keys | Notes |
|---|---|---|
| `text` | `text`; `marks` (optional) | The text itself. |
| `line_break` | none | A new line in the same paragraph. |
| `data_pill` | `reference` | A live value: a key of `figures`, such as `"total_deposits"`, or one cell, such as `"Deposits!B5"`. It follows when the figures change. In `latex` write it as `{{total_deposits}}`. |
| `sparkline` | `reference`; `style`: `"line"` (the usual) or `"bars"`; `color` (optional) | A small chart in the line of text, of a column such as `"Deposits[Balance]"`: at least two numbers. |
| `math` | `latex` | Math inside a line. |
| `footnote` | `inlines`; `endnote`: `true` (optional) | A footnote, or with `endnote` a note printed at the end (see `endnotes_at`), numbered i, ii, iii. It can't hold another note. |
| `cross_ref` | `target`: a block `id` | "see Table 3"; the block must have that id. |
| `citation` | `source`: a source's `id`; `pages` (optional), such as `"12"` or `"12-14"` | "(Bangladesh Bank, 2023, p. 12)"; the source must be in `sources`. |

`marks` (all optional) format a text item:

| Key | Allowed |
|---|---|
| `style` | an id of the theme's `styles`, of kind `"character"` |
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

## Tables, key figures, pivot tables and charts

A template can hold tables with **sample figures**. Whoever makes a report
from it types or pastes the real figures over them in **Tables & Calc**, and
the charts, the pivot tables (with **Refresh All Data**) and the live values in
the text follow. Until then DocuGrid says at the top of the window which tables
still have the samples, and so does an exported file's message.

```json
"tables": {
  "Deposits": {
    "columns": [
      { "name": "Branch" },
      { "name": "Region" },
      { "name": "Balance", "format": "#,##0" },
      { "name": "Share", "format": "0.0%", "align": "right" }
    ],
    "rows": [
      ["Motijheel", "Dhaka", 4515, "=[@Balance]/SUM(Deposits[Balance])"],
      ["Agrabad", "Chattogram", 2870, "=[@Balance]/SUM(Deposits[Balance])"]
    ],
    "looks": [ { "range": "A1:D1", "look": { "bold": true, "fill": "#EEF3F8" } } ]
  }
},
"figures": {
  "total_deposits": { "label": "Total deposits", "formula": "=SUM(Deposits[Balance])", "format": "#,##0" }
},
"pivots": {
  "ByRegion": { "from": "Deposits", "rows": ["Region"], "values": [ { "column": "Balance", "function": "sum" } ], "totals": "grand" }
},
"charts": {
  "by_branch": { "kind": "bar", "title": "Deposits by branch", "table": "Deposits", "category": "Branch", "series": [ { "column": "Balance" } ] }
}
```

They show in the report only where a block or a live value names them: a
`table` or `chart` block, a `data_pill` or a `sparkline` (see
[The document](#the-document-sections-blocks-and-text)). Up to 64 tables, 64
pivot tables, 64 charts and 256 key figures.

### tables

Each key is the table's name: an English letter, then letters, digits, `_` or
`.`, at most 64, and not like a cell's name (`Q1` won't do, `Quarter1` will).

| Key | Needed | What it is |
|---|---|---|
| `columns` | yes | the columns, from the left: `name` (needed, each once), `format` (a number format as in Excel, such as `"#,##0.00"`, `"0.0%"` or `"dd mmm yyyy"`) and `align` (`"left"`, `"center"` or `"right"`; numbers go right by themselves) |
| `rows` | yes | the rows, each with one value for every column: a number (`1250.5`, without quotes or commas), a text, `true`, `false`, or `null` for an empty cell. A text that starts with `=` is a formula |
| `looks` | no | how some of the cells look, see below |
| `merges` | no | cells made into one, such as `["A2:A4"]` |
| `sample` | no | `false` when the values are to stay as they are, such as a rating scale: no reminder to replace them. Default `true` |

- **Formulas** are written as in Excel. `[@Balance]` is the value in the same
  row, `Deposits[Balance]` a whole column (`[@[This quarter]]` and
  `Deposits[This quarter]` for a name with a space). Cells can be named too:
  the table stands on a sheet of its own, named after it, from cell A1, so row
  1 has the column names and row 2 is the first row of values.
- Leave a total out of the table and make it a key figure instead: it stays
  right when rows are added.
- A cell with one field and nothing else, such as `"{{target}}"`, holds a number
  when a number is filled in.

**looks**: each has a `range` inside the table (`"A1:D1"` is the column names),
a `look` and, if it isn't the column's, a `format`. In `look`, all optional:
`bold` and `italic` (`true`), `fill` and `color` (`#RRGGBB`: behind the text,
and of the text), `align` (`"left"`, `"center"`, `"right"`), `valign` (`"top"`,
`"middle"`, `"bottom"`) and `borders`: any of `top`, `bottom`, `left` and
`right`, each `{"style": "thin", "color": "#0B3D6B"}` with the style `"thin"`,
`"medium"`, `"thick"`, `"dashed"`, `"dotted"` or `"double"`. They are the
borders of every cell in the range.

### figures

Key figures: one value each, for the text. The key is what a `data_pill` names;
it follows the same rule as a field's name. `formula` (needed) starts with `=`
and can read any table or pivot table; `format` is a number format, `label` says
what it is, beside it on the sheet **Key figures**.

### pivots

A pivot table sums up a table. The key names the table with its result, which
blocks, charts and key figures use like any other; the rule for table names
holds, and no table may have the same name.

| Key | Needed | What it is |
|---|---|---|
| `from` | yes | a key of `tables` |
| `rows` | no | columns whose values become the rows, such as `["Region"]` |
| `columns` | no | columns whose values become columns, such as `["Month"]` |
| `values` | no | what is worked out: a list of `{"column": "Balance", "function": "sum"}`. `function`: `"sum"`, `"average"`, `"count"`, `"count_distinct"`, `"min"`, `"max"`, `"median"`, `"standard_deviation"` or `"variance"` (of a sample, as Excel's STDEV.S and VAR.S), `"product"`, `"first"` or `"last"` (the first or last filled value, in the order of the table's rows; text too). `count` needs no `column`; it is also what you get when `values` is left out. `format` (optional): the number format of its columns, `"general"`, `"number"`, `"thousands"`, `"percent"`, `"taka"`, `"accounting"` or a code as in Excel, such as `"#,##0.0"`. `show` (optional): how its numbers are shown, worked out from the rows: `{"kind": "share_of_grand_total"}`, `"share_of_row_total"`, `"share_of_column_total"`, `"share_of_parent_total"`, `{"kind": "difference_from", "field": "Month", "item": "Jan"}`, the same with `"percent_difference_from"` (`field` is one of `rows`, or the one column in `columns`; `item` is one of its values), `{"kind": "rank"}` (add `"smallest_first": true` for 1 as the smallest), or `{"kind": "running_total", "field": "Month"}` (for `"sum"` and `"count"`; adds up along `field`, one of `rows` or the one column in `columns`). Shares are shown as percentages unless `format` says otherwise |
| `filters` | no | which rows it reads: `[{"column": "Region", "keep": ["Dhaka", "Sylhet"]}]`. A date is `{"date": "2026-03-31"}` |
| `totals` | no | total rows, when there are `rows`: `"none"` (the usual), `"grand"` (a last row, Total) or `"subtotals"` (one for each group too) |
| `subtotals_on_top` | no | `true`, with `"subtotals"`: each stands above its group, not below it. Default `false` |
| `total_column` | no | `true`, with `columns`: a last column, Total, for each of `values`. Default `false` |
| `form` | no | how the report shows it, with two or more `rows`: `"tabular"` (the usual: a column for each), `"outline"` (with a row for each group's name too) or `"compact"` (all labels in one column). Calc keeps every row and label |
| `repeat_labels` | no | `false`: in the report, a group's label stands only in its first row. Default `true` |
| `blank_lines` | no | `true`: in the report, a blank line after each group. Default `false` |
| `sort` | no | the order of its fields: `["Branch by Sum of Balance"]` (largest first), `"Branch by Sum of Balance, smallest first"`, `"Month descending"`. Without it labels go by name, numbers by size, and names of months by the calendar |
| `conditions` | no | what it keeps: `["Branch top 10 by Sum of Balance"]` (or `bottom`), `"Branch where Sum of Balance > 1000"` (or `between 1000 and 5000`), and by what a column holds: `"Branch contains Dhaka"`, `begins with`, `ends with`, `does not contain`, `"Date >= 2026-01-01"`, `=`, `<>`, `"Balance between 1 and 5"`. Totals and shares still count what `top`, `bottom` and `where` leave out |
| `calculated_fields` | no | fields worked out from the sums of other columns: `["Profit = Sales - Cost", "Margin = Profit / Sales"]`. A column in a formula stands for its sum, so a margin is right in each total too. `+ - * /`, brackets, numbers, ABS, ROUND, FLOOR, CEIL, COALESCE and IF work; a name with signs in it goes in `[ ]`. Show one in `values`: `{ "column": "Profit", "function": "formula" }` |

In `rows`, `columns`, `filters` and `conditions` a column of dates can be
grouped: `"Date by year"`, `"Date by quarter"`, `"Date by month"` (*Jan 2026*),
`"Date by month name"` (*Jan*, all years together), `"Date by week"` (from
Sunday) or `"Date by day"`. A column of numbers goes in ranges: `"Balance by
1000"` for ranges of that size, or `"Balance by 0, 1000, 5000"` for those
between these numbers, below and above them. A number is in the range that
starts with it.

It needs at least one of `rows`, `columns` and `values`. The result has the
`rows` columns first. Then, with no `columns`, one column for each of `values`,
named `Sum of Balance`, `Average of Balance`, `Distinct count of Branch`, `Min of
…`, `Max of …`, `Median of …`, `Standard deviation of …`, `Variance of …`, `Product of …`, `First
of …`, `Last of …`, `Count of …` or `Count`. With `columns`, one
column for each value found, named after it (`Jan`), and with several `values`
`Jan · Sum of Balance`. A Total column is named `Total`, or with several
`values` `Total · Sum of Balance`. A value with `show` has it after "as" in
its name: `Sum of Balance as share of grand total`, `Sum of Balance as rank`,
`Sum of Balance as running total in Month`.
Charts name those columns.

### Document settings

`"settings"` in `document` holds values that give a document its own numbers:
a user changes the period in one place, and the tables follow.

```json
"settings": [ { "name": "Period", "value": { "type": "text", "value": "{{period}}" } } ]
```

`name`: letters, digits, spaces, `_` and `.`, at most 60. `value`: a `type`
(`"text"`, `"number"` or `"date"`) and a `value`: a text of at most 255
characters, which may have fields, a number, or a date as `"2026-12-31"`.
Live values and formulas read one as `Settings[Period]`. A pivot table keeps
the rows of one with `"filters": [{"column": "Period", "setting": "Period"}]`,
in place of `keep`.

### charts

The key is what a `chart` block names: 1 to 64 letters, digits, `_` or `-`.

| Key | Needed | What it is |
|---|---|---|
| `kind` | yes | `"bar"`, `"horizontal_bar"`, `"stacked_bar"`, `"line"`, `"dual_axis_combo"` (bars on the left axis, lines on the right), `"waterfall"`, `"pie"`, `"donut"` or `"heatmap"`. (`"scatter"` can't be in a template yet) |
| `table` | yes | a key of `tables` or `pivots` |
| `category` | no | the column with the names along the axis, or of the slices |
| `series` | yes | the columns drawn: `[{"column": "Balance"}]`; `"right_axis": true` for the lines of a `dual_axis_combo`. One only for `waterfall`, `pie` and `donut` |
| `title` | no | drawn above it |
| `name` | no | its name in the **Charts** panel; the title if left out |
| `skip_totals` | no | `true` leaves out the rows that say Total |
| `data_labels` | no | `true` writes the values on it |
| `totals` | no | for a `waterfall`: which bars are running totals, counted from 0, such as `[0, 5]` |
| `palette` | no | its colours in order, as `#RRGGBB` |

## What a template can't hold yet

Scatter charts, tables linked to a file on the PC, and pivot tables that read
two linked tables. Add them after the report is made, from **Charts** and the
**Data Panel**.

## Checking a template and making a document

In the DocuGrid folder, open a Command Prompt and run:

- `dgd template check letter.json`: checks everything and lists every
  problem with where it is, such as
  `error: document.sections[0].blocks[2] (paragraf): uses a value DocuGrid doesn't know: "paragraf"`.
  Errors must be fixed; warnings are worth a look. Add `--json` for the
  same as JSON.
- `dgd template new letter.json --out my-letter.dgd --set "recipient_name=Ms Rahman" --set "subject=Renewal"`:
  makes a document. It won't write over a file unless you add `--replace`.
  For a `multiline` field, give `--set` once for each line:
  `--set "address=House 12" --set "address=Dhaka 1212"`.
- `dgd template list`: the templates in the `templates` folder beside DocuGrid.
- `dgd template schema`: the format as a JSON Schema, for tools and models
  that use one.

In the app, **From template** at the top does the same as `new`: it checks
the template, asks for the fields and opens the new document. It lists the
templates of the `templates` folder beside DocuGrid, each with a small picture
of its first page with the fields' `example`s filled in, so give every field a
good one. To add your own to the list, put its folder there; keep a copy, as a
new version of DocuGrid comes with a new folder. **Open a template file…** takes
one from anywhere else.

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
>    used. Field names are lower-case with `_`. Give each an `example`, and
>    `"multiline": true` where a person may type several lines.
> 8. Where a table or chart belongs, put one in with a few rows of made-up
>    sample figures, plainly round ones. Write numbers without quotes, and use
>    a `data_pill` with a key of `figures` for every figure in the text.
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
| `formal-letter` | Fields (required and optional), a logo, right-aligned date, an address of several lines (`multiline`), line breaks inside a paragraph, a signature block. |
| `internal-memo` | A header and "Page 1 of 2" footer, headings, a numbered list and a callout. |
| `quarterly-report` | A table with sample figures and formulas, key figures in the text, a pivot table and a chart of it. Three Master Pages: a cover with the document title, a contents page (lower-case Roman page numbers, `table_of_contents`), and the body with numbered headings, a header and a footer. |
| `cover-bold` | A free-layout cover: coloured shapes behind text frames, white text on a dark colour, then a contents page and numbered sections. |
| `cover-picture` | A free-layout cover with a picture from edge to edge, and a list in a frame with a fill and an inset. |
| `flyer-event` | A one-page flyer: a large title, three cards beside each other, a list and a coloured foot. `number_headings` is off. |
| `flyer-service` | A one-page flyer with a picture, three cards and two linked frames that share one text. |
