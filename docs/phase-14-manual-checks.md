# Phase 14: checks on the owner's PC

Run these on the Windows build. **Try these first,** as nobody has seen them in
a real window yet: 7 to 13 and 28 (draw a cover), 29 to 32 (text around a
picture), 43 to 47 (sidebars), 57 to 64 (crop, turn and border), then 40, 55
and 69 (the Word copy, never opened in real Word). The rest can wait.

## Free-layout pages, made by an agent (session 1)

These use `dgd`, beside DocuGrid in its folder, and the sample in
`docs/samples/phase-14-cover.jsonl`.

1. Make a folder such as `C:\dgtest`, copy the sample into it, open a command
   prompt there and run
   `"C:\path\to\DocuGrid\dgd.exe" run --edit C:\dgtest --export C:\dgtest < phase-14-cover.jsonl`.
   The last line says `"kind":"exported"` with 2 pages, and `cover-test.dgd`
   and `cover-test.pdf` are in the folder.
2. Open `cover-test.pdf`. Page 1 has a dark blue band across the top with the
   title and "Treasury Division" in a white-outlined box, an orange circle at
   the right, a blue line, and the "Prepared for the Board" text lower down.
   Page 2 is the ordinary report page.
3. In Acrobat Reader, **View › Read Out Loud** (or the tags pane): it reads
   the title, then "Treasury Division", then "Prepared for the Board", then
   page 2. The band, circle and line are not read.
4. Open `cover-test.dgd` in DocuGrid. It opens without an error; the pages
   show the cover as in the PDF. Click in the title and type: it changes.
5. An older report made before this phase opens, edits, saves and exports as
   before.
6. If you have veraPDF: `cover-test.pdf` exported with the **Print** preset
   passes PDF/A-2a and PDF/UA-1.

## Free-layout pages on the screen (session 2)

Start with a new report with a few lines of text, in the page editor.

7. **Insert › Free-layout page › After this section**. An empty page comes
   after the text and is brought on screen, the **Frame** tab opens, and the
   **Frames** lists stand at the right. Do it again with **Before this
   section**: that page comes first (a cover).
8. **Frame › Text**, then drag on the page: the pointer is a cross, a blue
   outline and its size in mm follow the mouse, and it jumps to 5 mm steps.
   Let go: the caret is in the frame. Type two paragraphs with Enter between
   them. The text stays inside the frame's width.
9. **Frame › Text** and one click on the page (no drag): a frame 8 by 4 cm.
10. Move the pointer over the first frame's border: it turns into the move
    pointer. Drag the border: the frame moves. Near the page's edges and
    middle, the margins and the other frame's edges it snaps, and a pink line
    shows what it snapped to. With **Alt** held it moves freely.
11. Drag each of the eight handles. With **Shift** the frame keeps its shape.
    **Escape** during a drag leaves the frame as it was.
12. Draw a rectangle, a rounded rectangle, an ellipse (with Shift: a circle)
    and a line (with Shift: level or upright).
13. **Frame › Picture**, drag, choose a photo: it stands in the room drawn, in
    its own shape. Its corner handles keep that shape. The **Picture** tab is
    there too: Alt text and Caption work. Ctrl+Z once takes the picture and
    its frame away.
14. **Frame › Chart**, drag, make a chart: it stands in its own frame, and all
    of it shows. With the free-layout page in use, **Insert › Table** and
    **Insert › Equation** make a frame in the middle of the page.
15. In a text frame: click, type, select with the mouse (the selection stays
    in the frame), bold, a list, a heading, Bangla text, Ctrl+Z. Backspace at
    the very start of a frame does nothing; it doesn't join another frame.
16. With the caret in a frame press **Escape**: the frame itself is selected.
    The arrow keys move it 1 mm, with Shift 5 mm, with Ctrl 0.1 mm. **Tab**
    goes to the next frame, **Enter** back into the text, **Delete** takes the
    frame out. Ctrl+Z brings it back.
17. The Frame tab's **Left, Top, Width, Height, Inset, Line** boxes and the
    **Fill colour** and **Line colour** buttons change the frame. With View ›
    Units on inches the boxes are in inches.
18. Put a filled rectangle over the text: **To back** puts it behind.
    **Forward** and **Backward** go one step. The list **Layers, front first**
    follows, and its arrows do the same.
19. **Lock** a frame (tab or list): it can't be moved, resized or deleted, but
    its text can still be typed in.
20. **Reading order**: move a frame up or down there. Export a PDF and have
    Acrobat read it aloud: it follows that order.
21. Put two text frames over each other so that the one read first is in
    front: ⚠ stands beside both, and a note says what to do. It goes when you
    move one of them.
22. Make a text frame too low for its text: after a moment the list says that
    it is cut off. **Fit height** mends it.
23. **Frame › Add page**: another page after this one. **Delete page** takes
    it out with all on it.
24. On a free-layout page a double-click in the margin opens no header, and
    the ruler is hidden. **Ctrl+Enter** says that a page break can't go there.
25. With **Track changes** on: text typed in a frame is marked, and a deleted
    frame's text is struck out and stays. Accept the change: the frame goes.
26. **View › Classic editor**: the frames' text is there in reading order;
    Enter works. Back to the pages: it is in its frame.
27. Zoom to 50% and 200%, and two pages side by side: outlines, handles and
    guides stay on their frames.
28. Save, close and open the report again; export it to PDF: both show the
    pages as drawn.

## Text around pictures (session 3)

Make an ordinary report with a few long paragraphs, and put a picture in
between with **Insert › Image**.

29. Click the picture. On the **Picture** tab press **Wrap text**: it goes to
    the right, half as wide as the text, and the paragraphs after it stand at
    its left. Below its foot (and its caption) the lines are as wide as the
    page again. The button stays pressed. Ctrl+Z takes it all back in one step.
30. Press **Left**: the text goes to its right side. Press **Centre**: the
    text starts below it again and **Wrap text** is off.
31. Drag a corner handle to make it narrower and wider: the lines beside it
    follow. Above about three quarters of the column's width no text stands
    beside it any more.
32. Click in the text beside it and type, select with the mouse across the
    picture's foot, use the arrow keys up and down from the full lines into
    the narrow ones: the caret stays in the text and is drawn in the right
    place.
33. Typing beside it feels no slower than anywhere else.
34. Beside it put a small heading, a bulleted and a numbered list longer than
    the picture, an indented paragraph, a justified one and one in Arabic: all
    stand beside it; the list goes on below at full width with the right
    numbers.
35. After a short paragraph beside it put a table, an equation and another
    picture: each starts below the first picture's foot.
36. Add lines above until the picture no longer fits on the page: it goes to
    the next page with the text beside it, and the heading right above it too.
37. **Chart** tab: **Wrap text** makes the chart half as wide and puts it at
    the right. **Full** ends the wrapping. Two half charts in a row still stand
    side by side when neither wraps.
38. In a section with two columns, and on a free-layout page, **Wrap text** is
    grey and says why.
39. Export to PDF: the same as the pages. Have Acrobat read it aloud: the
    picture's description, its caption, then the text beside it.
40. Export to Word: the text goes around the picture and its caption in Word
    too. Dragging the picture's frame there moves both.
41. On a free-layout page, make a chart's frame lower than the chart: the chart
    gets smaller and isn't cut off.
42. Open a report saved before this version: its pictures and charts stand as
    they did.

## Sidebars and pull quotes (session 4)

Make an ordinary report with a few long paragraphs and a heading or two.

43. Click in a long paragraph and press **Insert › Sidebar**: a shaded box
    stands at the right, level with the paragraph's top, with the caret in it.
    Type: the box grows and the text goes around it. Enter gives another line in
    it; Enter on an empty last line goes on in the text below the box.
44. The **Sidebar** tab shows while the caret is in the box and goes when it
    isn't. **Left** and **Right** move the box; the caret goes with it.
45. **Width**, **Inset**, **Line**, **Fill colour** and **Line colour** change
    the whole box, each in one step of Ctrl+Z. At 140 mm wide it stands among
    the text, with nothing beside it.
46. Select a sentence and press **Insert › Pull quote**: the words are in the
    box in large type, in the colour of headings, with a line above and below.
    The sentence stays in the text too.
47. **Insert › Key figure**: type `42%`, Enter, and what it is: the figure is
    very large, the words below it as usual. On the tab, **Normal**, **Quote**
    and **Key figure** change one into the other.
48. Put a heading, a list, Bangla and bold words in a sidebar, and select and
    paste a few paragraphs into it: all stay in the box.
49. Click and use the arrow keys in the box and in the text beside it: the
    caret goes where it is put. Backspace at the box's start and at the start of
    the paragraph below it does nothing, unless the line is empty.
50. **Into the text** makes the box ordinary paragraphs; **Delete** takes it
    out with its text. Ctrl+Z brings each back.
51. Put the caret in the box and insert a table: it goes below the box.
52. Add lines above until the box no longer fits on the page: it goes to the
    next page with its paragraph.
53. In a section with two columns the box is as wide as the column and stands
    in it. On a free-layout page the buttons say to draw a text frame.
54. Export to PDF: the same as the pages. Have Acrobat read it aloud: the
    paragraph, then the box beside it, then the text below.
55. Export to Word: a real text box with the text around it, at the same side,
    as tall as its text. A footnote in a box is in brackets there.
56. Classic editor: the box's paragraphs are set in, with a blue line; Enter,
    Backspace and undo work as on the pages.

## Picture tools (session 5)

Make an ordinary report with a paragraph, a photo and another paragraph, and
click the photo: its tab, **Picture**, shows.

57. **Crop**: the whole photo shows with eight handles. Drag them: what goes is
    pale, and the numbers on the tab follow. Drag the photo itself: another part
    of it stays. **Enter** crops. What is left keeps its size and stays selected.
58. **Crop** again: the whole photo is still there. **Esc** leaves it as it was;
    a click elsewhere on the page crops. **No crop** brings all of it back.
59. Type numbers in **Left**, **Right**, **Top** and **Bottom**, with the
    handles showing and without. 99 is refused: at least 5% has to stay.
60. **Left** and **Right** under Rotate turn the photo by a quarter; press one
    three times quickly. Type 15 and -15 in **Angle**. The text below makes
    room, and a wide photo turned upright stays on the page.
61. Crop a turned photo: the handles are turned with it and go with the mouse.
62. **Border**: type 1 (mm), then pick a **Border colour**. It turns and is
    cropped with the photo. 0, or **No border** in the colours, takes it away.
63. Drag a handle of the frame round a turned photo with a border: it gets the
    size that the label said.
64. **Wrap text** beside a turned photo with a border: the text keeps clear of
    its corners.
65. Each change is one Ctrl+Z. Redo works too.
66. On a free-layout page: crop, turn and border a photo in a frame. The frame
    goes along, and what is left of the photo stays where it was. In a locked
    frame a message says to unlock it.
67. Do 57 to 62 with a logo (a drawing with few colours) as well.
68. Export to PDF: the same as the pages. The parts of a photo that were cut away
    are not in the PDF.
69. Export to Word: crop, turn and border are there, for wrapped photos too.
    Click a photo turned by 15 degrees: Word shows its own turning handle.
70. Classic editor: the numbers, the turning buttons and the border work on a
    selected photo; it shows there as it was, whole and upright. **Crop** says
    that the handles are on the pages.
71. Save, close and open the report: all of it is as it was.

## Agents, the guide and speed (session 6)

72. **Help**: the pages *Draw a cover or a free-layout page* and *Add a sidebar,
    pull quote or key figure* are under **Writing**, and *Add pictures* has parts
    on wrapping and cropping. Searching for *cover*, *crop* and *sidebar* finds
    them.
73. If you use an AI agent with DocuGrid: ask it for a cover page with a title and
    a coloured band, a key figure beside the first paragraph, and text around a
    picture that is turned and cropped. Open the report: you can change all of it
    on the pages as if you had made it yourself.
74. `typingcheck.exe --beside`: a key beside a picture and a sidebar shows within
    100 ms on the 33-page report.
75. Crop a photo, save, send yourself the .dgd file and open it: **No crop** brings
    the hidden part back, as the guide says.
