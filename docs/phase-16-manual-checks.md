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
7. Merge: `signback.exe merge letter.pdf scan.jpg -o letter-signed.pdf` stops and asks for
   `--allow-weaker-check`. Add that at the end, then open the signed PDF in Adobe Reader
   or Foxit: the signature sits where it is on the paper, to about a millimetre.
   `signback.exe verify letter-signed.pdf` says "lined up by content (a weaker check)".
8. Check a scan of a DocuGrid export with its corner marks: it still says "marks found 4 of 4".

## The download (session 1)

9. The portable zip opens in File Explorer with **Extract all**, and DocuGrid starts from the
   folder.

## The Review Studio with any PDF (session 2)

Open **Publish**, then **Smart Sign-Back Studio**. The PDF and scans of checks 1 to 6 will do.

10. Open the letter and add its scan. The list says **lined up by its print** and **weaker check**, not
    "0 of 4 marks". **Page with ink** shows the signature where it is on the paper.
11. **Save signed PDF…** is grey until **I have compared the ink with the paper** is ticked. Save, then
    open the result in Adobe Reader or Foxit: the signature is in its place, the text is unchanged.
12. Add another scan after ticking: the tick is off again.
13. Open the PDF with two pages that look the same and add a scan. It asks **Which page is it?** with a
    button for each; click one, and the scan is added with no file to pick again.
14. Take a DocuGrid export with corner marks, cut two corners off its scan (in Paint, say) and add it.
    It offers **Line up by its print**, which adds it as a weaker check.
15. Sign back a landscape or turned page of another program (many scanners make them, or turn a page
    in Foxit and save): the page is shown the right way up, and in the signed PDF the signature is in
    its place, in Adobe Reader too.
16. Open a PDF with a digital signature: a warning shows under its name. Saving needs its own tick.
    In Adobe Reader, the signed copy says that it was changed after the digital signature; the PDF you
    opened still checks out.
17. Open a PDF that is protected with a password, and one that only forbids editing. Both are refused
    at once, with the reason and what to do.
18. Leave a review with a weaker check, close DocuGrid, start it and click **Go on**: the scan still
    says **weaker check**, and saving asks for the tick again.
19. In **Help**, the page **Check signed paper copies** says all this and reads well.
