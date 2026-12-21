# Phase 9 manual checks (Windows PC)

The checks for Phase 9 that only the owner's Windows PC can do, run
together after the phase's last session (9-5), with every CI check. Each
session adds its items here.

Get the test build: open the `main` branch's latest CI run on GitHub,
download the `docugrid-windows-unsigned` artifact, unzip it and run
`DocuGrid.exe`.

## Typing and deleting on the pages (part 1)

1. **Letters appear on the page:** open a report on the pages, click in
   the middle of a paragraph and type a sentence in English. The letters
   should appear on the page where you clicked, the blinking caret should
   move along after them, and the window should stay on the pages.
2. **Backspace and Delete:** press `Backspace` a few times, then click
   elsewhere in the text and press `Delete` a few times. Each should take
   one letter (before the caret for `Backspace`, after it for `Delete`).
   `Backspace` at the very start of a paragraph should join it to the
   paragraph above.
3. **Typing over a selection:** drag over a few words and type a letter.
   The words should be replaced by that letter.
4. **Headings:** type a word into a heading on the pages. The heading on
   the page and the Outline should both show it.
5. **What still goes to the classic editor:** press `Enter`. The classic
   editor should open with the cursor at the same place and a short note
   saying so. Then press `Ctrl+Z` there a few times: what you typed on the
   pages should be undone.
6. **Kept when saved:** type on the pages, save, close DocuGrid and open
   the file again. The text you typed should be there.

## What to send back

The number of any item that did not behave as described, with what you
saw.
