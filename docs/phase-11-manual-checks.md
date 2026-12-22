# Phase 11 manual checks (Windows PC)

The checks for Phase 11 that only the owner's Windows PC can do. They run
after the phase's last session, with every CI check. Each session adds its
items here.

Get the test build: open the `main` branch's latest CI run on GitHub,
download the `docugrid-windows-unsigned` artifact, unzip it and run
`DocuGrid.exe`.

## Calc copy, cut and paste (11-1)

In Tables & Calc, type `2` in A1 and `=A1*10` in B1.

1. **Copy keeps formulas:** select A1:B1, press `Ctrl+C` (a dashed line
   should go round the cells), click A3 and press `Ctrl+V`. B3 should
   show `20`, and the formula bar should show `=A3*10` for B3.
2. **To other apps:** after the copy in item 1, paste into Notepad. It
   should show `2` and `20` with a tab between them.
3. **Cut:** select B1, press `Ctrl+X`. B1 should keep its value until you
   paste. Click D1 and press `Ctrl+V`: D1 should hold `=A1*10` (unchanged)
   and B1 should be empty. `Ctrl+Z` should put it back.
4. **Paste button:** make B1 bold, copy A1:B1 again, click A5, then
   **Home > Paste > Values only**: B5 should show `20` with no formula and
   not bold. At A6 choose **Formatting only**: B6 should turn bold and stay
   empty. At A7 choose **Transpose**: A7 and A8 should hold `2` and
   `=A7*10`. `Ctrl+Alt+V` should open the same menu.
5. **From Excel:** copy a few cells in Excel and press `Ctrl+V` in Calc.
   They should come in as text, as before.
6. **Escape:** after a copy, press `Escape`: the dashed line should go.

## Pasting into the report (11-2)

Work on the pages (the default editor), with some text typed first.

7. **From Word:** in Word, make a heading, a centred paragraph with red and
   highlighted words, a bulleted list with a second level, a small table
   and a picture. Copy all of it and press `Ctrl+V` in the report. All of
   it should come in, looking much as in Word, and the picture too.
8. **The table is Calc's:** double-click a cell of that table, change it
   and press `Enter`. In **Tables & Calc**, the "Document tables" sheet
   should hold the table.
9. **One undo:** go back to the report's text and paste once more, then
   press `Ctrl+Z` once. The text, table and picture should all go, and the
   new table should be gone from Tables & Calc.
10. **Paste options:** paste again and click **Paste options** at the
    bottom. **Match the report's style** should drop the fonts and
    colours; **Text only** should leave plain text without the table.
11. **From Excel:** copy a block of cells with bold names, a fill colour
    and numbers like `1,250.50`, and press `Ctrl+V` in the report. It
    should be a table with the same look, and the numbers should add up in
    Tables & Calc.
12. **As a picture:** with the same cells copied, choose **Home > Paste >
    As a picture**. A note should ask for `Ctrl+V`; press it, and a
    picture of the cells should come in.
13. **Screenshot:** take one with `Win+Shift+S` and press `Ctrl+V` in the
    report. It should come in as a picture.
14. **Text only:** copy something formatted and press `Ctrl+Shift+V`. Only
    plain text should come in.
15. **From a web page:** copy text with a picture in it. The text should
    come in, and a note should say that the picture was left out.
16. **Classic editor:** repeat items 7 and 10 in **View > Classic
    editor**.
