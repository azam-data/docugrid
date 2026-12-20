# Phase 7 manual checks (Windows PC)

The checks for the whole of Phase 7 that only the owner's Windows PC can
do. Each session adds its items here. They are run together after the
phase's last session, with every CI check.

Get the test build: open the pull request's (or `main`'s) CI run on
GitHub, download the `docugrid-windows-unsigned` artifact, and unzip it.
Open a Command Prompt in the unzipped folder.

## Session 7-1: speed test for typing on the pages

1. **Typing speed:** run `target\release\examples\typingcheck.exe`. It
   takes a minute or two. The first block (about 33 pages) should say
   `PASS`, with the `key` line's "95 in 100 within" at 100 ms or less and
   the `click` line far under 10 ms. The run ends with "PASS: the page
   layout keeps up with typing on this PC".
2. **Send the numbers:** copy all the lines it printed and send them. The
   second block (about 108 pages) is for information only (`INFO`); its
   numbers set how hard Phase 8 has to work on long reports.
3. **If it says FAIL:** run it again with the laptop plugged in and other
   programs closed, and send both runs. A FAIL here means the page editor
   needs the Phase 8 work (laying out only the changed page) before typing
   feels smooth on this PC.

## Session 7-2: caret and selection on the pages

Part 2 adds no new window yet; its checks ride on the same speed test.

4. **Caret and selection speed:** in the output of `typingcheck.exe`
   (item 1), the first block's `click` line now times placing the caret
   (finding the block and letter, and where to draw the caret); "95 in 100
   within" should be 10 ms or less. The new `select` line times shading a
   selection that runs from the start of the report over many pages; "95
   in 100 within" should be 50 ms or less. The summary line should say
   that most clicks placed the caret (the build machine gets "928 of
   1056": clicks on the contents pages and pages with no text place
   none).
5. **Send these lines too** with the numbers from item 2.
