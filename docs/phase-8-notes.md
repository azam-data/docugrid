# Phase 8 notes (for the next session)

Read this first instead of exploring the code. Keep it short; update it at
the end of each session.

## Goal and plan

Fast re-layout while typing on the pages (roadmap-v2 Phase 8). 8-1 one
pass a key, 8-2 one file per section, 8-3 one layout piece per section,
8-4 check when typing pauses + memory limit, 8-5 speed test through the
render worker (100 and 300 pages) + the phase's full check.

## Key files

- `crates/docugrid-typeset/src/live.rs`: `LiveLayout` (kept world +
  document). `update(markup, text)` splits, lays out (`warm::compile`),
  `put()` hashes pages and lists changed ones. `start_check()` lays out
  from nothing on its own thread over `SandboxWorld::snapshot`;
  `finish_check(wait)` swaps only if a page differs; `update` cancels a
  running check. `recheck()` = start + wait (tests). `trim_cache(memory, limit)`.
  `CACHE_AGE` 10 (comemo evict after each layout).
- `.../live/split.rs` (8-2, 8-3): markup → `main.typ`,
  `dg-live-prologue.typ`, `dg-live-section-N.typ`, `dg-live-root-N.typ`
  (prologue + one include). `Parts::roots()`, `markup_range()` maps spans
  back. Section starts come from `TextMap::section_starts`.
- `.../live/warm.rs` (8-1, 8-3): Typst's compile loop seeded with the
  previous document's introspector (`WARM_PASSES` 3, else cold
  `COLD_PASSES` 5); each root laid out with
  `typst_layout::layout_document_for_bundle` in `engine.parallelize`,
  pages joined. `Warm::new_pieces` = pieces laid out again (pointer
  compare).
- `.../livehost.rs`: `LiveCall`/`LiveReply` (Update, Recheck, Svgs, Caret,
  Select, Move, Text), `LiveHost`, `LocalLive`.
- `crates/docugrid-renderworker/src/worker.rs`: handles `Request::Live`,
  evicts, then `trim_cache(own_memory_bytes, LIVE_MEMORY_BYTES)`.
  Since 8-5 the worker does not age the cache itself (the live layout
  does after each layout). `client.rs`: `RenderPool` as `LiveRunner`, `RENDER_MEMORY_BYTES` 1.5 GiB,
  `LIVE_MEMORY_BYTES` = 2/3 of it.
- `crates/docugrid-renderworker/examples/typingcheck.rs`: the speed test.
  Default: through the render worker (`RenderPool` as `LiveRunner`), 33,
  108 and 297 pages, plus the pause check's time and the worker's peak
  (`RenderPool::live_peak_memory_bytes`). `--in-process`: 33 and 108
  pages with passes and sections laid out again.
- `crates/docugrid-core/src/live_ops.rs`, `session.rs`, `ipc.rs`: requests
  `live_layout`, `live_recheck`, `live_svgs`, ... CLI policy list in
  `crates/docugrid-cli/src/policy.rs` (a test keeps both lists in step).
- `apps/desktop/frontend/src/pageedit.js`: relayout 400 ms after a change;
  recheck `RECHECK_AFTER_MS` 1500 after a layout with no change since,
  polled every 250 ms while the reply is `live_checking`.
  Rebuild `apps/desktop/ui/app.js` with `npm run build` in
  `apps/desktop/frontend` (committed).

## Decisions

- Every section starts a new page, so per-section pieces give the same
  pages as one document.
- Cold check reuses Typst's cache (correct by comemo's constraints).
- Memory limit drops the whole cache; the document stays.
- The check must not block the worker (a blocking version failed the
  page-editor UI test: a click waited behind it in CI's debug build).

## Numbers (build machine, 60 keys)

- In process, 108 pages: key p95 121 → 83 (8-1) → 68 (8-2) → 38 ms (8-3);
  peak ~293 MB. 33 pages: key p95 35 → 15.5 ms.
- Through the worker (8-5): 33p 22.9 ms, 108p 46.6 ms, 297p 110 ms key p95;
  pause check 107 / 341 / 901 ms; worker peak 111 / 265 / 637 MB.

## Session workflow

Own branch + PR, minimum local tests (typeset `live`, `livehost`, lib;
clippy on changed crates), turn on auto-merge (squash) and end the turn.
Manual items: `docs/phase-8-manual-checks.md`, final list of 5 (8-5).
Speed test only when typing speed changes, and in 8-5.

## Caret after a layout (fix after 8-5)

The page-editor click UI tests failed on and off since 7-4. Cause:
`relayout()` called `live_layout` without waiting for the classic
editor's edits, which go through `callInOrder`; switching to the pages
right after typing laid out the document without its last edits (page 2
still empty), so a click there found no text. Now `relayout()` awaits
`settled()` first. Also, a layout that changes pages just after a click
no longer drops the caret: `placeAgain()` looks it (and the selection's
start) up again where it was drawn. Checked with a probe in typeset:
caret lookup is right after cold, warm, recheck and fresh layouts.

## Phase 8 done (8-5)

Left for later: on ~300 pages a key is ~110 ms (p95); per-key cost left is
the markup (~20 ms on 297p) and the introspector rebuild over all pages.
