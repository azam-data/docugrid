# Phase 17: checks on the owner's PC

Run these on the Windows build from the end of the phase. Use copies of your reports: a report
saved with a PC font by this build does not open in older builds.

## Fonts kept in a report (session 1)

1. Open a copy of a report that uses Calibri (or set **Layout > Document font** to Calibri in a
   new one), note the file's size in File Explorer, save, and look again. With Calibri in it
   the file is much smaller: about 40 KB for each style used, in place of about 0.5 to 1 MB.
2. Export the PDF before and after that save and compare a page with much text: the letters,
   their spacing and the page breaks are the same.
3. Do the same with a Bangla font of yours (Kalpurush, SolaimanLipi, Nikosh or Nirmala UI) and a page with
   many joined letters (ক্ষ, জ্ঞ, ন্দ্র, স্থ, র্য): the same before and after.
4. Save twice without a change: the size stays the same. Saving feels as quick as before.
5. Type a letter that the report hasn't had, such as ő or ঔ, and save: it is in the report's font, and no
   note is shown.
6. On a second PC without that font (or after taking the font off this one for a moment), open
   the report: it looks the same, with no note.
7. There, type a letter that is new to the report and not in English, such as ű. It is shown in
   Noto Sans, and a note names the font and the letter. Save, and open the file on the first
   PC: the letter is in the report's font, and the note is gone.
8. Open an old report that was saved with a PC font by an older build, and save a copy of it: it looks the
   same and is smaller.
9. Open a report saved by this build with a PC font in an older build (v0.0.1): it is refused with a
   message, and nothing happens to the file. One that uses only the Noto fonts opens.

## Whole fonts, and smaller copies (session 2)

10. In a copy of a report that uses Calibri, open **Layout > Fonts in the file**: Calibri is listed, with only the
    letters used kept. Tick **Keep whole fonts in this report**, **Apply**, and save: the file grows
    by 1 MB or more. Open the window again: Calibri is kept whole.
11. Ctrl+Z after **Apply** takes the choice back. After taking the tick away and saving, the file is small again.
12. Open the whole-font report on a PC without the font (or with the font taken off for a moment). Type letters
    that are new to the report, such as ű, and an italic word: all in the font, with no note. Save, and they
    still are on the first PC.
13. On that PC, tick the choice in a report whose copy is already cut down: the window says that the PC
    doesn't have the font, and that it is kept whole once saved on a PC that has it. Save it on
    the first PC: it is whole.
14. With text that shows kerning and accents (AVATAR, To, Wä, ক্ষ, র্য, শ্রী) in Calibri, Cambria and a Bangla font, compare
    the page before the first save and after saving and opening again: nothing moves.
15. Set the document font to **Bahnschrift**, with a bold word, and look at the page. Save, open again, and compare: the
    same weights and letters, and the file is well under the size of the font (about 350 KB). Try **Segoe UI Variable** on
    Windows 11 if there is a PC with it.
16. Read **Help > Fonts, Bangla and Arabic** and **Open, save and name your reports** ("The size of a report"): do they say what you saw?

## Photos made smaller when they are added (session 3)

17. In a new report, **Insert > Image** and pick a photo straight from a phone (several MB): a message says its size
    before and now. Save: the report's file is about as large as what it says now, and the photo is sharp on the page.
18. Export with **Print / board pack** and print the page, or zoom in to 200%: the photo is as sharp as one
    inserted by the older build (upright photos are sharper than there).
19. Insert a photo taken upright and one taken with the phone on its side: both stand the right way up.
20. Insert an iPhone photo saved as JPEG, and compare its colours with the Photos app: the reds and greens are as strong.
21. Copy a photo (in Photos or a web browser) and paste it, and take a screenshot with Win+Shift+S and paste that: the photo is made
    smaller, and the screenshot's small text is sharp.
22. **Layout > Pictures in the file**: tick **Keep full pictures in this report**, **Apply**, and insert the photo from 17 again: no
    message, or one that it keeps its pixels, and the saved file grows by about the photo's own size. Ctrl+Z after **Apply** takes the choice back.
23. Put a photo behind the page with **Layout > Page design** and one in a header: both show, with the message.
24. **Insert > Logo as shapes** with a PNG of the bank's logo: it is redrawn, and sharp at 400%. With a photo it
    is refused with a reason. **Insert > Image** with the same logo now keeps it as it is.
25. Open a copy of an old report with photos and save it: the photos look the same and take the same room.
26. Ask for the details of a photo that is in a report: rename a copy of the .dgd to .zip, open `assets`, and look at
    the photo's **Properties > Details**: no GPS, no camera.
27. Read **Help > Add pictures, equations and page breaks** ("How DocuGrid keeps pictures small"): does it say what you saw?
