# Phase 3: Render Engines

Blueprint v2.2, Phase 3 (sessions S23–S32). This phase turns a document
(`document.json` + `theme.json` + `charts.json` + assets + calc data) into a
tagged PDF. As before there is no new UI yet; the editor, chart builder and
spellcheck underlines arrive with Phase 4 and call the code below.

## What is in the repository

| Path | Purpose |
|---|---|
| `crates/docugrid-typeset/src/compile.rs` | AST → Typst compiler. All document text is emitted as escaped string literals, never as markup |
| `crates/docugrid-typeset/src/world.rs` | The in-memory VFS world: serves only the compiled markup, the bundled fonts, the vendored MiTeX scope and files the compiler prepared (`assets/<blake3>.<ext>`, `charts/<id>.svg`). Everything else is `AccessDenied`; packages are refused |
| `crates/docugrid-typeset/src/theme.rs` | `theme.json`: typography and Master Pages (paper, orientation, margins, columns, running header/footer, watermark, page numbering incl. Bangla and Arabic-Indic digits, generated contents/tables/figures lists) |
| `crates/docugrid-typeset/src/math.rs` | LaTeX math through MiTeX, Data Pills resolved first, size/depth limits and a deny-list of commands that could read files or run code |
| `crates/docugrid-typeset/src/outline.rs` | Draws the text inside chart and picture SVGs as outlines (see "Decisions") |
| `crates/docugrid-typeset/mitex/` | MiTeX's Typst command scope, vendored (Apache-2.0) |
| `crates/docugrid-charts` | `ChartSpec` (bar, stacked bar, horizontal bar, line, dual-axis combo, waterfall, pie, donut, heatmap, scatter, sparkline) → charts-rs SVG, 5,000-point cap |
| `crates/docugrid-svg` | Allow-list SVG sanitizer: rebuilds the SVG from known-safe elements and attributes; scripts, event handlers, external links, `foreignObject`, CSS `url()` to other files and the like are dropped |
| `crates/docugrid-media` | 3-track image pipeline: logos → vtracer vectors (sanitized), photos → fast_image_resize + mozjpeg, screenshots → oxipng. BLAKE3 content names, decode-size limits, crop baked at export, Print (300 dpi, Q85) and Digital (150 dpi, Q78) presets |
| `crates/docugrid-spell` | Offline spellcheck (spellbook) for English, Bangla and Arabic, with a personal word list. Dictionaries are separate files, SHA-256 pinned |
| `scripts/fetch-dictionaries.ps1`, `.sh` | Download the pinned dictionaries into `dictionaries/` |
| `crates/docugrid-typeset/examples/phase3_gate.rs` | The 200-page exit-gate report as one command |
| `crates/dgd-vault` | New allowed part `charts.json` (must be well-formed JSON) |

## How the exit gate is met

| Gate | Where it is proven |
|---|---|
| In-memory VFS blocks file reads | `tests/document.rs::virtual_file_system_serves_only_prepared_archive_files` (absolute paths, `..`, `C:\…`, unknown names, a cancelled compile), `tests/sandbox.rs` (Typst `read`, `image`, `include`, `@preview` packages from markup), `document_text_cannot_become_typst_code` (hostile text such as `#read("/etc/passwd")` prints literally), `hostile_latex_is_refused` (`\includegraphics`, `\input`, code inside `\hspace`) |
| Malicious SVG stripped | `crates/docugrid-svg/tests`, and `malicious_svg_is_stripped_before_typesetting` (script, `onload`, `javascript:` link, `file:` image, remote `use`, `foreignObject` all gone from the file Typst sees) |
| 200-page multilingual PDF under 5 MB | `phase3_gate` example, run in CI on Windows and Linux: 203 pages of English, Bangla and Arabic with charts, photos, a vector logo, wide landscape tables, equations and data pills, PDF/A-2a + PDF/UA-1, about 2.6 MB, then read back for Bangla/Arabic text and pill values. On Linux CI veraPDF 1.28.2 validates it as PDF/A-2a and PDF/UA-1 |

## Decisions and honest notes

- **Copied Bangla and Arabic text comes out once, in every viewer.** The PDF
  writer (krilla 0.8.2, under Typst) gave each glyph the text of the first
  cluster it was drawn for, so viewers that ignore `/ActualText`, Firefox
  among them, copied Bangla with repeated letters and Arabic with wrong ones.
  `vendor/krilla` maps every glyph occurrence to just its own share of the
  text and draws pieces with no text of their own (Arabic dots, split vowel
  signs) as shapes, so a copy holds no hidden characters (see
  `vendor/krilla/DOCUGRID-PATCH.md`). Tests read the text back the way these
  viewers do and fail on any zero-width or format character. The contents
  lists are built without Typst's hidden word joiner for the same reason.
  Each Bangla word is also wrapped whole in `/ActualText`, so Acrobat,
  Chrome, Edge and SumatraPDF copy it exactly, conjuncts, ra and ba forms
  and the taka sign included; tests check this word for word. For readers
  that copy glyph by glyph, ra and ba forms and vowel signs drawn under or
  over a letter now carry no text of their own, so no space splits them off.
  The drawn shapes add about 0.8 MB to the 200-page report (now about 3.4 MB).
  Known limit: in readers that copy glyph by glyph, a space can still appear
  inside a word after a conjunct the font draws narrower than its room
  (শক্তি শালী) and before a mid-word ো or ৌ (অনু মোদিত), and Firefox adds a
  space after some conjuncts; the letters are exact and in order.
- **Long tables flow across pages.** Table figures may break, so a wide table
  continues on the next landscape page under its repeated header. Before,
  the last rows of a long table were drawn on top of each other.

- **Chart and SVG text is drawn as outlines.** Typst places SVG text through
  the PDF writer's SVG converter, which cannot say which characters a shaped
  Bangla or Arabic glyph stands for, and PDF/A + PDF/UA then refuse the file.
  Charts and pictures are tagged figures whose alt text (caption or chart
  title) carries their meaning, so their inner lettering is converted to
  shapes with the bundled fonts before typesetting. It looks the same; the
  axis labels inside a chart are not selectable text in the PDF.
- **PDF packing.** Typst writes each tag of the structure tree (every
  paragraph, span, link and table cell) as a separate uncompressed object,
  about 14 KB per page in a dense report. After export the file is rewritten
  with compressed object streams (allowed by PDF/A-2 and PDF/UA-1); page
  content, fonts and images are copied unchanged. This roughly halves the
  file. CI checks the result with veraPDF (`scripts/verapdf-check.sh`).
- **Data Pills in equations** are inserted after the LaTeX conversion as
  quoted text, so `1,250.50` keeps its comma without math spacing and a
  value can never become LaTeX or Typst code.
- **Compile time limit.** Each compile runs on its own thread with a time
  limit (default 180 s). On timeout the caller gets `Timeout` at once and the
  world refuses every further file and font request so the compile stops
  early, but a thread cannot be killed. Phase 6 moves rendering into the
  killable worker process, as the blueprint plans.
- **MiTeX scope.** The `mitex` crate on crates.io is 0.2.4; its Typst-side
  scope is vendored from the exact commit it was published from. Two small
  changes are marked in the file: a local stand-in for the
  `@preview/xarrow` package (packages are refused) and `\KaTeX` (Typst 0.15
  removed a symbol it used). `mitex-spec-gen` is forced to its prebuilt table
  so the build never runs a `typst` command.
- **Auto-Landscape.** A table marked `auto_landscape` is turned onto its own
  landscape page when it has 9 or more columns or its estimated width is
  wider than the text block. Charts marked `auto_landscape` get a landscape
  page too. A Master Page can also be landscape for whole sections.
- **SVG crop** nests the original drawing in a smaller view box. Shapes
  outside the crop are hidden, not removed, so they still add a little to the
  file size.
- **Not in the AST yet:** inline sparklines and citations have no AST node
  (sparkline charts render as normal charts). Phase 4 adds the nodes with the
  editor. The compiler never emits a Typst `bibliography`, which keeps the
  quick-xml advisory unreachable.
- **`charts.json`** is a new vault part. Older files without it still open.
- **Dictionaries are data, not code.** They are not compiled into the binary;
  the installer (Phase 6) ships them as separate files next to the app.

## Licences

New Rust crates were checked against `deny.toml`. New exceptions:

| Crate | Licence | Why |
|---|---|---|
| `spellbook` | MPL-2.0 | Spellcheck engine, used unmodified as a library (same terms as the Tauri MPL crates from Phase 0) |
| `roots` | BSD-2-Clause | Under vtracer; permissive, notice-only |

New advisory ignores (in `deny.toml` and `.cargo/audit.toml`):
`RUSTSEC-2026-0235` (rkyv 0.7 inside `mitex-spec`; it only reads the command
table compiled into the binary, never document data) and `RUSTSEC-2025-0057`
(fxhash unmaintained, no known flaw). Remove both when MiTeX updates.

Earlier concerns now settled: resvg/usvg are MIT OR Apache-2.0 (no longer
MPL); mozjpeg is used through `mozjpeg-rs`, a pure-Rust BSD-3 port, so no C
library is linked; charts-rs, mitex, vtracer, oxipng and fast_image_resize are
MIT and/or Apache-2.0. The math font is Noto Sans Math (OFL-1.1, bundled like
the other Noto fonts).

Dictionaries (from LibreOffice/dictionaries, pinned commit
`79195b0`), shipped as separate data files with their licence files:

| Language | Licence | Note |
|---|---|---|
| English (en_US) | SCOWL / permissive | |
| Bangla (bn_BD) | **GPL-2.0** | Loaded at run time as data, not linked into DocuGrid. Shipping it means shipping its licence and offering its source (it is plain text). Please confirm this is acceptable for your distribution; if not, the Bangla checker can be left out of the installer and added by the user |
| Arabic (ar) | GPL-2.0 / LGPL-2.1 / MPL-1.1 (choose one) | Used under MPL-1.1 |

The Bangla `.aff` file has a few malformed rules that spellbook refuses; they
are repaired in memory after the hash check (the file on disk is unchanged).

## Windows gate checklist (on your PC)

Download the `docugrid-phase3-windows-unsigned` artifact from the pull
request's CI run and unzip it. The files are unsigned, so SmartScreen may
warn.

1. **Open the sample report:** open `docugrid-phase3-report.pdf` (made by CI
   on Windows). It should be over 200 pages and under 5 MB. Check that the
   Bangla and Arabic paragraphs look right (joined letters, Arabic right to
   left), that chart labels in Bangla and Arabic are readable, and that the
   wide monthly tables are on landscape pages. Each wide table runs over two
   landscape pages with the header row repeated, and no rows overlap at the
   foot of a page.
2. **Copy text:** select a Bangla paragraph and an Arabic paragraph, copy and
   paste them into Notepad. Do it from Firefox, from Edge and from any other
   PDF reader you use. The letters should come out once each, in order, with
   no boxes. From Edge, Chrome or Acrobat the Bangla should match the page
   exactly. Firefox and some other readers may still put a space inside a
   few words.
3. **Make it yourself:** in PowerShell in `target\release`, run
   `.\examples\phase3_gate.exe my-report.pdf`. The last line should say
   `Phase 3 exit gate: PASS`.
4. **Accessibility (optional):** open the PDF in Acrobat Reader, File →
   Properties shows PDF/A and the title; Read Out Loud reads the text in
   order.
5. **Spellcheck data:** the `dictionaries` folder holds the English, Bangla
   and Arabic files; the spellcheck itself is tested by CI on Windows and gets
   its underlines in Phase 4.

`docugrid.exe`, `dgd.exe` and `datacheck.exe` are unchanged from Phase 2.

## How to run locally

```
./scripts/fetch-dictionaries.sh      # or .\scripts\fetch-dictionaries.ps1 on Windows
cargo test -p docugrid-typeset -p docugrid-charts -p docugrid-svg -p docugrid-media -p docugrid-spell
cargo run --release -p docugrid-typeset --example phase3_gate -- report.pdf
```
