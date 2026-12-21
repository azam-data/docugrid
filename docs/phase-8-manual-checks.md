# Phase 8 manual checks (Windows PC)

The checks for the whole of Phase 8 that only the owner's Windows PC can
do. Each session adds its items here. They are run together after the
phase's last session, with every CI check.

Get the test build: open the pull request's (or `main`'s) CI run on
GitHub, download the `docugrid-windows-unsigned` artifact, and unzip it.
Open a Command Prompt in the unzipped folder.

## Session 8-1: one layout pass a key

1. **Typing speed:** run `target\release\examples\typingcheck.exe`. The
   first block (about 33 pages) should say `PASS`. In both blocks the new
   line "layout passes a key" should say `1.0 on average`, and the `key`
   line's "95 in 100 within" should be lower than in the Phase 7 run
   (Phase 7 manual item 2), on the 108-page block most of all.
2. **Send the numbers:** copy all the lines it printed and send them, so
   the parts that follow can be judged on this PC as well as on the build
   machine.

## Session 8-2: each section in a file of its own

3. **Typing speed again:** run `target\release\examples\typingcheck.exe`
   once more. The `layout` line's "middle" on the 108-page block should
   be lower than in item 1 (about half on the build machine), and the
   "clicks that placed the caret" counts should be the same as in item 1.
   Send all the lines it printed.

## Session 8-3: each section laid out as a piece of its own

4. **Typing speed again:** run `target\release\examples\typingcheck.exe`
   once more. The new line "sections laid out again a key" should say
   `1.0 on average` in both blocks. The `layout` line's "middle" on the
   108-page block should be lower than in item 3 (about half on the build
   machine), and the "clicks that placed the caret" counts should be the
   same as in item 3. Send all the lines it printed.
