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
