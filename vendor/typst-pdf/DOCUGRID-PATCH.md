# DocuGrid patch to `typst-pdf` 0.15.1

This directory is the `typst-pdf` 0.15.1 crate from crates.io (Apache-2.0,
<https://github.com/typst/typst>, licence in `LICENSE`) with one change. It is
wired in through `[patch.crates-io]` in the workspace `Cargo.toml`.

## Problem

A long DocuGrid report is laid out and exported in pieces, which are then
joined into one PDF (Phase 6 part 2c, `crates/docugrid-typeset/src/chunks.rs`).
Under PDF/UA-1, typst-pdf checks that heading levels never skip, starting
from the top of the document it exports. A piece that starts in the middle
of a chapter starts with a level 2 or 3 heading, so its export failed with
"the first heading must be of level 1" although the joined PDF is in order.

## Fix

- `src/lib.rs`: `PdfOptions` gains a hidden field `heading_start` (default 0):
  the level of the heading before this document.
- `src/tags/resolve/mod.rs`: the heading-order check starts from
  `heading_start` instead of "no heading yet".

With the default 0 the output is unchanged.
