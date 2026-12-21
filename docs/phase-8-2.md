# Phase 8 part 2: each section in a file of its own

The second part of Phase 8, fast re-layout while typing on the pages.
After part 1 a key took one layout pass, but Typst still read (evaluated)
the whole report's markup again for every key: it reads a file again
whenever any of its text changes, and the report was one file.

## What was built

- **One file per section** (`docugrid-typeset/src/live/split.rs`): the
  live layout gives Typst the report as `main.typ` (the prologue, then one
  `#include` line per section), the prologue again as a file the sections
  import for its helpers, and one file per section. A key changes one
  section's file, so only that file is read again; Typst reuses what it
  read from the others. The files sit next to `main.typ`, so a picture's
  or chart's path means the same as before.
- **Where the sections start**: the live compile now records it in the
  map of the document's text (`TextMap::section_starts`). A map without
  it (or one that does not fit the markup) keeps the markup one file.
- **Places stay where they were**: offsets in the text map and a click's
  range are still offsets in the one markup string the compile made; the
  split maps a place in a section's file back to it.
- The sandbox world serves the live layout's files only to the live
  layout (`SandboxWorld::edit_parts`); exports still lay the report out as
  one file.

## Results on the build machine (Linux, 4 cores, 60 keys)

Both runs on the same machine, before and after this part.

| Report | Key, 95 in 100 (before) | Key, 95 in 100 (now) | Layout middle (before) | Layout middle (now) | Peak memory (before, now) |
|---|---|---|---|---|---|
| 33 pages | 38.9 ms | 27.0 ms | 19.4 ms | 10.9 ms | 138, 119 MB |
| 108 pages | 89.2 ms | 68.2 ms | 64.5 ms | 32.4 ms | 389, 286 MB |

The layout fell by more than the reading alone (about 14 ms): with the
sections apart, Typst also reuses more of the laid-out sections the key
did not touch. The layout still grows with the report's length, since
every page is still laid out again; part 3 takes that on.

## Tests

| Where | What |
|---|---|
| `docugrid-typeset/src/live/split.rs` | the markup is cut into a main file, the prologue and one file per section, and a place in a section's file maps back to the same text in the markup; starts that do not fit the markup keep it one file |
| `docugrid-typeset/tests/live.rs` | after keys typed into the sample report, every page matches both a fresh live layout and the same markup laid out as one file; a click on a later section's page finds its text in the markup and places the caret there |

## Windows check

See [phase-8-manual-checks.md](phase-8-manual-checks.md), item 3.
