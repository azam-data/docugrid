# Phase 16: checks on the owner's PC

Run these on the Windows build from the end of the phase. Checks 1 to 8 use `signback.exe`
in DocuGrid's folder. Real paper is what the automatic tests can't try, so a printer and a
scanner or phone are worth the time.

## Lining up by content (session 1)

1. Take a PDF that DocuGrid did not make, such as a letter saved from Word. Print page 1,
   sign it, scan it flat at 200 dpi or more as PNG or JPEG. In a command prompt in that
   folder, run
   `"C:\path\to\DocuGrid\signback.exe" check letter.pdf scan.jpg --ink ink.png --aligned aligned.png`.
   It says "lined up by content", the right page, no changes to the print, and that the check
   is weaker. `ink.png` shows the signature alone.
2. Take a phone photo of the same paper on a dark table, a little from the side, and check it
   the same way: same page, and the desk is not taken for ink.
3. Scan the paper upside down: the answer says how it was turned.
4. Strike a word through and cover another with correction fluid or white paper, scan, check:
   both places are listed.
5. Check a scan of another document against the letter: it is refused, with a reason.
6. Use a PDF with two pages that look the same (an empty form twice). It names both pages
   and asks which one; adding `--page 2` settles it.
7. Merge: `signback.exe merge letter.pdf scan.jpg -o letter-signed.pdf`, open it in Adobe Reader
   or Foxit: the signature sits where it is on the paper, to about a millimetre.
   `signback.exe verify letter-signed.pdf` says "lined up by content (a weaker check)".
8. Check a scan of a DocuGrid export with its corner marks: it still says "marks found 4 of 4".

## The download (session 1)

9. The portable zip opens in File Explorer with **Extract all**, and DocuGrid starts from the
   folder.
