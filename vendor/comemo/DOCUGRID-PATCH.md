# DocuGrid patch to `comemo` 0.5.1

This directory is the `comemo` 0.5.1 crate from crates.io (MIT OR Apache-2.0,
<https://github.com/typst/comemo>, licences in `LICENSE-MIT` and
`LICENSE-APACHE`), the cache under Typst, with the change below. It is wired
in through `[patch.crates-io]` in the workspace `Cargo.toml`.

## Problem

A long report is laid out in pieces, with `comemo::evict(0)` after each
piece. Eviction empties the caches but keeps their memory allocated at the
largest size ever reached. The first piece (which also lays out the
contents and lists for the whole report) fills the caches the most, so about
130 MB of empty cache space stayed held for the rest of a 1,000-page run,
including while the pieces were joined into one PDF.

## Fix

- `src/tree.rs`: `CallTree::retain` resets the tree to a new, empty one when
  no entry is left, which frees its memory.
- `src/accelerate.rs`: `evict` replaces each accelerator map with a new one
  instead of clearing it in place.

Entries that survive an eviction (`evict` with a non-zero age) are kept as
before.

## Removing it

Delete this directory and the `[patch.crates-io]` entry once upstream comemo
frees evicted memory, then check `examples/memprobe`-style peak memory on a
1,000-page report.
