# Type and format text

Click anywhere on the page and type. Each paragraph you type is one block. Press `Enter` for a new paragraph, or `Shift+Enter` for a new line inside the same paragraph.

![The Home tab of the ribbon, with the style, font and size boxes and the formatting buttons](img/home-ribbon.jpg)

## The pages and the classic editor

DocuGrid opens your report on its real pages, laid out exactly as the PDF will be. Click on a page to put the blinking cursor there. To select text, drag over it, or click where it starts and hold `Shift` while you click where it ends. A selection can run from one page to the next.

The keyboard works on the pages too:

- The arrow keys move the cursor one letter or one line. On the last line of a page, the down arrow goes on to the next page; at the bottom of a column, to the top of the next column.
- `Ctrl` with the left or right arrow moves one word.
- `Page Up` and `Page Down` move the cursor one page up or down, at the same height on the page.
- `Home` and `End` go to the start and end of the line. `Ctrl+Home` and `Ctrl+End` go to the start and end of the report.
- Hold `Shift` with any of these keys to select as you move. `Ctrl+A` selects the whole report.
- `Ctrl+C` copies the selected text, one line for each paragraph, ready to paste into an email or another program.

You can type straight onto the pages in ordinary paragraphs and headings: letters appear where the cursor is, `Backspace` and `Delete` remove them, and typing over a selection replaces it. `Enter` starts a new paragraph and `Shift+Enter` a new line, and an empty line shows on the page (and in the PDF) with room for the cursor. `Ctrl+Z` undoes and `Ctrl+Y` redoes, `Ctrl+X` cuts the selected text and `Ctrl+V` pastes.

You can type in a table's cells on the pages too. A table shows a table from Tables & Calc, so the cells are Calc's: click a cell and type, and a small box opens over it; press `Enter` (or `Tab`) to put what you typed into the cell, or `Escape` to leave it as it was. To change what a cell holds rather than start afresh, press `F2` or double-click it: a formula shows with its `=`. (A double-click on a figure of a pivot table shows the rows behind it instead.) `Tab` and `Shift+Tab` step from cell to cell, `Enter` goes down a row, `Delete` empties a cell, and `Ctrl+Z` undoes a cell change. Column names, and a cell's look (bold, colours, borders, alignment), are changed in Tables & Calc.

To change an equation, a live value, a footnote or a link on the pages, double-click it: its own box opens, as in the classic editor. With the caret in a link, `Ctrl+K` opens the link's box too.

A few things can't be done on the pages yet, such as changing a contents list. For those, DocuGrid switches to the classic editor with the cursor at the same place, and your typing carries on there. A note at the top says so; click **Back to pages** in it to go back. To work in the classic editor from the start, click **View** › **Classic editor**. DocuGrid remembers which of the two you picked there and starts with it next time. **View** › **Pages** goes back.

## Pick a style for the paragraph

The style box on the **Home** tab sets what a paragraph is:

- **Normal:** ordinary text.
- **Heading 1** to **Heading 6:** titles for the parts of your report, from biggest to smallest. Use them in order: Heading 2 sits under Heading 1.
- **Callout:** a highlighted note that stands out from the text.
- **Quote:** words quoted from someone else.

Typing shortcuts work too. At the start of an empty line, type `#` and a space for Heading 1, `##` for Heading 2, and so on up to `######`.

You can add styles of your own to the box: see [Styles and the look of the whole report](styles.md).

> **Start with Heading 1.** The first heading in the report must be Heading 1, or the PDF cannot be made. After that, do not skip a level: a Heading 3 goes under a Heading 2. Use headings, not just big bold text: headings make the outline and the PDF's bookmarks, and screen readers use them to find their way.

## Make words bold, italic or coloured

1. Select the words: drag over them with the mouse, or hold `Shift` and use the arrow keys.
2. A small bar appears above them. Click a button on it, or use the ribbon:
   - **B** bold (`Ctrl+B`), **I** italic (`Ctrl+I`), **U** underline (`Ctrl+U`), **S** strikethrough.
   - **A▾** text colour and **▮▾** highlight. Pick a colour from your report's palette.
   - **✕** removes all formatting from the selected words.

## Lists

- Type `-` and a space for a bullet list, or `1.` and a space for a numbered list. Or click the list buttons on the **Home** tab.
- Press `Enter` for the next item. Press `Enter` on an empty item to end the list.
- Press `Tab` at the start of an item to put it under the one above, and `Shift+Tab` to bring it out again.
- Click **1.a▾** for other marks: a), i., 1.1, dashes, ticks or a sign of your own. They count for the level the cursor is in.
- The same menu has **Start at…** for the first number, and **Continue the list above** to go on counting after a paragraph in between.

## Line up a paragraph or heading

Use the four buttons on the **Home** tab, or the keys: left (`Ctrl+L`), centre (`Ctrl+E`), right (`Ctrl+R`) or justified (`Ctrl+J`), where both edges are straight. In Arabic text, left and right change places.

Line spacing, indents, tab stops and borders are in [Spacing, tabs and borders of a paragraph](paragraphs.md).

## Add a link

1. Select the words.
2. Press `Ctrl+K`, or click the link button.
3. Type the address. It must start with https:// or mailto: and click **OK**.

In the PDF, readers can click the words to open the link. In DocuGrid, clicking a link shows the address first and asks before opening it.

## Paste from Word, Excel or a web page

`Ctrl+V` keeps the look of what you copied: headings, lists, tables and pictures come in too. A table's cells go to **Tables & Calc**, so its numbers can be used there. Click **Paste options** after a paste to match the report's style or to keep only the text. `Ctrl+Shift+V` pastes plain text straight away.

## Work faster

- **Move words:** select them and drag them to their new place. Hold `Ctrl` as you let go to copy them.
- **Change case:** select words and press `Shift+F3`, once or more, for first letters, all capitals or small letters.
- **Copy a look:** click in text that looks right, click **Format painter** on the **Home** tab, then select the text that should look the same. Double-click the button to do several.
- **Keep standard paragraphs:** select a paragraph such as a disclaimer, then **Insert** › **Saved text** › **Save the selected text**. Pick it from the same menu whenever you need it.
- **See hidden marks:** press `Ctrl+Shift+8` to show spaces, paragraph ends and breaks. They are never printed.

## Take back a change

Press `Ctrl+Z` to undo and `Ctrl+Y` to redo. Typing is undone in bursts: one undo takes back what you typed since your last short pause.
