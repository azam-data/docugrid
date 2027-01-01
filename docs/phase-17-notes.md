# Phase 17 notes: smaller files

Read this first instead of exploring the code. Keep it short; update it at the end of
each session. How to run the tests: `phase-13-notes.md`. The 10 rules: `CLAUDE.md`.

## How this phase is built

- One branch, `phase-17`, made from `main` on 2027-01-01 (c5c4ff4). Each session is a new
  thread: start from the newest commit, read this file, do your part, run quick local tests
  for what you touched, commit, push, add to this file and `phase-17-manual-checks.md`.
- One pull request after session 3, by a small session of its own (full checks, fixes, merge).

## The three sessions

1. **Fonts, the engine and the rules (done):** WOFF2, cutting a font down to the report's letters, what
   is kept and when, editing on a PC without the font, older files.
2. **Fonts, smaller still and the rest:** what session 1 left whole, tighter packing, the guide.
3. **Photos** shrunk when they are added (17-2), guide, phase end.

## What session 1 built

Nothing to press and no new command: it happens when a report is saved. No new package (`brotli`
and `skrifa` were in `Cargo.lock` already, and are direct ones now).

- **`docugrid-typeset/src/cutfont.rs`, `cut`:** every glyph keeps its number, and `GSUB`/`GPOS` stay, so
  shaping is the same by construction. Glyphs that the kept letters can't reach through `GSUB` (or as a
  part) get an empty drawing; their letters leave `cmap`, so they fall to the next font and never come
  out blank. At the end each kept glyph is drawn from both files and compared; any difference: whole.
- **Letters kept:** those drawn (`used_fonts` now answers with them), all of ASCII, signs that numbers and
  dates bring (`ALWAYS`), the digits of the script, the parts of a letter, and the letter for parts
  that are there (য and a dot, as য়). One set for all styles of a family, so a word made bold has them.
- **Features:** `never_asked` lists the OpenType features the pages never use (small capitals, old
  figures ...); what only they reach is left out, and they are renamed in the copy. **Take a feature
  out of that list before the pages start to use it.**
- **Kept whole** (`whole`, still packed): variable and colour fonts, Apple/Graphite rules, symbol fonts,
  joined scripts without `GSUB`. One face of a collection (`.ttc`) is kept, not the file.
- **`woff2.rs`:** writes tables as they are ("null transform") and reads only such files, 40 MB at most
  unpacked. `sfnt.rs`: the list of tables.
- **The copy says what it is:** table `DGct`: version, the font it was cut from (`FaceId`, a hash of
  its tables but the name), and the letters that one has and the copy hasn't.
- **`docugrid-core/src/kept_fonts.rs`** (moved out of `session.rs`): what is kept and used. A copy that
  does is taken as it is (`CutInfo::suits`), so a save changes nothing and versions share it.
- Fixed on the way: fonts were told apart by address, and Typst can hand back text it laid out before
  with an equal copy. Then a used font was not seen, and was dropped at a save. That was the font
  test that failed beside another.

## The points that were settled

- **Licence:** `fsType` in `OS/2`, as before (`pcfonts::Embedding`). Installable or editable: cut and kept.
  Preview and print: in the PDF, not kept. Restricted, or no subsetting: not used at all, since a PDF
  takes a subset too; so there is no case of "kept whole because subsetting is forbidden".
- **Typing a letter the copy lacks.** The text is never touched, only the font it is shown in:
  - *The PC has the same font:* that one is used, and the next save puts the letter in the copy.
  - *The PC has another version of it:* the copy is used, so the look stays; its missing letters come
    from the PC's (under the name `own_name`). The next save cuts a new copy from the PC's version.
  - *The PC lacks it:* Noto Sans for those letters, with a note naming them (`compile/letters.rs`).
    Saving there keeps the copy as it came: **a copy is only ever cut from the PC's own font.**
- **Older files** open as before. Saved where the font is installed, their whole fonts are cut (each
  document that uses them is laid out once); elsewhere they are only packed.
- **Older builds** refuse a file with a packed font ("unsafe or unknown entry fonts/....woff2"), as for
  all new parts, and rather that than a cut font taken for a whole one. Files without a PC font
  are as they were. Way back: set the fonts to Noto and save.

## Sizes

A one-page report with Carlito (the same measures as Calibri) in regular, bold and italic: 846 KB
before, 119 KB now; without a font 8 KB. One style: Carlito 269 KB to 38, Liberation Serif 212 to 30,
FreeSerif with Bangla 2.1 MB to 163 KB. Packing takes about 1 s a style in a test build, once.

## For session 2

- **Smaller:** the two large parts of a copy are `glyf` (about 20 KB of 36) and `GPOS` (15 to 18).
  WOFF2's own transform of `glyf` saves perhaps a fifth of it; `GPOS`, `GSUB` rules for emptied glyphs can go
  (Inter's and Libertinus's copies are 75 KB for that, and for CFF's shared pieces). `same_pages` in
  `tests/cutfont.rs` is the check. It is optional: the big saving is made.
- **Variable fonts** (Bahnschrift, Segoe UI Variable) are kept whole.
- **The guide:** `fonts-languages.md` line 16 (which letters are kept; what the note means), `files.md`.
- **To ask the owner:** a choice "keep whole fonts in this report", for a report that others go on
  writing without the font. Not built; it would be a command with its preview, test and example.
- Try it with Kalpurush, SolaimanLipi, Nikosh and Nirmala UI if the owner sends or names what is used:
  only fonts on the cloud machine were tried (Noto, FreeSerif, FreeSans for Bangla).

## Known limits

- On a PC without the font, a style that wasn't used (the first italic word) is shown in the nearest
  style kept, as before this phase.
- The note can name a letter that is only in a picture's description, or leave one out that stands both in
  a table and in text with another font.
- A document in a group that wasn't opened since the last save keeps its letters as they were kept.
- Old versions of a report keep the copies they were saved with, whole ones too.
- The editor's own text still shows only fonts installed on the PC (the pages show the copy).

**Checked on the cloud machine:** tests of vault, render worker and core (the five that need the data
engine fail here only), typeset's `cutfont`, `pcfonts`, `chunks`, `document`, `group`, `live`, `multilingual`, two new
hostile files (`REDTEAM_ONLY=packed`), clippy on those. **Not run:** CI, cli tests, the whole hostile set,
Windows, real Windows fonts.
