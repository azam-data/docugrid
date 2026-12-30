# Phase 15: checks on the owner's PC

Run these on the Windows build.

## Check these first

If time is short, these ten cover what is new and most likely to go wrong:

- **40, 41:** the Word copy of a free-layout page, in real Word (nobody has done this yet).
- **46, 47, 49:** the new covers and flyers.
- **7, 9, 16:** linked frames on the screen: link, the caret, the typing speed.
- **28:** Undo over text, Calc, data and look, in one row.
- **18, 21:** live values when rows are added and deleted.

## Linked frames, made by an agent (session 1)

These use `dgd`, beside DocuGrid in its folder, and the sample in
`docs/samples/phase-15-linked.jsonl`.

1. Make a folder such as `C:\dgtest`, copy the sample into it, open a command
   prompt there and run
   `"C:\path\to\DocuGrid\dgd.exe" run --edit C:\dgtest --export C:\dgtest < phase-15-linked.jsonl`.
   The last line says `"kind":"exported"`, and `linked-test.dgd` and
   `linked-test.pdf` are in the folder.
2. Open `linked-test.pdf`. The story starts in the left frame of page 1, goes on
   in the right one, then in the two of page 2, and ends with "This is the last
   line of the story." No line is missing, doubled or cut through between two
   frames, in the Bangla either.
3. In Acrobat Reader, **View › Read Out Loud** (or the tags pane): it reads the
   whole story, then "This note is read after the story", then the report page.
4. Open `linked-test.dgd` in DocuGrid. It opens without an error and looks as the
   PDF does. Click in the left frame and type a few lines: the text in the other
   frames moves along. Click in the right frame: the caret goes where you
   clicked.
5. Delete the right frame (click its border, then Delete): the story goes on
   from the left frame to page 2. Undo brings it back.
6. An older report, and one with a free-layout page made before this phase, opens,
   edits, saves and exports as before.

## Linked frames on the screen (session 2)

7. **Insert › Free-layout page**, draw two text frames side by side and type more in the
   first than it holds. **⚠** and a warning say that not all of it fits. Click in the
   first frame, press **Frame › Link**, then click the second: the text goes on there and
   the warning goes. The second is now as wide as the first.
8. While one of them is in use, the pages show "1 of 2", "2 of 2" and a dashed line from
   one to the other. **Layers** shows the same numbers, and **Reading order** one row.
9. Press Down on the last line of the first frame: the caret goes to the first line of
   the second. Up goes back, and so do Left and Right at the ends.
10. Click in the empty part at the foot of the second frame: the caret stays in that
    frame. Drag from the first to the second: the text of both is selected.
11. Add a page, press **Link** in the second frame and drag a new frame on that page: the
    text goes on there when it is long enough. The Reading order row says "p. 1–2".
12. Make one of the three wider, or change its inset: the others follow, their
    heights stay. Lock one of them and try again: a message says why not.
13. Type until the third frame is full: only then the warning comes back. **Fit
    height** makes the third as tall as its text; in the first two it is grey.
14. Press **Link**, then click a frame that is in the chain already, a picture, or a
    frame on an earlier page: a message says why not. Escape stops linking.
15. **Unlink** in the third frame: it is empty, and the text ends in the second. Undo
    brings it back. **Unlink** in the first: the text ends there.
16. Type in the first frame of a full chain: is it as quick as in an ordinary frame?
17. Save, close and open the report, and export it as PDF: both look as on the screen.

## Gap fixes 1 and 3 (live values follow their cells; wrong names refused)

18. In Calc put 100 in Sheet1 A1 and 200 in A2. In the report insert a live value
    for Sheet1!A2: it shows 200. Insert a row above row 1 in Calc: the live value
    still shows 200, and says Sheet1!A3.
19. Undo in Calc: it says Sheet1!A2 again. Redo: Sheet1!A3.
20. Insert two columns at A: it says Sheet1!C3, still 200.
21. Delete the row with 200: the live value shows as broken (#REF!), never another
    number, and the export lists it.
22. Name a cell (for example Second = Sheet1!$A$2), insert a row above it: the name
    now points at A3 and a live value of Second still shows 200.
23. In Calc type `=SUM(Nope[Amount])`: a message says there is no table called Nope
    and lists the tables. Type `=SUM(YourTable[Nope])`: it lists that table's columns.
    Nothing is written in the cell.
24. With the agent or `dgd`, insert a live value `Deposits[Amount]`, a table block for
    a missing table, a cross-reference to a missing ID and text in "Nope Font": each
    is refused with what is there, and the report is unchanged.
25. Set the document font to a font that isn't on this PC: refused, with the fonts
    that are. A font installed on this PC still works.
26. Open an older report that has a broken live value: it opens, and you can type in
    that paragraph and press Enter in it.
27. Paste text with live values from another report whose tables aren't here: a
    message says which table is missing, and nothing is pasted.

## Gap fix 2 (undo)

28. On the pages type a sentence, then change a cell in Calc, paste data in the Data
    panel and change the report's font size. Back on the pages press Ctrl+Z four
    times: each takes back one of them, the newest first, and a message names each
    one that isn't in the text. Ctrl+Y four times brings all back.
29. Do the same with the Undo button, and hold the mouse over it first: it names the
    change it will take back.
30. Type in a table's cell on the pages, then a sentence below it. Ctrl+Z takes the
    sentence, Ctrl+Z again the cell. Does it feel natural?
31. In Calc and in Charts, Ctrl+Z takes back the last change to Calc or a chart only.
32. Save a new chart after changing a cell. Undo once: the chart goes, the cell stays.
    Undo again: the cell goes back.
33. In the Data panel change the steps of a view, rename it and remove it. Ctrl+Z in
    the panel brings back each. A linked file that you had allowed is still allowed.
34. Click Refresh, then Undo: all tables and charts have the numbers from before.
35. Add a document, delete a group and move a document. Undo takes back each one, with
    the text that was in it.
36. Two documents with a live value for the same cell: delete that row in Calc, then
    undo. Both show the number again.
37. Version history: go back to a version, then Undo. The report is as it was.
38. With unsaved changes click New, Open, a recent report and From a template: each
    still asks first, and Cancel keeps your work.
39. In the SQL editor change a table, then Undo on the pages. The change log has a
    line UNDO.

## Free-layout pages in the Word copy (session 3)

40. **In real Word:** make a report with a free-layout page (a coloured band, a title on
    it, a text frame, a picture, an ellipse and a line) and an ordinary page after it.
    Export the Word copy and open it. Word opens it with no message about unreadable
    content, and each thing is where it is in the PDF. The ordinary page has its header
    and footer; the free-layout page has none.
41. Link a text through three frames, the last on the next page, and export. In Word the
    text runs through the three boxes. Type a few lines in the first box: the rest moves
    on to the next ones.
42. A frame with much text and no colour: in Word its last line is there. Give it a
    colour and make it too low for the text, and export: the export says so, and in Word
    the box is higher.
43. A picture without a caption, one with a caption, one turned and with a border, a chart
    and a table, each in a frame: all are in Word, at the right size and place. Right-click
    a picture, **View Alt Text**: it has your alt text.
44. A frame with a footnote and a paragraph with a large first letter: the export names
    both, and in Word the note is in brackets.
45. Update the contents list in Word (right-click, **Update Field**): headings in frames
    are in it.

## Covers, flyers and the guide (session 4)

46. Click **From template**: eight templates show, each with a picture of its first page.
    Pick **Report with a bold cover**, fill in the fields and click **Make document**:
    the cover, a contents page and a numbered report. Do the same with **Report with a
    picture cover**. Do they look good enough to send out? Say what you would change.
47. The same with **Flyer for an event** and **Flyer for a product or service**. Each is
    one page and nothing is cut off. In the second, type in the left column under **How it
    works**: the text goes on in the right one.
48. On a cover, move a coloured block, change its colour and drag the title. Undo each.
49. Export the picture cover and the service flyer as PDF and as a Word copy, and open the
    Word copies in real Word: the same picture, colours and places, and the white text is
    on its dark colour.
50. Make a cover with a long title of about 100 letters, and one in Bangla: does the title
    stay in its frame? If not, the **Frames** list warns.
51. In the open report, **+ New › From a template…** and pick a cover: it comes in as a
    document of its own. Undo takes it out.
52. Replace the drawing on the picture cover with a photo of your own, as the guide says
    (**Start from a template**, "Change a cover or a flyer").
53. Read the guide pages **Draw a cover or a free-layout page**, **Start from a template** and
    "When rows and columns move" in **Put live numbers in your sentences**. Is anything
    unclear or not as you see it on the screen?
54. **typingcheck.exe --linked** (in the test build): types in a text that runs through
    eight linked frames. The first report should say PASS.
