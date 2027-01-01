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

## Lining up by hand, and long PDFs (session 3)

20. Take a scan that DocuGrid refuses, such as a photo taken in dim light, or one of the letter's
    scan with most of the text cut off (in Paint). Pick its page under **Page of the scan**, add it,
    and when it is refused click **Line it up by hand**. The page and the scan show side by side.
21. Click 3 places on the page, each followed by the same place on the scan (table corners, the
    start of a line), spread over the page. The numbered dots sit where you clicked, and **Line up
    with these spots** turns on after the third pair. A second click on the page before the scan
    moves the waiting dot; **Clear spots** starts over; **Cancel** goes back.
22. Click **Line up with these spots**: the scan is added, the list says **lined up by 3 spots and
    its print** and **weaker check**, and **Page with ink** shows the signature where it is on the
    paper. Saving asks for the weaker-check tick.
23. Try again with two spots swapped on the scan, or three spots almost in a row: it is refused with
    which spot is wrong, the picker stays open with your spots, and you can move one and try again.
24. Try the letter's scan with spots said to be on page 2 of the letter: it is refused, because the
    print doesn't agree with the spots.
25. In a command prompt: `signback.exe check letter.pdf scan.jpg --page 1 --spots "20,25=260,310
    190,25=2470,300 20,270=250,3520"`, with your own numbers (page mm = scan pixels, as Paint shows
    them at the bottom of its window). It says "lined up by 3 spots given by hand". After
    `signback.exe merge letter.pdf scan.jpg:1 -o out.pdf --spots "..." --allow-weaker-check`,
    `signback.exe verify out.pdf` says "lined up by hand and content (a weaker check)".
26. A long PDF of another program (100 pages or more): add a scan with **Find the page for me**. It
    takes about 7 seconds on the cloud machine with 4 cores; note how long it takes on your PC. With
    the page picked, it takes as long as for a one-page PDF.
27. Open a signed PDF made in check 22 in an older DocuGrid build (v0.0.1 or a build of Phase 15):
    **Check a signed PDF…** still reads the record.
