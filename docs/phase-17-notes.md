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
2. **Fonts, the rest (done):** the choice to keep whole fonts, variable fonts, the guide.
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
- **Kept whole** (`whole`, still packed): colour fonts, variable ones with PostScript drawings (`CFF2`), Apple/Graphite rules, symbol fonts,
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

## What session 2 built

- **`set_whole_fonts {on}`** (`kept_fonts.rs`), **Layout > Fonts in the file** (`fontsinfile.js`). The choice is
  `keep_whole_fonts` in the theme, so for the whole file, off when left out, one undo step ("Keep
  whole fonts"), and copied with the look of a file. It is done at the next save.
- **What is kept then** (`keep_family_whole`): each style used, kept already or usual (400 and 700, upright and
  italic), whole: the file's whole copy first, then this PC's font, else the cut copy as it came.
- **What is said:** `fonts` answers with `keep_whole` and `in_file` (family, `whole`, `note`), the command with
  `notes` (new in `Response::Document`, and in a dry run). One place for the words: `fonts_in_file`. The
  window shows them as they are.
- **Variable fonts** (Bahnschrift, Segoe UI Variable) are cut too: `gvar` loses the changes of the glyphs left
  out (`empty_gvar`), the rest stays, so all weights and widths work. The comparison at the end
  draws each glyph at both ends of each axis too.
- **Fixed on the way:** with older versions in the file, two copies of one style could be there, and a PC without the
  font could take the one with fewer letters. `fullest` picks the one with the most.
- **Tighter packing, tried and left out:** zeros for the distances (`GPOS`) of glyphs left out saved 2.5 KB of 40 for
  Carlito, 2.7 of 31 for Liberation Serif, 0.8 of 40 for Noto Sans Bengali, 8 of 74 for Inter, for 230 lines
  of code. WOFF2's transform of `glyf` (about 20 KB of a copy) would save perhaps 4 and need a reader for it too. Neither
  is worth it: the letters themselves are most of what is left.

## The points that were settled

- **Licence:** `fsType` in `OS/2`, as before (`pcfonts::Embedding`). Installable or editable: cut and kept.
  Preview and print: in the PDF, not kept. Restricted, or no subsetting: not used at all, since a PDF
  takes a subset too; so there is no case of "kept whole because subsetting is forbidden".
- **Whole fonts, switched on where copies are cut already.** *The PC has the font* (this version or another): whole from
  the next save on. *It lacks it:* not refused, since the choice is right for the PC that has it; the copy stays
  cut, `whole` is false, and the note says what is missing and where it can be done.
- **Switched off:** cut at the next save where the same font is installed. Elsewhere a whole copy of a style used
  stays, by the rule below, and the note says so; usual styles that nobody used go.
- **No room** (60 MB in all): that family is cut as without the choice, and the note says so. The licence goes as before.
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

Kept whole, a style of Carlito is 212 KB packed (628 KB as a file), so about 850 KB for the four usual ones.
A one-page report with Carlito (the same measures as Calibri) in regular, bold and italic: 846 KB
before, 119 KB now; without a font 8 KB. One style: Carlito 269 KB to 38, Liberation Serif 212 to 30,
FreeSerif with Bangla 2.1 MB to 163 KB. Packing takes about 1 s a style in a test build, once.

## For session 3

- Photos shrunk when they are added (17-2 in `roadmap-v2.md`), with its guide page (`files.md` has "The size of a report" to
  add a line to), PC checks from 17 on, and the phase end's list for the checks-and-merge session.
- A choice that is for the whole file fits in the theme as `keep_whole_fonts` does; `notes` in `Response::Document` can say what
  a command did that the document doesn't show.
- **The disk here fills up** when all test programs are built: name the ones you need (`--lib --test session ...`).

## Known limits

- On a PC without the font, a style that wasn't used (the first italic word) is shown in the nearest
  style kept, as before this phase.
- The note can name a letter that is only in a picture's description, or leave one out that stands both in
  a table and in text with another font.
- A document in a group that wasn't opened since the last save keeps its letters as they were kept.
- Old versions of a report keep the copies they were saved with, whole ones too: `in_file` can then call a
  font whole on a PC without it because an older version's copy is.
- Whole fonts from another version of the font than the copy's can move lines a little, as the font itself may differ.
- A style that is neither used nor usual (light, condensed) isn't kept by the choice.
- The editor's own text still shows only fonts installed on the PC (the pages show the copy).

- Variable fonts were tried with a font made variable for the test and one small real one (with `HVAR`), not with Bahnschrift or
  Segoe UI Variable, which aren't on the cloud machine.

**Checked on the cloud machine, session 1:** tests of vault, render worker and core (the five that need the data
engine fail here only), typeset's `cutfont`, `pcfonts`, `chunks`, `document`, `group`, `live`, `multilingual`, two new
hostile files (`REDTEAM_ONLY=packed`), clippy on those.
**Session 2:** core's `session` (the same five fail), typeset's `cutfont` and its unit tests on fonts, cli's `commands`, `steady`,
`reference`, `mcp`, `dry_run` and `parity`, the screen's unit tests and checks, clippy on typeset, core and cli.
**Not run:** CI, the whole hostile set, e2e (one new test in `pageview.spec.mjs`), Windows, real Windows fonts.
