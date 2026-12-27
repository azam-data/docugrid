# Phase 12: checks on your PC

To run after the phase's last session, on the app from that build. Tell us
the numbers of the items that fail.

**If time is short**, do these first: 1 to 6 (a template with data), 13 (the list's
pictures), 30 and 43 (Word itself, which we can't run), 46 to 52 (the look and
alignment) and 53 (typing speed).

## Templates with tables, charts and live values (session 1)

1. **Make one:** click **From template** and pick **Quarterly report**. Fill in the title and the
   period and click **Make document**. The report should have a table of deposits
   by branch, a chart by region, and two figures in the text under **Results**.
2. **The bar:** a yellow bar at the top should say that the figures in Deposits
   are the template's samples.
3. **Show:** click **Show** on the bar. **Tables & Calc** should open on the table
   Deposits.
4. **Your own figures:** type other numbers over two of the samples. The figures in
   the text and the **Change** column should follow at once. The bar should now
   say that ByRegion still shows the sample figures.
5. **Refresh:** click **Refresh All Data**. The chart should follow, and the bar
   should go.
6. **More rows:** add two branches at the end of the table (or paste a longer list
   over it), then **Refresh All Data**. They should be in the text's figures, the
   table on the pages and the chart.
7. **Undo:** press `Ctrl+Z` in Calc until the samples are back. The bar should come
   back too.
8. **Keep:** click **Keep these figures**. The bar should go, and stay away after
   you save, close and open the report.
9. **Export with samples:** make the report again and export a PDF at once. The
   message should say that the tables still have the template's sample figures.
10. **Edit pivot:** in the **Data Panel**, pick ByRegion and click **Edit pivot**. It
    should open with Region in Rows and the two sums in Values.
11. **A mistake:** in a copy of the template, change `"table": "Deposits"` to
    `"table": "Loans"` with Notepad and pick it with **From template**, then **Open a template
    file…**. The list should
    say that Loans isn't in "tables" or "pivots".
12. **An AI model:** give `TEMPLATE-GUIDE.md` to an AI model and ask for a report with
    a table, a chart and a key figure in the text. Its template should pass the
    check, or pass once it has fixed what the list says.

## The list of templates and fields of several lines (session 2)

13. **The list:** click **From template**. Four templates should show, each with
    a small picture of its first page, its name and what it is for. The pictures
    should be sharp and not cut off.
14. **Keyboard:** the first template should have the focus. Move with `Tab` and
    pick one with `Enter`.
15. **Back:** pick **Internal memo**, then click **All templates**. The list should
    come back. **Cancel** should close it and leave your report as it was.
16. **An address:** pick **Formal letter**. **Recipient's address** should be a
    box of three lines. Type an address of three lines, fill in the fields with a
    star and click **Make document**. The letter should have the address on
    three lines, also in the PDF and the Word copy.
17. **Your own template:** copy the folder `templates\internal-memo`, name the copy
    `my-memo`, and change `"name"` in its file with Notepad. **From template** should
    list it too.
18. **A broken one:** delete the last `}` of that file. The list should say "Has
    mistakes" in place of its picture, and a click should tell where. Put it right,
    click **All templates**, and the picture should be there. Delete the copy after.
19. **From elsewhere:** click **Open a template file…** and pick a template in
    another folder. Its fields should come up.

## Your own styles (session 3)

20. **Make one:** put the cursor in a paragraph and click **Styles…** on the Home
    tab, then **New style for paragraphs…**. Name it Key message, give it size 15,
    bold, a colour, and under **Spacing, indents, borders and page flow** 10 mm at
    the left, a line at the left and shading. Click **Make it**. The paragraph on
    the page should look so at once, and the style box should say Key message.
21. **Use it:** select two other paragraphs and pick **Key message** under **My
    styles** in the style box. Both should change.
22. **Change it:** in **Styles…**, click **Change…** beside it and pick another
    colour. All three should follow. `Ctrl+Z` should take it back in one step.
23. **Turn over:** select one word in such a paragraph and press `Ctrl+B`. It
    should stop being bold, and the **B** button should go off for it.
24. **Over the style:** in one of the paragraphs click **Less indent**. Only that one should
    move, and it should keep the rest of the style, also when you change the
    style's colour.
25. **Out of it:** pick **Normal** in the style box. The paragraph should look as
    plain text again.
26. **For words:** select a word, click **Styles…**, **New style for words…**, name
    it Term with a colour of its own. Give it to another word from **My styles for
    words** in the box. Picking it again on the same word should take it off.
27. **From the text:** format a paragraph by hand, open **Styles…**, **Change…**,
    then **Take the look of the selected text**. The form should fill in from the
    paragraph. **Save** should give that look to all the text in the style.
28. **A list and a heading:** give the style to a list (it should stay a list) and to
    a heading (it should become a paragraph).
29. **Delete:** click **Delete…** beside a style. The question should say how many
    texts use it. After it they should look as plain text; `Ctrl+Z` should bring
    the style and the looks back.
30. **PDF and Word:** export both. They should look the same as the pages. In
    Word, the style should be in the **Styles** list under its name, and changing it there
    should change its paragraphs.
31. **Classic editor:** switch to it under **View**. The styles should show there too.
32. **Save and open:** save, close and open the report. The styles should still be
    there. A report without styles should still open in the version before this one.

## Headings 4 to 6 and list formats (session 4)

33. **Small headings:** the style box should offer **Heading 4**, **5** and **6**.
    On an empty line type `####` and a space: it should become a Heading 4. Each
    should be numbered on (1.1.1.1) and look the same in the classic editor.
34. **Contents list:** click **Insert > Contents list**. **Headings listed** should
    go up to **All headings** (1 to 6). Left alone, a list should still show 1 to 3.
35. **List formats:** put the cursor in a paragraph and click the new **1.a▾** button
    beside the list buttons (Home > Paragraph). Pick **a) b) c)**. It should become a
    lettered list. Try **i.**, **1 1.1 1.1.1**, **Dashes** and **Ticks**.
36. **Levels:** press Enter for a new item, then `Tab`: it should go under the item
    above. `Shift+Tab` at the start of the item should bring it out again, and so should
    `Enter` on an empty one. The menu's **Move the item in** and **out** do the same.
37. **One level at a time:** with the cursor in an item that is under another,
    pick **i. ii. iii.**: only that level should change.
38. **Another mark:** click **Other…** and type `(A)`, then `★`. Both should work.
    `x1` should be refused with a word on why.
39. **Where numbers start:** click **Start at…** and type 5. Then make a second
    numbered list further down and click **Continue the list above**: its numbers should
    go on, and follow when you add an item to the first.
40. **Typing a list:** on an empty line type `a)` and a space, then `(1)` and a
    space on another. Each should start a list marked so.
41. **List off:** click the numbered list button on a list with levels. Every item,
    also those under others, should become a paragraph.
42. **Style on a list:** give a style with a colour and a larger size to a list and to
    a heading (a heading only by an agent). The numbers and bullets should follow.
43. **PDF and Word:** export both. The numbers and bullets should be those of the
    pages. In Word, add an item to a list: the numbers after it should follow, also
    in a list that continues it.
44. **Paste:** copy a list that starts at c. from a web page or Word on the web. It
    should keep its letters and its first one.
45. **Old reports:** open one made before this version. Its lists should look as they
    did.

## The report's look and alignment (session 5)

46. **The look:** click **Layout > Report look**. Click each ready-made look: the sample
    should change at once. Pick **Green** and click **Apply**: headings, links and
    callouts on the pages should be green, and one `Ctrl+Z` should take it all back.
47. **Your own sizes:** set **Text** to 12 and **Heading 1** to 20, tick **Set Headings 4
    to 6 too** and change one. The pages should follow. Type 60 for a heading: it should be
    refused in words.
48. **Heading numbers:** untick **Number the headings**. The numbers should go from the
    pages, the contents list and the PDF. Tick it again.
49. **Align right:** the four buttons on **Home > Paragraph** should show lines at the
    left, middle, right and both edges, and the one that fits the cursor's paragraph
    should be lit.
50. **Keys:** in a paragraph press `Ctrl+E`, `Ctrl+R`, `Ctrl+J`, then `Ctrl+L`. Do
    the same with several paragraphs selected, and in the classic editor. `Ctrl+R` must
    never load the window again, also with the cursor in a box or window.
51. **Headings:** centre a heading and put another at the right. Click and type in
    them: the cursor should be where you click. A heading over two lines should be
    centred on both.
52. **PDF and Word:** export both with the look and the headings changed. They should
    look as the pages do. (Word has no heading numbers.)
53. **Typing speed:** in your longest report, type a few lines on a page near the end. It
    should feel as quick as in the version before.
54. **The guide:** press `F1` and open **Styles and the look of the whole report**. Do what it
    says once.
