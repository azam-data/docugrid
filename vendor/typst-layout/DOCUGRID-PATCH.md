# DocuGrid patch to `typst-layout` 0.15.1

This directory is the unmodified `typst-layout` 0.15.1 crate from crates.io
(Apache-2.0, <https://github.com/typst/typst>, licence in `LICENSE`) with the
seven changes below; each place is marked "DocuGrid patch". It is wired in through `[patch.crates-io]`
in the workspace `Cargo.toml`.

## Problem

Typst 0.15.1 splits a line of shaped text into separate text items whenever
a glyph has a vertical offset. In Arabic (Noto Naskh's dots and marks) and
Bangla (nukta, ra-phala, some vowel signs) one shaping cluster then lands in
two text items, and the PDF exporter maps *both* items to the cluster's full
text. Copying or extracting text from the PDF duplicates letters, for example
`التتققريير` for `التقرير` and `প্রপ্রতিবেদন` for `প্রতিবেদন`. This breaks the
Phase 0 exit gate (intact Bangla/Arabic `/ToUnicode` read-back) and PDF/UA
accessibility.

## Fix

Keep the run in one text item and carry each glyph's vertical offset on the
glyph itself (`Glyph::y_offset`, which the PDF exporter already honours).
Page rendering is unchanged: the fixture renders pixel-identical before and
after the patch (checked with `pdftoppm` at 110 dpi). Text read-back becomes
exact (`crates/docugrid-typeset/tests/multilingual.rs`).

## Removing it

Delete this directory and the `[patch.crates-io]` entry once upstream Typst
fixes the issue, then confirm `cargo test -p docugrid-typeset` still passes.

## Diff

```diff
--- a/src/inline/shaping.rs
+++ b/src/inline/shaping.rs
@@ -336,7 +336,6 @@
         let mut frame = Frame::soft(size);
         frame.set_baseline(top);
 
-        let size = self.styles.resolve(TextElem::size);
         let shift = self.styles.resolve(TextElem::baseline);
         let decos = self.styles.get_cloned(TextElem::deco);
         let fill = self.styles.get_ref(TextElem::fill);
@@ -344,10 +343,14 @@
         let span_offset = self.styles.get(TextElem::span_offset);
 
         let mut i = 0;
-        for ((font, y_offset, glyph_size), group) in self
-            .glyphs
-            .all()
-            .group_by_key(|g| (g.font.clone(), g.y_offset, g.size))
+        // DocuGrid patch: do not split a run into separate text items at
+        // glyphs with a vertical offset (Arabic dots, Bangla nukta, ra-phala,
+        // vowel signs). Splitting put one shaping cluster into two text items,
+        // and the PDF exporter then mapped *both* items to the cluster's
+        // text, duplicating characters in copied/extracted text. The vertical
+        // offset is carried per glyph instead (`Glyph::y_offset`).
+        for ((font, glyph_size), group) in
+            self.glyphs.all().group_by_key(|g| (g.font.clone(), g.size))
         {
             let mut range = group[0].range.clone();
             for glyph in group {
@@ -355,7 +358,7 @@
                 range.end = range.end.max(glyph.range.end);
             }
 
-            let pos = Point::new(offset, top + shift - y_offset.at(size));
+            let pos = Point::new(offset, top + shift);
             let glyphs: Vec<Glyph> = group
                 .iter()
                 .map(|shaped: &ShapedGlyph| {
@@ -426,7 +429,7 @@
                         x_advance,
                         x_offset,
                         y_advance: Em::zero(),
-                        y_offset: Em::zero(),
+                        y_offset: shaped.y_offset,
                         range: (shaped.range.start - range.start).saturating_as()
                             ..(shaped.range.end - range.start).saturating_as(),
                         span,
```

## Second change: line numbers that start again in a section

Typst starts line numbers again only on each page (`numbering-scope:
"page"`), and its line counter can't be set from markup. DocuGrid's line
numbers can also start again at each section (Phase WP). A section always
starts a page, so `layout_line_numbers` in `src/flow/compose.rs` also resets
the count at the top of a page whose first column holds a `<dg-lnr>` mark
(`has_line_reset`), which the compiler writes at a section's start.

## Third change: a large first letter

Typst has no drop cap, and markup can't set in only some lines of a
paragraph. In a paragraph labelled `<dg-drop-N>` (Phase WP) the first box is
the letter, and lines 2 to N start (and break) as much further in as the box
is wide: `drop_cap_lines` (`inline/mod.rs`), `Preparation::drop` and
`drop_indent` (`prepare.rs`), used in `linebreak.rs`, `line.rs` and
`finalize.rs`. Such a paragraph is broken first-fit, also when justified; one
with fewer lines gets empty ones to N; and `lines` in `flow/collect.rs` keeps
its first N lines on one page.

## Fourth change: double lines in tables

`src/grid/layouter.rs`, `split_double_lines`: a grid line whose stroke has the
miter limit 2 is drawn as two lines of its thickness, one each side of the
edge. DocuGrid writes it for a cell border set to **Double** in Calc.

## Fifth change: text beside a picture

Typst has no text wrap. Here `#place(left, ..) <dg-wrap-G-C>` (or `right`), on
its own among blocks, has what follows it set narrower until its foot is
passed, `G` tenths of a mm from it and to `C` tenths of a mm below it (Phase
14). Most of it is in `src/flow/beside.rs`:

- `flow/collect.rs`: the collector keeps a `Wrap`, how much of the picture is
  left below the last child (`Wrap::space` collapses spacing as the
  distributor does). A paragraph is laid out until its number of narrow lines
  and their heights agree (`lines_beside`). A block whose content is as wide as
  the flow and that draws nothing passes the picture on to the flow inside it;
  any other block is set narrower when it fits above the picture's foot, and
  else starts below; a list is set in two pieces (`AnyList`), in the same tag.
- `#metadata(none) <dg-wrap-end>` starts what follows below the picture; so
  does the end of the flow.
- `flow/distribute.rs`: `PlacedChild::need` sends the picture to the next page
  when it doesn't fit.
- `inline/`: `Preparation::beside`; such a paragraph is broken first-fit, as
  one with a large first letter.
- `layout_fragment_impl` and `layout_par_impl` take two of their arguments as
  one, since comemo hashes twelve at most.

## Sixth change: a box beside the block above it

`#metadata(none) <dg-side-start>`, then a block, then `#place(right,
block(..)[..]) <dg-side-G-C>` sets the box beside that block, from its top, as
the fifth change does with what follows a picture, but it is read (tags,
counters, footnote numbers) where it is written: after the block (Phase 14).

- `flow/collect.rs`: `side_ahead` collects the box at the mark; its frame has
  the place element as its parent, as a floating one has (`PlacedChild::layout`;
  the PDF's side of it is in `typst-pdf`).
- Without the mark it stands beside what follows, as a picture does.
- A box taller than the page isn't placed: its body is set as a block where it is
  written, and goes on from page to page.

## Seventh change: text that runs on from frame to frame

Typst can't flow text through boxes placed by hand. A block with the label
`<dg-link:N:W:H0.H1.H2:ID>` holds the whole text of a chain of frames and shows
the part that lands in frame `N` (from 0), when the text is set `W` wide into
the heights `H0`, `H1`, ... (tenths of a mm; Phase 15). Each frame of the chain is
such a block with the very same body (one `#let`), so the text is laid out once.
All in `src/flow/linked.rs`, asked by `layout_single_block`.

- The text's locations are made from `ID` alone, so an element has the same one
  whichever frame asks, and is found once.
- Each part has the place element `#place(..) <dg-chain:ID>`, round the first
  frame, as its parent, as a table cell broken over pages has: a paragraph cut
  between two frames is one paragraph in the tags, and the whole text is read
  there (`typst-pdf`'s second change). The blocks must be written in the chain's
  order.
