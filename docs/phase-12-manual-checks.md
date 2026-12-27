# Phase 12: checks on your PC

To run after the phase's last session, on the app from that build. Tell us
the numbers of the items that fail.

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
