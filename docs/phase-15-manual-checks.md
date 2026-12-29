# Phase 15: checks on the owner's PC

Run these on the Windows build. The list grows with each session.

## Linked frames, made by an agent (session 1)

These use `dgd`, beside DocuGrid in its folder, and the sample in
`docs/samples/phase-15-linked.jsonl`. The buttons for this come in session 2.

1. Make a folder such as `C:\dgtest`, copy the sample into it, open a command
   prompt there and run
   `"C:\path\to\DocuGrid\dgd.exe" run --edit C:\dgtest --export C:\dgtest < phase-15-linked.jsonl`.
   The last line says `"kind":"exported"`, and `linked-test.dgd` and
   `linked-test.pdf` are in the folder.
2. Open `linked-test.pdf`. The story starts in the left frame of page 1, goes on
   in the right one, and ends in the wide frame of page 2 with "This is the last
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
