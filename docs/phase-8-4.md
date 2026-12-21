# Phase 8 part 4: a check when typing pauses, and a memory limit

The fourth part of Phase 8, fast re-layout while typing on the pages.
Since part 1 each key's layout starts from what the layout before found,
and since part 3 only the key's section is laid out again. Typst's own
test says when such a layout is settled, but a layout that starts from
the one before could in rare cases settle on other page numbers or
counters than a layout from nothing. This part checks that once typing
pauses, and keeps the kept layout from growing without end.

## What was built

- **A check when typing pauses** (`LiveLayout::recheck` in
  `docugrid-typeset/src/live.rs`, the `live_recheck` request): 1.5 seconds
  after the pages were last laid out with no change since, the page
  editor asks the render worker to lay the report out from nothing, as the
  first layout does, on a thread of its own over a copy of the markup
  (`start_check` and `finish_check`); the page editor asks every 250 ms
  whether it has ended. When any page differs from the pages shown, that
  layout takes their place and only the pages that differ are drawn
  again; otherwise nothing changes on screen. Typst's cache keeps the
  layout of every section whose facts still hold, so the check is much
  quicker than the first layout. Clicks and keys go on while the check
  runs; a change stops the check and drops it.
- **A memory limit** (`trim_cache`, called by the render worker after
  every page-editor call): when the worker's committed memory (Windows,
  as its Job Object counts it; resident memory on Linux) is past two
  thirds of its 1.5 GiB cap, the whole of Typst's cache is dropped. The
  laid-out pages stay, so clicks still work; the next key lays out every
  section again and the cache fills from there. Before, only cache entries
  unused for 10 layouts were dropped, with no limit on the total.
- `dgd_sandbox::own_memory_bytes` reads the process's memory now (next to
  `own_peak_memory_bytes`).

## Known limits

- The check shares the worker's processor cores with the keys while it
  runs, so a key during a check can be a little slower.
- Dropping the cache costs one slow key (every section laid out again).

## Tests

| Where | What |
|---|---|
| `docugrid-typeset/tests/live.rs` | after keys that move headings to other pages and back, the check from nothing finds no page different and matches a fresh layout; a key during a check drops it; the memory limit drops the cache only past the limit, and the next key still takes one pass and matches a fresh layout |
| `docugrid-typeset/tests/livehost.rs` | the check before any layout is refused; after keys it answers "still checking" and then the same pages, none changed |

## Windows check

See [phase-8-manual-checks.md](phase-8-manual-checks.md), items 5 and 6.
