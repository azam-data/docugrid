# Page view part 3: fonts installed on the PC

This is the last part of the page view phase. A report can now use the
fonts installed on the PC, not only the fonts bundled with DocuGrid.

- **Fonts on this PC:** the Font box (Home) and the new **Document font**
  box (Layout) list the bundled fonts first, then the fonts installed on
  this PC (the Windows font folder and the fonts installed for this user
  only). Only font names reach the editor, never file paths.
- **Document font:** Layout > Document font sets the font for the body
  text and headings of the whole report. The Font box on Home still
  changes the font of the selected text only. Equations keep Noto Sans
  Math.
- **Licence check before the PDF:** every font file says what its licence
  allows (the font's embedding permission). DocuGrid reads it before the
  font goes anywhere:
  - allowed (installable or editable): used in the PDF, and kept inside
    the `.dgd` file, so the report looks the same on a PC without the font;
  - preview and print only: used in the PDF, but not kept in the `.dgd`
    file;
  - not allowed (restricted, or no subsetting): shown greyed out as "not
    allowed in PDF" and can't be picked. A report from elsewhere that names
    such a font uses Noto Sans, with a note.
- **Only the styles used are kept:** when DocuGrid keeps a font in the
  `.dgd` file, it keeps only the styles (weight and italic) the report
  actually draws text with, found by laying the report out on save. A
  report in Regular and Bold keeps those two files, not the family's
  Light, Black or italic files. A style used later (say an italic word) is
  taken from this PC on the next save, and a style no longer used is
  dropped. Each font file is kept once (named by its fingerprint) and
  compressed inside the file.
- **Missing font:** a report that names a font this PC doesn't have and the
  file doesn't keep uses Noto Sans, with the note "font "…" is not
  installed on this PC; using Noto Sans". The box shows it as "(not on this
  PC)" so the choice is not lost.
- **Bangla and Arabic letters:** text in a font without Bangla letters uses
  Noto Sans Bengali for the Bangla letters (and Noto Naskh Arabic for
  Arabic), in the PDF and in the editor. A font that has Bangla letters
  uses its own.

## What changed

| Path | Purpose |
|---|---|
| `crates/docugrid-typeset/src/pcfonts.rs` | lists the font folders by reading only each file's small tables; reads the embedding permission; loads a family's faces; works out which families a document names |
| `crates/docugrid-typeset/src/lib.rs` | `used_fonts`: lays the report out in the sandbox and lists the font styles it draws text with |
| `crates/docugrid-typeset/src/compile.rs`, `theme.rs`, `world.rs` | the document font (`typography.font` in `theme.json`); each font list ends with the bundled Noto fonts; the "not installed" and "not allowed" notes; the sandbox takes the faces it is handed, and still never scans a folder itself |
| `crates/dgd-vault` | a new optional part, `fonts/<BLAKE3>.<ttf/otf/ttc>`, checked by name, hash, size (40 MB at most) and file type |
| `crates/docugrid-core` | the `fonts` answer lists the PC's fonts with their licence; `set_document_font`; fonts kept in the file come first, then the PC's; on save, lays the report out and keeps only the allowed font styles it draws text with (60 MB at most), dropping the rest; a style not kept yet is found on this PC |
| `apps/desktop/src/lib.rs` | the Windows font folders |
| `apps/desktop/frontend/src/fontlist.js`, `main.js`, `ribbon.js`, `pagelook.js` | the two font boxes and the editor's font |
| tests | typeset: `pcfonts.rs` (listing, licence cases, the PDF's fonts, Bangla fallback, the notes); vault: `fonts/` names; core: `pc_fonts_are_listed_used_kept_or_refused` (kept in the file and used on a PC without it), `only_the_font_styles_used_are_kept` (a 6-style family: Regular and Bold kept, Italic added when used, dropped when not); unit: `fontlist.test.mjs`; e2e: `pageview.spec.mjs` |

## Limits in this part

- A font kept in the file is used in the PDF on any PC, but the editor
  can only show fonts installed on this PC. On a PC without it, the editor
  shows Noto Sans while the PDF uses the kept copy.
- Each kept style's whole file is kept, not only the letters used, so a
  report grows by about 0.5 to 2 MB per style used.
- A font collection (`.ttc`, several styles in one file) is kept whole if
  any of its styles is used; it is not split.
- If the report can't be laid out when saving (an error in it, or it takes
  too long), every style of the fonts it names is kept, as before, so no
  style is lost.
- Files that keep a font don't open in builds before this one.
- Changing the document font is not on the Undo list yet; pick the old
  font again to go back.
- Fonts in subfolders of the font folders, and fonts added while the app
  is open, are not listed until the app starts again.
- The editor uses Noto Sans Bengali for text marked as Bangla even when the
  document font has Bangla letters; the PDF uses the font's own.

## Windows gate checklist (on your PC)

Download the `docugrid-pv3-windows-unsigned` artifact from the pull
request's CI run, unzip it, and start `docugrid.exe` (keep
`docugrid-dataworker.exe`, `duckdb.dll` and `dictionaries/` next to it).

1. **The font list:** open **Layout**. The **Document font** box shows
   "Bundled with DocuGrid" (3 Noto fonts) and "On this PC" with your
   Windows fonts (Arial, Calibri, Times New Roman and so on). Fonts marked
   "(not allowed in PDF)", if any, are greyed out.
2. **Document font:** pick **Calibri**. The text and headings in the
   editor change to Calibri.
3. **Bangla in a Latin font:** type a line in English and a line in Bangla
   (for example "আমানত বেড়েছে"). The Bangla letters show in Noto Sans
   Bengali, not as boxes.
4. **The PDF:** **Quick Export PDF** and open it in Foxit. In
   **File > Properties > Fonts**, Calibri and NotoSansBengali are listed
   as embedded subsets. Copying the Bangla line still gives Bangla text.
5. **A font for a few words:** select one word, and on **Home** pick
   **Times New Roman** in the Font box. Export again: that word is in
   Times New Roman.
6. **Kept in the file:** save the report. The file is about 1 to 2 MB
   bigger than before (Calibri is kept inside it). Close and open it: the
   Document font box still shows Calibri.
7. **Only the styles used:** with Calibri as the Document font and no bold
   or italic text, save and note the file size. Make one word bold
   (headings count as bold too, so use a report with no headings for a
   clear test), save again: the file grows by one style (about 0.5 to
   1 MB), not by the whole Calibri family.
8. **Back to Noto:** pick **Noto Sans** in the Document font box. Save:
   the file shrinks again (the kept font is dropped).
