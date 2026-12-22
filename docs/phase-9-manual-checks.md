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
5. **What still goes to the classic editor:** click in a list item on the
   pages and type a letter. The classic editor should open with the
   cursor at the same place and a short note saying so.
6. **Kept when saved:** type on the pages, save, close DocuGrid and open
   the file again. The text you typed should be there.

## Enter, empty lines, undo, cut and paste (part 2)

7. **Enter and empty lines:** click at the end of a paragraph on the pages
   and press `Enter` twice. Two empty lines should open below it on the
   page, with the blinking caret on the second one, and the window should
   stay on the pages. Type a word: it should appear on that line.
8. **Shift+Enter:** in the middle of a sentence press `Shift+Enter`. The
   rest of the sentence should move to a new line in the same paragraph
   (no extra space above it, as between paragraphs).
9. **Click on an empty line:** click on one of the empty lines from item 7
   and type. The letters should appear on that line.
10. **Undo and redo:** type a few words on the pages, then press `Ctrl+Z`.
    The words should go and the caret should stand where they were. Press
    `Ctrl+Y`: they should come back.
11. **Cut and paste:** select a few words on the pages, press `Ctrl+X`
    (they should go), click elsewhere and press `Ctrl+V` (they should
    appear there). Also paste some text copied from Foxit or a web page:
    it should appear at the caret.
12. **Empty lines in the PDF:** make a PDF of a report with empty lines.
    They should show in the PDF as blank lines, as on the pages.

## Formatting, lists and captions (part 3)

13. **Bold, italic, underline:** select a few words on the pages and press
    `Ctrl+B`, then `Ctrl+I`, then `Ctrl+U`. The words should turn bold,
    italic and underlined on the page, and the window should stay on the
    pages with the words still selected.
14. **Home tab on the pages:** with words selected on the pages, pick a
    font and a size on the Home tab, and a text colour. The words on the
    page should change. Then click in a paragraph and pick Heading 1 in
    the style box: the paragraph should become a heading.
15. **Lists:** click in a paragraph on the pages and press the bullet list
    button. It should become a list item. Type at its end, press `Enter`
    and type again: a second item should appear with the caret in it.
    Press `Enter` on an empty item: the list should end and a normal
    paragraph start.
16. **Captions:** click in a table's or chart's caption on the pages and
    type a word, then `Backspace`. The caption should change on the page
    and in the classic editor's caption box (View › Classic editor).

## Bangla and Arabic input (part 4)

17. **Bangla keyboard:** switch Windows to your Bangla keyboard (Avro, the
    Windows Bangla keyboard or the one you use) and click at the end of a
    paragraph on the pages. Type a few words with conjuncts and vowel
    signs, for example ক্ষমা, স্ত্রী, কিছু. The words should appear on the
    page as typed, the window should stay on the pages, and the caret
    should sit after the last letter. With Avro's phonetic mode, the word
    you are spelling should show in a small box at the caret until Avro
    puts it in.
18. **Arabic keyboard:** switch to an Arabic keyboard and type a few words
    in an Arabic paragraph (for example السيولة مستقرة). The letters
    should join on the page as you type, and the window should stay on
    the pages.
19. **Backspace and Delete in joined letters:** after typing ক্ষ, press
    `Backspace` once: ক্ should remain (one character goes, as it was
    typed). Then click just before a letter with a vowel sign, such as কি,
    and press `Delete`: the whole letter কি should go, not only part of
    it.
20. **Undo inside joined letters:** type ক্ষমা, then press `Ctrl+Z` and
    `Ctrl+Y` a few times. The caret should always be drawn on the page
    (after the letter it is in), never missing.

## Right-to-left and mixed lines (part 5)

21. **Arrows in Arabic:** click at the right end of an Arabic paragraph on
    the pages and press `Left` a few times, then `Right`. The caret should
    move one letter the way the arrow points each time, never jump.
22. **Mixed lines:** in an Arabic paragraph, type a few Arabic words, then
    switch to English and type `LCR 135`, then Arabic again. The English
    word and the number should read left to right inside the Arabic line.
    Press `Left` and `Right` across the whole line: the caret should step
    one letter at a time the way the arrow points, also across the English
    word and the number. Do the same in an English paragraph with an
    Arabic word in it.
23. **Clicks where directions meet:** in that English paragraph, click
    just after the space before the Arabic word, then just before the
    space after it. The caret should be drawn where you clicked each time
    (not at the Arabic word's other end).
24. **Selecting in mixed lines:** hold `Shift` and press `Left` or `Right`
    across the Arabic word and the English word, then drag over part of a
    mixed line with the mouse. The shading should cover the letters
    picked, and `Ctrl+C` then a paste into Notepad should give those
    letters.
25. **Typing speed:** run `target\release\examples\typingcheck.exe` from
    the test build with no options. It should end with `PASS`. Send its
    lines for 33, 108 and 297 pages.



The number of any item that did not behave as described, with what you
saw.
