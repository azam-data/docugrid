# Phase 15: checks on the owner's PC

Run these on the Windows build. The list grows with each session.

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
