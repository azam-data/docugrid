# Let an AI agent use DocuGrid

An AI agent, such as Claude Desktop, can make and change DocuGrid reports for you: write text, build tables from data, make charts and export PDFs. It does this through **dgd.exe**, a small program in the DocuGrid folder, using the same commands as the app's buttons.

This is optional. You do not need it to use DocuGrid.

## What an agent can and cannot do

- It works **only in the folders you give it**. You decide, folder by folder, whether it may only open files there, also save reports there, or also save PDF and Word exports there.
- **It can't guess a name.** If it asks for a table, column, sheet, chart or font that isn't there, nothing changes and it gets the list of those that are.
- **It can look before it reads.** One command, `outline`, gives it a short list of the headings, tables, columns and charts, so even a small AI model on your own PC can find its way in a long report.
- **It can say first what a command would do**, in plain words, without doing it. Ask it to "try out" a change.
- **Each change can be undone** in one step while it works on the report. Once it has saved, go back with [Version history](files.md) if versions were kept.
- Some things stay **for people only**: passphrases and keyfiles, allowing linked files and SQL views, clearing the SQL history and change log, and opening links. An agent that asks is refused.
- **Everything it does is recorded in the report.** Open the report in DocuGrid and click the lock at the bottom of the left strip: the security list says **An agent used dgd on this file**, with how many commands and when.

## Set it up in Claude Desktop

1. Make a folder for the agent's work, for example `C:\Reports\Agent`, and one for its exports, for example `C:\Reports\Out`.
2. In Claude Desktop, open its settings for MCP servers. Its settings file is `%APPDATA%\Claude\claude_desktop_config.json`.
3. Add DocuGrid, with your folder for DocuGrid and your two folders:

```
{
  "mcpServers": {
    "docugrid": {
      "command": "C:\\DocuGrid\\dgd.exe",
      "args": ["mcp", "--edit", "C:\\Reports\\Agent",
               "--export", "C:\\Reports\\Out"]
    }
  }
}
```

4. Restart Claude Desktop and ask it, for example, to "make a one-page DocuGrid report about this month's deposits and export it as a PDF".
5. Open the report it saved in DocuGrid to check it before you use it.

- `--read` lets the agent open files in a folder but not save there.
- `--edit` also lets it save reports there.
- `--export` also lets it save PDF and Word exports there.

Write each folder path with two backslashes, as above.

## If your AI app takes only so many tools

DocuGrid offers each of its commands as a tool, well over 100. Some AI apps refuse that many, or warn that there are too many. Add `"--tools", "few"` to the list after `"mcp"`:

```
"args": ["mcp", "--tools", "few",
         "--edit", "C:\\Reports\\Agent",
         "--export", "C:\\Reports\\Out"]
```

The app then sees 38 tools: the commands used most, and two that find and run all the others. The agent can still do everything, with the same limits, but it may need a step more for the rarer things. Leave the option out if your app has no such limit.

### For a small AI model on your PC

A small model, of about 4 billion parameters, reads little at a time. Use `"--tools", "small"` in place of `"few"`. It then sees 15 tools: `outline`, `open_document`, `add_text`, `insert`, `set_text_kind`, `format_text`, `replace`, `undo`, `calc_set_cell`, `add_pivot`, `refresh_all`, `save` and `export_pdf`, and the two that find and run the others. Each has a one-line description with an example, and takes only plain values: words, numbers, yes or no, or a list of them. All of it, with the instructions, is about 15 KB, where `few` is about 115 KB. The other commands, and the other fields of these, still work through `run_command`.

## How an agent finds its way in a report

This part is for whoever writes a script or sets up a small AI model. `outline` changes nothing and answers in one short piece, however long the report is:

- `{"cmd":"outline"}` gives the open document's sections, headings and figures, and the file's tables, with each column's type and a few of its values, its named cells, charts and Data views. If the file has more documents, it names those too.
- `{"cmd":"outline","part":"ID"}`, with the ID of a heading or section, lists each paragraph, table and picture in it by its first words.
- `{"cmd":"outline","table":"Loans"}` gives all the columns of one table.
- `{"cmd":"outline","document":"ID"}` looks at another document of the file without opening it.

The names and IDs in the answer are the ones that all other commands take. If there is more than fits, `left_out` says how much, and how to ask for it. A live value shows as what it reads, such as `{Loans[Amount]}`, so that nobody copies its number by hand.

Put such lines in a file and give it to `dgd run`, or use the same names as tools with `dgd mcp`. `dgd reference` prints a page with every command: what it does, its fields and an example. `dgd schema` gives the same for a program to read.

## How an agent writes and formats text

These commands do what the buttons on the **Home** tab do, and the buttons use them too. A place is always an ID from the outline, never a number of lines or letters:

- `{"cmd":"add_text","under":"ID","kind":"heading_2","text":"Results"}` puts a heading at the end of the part under a heading. With `after` it comes right after a block. `kind` can be `paragraph`, `callout`, `quote`, `heading_1` to `heading_6`, `bullets` or `numbers`; each line of a list's text is an item.
- `{"cmd":"set_text_kind","blocks":["ID"],"kind":"bullets"}` makes text that is there a heading, a list or a paragraph.
- `{"cmd":"format_text","blocks":["ID"],"words":"net profit","bold":true}` changes how those words look; without `words`, all of the block.
- `{"cmd":"format_paragraphs","blocks":["ID"],"align":"justify","space_after_pt":6}` sets the alignment, spacing, indents, text direction or a style of your own.
- `{"cmd":"add_image","data_base64":"..."}` brings a picture into the file. One with more in it than the page can show is made smaller, and `note` says so. `{"cmd":"set_full_pictures","on":true}` keeps those added after it in full, and `as_shapes` redraws a simple logo as shapes.
- `{"cmd":"insert","kind":"table","table":"Loans","after":"ID","caption":"Loans by branch"}` does what the **Insert** tab does, and its buttons use it: `kind` is `page_break`, `column_break`, `divider`, `picture` (with `picture`, an asset from `add_image` or `insert_image`), `table`, `chart` (its ID or name), `equation` (with `latex`), `contents` (with `list`, `title` and `levels`), `bibliography`, `index`, `sidebar`, `pull_quote` or `key_figure` (with `text`). A field that the kind doesn't take is refused.
- `format_list` changes a list's numbers or bullets, and `move_list_item` moves an item a level in or out.

A cell in braces, by its name or its place, is a live value: `"text":"Loans are {TotalLoans} taka."` or `{Data!C2}` keeps showing what the cell has. When an ID, a style or the words aren't there, or the words are there twice, nothing is changed, and the answer says what there is to choose from. Each command is one step for **Undo**.

## What a command would do

Put `"dry_run": true` beside the fields of any command that changes, opens, saves or exports something. The answer says in plain words what it would do, and nothing happens, in the report or outside it:

```
{"cmd":"insert","kind":"table","table":"Loans","after":"p-loans","dry_run":true}
```

```
{"kind":"dry_run","would":["Add a table of Loans after the paragraph \"The first loan was…\" (p-loans)."],"note":"This was a dry run: nothing was changed or written. Send the same command without dry_run to do it."}
```

- It is refused as the command itself would be, with the same message, such as a table that isn't there.
- For a save or an export it names the file and says whether one is there already. An export is not made, so a fault that only shows while the file is made isn't told ahead.

## When an agent types a figure itself

DocuGrid works figures out, an AI model shouldn't. So when a command of an agent or a script puts a figure in the report by hand, such as "grew 42%", the command still runs, but its answer begins with a `warning`. It names the figures and says how to do it instead: put the number or its formula in a Calc cell, and write that cell in the text as a live value.

- **No warning** for a figure that the file's tables, cells, settings or live charts have, also rounded (12.4% for 0.12418), or that was in the report already.
- **No warning** for ordinary numbers: dates, years, times and periods, numbers of tables, sections and rules, and counts up to ten.
- **Charts too:** `chart_save` with values that no table has is warned of. So is a number typed over a formula in Calc with `calc_set_cell` or `calc_set_cells`.
- **For you:** the list of what agents did, under the shield, notes how many figures a command typed. What you type in the window yourself never gives a warning.

Numbers that an agent puts in Calc cells count as data, so look at those too.

## How an agent pastes, and makes pivot tables

- `{"cmd":"paste","under":"ID","html":"<table>…</table>"}` puts in what was copied from Word, Excel or a web page, as **Ctrl+V** does. Tables become Calc tables, and the answer says what was left out. Nothing is fetched from the web.
- `{"cmd":"add_pivot","from":"Loans","rows":["Branch"],"values":["Sum of Amount","Count"],"totals":"grand"}` makes a pivot table by the names of the columns. The app works out the figures. A value is Sum, Average, Count, Distinct count, Min, Max, Median, Standard deviation, Variance, Product, First or Last, "of" and a column; First and Last go by the order of the rows in the source.
- A value can be shown otherwise after "as": `"values":["Sum of Amount","Sum of Amount as share of grand total"]`. The others are share of row total, share of column total, share of parent total, difference from Month = Jan, % difference from Month = Jan, rank, rank smallest first and running total in Month (of a Sum or a Count). The app works them out; that is then the value's name, in `formats` too.
- In `rows` and `columns`, `"Date by month"` (or year, quarter, month name, week, day) groups dates, and `"Amount by 100000"` or `"Amount by 0, 100000, 500000"` puts numbers in ranges. `"sort":["Branch by Sum of Amount"]` puts the largest first. `"conditions":["Branch top 10 by Sum of Amount","Branch contains Dhaka"]` keeps only those; totals still count what top, bottom and where leave out. Names of months go by the calendar.
- `"calculated_fields":["Profit = Sales - Cost","Margin = Profit / Sales"]` with `"values":["Profit","Margin"]` adds fields that the app works out. A column in a formula stands for its sum, so a margin is right in every total too. A formula can use + - * / and brackets, numbers, and ABS, ROUND, FLOOR, CEIL, COALESCE and IF; write a name with signs in it in square brackets.
- `{"cmd":"change_pivot","pivot":"By branch","columns":["Month"]}` changes one; what is left out stays. `"form":"compact"`, `"blank_lines":true` and `"closed":["East"]` change only how the report shows it, so they need no refresh; the table in Calc keeps every row.
- `{"cmd":"pivot_fields","from":"Loans"}` lists the columns to use, and with `"values_of":"Branch"` the values to filter by.
- `{"cmd":"pivot_rows","pivot":"By branch","row":["Dhaka"],"column":"Sum of Amount"}` shows the rows behind a figure. `row` has its labels, the outermost first: fewer of them for a subtotal, none for the grand total. The answer has 100 rows at most unless `limit` says otherwise (200 at most), and `total` says how many there are.
- `{"cmd":"data_send_to_calc","pipeline":"view2","table":"Totals"}`, with the `view` that `add_pivot` answered, makes a table of it for the report.

A column that isn't there is refused, with the columns that are.

## What to ask for

An agent can do nearly all that the buttons do. For example:

- "Make a cover page with our logo, the title and a blue band across the top."
- "Make a flyer for our open day from the event template."
- "Let the text of the left frame go on in the right one."
- "Put the 42% growth as a key figure beside the first paragraph."
- "Let the text go around the branch photo, and cut a tenth off its left side."

> Check an agent's work as you would a new colleague's, especially numbers and anything that goes outside your organisation.
