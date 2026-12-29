# Phase 14: checks on the owner's PC

Run these on the Windows build at the end of the phase. Items are added by
each session.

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
