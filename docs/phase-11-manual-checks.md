# Phase 11 manual checks (Windows PC)

The checks for Phase 11 that only the owner's Windows PC can do. They run
after the phase's last session, with every CI check. Each session adds its
items here.

Get the test build: open the `main` branch's latest CI run on GitHub,
download the `docugrid-windows-unsigned` artifact, unzip it and run
`DocuGrid.exe`.

## Calc copy, cut and paste (11-1)

In Tables & Calc, type `2` in A1 and `=A1*10` in B1.

1. **Copy keeps formulas:** select A1:B1, press `Ctrl+C` (a dashed line
   should go round the cells), click A3 and press `Ctrl+V`. B3 should
   show `20`, and the formula bar should show `=A3*10` for B3.
2. **To other apps:** after the copy in item 1, paste into Notepad. It
   should show `2` and `20` with a tab between them.
3. **Cut:** select B1, press `Ctrl+X`. B1 should keep its value until you
   paste. Click D1 and press `Ctrl+V`: D1 should hold `=A1*10` (unchanged)
   and B1 should be empty. `Ctrl+Z` should put it back.
4. **Paste button:** make B1 bold, copy A1:B1 again, click A5, then
   **Home > Paste > Values only**: B5 should show `20` with no formula and
   not bold. At A6 choose **Formatting only**: B6 should turn bold and stay
   empty. At A7 choose **Transpose**: A7 and A8 should hold `2` and
   `=A7*10`. `Ctrl+Alt+V` should open the same menu.
5. **From Excel:** copy a few cells in Excel and press `Ctrl+V` in Calc.
   They should come in as text, as before.
6. **Escape:** after a copy, press `Escape`: the dashed line should go.

## Pasting into the report (11-2)

Work on the pages (the default editor), with some text typed first.

7. **From Word:** in Word, make a heading, a centred paragraph with red and
   highlighted words, a bulleted list with a second level, a small table
   and a picture. Copy all of it and press `Ctrl+V` in the report. All of
   it should come in, looking much as in Word, and the picture too.
8. **The table is Calc's:** double-click a cell of that table, change it
   and press `Enter`. In **Tables & Calc**, the "Document tables" sheet
   should hold the table.
9. **One undo:** go back to the report's text and paste once more, then
   press `Ctrl+Z` once. The text, table and picture should all go, and the
   new table should be gone from Tables & Calc.
10. **Paste options:** paste again and click **Paste options** at the
    bottom. **Match the report's style** should drop the fonts and
    colours; **Text only** should leave plain text without the table.
11. **From Excel:** copy a block of cells with bold names, a fill colour
    and numbers like `1,250.50`, and press `Ctrl+V` in the report. It
    should be a table with the same look, and the numbers should add up in
    Tables & Calc.
12. **As a picture:** with the same cells copied, choose **Home > Paste >
    As a picture**. A note should ask for `Ctrl+V`; press it, and a
    picture of the cells should come in.
13. **Screenshot:** take one with `Win+Shift+S` and press `Ctrl+V` in the
    report. It should come in as a picture.
14. **Text only:** copy something formatted and press `Ctrl+Shift+V`. Only
    plain text should come in.
15. **From a web page:** copy text with a picture in it. The text should
    come in, and a note should say that the picture was left out.
16. **Classic editor:** repeat items 7 and 10 in **View > Classic
    editor**.

## Find and replace, word count (11-3)

Use a report of a few pages with a table, a live value and a footnote.

17. **Find:** on the pages, press `Ctrl+F` and type a word that is there
    several times, once partly in bold. Every match should turn yellow and
    the current one orange, with "1 of N" in the bar. `Enter` and
    `Shift+Enter` should step through them and scroll to each.
18. **Options:** **Match case** and **Whole words** should each lower the
    count as you would expect.
19. **Bangla and Arabic:** find `ব্যাংক` in text with `ব্যাংকের`: it should
    match, and with **Whole words** it should not. Find an Arabic word typed
    without vowel marks in text that has them: it should match.
20. **Replace:** press `Ctrl+H`, type a new word and click **Replace**: only
    that match should change, keep its formatting, and the next one should
    be the current one. Click **Replace all**, then press `Ctrl+Z` in the
    report once: all of them should come back.
21. **Left alone:** find a word that is also in a table cell or a live
    value. A line in the bar should say how many, and **Replace all** should
    not change them.
22. **Carry on typing:** find a word, press `Escape` and type. The word
    should be selected, so what you type takes its place.
23. **Classic editor:** repeat items 17 and 20 in **View > Classic editor**.
24. **Counts:** the bar at the bottom should show pages, words and
    characters. Compare the words with Word's count of the same text (table
    cells are not counted here). Select a few words: it should show, say,
    "4 of 210 words".

## Thumbnails, two pages, recent reports (11-4)

Use a report of ten pages or more, one of them landscape if you have it.

25. **Thumbnails:** on the pages, click **View > Thumbnails**. Every page
    should show small, landscape pages lying down. Click one far down: the
    pages should jump there. The arrow keys, `Home` and `End` should step
    through them.
26. **They follow you:** scroll the pages: the marked thumbnail should
    follow. Type a line: its thumbnail should be up to date about a second
    after you stop, and typing should feel as quick as with the panel closed.
27. **Two pages:** click **View > Two pages**. Pages should show side by
    side, both fitting across. Click and type on a right-hand page, then
    select text from a left page to the right one. Click the button again:
    one page across, at the zoom from before.
28. **Zoom box:** **View > Zoom** should show the zoom and change it. At
    200% you should be able to scroll to both edges of a page.
29. **Recent reports:** save two reports, close DocuGrid and start it
    again. The empty page should list both, newest first. Click one: it
    should open. **Recent** beside Open should list them too.
30. **Protected and missing:** open a protected report from the list: it
    should ask for the passphrase. Rename a listed report's file in
    Explorer and click it in the list: a note should say it can't be found.
31. **Taking off:** the ✕ beside a report should take it off the list and
    leave the file. **Recent > Clear this list** should empty it.

## Spellcheck (11-5, first part)

32. **Underlines:** on the pages, type `The liqudity repotr was recieved`
    and a space. Each misspelled word should get a red dotted line a moment
    after you stop typing. A word you are still typing should have none
    until you go on. Typing should feel as quick as before.
33. **Bangla and Arabic:** type a few lines of real Bangla report text with
    one mistake in it. Only the mistake should be underlined. Do the same
    in Arabic. Note any correct word that is underlined often.
34. **Right-click:** on an underlined word, right-click. Pick a spelling
    from the menu: the word should change, and one `Ctrl+Z` should bring it
    back.
35. **Your own words:** right-click a name and pick **Add to my
    dictionary**: its underline should go everywhere. Close DocuGrid, start
    it again and type the name: no underline. **Review > My dictionary**
    should list it; take it out there and it should be underlined again.
36. **Ignore all:** on another word, pick **Ignore all**. It should stay
    without an underline until you close DocuGrid.
37. **F7:** press it several times. It should go from one mistake to the
    next through the report, bring each on screen and open its menu, also
    for a word in a footnote and in a table's caption.
38. **Off and on:** **Review > Check typing** should take every underline
    away, and still be off after a restart. Turn it on again.
39. **Classic editor:** in **View > Classic editor**, the same words should
    have wavy red lines, right-click should open the same menu, and
    WebView2's own red lines and menu should not show as well.
40. **Long report:** open your longest report, scroll through it and type
    in it. The lines should come in as you stop, with no wait.

## AutoCorrect (11-5, last part)

41. **Quotes and dashes:** on the pages, type `The "base" rate isn't fixed`,
    then `Total - net` and `the rate--as before`. The quotes should turn
    curly, the ` - ` into a longer dash and the `--` into a long one, as in
    Word. Typing should feel as quick as before.
42. **Taking one back:** type `a--b` and press `Ctrl+Z` once: the two
    hyphens should come back, and stay when you type on.
43. **Your own:** in **Review > AutoCorrect**, add the line
    `bb = Bangladesh Bank` and save. Type `bb` and a space, `bb.` and `bb`
    with Enter: each should change. `info@bb` should not. Close DocuGrid and
    start it again: the line should still be there and work.
44. **Bangla and Arabic:** add a Bangla shortcut and try it with your usual
    keyboard (Avro or Bijoy too). Type a quoted word in Bangla and one in an
    Arabic paragraph, and look whether the quotes face the right way.
45. **From the spelling menu:** right-click an underlined word and pick
    **AutoCorrect…**. The box should open with that word and its first
    suggestion on the last line. Save, and type the wrong spelling again.
46. **Off:** clear both boxes at the top of **Review > AutoCorrect**: quotes
    and hyphens should stay as typed. Your own lines still work.
47. **Classic editor:** items 41 to 43 again in **View > Classic editor**.

## Grammar and British English (11-5, middle part)

48. **Grammar:** on the pages, type `The Board could of approved an loan for
    the the client.` and stop. `could of`, `an` and `the the` should get blue
    dotted lines (spelling stays red). The first one may take a second or two
    after DocuGrid starts.
49. **Fixing:** right-click `an`: the menu should say what is wrong and offer
    `a`. Pick it, and press `Ctrl+Z` once: it should come back.
50. **F7** should now stop at spelling and grammar mistakes in reading order.
    On your longest report it may say **Checking the report…** first.
51. **Ignore and stop:** pick **Ignore** on `the the`: its line should go
    until you close DocuGrid. Pick **Stop checking for this** on `could of`,
    restart, and type it again: no line. **Review > Checking options** should
    list it, to turn it on again.
52. **British and American:** type `organisation`, `organization`, `programme`
    and `color`: none should be underlined. In **Review > Checking options**
    choose **British only**: `organization` and `color` should be. Choose
    what you want to keep.
53. **Your own reports:** open two or three real ones and look at the blue
    lines. Note any that are wrong about good business English, with the
    sentence, so that those checks can be left out for everyone.
54. **Bangla and Arabic** paragraphs should have no blue lines.
55. **Classic editor:** items 48 and 49 again in **View > Classic editor**.
56. **Off:** clear **Check grammar** in **Review > Checking options**: the
    blue lines should go and the red ones stay.

## Quicker editing (11-6)

57. **Drag text:** on the pages, select a word, press the mouse on it and
    drag: a red line should show where it would go. Let go in another
    paragraph: the word should move, with one space on either side. `Ctrl+Z`
    once puts it back. Hold `Ctrl` while letting go: it is copied.
58. **A click** on selected text (no drag) should only put the cursor there.
59. **Change case:** select a few words and press `Shift+F3` three times:
    first letters, all capitals, small letters. **Home > Aa** has the same
    and **Sentence case**. With the find bar open, `Shift+F3` goes to the
    previous match instead.
60. **Hidden marks:** press `Ctrl+Shift+8` (or **Home > ¶**). Look for dots
    for spaces, `¶` after each paragraph (Arabic: on its left), `↵` at a
    `Shift+Enter`, and dashed lines for page and column breaks. Are they in
    the right places, also at 150% zoom? Press it again: all gone.
61. **Format painter:** put the cursor in a formatted paragraph, press
    **Home > Format painter**, and click another paragraph: it should get
    the same style, alignment and letters. Again, but select two words:
    only those change. Double-click the button to format several, then
    `Escape`.
62. **Save a text:** select a disclaimer paragraph, **Insert > Saved text >
    Save the selected text**, and name it. Click elsewhere and pick it from
    **Insert > Saved text**: it should go in after that paragraph.
63. **Kept in the file:** save, close and open the report: the saved text
    should still be in the menu. Rename it with **Rename or delete**, then
    empty its name to delete it.
64. **Templates:** make a report from the quarterly report template:
    **Insert > Saved text** should offer **Forward-looking statements**.
65. **Older reports** should open as before.
66. **Classic editor:** items 57 and 59 to 62 again in **View > Classic
    editor**.

## Sparklines (11-7)

67. **Add one:** in Calc, make a table with a column of numbers. In a
    sentence on the pages, press **Insert > Sparkline**, pick the column and
    press **Insert**. A small line chart should stand in the sentence, about
    as high as a capital letter, with the lines of text no further apart.
68. **Bars and colour:** double-click the sparkline, choose **Bars** and
    another colour, and press **Change**. `Ctrl+Z` once puts it back.
69. **A range:** add one with a range such as `Sheet1!B2:M2`. Type a wrong
    one: the window should say so and stay open.
70. **It follows Calc:** change one of its numbers in Calc and go back: the
    chart should have changed. Rename the table: it should still work.
71. **PDF and Word:** export both. Is the sparkline sharp and in its place?
72. **Classic editor:** items 67 and 68 again in **View > Classic editor**
    (one click opens the window there).

## Citations and the reference list (11-8, part 1)

73. **First citation:** in a sentence on the pages, press **Insert >
    Citation**. With no sources yet, the **New source** window opens: add
    Bangladesh Bank, *Annual Report*, 2023, and press **Add**, then
    type `12` in **Pages** and press **Insert**. The sentence should show
    "(Bangladesh Bank, 2023, p. 12)".
74. **Same author, same year:** add a second 2023 source by Bangladesh
    Bank and cite it. The two should read "2023a" and "2023b".
75. **Reference list:** put the cursor at the end and press **Insert >
    Reference list**. It should list the two works, by author and year,
    each with a hanging indent and its title in italics.
76. **Numbered:** **Insert > Sources**, set the style to **Numbered** and
    press **Done**. Citations should read "[1, p. 12]", "[2]", numbered in
    the order they are first cited, and the list should follow. `Ctrl+Z`
    puts the old style back.
77. **Change and delete:** double-click a citation and change its pages.
    In **Insert > Sources**, change a source's title: the list should
    follow. **Delete** on a cited source should say to remove its
    citations first; on one not cited, it should go.
78. **Every source:** in the classic editor, click the reference list and
    tick **List every source**: the source no one cites should be listed
    too.
79. **PDF and Word:** export both. Are the citations and the list right,
    with italics and hanging indents?
80. **Bangla and Arabic:** a source with a Bangla title, cited in a Bangla
    paragraph, should show and export correctly.
81. **Classic editor:** items 73, 76 and 77 again in **View > Classic
    editor** (one click opens a citation there).

## Index (11-8, part 2)

82. **Mark words:** on the pages, select a term that the report uses several
    times and press **Insert > Mark for index**. **Listed as** should hold
    the words. Tick the box at the bottom and press **Mark**: a note should
    say in how many places. The words should look the same as before.
83. **A term under another:** mark `LCR` listed as `Ratios`, and under that
    as `LCR`. Mark a word in a heading and one in a footnote too.
84. **The index:** put the cursor at the end and press **Insert > Index**. It
    should list the terms in order of the alphabet with their page numbers,
    `LCR` set in under `Ratios`, and each page once. Check a few pages.
85. **It follows:** add a page break near the start: the page numbers should
    go up by one a moment later. Typing should feel as quick as before.
86. **Change and take out:** click in a marked word and press **Mark for
    index**: change the term, then take it out. `Ctrl+Z` puts it back.
87. **PDF:** export it. The numbers should match the PDF's pages, and a click
    on one should go there.
88. **Word:** export it and open it in Word. Choose **Yes** if it asks to
    update fields, or right-click the index and choose **Update Field**. It
    should list the terms with Word's own page numbers.
89. **Bangla and Arabic:** mark a Bangla and an Arabic term: they should
    come after the English ones and look right.
90. **Classic editor:** items 82 and 84 again in **View > Classic editor**:
    marked words have a dotted violet line there, and the index shows how
    many places in place of page numbers.
