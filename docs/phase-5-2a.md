# Phase 5, part 2a: the sign-back engine

Part 2 of Phase 5 (blueprint sessions S49 to S52, Smart Sign-Back) comes in
two pull requests. This one, **2a**, is the engine and a command-line tool
called `signback`. **2b** adds the Review Studio to the Publish panel, which
will use the same engine.

## What's new

- **Corner marks on export.** Every exported PDF page gets four small
  (1 mm) black squares, 7 mm in from each corner. They are how the engine
  finds and straightens the page in a scan or photo. Publish has a new
  tick box, **Add sign-back corner marks**, on by default. The marks are
  drawn as background artwork, on no PDF layer, so switching layers off
  before printing never removes them, and screen readers skip them.
- **`signback check`** reads the exported PDF and a scan or phone photo
  (PNG or JPEG) of one printed, signed page, and:
  1. finds the corner marks (four, or three if one is hidden by a thumb or
     a fold);
  2. works out which page it is and which way up (any quarter turn), and
     says so when the picture is not from this PDF;
  3. straightens it onto the PDF page, then corrects small local shifts
     from paper that is not flat (20 mm tiles, up to 0.75 mm each);
  4. evens out uneven light (phone shadows, scanner lids);
  5. keeps only what was added by hand: dark ink away from the printed
     text (the 0.5 mm halo around printed text is ignored, so small
     misalignment does not show up as ink) and coloured ink anywhere,
     including blue pen over black text; specks under 0.3 mm² are dropped
     as dust;
  6. checks the print **both ways**:
     - **marks over printed content**: dark marks that are not in the PDF,
       on or right next to the print (a strike-through, a changed or added
       figure);
     - **printed content missing**: solid print that is not on the paper
       (whited out, scraped off, or a replaced page);
     - **ink touches printed content**: ink that partly touches the print,
       such as a signature crossing a signature line. Usually fine; worth a
       look.
- **`signback merge`** checks each scan and merges the ink into the PDF:
  - the original export's bytes are kept exactly; the ink is added after
    them as an "incremental update";
  - each page's ink is an image with transparency, drawn with Multiply
    blending so printed text under a signature stays readable, searchable
    and copyable;
  - it sits on a PDF layer named **Signed Validation Overlay**, listed as
    on and **locked**, so viewers that honour locking (Acrobat does) do
    not let readers hide it;
  - the XMP metadata gets a sign-back record: the SHA-256 and length of
    the original export, and per page the SHA-256 of the scan file and of
    the ink, the match score and the number of findings;
  - the signed file stays PDF/A-2a and PDF/UA-1 (checked with veraPDF in
    CI);
  - merge stops if a scan shows marks over or missing print, unless you
    add `--allow-findings` after looking at those places.
- **`signback verify`** checks a signed PDF: is the original export still
  intact inside it (hash of the first bytes), was the file saved again
  after signing, and is the overlay layer locked.

```text
signback check  <exported.pdf> <scan> [--page N] [--ink ink.png] [--aligned aligned.png] [--json]
signback merge  <exported.pdf> <scan>[:N] [<scan>[:N] ...] -o <signed.pdf> [--allow-findings]
signback verify <signed.pdf> [--json]
```

Exit codes: 0 fine, 1 error, 2 changes to the print found (check, merge) or
verify failed.

## Limits, written down honestly

- **The SHA-256 record is not tamper-proof.** It shows that the original
  export sits unchanged inside the signed file and that nobody saved the
  file again with an ordinary editor. It does **not** stop a forger: anyone
  can rebuild a PDF from scratch and write a new record with fresh
  fingerprints, because no secret key is involved. The real fix is a
  **PAdES digital signature** (a certificate-based signature that PDF
  readers check, also covering the overlay). That needs a certificate and a
  timestamp service, so it is left for a later phase. Until then, keep the
  signed file's SHA-256 (printed by `merge` and `verify`) somewhere the
  document's readers cannot change, such as the approval email. There is
  deliberately no home-made encryption or chain of hashes here; plain
  SHA-256 is the whole record.
- **The marks show on screen too.** The blueprint asked for print-only
  marks, but PDF/A-2 does not allow content that only prints. They are
  small and in the corners.
- **What is not caught:**
  - faint pencil, or very light ink: not picked up as ink;
  - added marks smaller than about 1 mm² of ink (a single added stroke
    turning 1 into 4 can be missed); missing print smaller than about
    0.4 mm²;
  - coloured ink over print of the same colour;
  - a page re-typed and re-printed to look the same, with the same marks.
    Sign-back compares the paper with the PDF; it does not prove which
    piece of paper was used.
- **False alarms:** a signature that crosses printed text can show up as
  "marks over printed content" or "ink touches printed content". Look at
  the place it names before using `--allow-findings`.
- **Photos:** a flat scan at 200 to 300 dpi works best. Phone photos work
  if all four corners are in the picture, the page is flat and in focus;
  with only three marks found the result is less exact on a curved page.
  Very large pictures are scaled to 3,000 pixels on the long side; files
  over 80 MB are refused.
- **One signing round per export:** merge refuses a PDF that already has a
  sign-back layer. Sign back onto the original export, with all signed
  pages in one merge.
- **Layer lock** is honoured by Acrobat; some other viewers let readers
  hide a locked layer anyway.
- **Accessibility:** the signature image is marked as artwork (skipped by
  screen readers), not described with alternative text.
- **Not supported:** PDFs with rotated pages, encrypted PDFs, and pages
  whose look depends on layers switched off by default (the check compares
  the page as it shows on screen).

## Windows test steps (on your PC)

Download the **`docugrid-phase5-2a-windows-unsigned`** artifact from the
pull request's checks, and unzip it. It has `target\release\signback.exe`
and a `signback-sample` folder with a sample export and three made-up
scans, so you can try it without a printer.

1. **Sample, signed:** open Command Prompt in the `signback-sample` folder
   and run:

   ```text
   ..\target\release\signback.exe check signback-sample.pdf signback-scan-p1-signed.png --ink ink.png
   ```

   It says page 1, 4 marks, upright, a match above 90 %, the ink's size
   and place, and "printed content: no changes found". `ink.png` shows only
   the blue signature on a transparent background.
2. **Upside down:** run `check` on `signback-scan-p2-upside-down.png`. It
   says page 2, upside down.
3. **Tampered:** run `check` on `signback-scan-p1-tampered.png`. It lists
   "marks over printed content" (the struck-through figure) and "printed
   content missing" (the whited-out words).
4. **Merge:**

   ```text
   ..\target\release\signback.exe merge signback-sample.pdf signback-scan-p1-signed.png signback-scan-p2-upside-down.png -o signed.pdf
   ```

   Open `signed.pdf` in Acrobat Reader or Foxit: both signatures show; text
   under and around them still selects and copies; the Layers panel lists
   **Signed Validation Overlay** (Acrobat shows it locked). Merging with the
   tampered scan instead stops with a message, unless `--allow-findings`.
5. **Verify:** run `..\target\release\signback.exe verify signed.pdf`. It
   ends with "result: OK". Then open `signed.pdf` in an editor, change
   anything, save, and verify again: it says the file was changed after
   signing, that the original is no longer intact, or (if the editor
   dropped the metadata) that the file has no sign-back record.
6. **Real paper:** in the app (`target\release\docugrid.exe`, with
   `docugrid-dataworker.exe`, `duckdb.dll` and `dictionaries\` next to it,
   as before), export a short report as PDF with **Add sign-back corner
   marks** ticked. Print a page, sign it in blue or black pen, scan it
   (200 to 300 dpi) or photograph it flat with all four corners showing,
   and run `check`, then `merge`, on it. Try once with a figure crossed
   out by pen.
7. **Marks off:** untick **Add sign-back corner marks** and export again.
   The PDF has no corner squares.

Part 2b (the Review Studio in Publish, with the dust brush and the
side-by-side size check) starts on your go.
