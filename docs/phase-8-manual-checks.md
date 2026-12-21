# Phase 8 manual checks (Windows PC)

The checks for the whole of Phase 8 that only the owner's Windows PC can
do, run together after the phase's last session (8-5), with every CI
check. This is the final list: earlier sessions' items 1 to 4 asked for
the typing check after each part; with all parts merged, one run of each
check below covers them.

Get the test build: open the `main` branch's latest CI run on
GitHub, download the `docugrid-windows-unsigned` artifact, and unzip it.
Open a Command Prompt in the unzipped folder.

## Typing speed

1. **Speed in this process (parts 1 to 3):** run
   `target\release\examples\typingcheck.exe --in-process`. The first
   block (about 33 pages) should say `PASS`. In both blocks "layout passes
   a key" and "sections laid out again a key" should say `1.0 on
   average`, and the `key` line's "95 in 100 within" should be well under
   the Phase 7 run (Phase 7 manual item 2), on the 108-page block most of
   all. Send all the lines it printed.
2. **Speed through the render worker, as in the app (part 5):** run
   `target\release\examples\typingcheck.exe` with no options. It should
   end with `PASS` and print three blocks (about 33, 108 and 300 pages),
   each with a "check when typing pauses" line and a peak memory "(render
   worker)" under about 1,000 MB. Send all the lines it printed.
3. **Typing feels quick:** open a long report (100 pages or more) on the
   pages and type a sentence in the middle of it, in English and in
   Bangla. Letters should appear as you type without a noticeable wait,
   and clicking to move the caret should answer at once.

## A check when typing pauses, and a memory limit (part 4)

4. **Pages stay right after a pause:** with the same report on the pages,
   change a word in the first section in the classic editor (**View**
   tab, **Classic editor**), go back with **View**, **Pages**, and wait
   two seconds without doing anything. The pages should not flicker or
   redraw a second time, and the changed word, the contents list and the
   page numbers should be right.
5. **Memory stays level:** with the same report on the pages, open Task
   Manager and find `docugrid-renderworker`. Make about 20 small edits,
   going back to **Pages** after each. The worker's memory (Details tab,
   "Commit size") should stay under about 1 GB and not keep climbing.

## What to send back

The lines from items 1 and 2, and the number of any item that did not
behave as described, with what you saw.
