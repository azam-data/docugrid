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
