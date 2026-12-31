# Gaps 4 to 9: checks on the owner's PC

Run these on the Windows build. Checks 1 to 7 and 20 use `dgd`, beside DocuGrid in its
folder. The others are in the window: it should look and work as before, since only what
the buttons send to the app's core is new.

## The outline (session 1)

1. Make a folder such as `C:\dgtest`, copy `docs/samples/gaps-4-9-outline.jsonl` into it,
   open a command prompt there and run
   `"C:\path\to\DocuGrid\dgd.exe" run --edit C:\dgtest < gaps-4-9-outline.jsonl`.
   The last four lines are the outlines. The first of them names the headings Loans,
   Dhaka and Deposits, and the tables Loans and Deposit_Summary with the type of each
   column.
2. The last line but one is refused: "No table called Deposits. Tables here:
   Deposit_Summary, Loans."
3. Open `outline-test.dgd` in DocuGrid: headings, table names, columns and values are
   those that the outline gave.
4. If you use an AI app with DocuGrid (**Let an AI agent use DocuGrid** in the guide): open
   a long report of yours with it and ask "What is in this report?". It answers from the
   outline, without reading all of the text.

## Headings, lists and formatting as commands (session 2)

5. After check 1, copy `docs/samples/gaps-4-9-text.jsonl` into the same folder and run it the
   same way. The seventh line is refused ("second loan" isn't there, and what the paragraph
   reads), and so is the eighth ("No block called p-none", with the blocks there are).
6. Open `text-test.dgd`: the heading "What we did" comes after the first paragraph under Loans.
   At the end of the Loans part, after Dhaka, are a sentence with the first loan's amount as a
   live value, a Bangla sentence, and a numbered list of three. "first loan"
   is bold and red, its paragraph is justified, and it is not a callout.
7. If you use an AI app: ask it "Make the words 'first loan' italic, and add a heading Next
   steps with three bullets at the end." Both are right, and **Undo** takes back one at a time.
8. On the pages, select some words: bold, italic, underline, strikethrough, a colour, a
   highlight, a font, a size, superscript, small caps, letter spacing, and Clear formatting.
   The words stay selected each time. **Undo** takes back one at a time.
9. The same with Ctrl+B, Ctrl+I and Ctrl+U on a selection over three paragraphs and a list.
10. With nothing selected press Ctrl+B, type a word, press Ctrl+B again and type on: only that
    word is bold.
11. Put the cursor in a paragraph with a Bangla word before it, choose Heading 2 in the style
    box and type at once, fast: no letter is lost and the cursor doesn't jump.
12. Make a paragraph bullets, then numbers, then a paragraph again with the same button. Tab
    and Shift+Tab at the start of an item move it in and out. List formats: letters, "Start
    at", "Continue the list above".
13. Align left, centred, right and justified, over several paragraphs; line spacing, spacing
    before and after, indent more and less.
14. An Arabic paragraph: text direction, bold on one word, make it a list and back.
15. Give a paragraph and a heading a style of your own, and words a style for words; take them
    off again.
16. Turn on Track changes: bold on a few words, a paragraph made a heading, another alignment.
    Each shows as a change in Review and can be accepted and rejected.
17. Checks 8, 11 and 12 again in the classic editor (**View**).
18. On a free-layout page: make two paragraphs of a frame lists, and one of the lists
    paragraphs again. All of it stays in the frame.
19. In a new, empty report choose Heading 1 before you type anything, then type: it is a
    heading, also after saving and opening again.

## Pasting and pivot tables as commands (session 3)

20. After check 1, copy `docs/samples/gaps-4-9-paste.jsonl` into the same folder and run it the
    same way. The fifth line is refused ("No block called p-none"), and so is the eighth ("No
    column called Region. Columns here: Branch, Month, Amount."). No other line is an error.
21. Open `paste-test.dgd`: at the end of the Loans part are the heading From the branches, a red
    line with 12% in bold and no link, two Bangla bullets, an Arabic line from the right, and the
    table Sales. In Calc, Branch_Totals has Dhaka 30, Sylhet 5 and Total 35.
22. **From real Word:** copy two pages with headings, bold and coloured words, a numbered list with
    levels, a table with merged cells and a picture. Paste on the pages: all is there and looks
    right. One **Undo** takes all of it back, the Calc table too.
23. **From real Excel:** copy a range with formats. It comes in as a table whose numbers are numbers.
24. After a paste, use the Paste options button: match the report's style, text only, as a
    picture (for the Excel copy), and back to keep the formatting.
25. Ctrl+Shift+V pastes only text. A picture copied from Paint or a screenshot comes in as a picture.
26. Paste some words into the middle of a Bangla paragraph, a list item, a heading, a caption and a
    table cell. The cursor stands after them; type on at once, fast: no letter is lost.
27. Paste a Bangla text from Foxit and an Arabic one from a web page.
28. Paste over a selection of words, over three selected paragraphs, and over a selected picture.
29. With Track changes on, paste words, three paragraphs and a list: each shows as a change in
    Review; reject one and accept one.
30. Copy a part of one of your reports with a live value and a table, and paste it in the same
    report.
31. Drag a selected table from Word or a web page onto the report: the table comes in.
32. Checks 22, 24 and 26 again in the classic editor (**View**).
33. **Data > Pivot table:** Rows, Columns, two Values and a Filter with one value unticked. The
    result is right. **Undo** takes it back in one step.
34. **Edit pivot** opens it with the same layout. Move the Columns field out, choose Totals, save: the
    table changes, and so does a chart made from it.
35. A pivot table with a column of a linked table, and one with a filter that reads a document
    setting. Edit both once.
36. If you use an AI app: "Make a pivot table of Loans by branch with the sum of Amount and put it in
    Calc." It is right, and it typed no figure itself.

## Session 4: the Insert tab and the small tool set (2026-12-31)

37. **Insert > Page break**, **Column break** (in a section with page columns), **Divider**,
    **Picture**, **Table**, **Chart**, **Equation**, **Contents**, **Reference list** and **Index**, one
    after another, each in the middle of a paragraph's part: each comes in after that paragraph,
    with no message, and one **Undo** takes it out again. First in the classic editor, then on the
    pages.
38. **Insert > Page break** after the last paragraph: the cursor goes to a new empty line after it;
    type there. Save, close and open: the line and what you typed are there.
39. **Sidebar**, **Pull quote** (with a few words selected first, one of them a `{`) and **Key
    figure** from the Sidebar tab, each beside a paragraph that already has a box: the new box comes
    after the old one. Undo each.
40. With the cursor in a sidebar's text, **Insert > Page break**: it goes below the box. A
    **Divider** there is in the box.
41. **Review > Track changes** on, then put in a page break and a table: both show as changes;
    reject one.
42. **Insert > Chart** with a caption typed in its box: the chart comes in with the caption under
    it, and **Undo** takes both out.
43. If you use an AI app with `"--tools", "small"` (see the guide's page on agents): it lists 15
    tools. Ask it "Put the Loans table after the first paragraph, with the caption Loans by branch,
    then a page break." Both are there, and it typed no figure.
44. In the same app, ask for a table that isn't there, such as Deposits: it says that there is
    none and names the tables that are, and the report hasn't changed.
45. With `"--tools", "few"`: 38 tools, `insert` among them.


## Session 5: typed figures (2026-12-31)

46. If you use an AI app: "Add a sentence that loans grew 42%." The sentence comes in, and the AI
    says that the figure is typed by hand and in no table. Ask it to do it the right way: it puts the
    figure or its formula in Calc and a live value in the sentence.
47. In the same app: "Add a sentence with the total of the Loans table." It writes a live value, or a
    figure that the table has, with no warning.
48. In the same app: "Make a bar chart of 12, 15 and 19 called Test." The chart is made, and the AI
    says that its values are typed.
49. Save that report and open it in DocuGrid. The list of what agents did, under the shield, says
    "1 figure typed by hand" beside the first change, and doesn't show the figure.
50. Type "grew 42%" in the window yourself, and make a chart with values of your own: no warning,
    and nothing in that list.

## Session 6: what a command would do (2026-12-31)

These need an AI app with DocuGrid's tools (the guide's page on agents).

51. "Without changing anything, tell me what would happen if you put the Loans table after the first
    paragraph." It says so in plain words, and the report hasn't changed: save it and open it in DocuGrid to see.
    Then "Do it": the table is where it said.
52. "Try out, without doing it, adding a sentence that loans grew 42%." It says what it would add, and that the
    figure is typed by hand.
53. "Try out deleting the sheet that the Loans table is on." It names the tables that would go. The sheet is still
    there.
54. "Try out saving this over the file, and exporting a PDF." It names the files and says whether one is there
    already. In the folder no file is new, and the report's file has its old time.
55. With a report that has a pivot table: "Try out changing the pivot to count the rows." Then look at the
    pivot in the app: as it was. Then let it do it, and **Refresh** still works.
56. Ask it to try out something with a table that isn't there: it says that there is none, and names those that are.
57. "Add a sentence with {Loans[Amount]} in it", with a Loans table of several rows: it is told that this is several
    cells, and uses one cell or a sum instead.
58. The list of what agents did, under the shield, has none of what was only tried out.

## Session 7: wrong names, and the command reference (2026-12-31)

59. In a command prompt, run `"C:\path\to\DocuGrid\dgd.exe" reference > C:\dgtest\commands.md` and open the file:
    each command has a description and an example.
60. In an AI app with DocuGrid's tools: "Rename the sheet Budget to Plan", with no such sheet. It says that there is
    none and names the sheets that are there. The same with a chart, a document of the file and a template.
61. In the window, in the Data panel: remove a source, then a view made on another view. Both go, as before.
62. In the window: rename, copy, colour, hide and delete a sheet; rename and delete a table, a named cell, a chart,
    a document and a group. All work as before, with no message.
63. In an AI app: "Try out, without doing it, making the first frame on the cover twice as wide." It says the old and
    the new width.
