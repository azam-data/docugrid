# DocuGrid patch to `krilla` 0.8.2

This directory is the `krilla` 0.8.2 crate from crates.io (MIT OR Apache-2.0,
<https://github.com/LaurenzV/krilla>, licences in `LICENSE-MIT` and
`LICENSE-APACHE`), the PDF writer under `typst-pdf`, with the changes below.
It is wired in through `[patch.crates-io]` in the workspace `Cargo.toml`.

## Problem

A PDF maps text to glyphs in two ways: `/ActualText` on a span, and the
font's `/ToUnicode` map, which gives one text per glyph code. krilla 0.8.2
writes `/ToUnicode` from the first text each glyph was drawn for, and under
PDF/UA gives every glyph of a multi-glyph cluster the cluster's whole text.
Viewers that read `/ActualText` (Edge, Chrome, Acrobat, poppler) copy text
correctly. Viewers that use only `/ToUnicode` (Firefox's pdf.js, many
extraction tools) copy Bangla with repeated letters (`ত্রৈত্রৈমি...` for
`ত্রৈমাসিক`) and Arabic with wrong or repeated letters, because Noto Naskh
Arabic draws dots as separate glyphs and shares letter bodies between letters.

## Fix

- `src/text/group.rs`: `split_cluster` splits each cluster's text over its
  glyphs in drawing order, so the pieces join back to the exact text. It
  prefers giving combining marks to glyphs that do not move the pen, because
  pdf.js treats a glyph whose text holds a non-spacing mark as having no
  width. `assign_cluster_cids` picks a code for each glyph occurrence. A glyph
  left with no text of its own (an Arabic letter's separate dot, the second
  half of a split Bangla vowel sign) is not written as text at all: it is
  drawn as a filled outline right after the text object, in the same colour.
  An earlier version mapped those glyphs to U+2060 WORD JOINER, which some
  viewers copy and plain-text editors then show as boxes.
- `src/text/cid.rs`: `cid_for_text` gives a glyph that already stands for
  other text an alias CID (allocated down from 0xFFFF) that draws the same
  glyph through a `/CIDToGIDMap` stream, with the same width in `/W` and its
  own `/ToUnicode` entry. `/CIDSet` is left out when aliases exist (optional
  in PDF/A-2). Only TrueType (`glyf`) fonts get aliases.
- `src/content.rs`: glyphs are written with the code chosen above, textless
  glyphs are collected and drawn as outlines after `ET` (filled in font
  units under a scaling matrix to keep streams small); a run with a
  multi-glyph cluster always gets its `/ActualText` span.
- `src/text/mod.rs`: `FontContainer::cid_font_mut`.
- `Cargo.toml`: depends on `unicode-properties` for character categories.

Page rendering looks the same (checked side by side with `pdftoppm`); the
200-page test report grows from about 2.6 MB to 3.3 MB because of the drawn
outlines. The full test report still passes veraPDF
PDF/A-2a and PDF/UA-1. `crates/docugrid-typeset/tests/multilingual.rs`
reads text from `/ToUnicode` alone and checks Bangla and Arabic come back
without repeats and without any zero-width, format, replacement or
private-use character.

## Known limit

In Firefox, a Bangla conjunct drawn as one glyph (such as স্থ or ক্ষ) still
holds the virama, so pdf.js may add a space after it inside a word. The
letters are exact and in order. Viewers that read `/ActualText` are not
affected.

## Removing it

Delete this directory and the `[patch.crates-io]` entry once upstream krilla
writes per-occurrence `/ToUnicode` mappings, then confirm
`cargo test -p docugrid-typeset` still passes.
