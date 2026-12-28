# Phase 14: checks on the owner's PC

Run these on the Windows build at the end of the phase. Items are added by
each session.

## Free-layout pages, made by an agent (session 1)

Nothing on the screen makes a free-layout page yet (session 2 adds it), so
these use `dgd`, beside DocuGrid in its folder, and the sample in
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
   show the cover as in the PDF. (Typing in the cover's text is not part of
   this session; see the notes.)
5. An older report made before this phase opens, edits, saves and exports as
   before.
6. If you have veraPDF: `cover-test.pdf` exported with the **Print** preset
   passes PDF/A-2a and PDF/UA-1.
