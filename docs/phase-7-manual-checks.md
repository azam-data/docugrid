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

## Session 7-3: the pages as the default editor

Run `DocuGrid.exe` from the unzipped folder (or the portable zip).

6. **Opens on the pages:** the window opens on an empty page that says
   "This report is empty. Press any key to start writing." Open a report
   of a few pages. Its real pages show one under the other, laid out as
   in the exported PDF (same line breaks, headers, footers, page
   numbers). Scroll to the end: every page fills in as it comes on
   screen.
7. **Caret:** click in a paragraph. A thin caret blinks at the letter you
   clicked, at the right height for the line. Click in a Bangla and an
   Arabic paragraph: the caret falls between letters (never inside a
   joined letter), on the right side of an Arabic letter you clicked on
   the right half. With Windows' "Show animations" turned off, the caret
   stays still instead of blinking.
8. **Selection across pages:** drag from a line on one page down onto the
   next page. The text between turns light blue on both pages, and the
   page scrolls when the mouse is held near the bottom edge. Then click
   on one page and hold `Shift` while you click two pages further on: the
   whole span is shaded. `Esc` clears the shading.
9. **Typing hands over:** click in a paragraph on page 2 and type a word.
   The classic editor opens with the word typed where you clicked, and a
   note says the pages can type in a later update. With the Bangla
   keyboard (Avro or Windows Bangla), the first key opens the classic
   editor and the rest of the word types there.
10. **View menu:** on the **View** tab, **Classic editor** shows the
    editor of earlier versions and **Pages** brings the pages back. Close
    and open DocuGrid: it opens on the pages again.
11. **Speed:** on a long report (100 pages or more), note how long the
    pages take to show after opening it, and whether clicks and drags feel
    instant. Send the numbers or a rough feel.


## Session 7-4: the keyboard on the pages

Run `DocuGrid.exe` as for item 6 and open a report of a few pages with a
Bangla and an Arabic paragraph (or type them in the classic editor first).

12. **Arrow keys:** click in an English paragraph. The right and left
    arrows move the caret one letter at a time, on into the next paragraph
    at a paragraph's end. The up and down arrows move one line, staying
    near the same distance across the page; on a page's last line, down
    goes to the next page's first line and the window scrolls to show the
    caret. Hold the down arrow for a few seconds: the caret keeps up and
    stops soon after you let go.
13. **Bangla and Arabic:** in the Bangla paragraph, the right arrow never
    stops inside a joined letter (a conjunct such as স্থ, or a letter with
    its vowel sign). In the Arabic paragraph, the right arrow moves the
    caret to the right on the screen and the left arrow to the left.
14. **Home, End and the report's ends:** `Home` and `End` go to the start
    and end of the line the caret is on (in Arabic, `Home` goes to the
    line's right edge). `Ctrl+Home` and `Ctrl+End` go to the first and
    last letter of the report.
15. **Selecting:** hold `Shift` with the arrow keys, `Home` or `End`: the
    shading grows and shrinks with the caret, also across pages. An arrow
    key without `Shift` drops the shading. `Ctrl+A` shades the whole
    report.
16. **Copy:** select a heading and the paragraph under it, press
    `Ctrl+C` and paste into Notepad: the heading and the paragraph come on
    lines of their own, with no footnote text. Copy a Bangla line and
    paste it into Word: the letters are the same as in DocuGrid (no added
    spaces, unlike copying from a PDF in Foxit).

## Session 7-5: word steps, Page Up / Page Down, columns

Run `DocuGrid.exe` and open the same report as for item 12.

17. **Word steps:** click in an English paragraph. `Ctrl+Right` jumps to
    the start of the next word (at a paragraph's end it stops once, then
    goes on into the next paragraph); `Ctrl+Left` jumps back a word. With
    `Shift` held, the shading grows a word at a time. In the Bangla
    paragraph the caret stops at the start of each word. In the Arabic
    paragraph, `Ctrl+Left` moves the caret left on the screen.
18. **Page Up and Page Down:** click on page 2. `Page Down` moves the
    caret to the same height on page 3 and the window follows, keeping the
    caret at about the same height on screen; `Page Up` goes back. On the
    first page `Page Up` goes to the report's start, and on the last page
    `Page Down` goes to its end.
19. **Columns:** in a section set to two columns (Document panel, Page
    columns), click on the left column's last line and press the down
    arrow: the caret goes to the top of the right column. The up arrow
    goes back to the end of the left column. At the bottom of the right
    column, the down arrow goes on below the columns (or to the next
    page).

## Running the whole list (after session 7-5)

Phase 7 is complete, so run items 1 to 19 together on the Windows PC.

- **Download:** on GitHub, open the repository's **Actions** tab, pick
  the latest **CI** run on `main` (the one after "Phase 7-5"), and
  download the `docugrid-windows-unsigned` artifact at the bottom of the
  run's page. Unzip it to a folder of its own.
- **Items 1 to 5** use `target\release\examples\typingcheck.exe` in that
  folder, from a Command Prompt opened there.
- **Items 6 to 19** use `DocuGrid.exe` in the same folder.
- Send the `typingcheck` lines (items 2 and 5), and for the rest a note of
  any item that did not behave as written, with its number.
