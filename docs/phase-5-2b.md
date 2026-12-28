# Phase 5, part 2b: the Smart Sign-Back Review Studio

Part 2b puts the sign-back engine from part 2a
([phase-5-2a.md](phase-5-2a.md)) into the app. Open **Publish ▸ Smart
Sign-Back Studio**. Everything runs on your PC; the screen never sees
folder paths, and files are picked with the normal Windows dialogs.

## What's new

The studio has three steps down the left, and the page on the right.

1. **Load and line up**
   - **Open exported PDF** picks the PDF you exported from DocuGrid (with
     corner marks). The studio shows its name, pages, size and SHA-256.
   - **Add scan or photo** picks a PNG or JPEG of one printed, signed page.
     The page is found automatically (or pick it in the **Page** list) and
     the scan is straightened onto it. Each scan in the list shows the
     page, which way up it was, the match and how many corner marks were
     found, with a badge: **no warnings**, **N warnings** (red) or
     **N to look at** (amber).
   - One scan per page; remove a scan with ✕ to use another.
2. **Look and clean up**
   - **Page with ink** shows the PDF page with only the ink from the scan
     laid over it (dashed box). **Straightened scan** shows the scan
     itself, to compare.
   - Warnings are listed under the page and drawn on it: red boxes for
     **marks over printed content** (a strike-through, a changed figure)
     and **printed content missing** (whited out or scraped off); amber
     for **ink touches printed content** (often just a signature crossing
     a line). Click a warning to highlight it.
   - **Clean-up brush**: tick it, pick a size (1 to 12 mm across) and paint over
     specks or stray marks to take them out of the ink. **Undo stroke**
     takes back the last stroke.
3. **Save and seal**
   - If any page has red warnings, the **I have looked at the warnings on
     these pages** box appears and must be ticked before saving.
   - **Save signed PDF** asks for a new file name (it suggests
     `<name>-signed.pdf` and refuses to overwrite the exported PDF), then
     shows the size before and after and the **SHA-256 audit record**:
     the original export's SHA-256 and length, the signed file's SHA-256,
     and per page the scan's and ink's SHA-256, match, warnings counted and
     brush strokes used.
   - **Check a signed PDF** opens any signed copy and shows whether its
     record still checks out.

The record in the PDF now also stores the number of brush strokes per page. Files signed with part 2a still verify.

## Limits, written down honestly

- **The SHA-256 record is not tamper-proof.** Same as part 2a: it shows the
  original export is intact inside the signed copy and nobody re-saved it
  with an ordinary editor, but anyone can build a new PDF with a fresh
  record because no secret key is involved. The real fix is a **PAdES
  digital signature** with a certificate and timestamp, left for a later
  phase. Keep the signed file's SHA-256 (shown after saving) somewhere
  readers cannot change it, such as the approval email.
- **The brush only removes ink.** It cannot clear a warning: warnings are
  worked out from the scan as it came in, and the record keeps the count
  from before any clean-up. To get rid of a real warning, scan the page
  again.
- **One signing round per export.** The studio refuses a PDF that already
  has a sign-back record; sign back onto the original export, with all
  signed pages in one save.
- **Brush strokes and the studio's state are not kept.** Closing the app or
  opening another PDF starts the studio fresh. Undo goes one stroke at a
  time. (Since Phase 13 they are kept on the PC: `phase-13-notes.md`.)
- Everything in part 2a's limits still applies (faint pencil, marks under
  about 1 mm², same-colour ink over print, a re-printed look-alike page,
  phone photos need all corners in view, no rotated or encrypted PDFs).
- Large scans take a few seconds to check; the studio shows "Lining up the scan
  and looking for ink…" meanwhile.

## Windows test steps (on your PC)

Download the **`docugrid-phase5-2b-windows-unsigned`** artifact from the
pull request's checks and unzip it. Start `docugrid.exe` (keep
`docugrid-dataworker.exe`, `duckdb.dll` and `dictionaries/` next to it).
The `signback-sample` folder has a sample export and three made-up scans,
so you can try it without a printer.

1. **Open:** Publish ▸ **Smart Sign-Back Studio** ▸ **Open exported PDF** ▸
   `signback-sample\signback-sample.pdf`. It shows 2 pages and a SHA-256.
2. **Signed page:** **Add scan or photo** ▸ `signback-scan-p1-signed.png`.
   It shows page 1, **no warnings**, and the blue signature over the page.
   Switch to **Straightened scan** and back.
3. **Upside down:** add `signback-scan-p2-upside-down.png`. It shows page
   2, "upside down", with the ink placed the right way up.
4. **Brush:** with page 2 selected, tick **Clean-up brush**, paint across
   part of the ink; that part disappears. Click **Undo stroke**; it comes
   back.
5. **Save:** **Save signed PDF**, keep the suggested
   `signback-sample-signed.pdf`. It shows "Saved", the two sizes, and the
   SHA-256 audit record with 2 pages.
6. **Open it** in Acrobat or Foxit: both signatures are on the pages, the
   text under them can still be selected and copied, and the layers list
   shows **Signed Validation Overlay** (locked in Acrobat).
7. **Check:** **Check a signed PDF** ▸ the signed file: "the sign-back
   record checks out". Then pick `signback-sample.pdf`: it says it has no
   sign-back record.
8. **Not over the original:** **Save signed PDF** again and pick
   `signback-sample.pdf` itself: it refuses and asks for a new name.
9. **Tampered:** remove the page 1 scan (✕), add
   `signback-scan-p1-tampered.png`. It shows red warnings (struck-through
   figure, whited-out words) drawn as red boxes; **Save** stays disabled
   until you tick the box.
10. **Duplicate page:** add `signback-scan-p1-signed.png` again: it says
    page 1 already has a scan.
11. **Already signed:** **Open exported PDF** ▸ the signed file from step
    5: it refuses ("already carries a sign-back record").
12. **Your own:** export one of your reports from Publish (corner marks
    ticked), print a page, sign it, scan or photograph it, and run it
    through the studio.

`signback.exe` from part 2a is still in the artifact and works as before.
