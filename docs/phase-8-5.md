# Phase 8 part 5: the speed test through the render worker

The last part of Phase 8, fast re-layout while typing on the pages. Parts
1 to 4 were timed with the layout in the test's own process. This part
times typing the way the app does it: the layout is kept in the
sandboxed render worker, every key's document is sent to it, the changed
pages come back as SVG, and clicks, selections and the check when typing
pauses each make a trip to the worker and back.

## What was built

- **The typing check runs through the render worker**
  (`docugrid-renderworker/examples/typingcheck.rs`): by default it starts
  the worker with the app's own limits and types 60 keys into reports of
  about 30, 100 and 300 pages. After the keys it times the check made
  when typing pauses (asking every 20 ms until it ends, as the page
  editor does every 250 ms) and reads the worker's peak memory
  (`RenderPool::live_peak_memory_bytes`). `--in-process` gives the old
  test, with the layout passes and sections laid out again a key.
- **A fix the test showed** (`docugrid-renderworker/src/worker.rs`): the
  worker aged Typst's cache after every page-editor call, as well as after
  each layout. Every click, page drawn and selection made the cache older,
  so the check when typing pauses (asked about every 250 ms) could age out
  what typing had built and lay out almost everything again; and going
  over the cache took milliseconds a call on long reports. The live
  layout already ages the cache after each layout, so the worker now only
  applies the memory limit after a call.

## Numbers (build machine, 4 cores, 60 keys, through the worker)

| Report | Key, 95 in 100 | Click, 95 in 100 | Check after a pause | Peak memory |
|---|---|---|---|---|
| 33 pages | 26.5 → 22.9 ms | 1.8 → 1.1 ms | 130 → 107 ms | 111 MB |
| 108 pages | 57.5 → 46.6 ms | 5.4 → 2.4 ms | 566 → 341 ms | 265 MB |
| 297 pages | 118 → 110 ms | 15.2 → 11.3 ms | 3,704 → 901 ms | 637 MB |

Before → after the fix. The target (a key within 100 ms on about 30
pages, a click within 10 ms, a selection within 50 ms) is met on 33 and
108 pages. On 297 pages a key takes about 88 ms in the middle and 110 ms
for 95 keys in 100. The worker adds about 8 ms a key on 108 pages over
the in-process test (sending the markup, drawing SVG across the pipe).

## Known limits

- On reports of about 300 pages a key can take a little over 100 ms; the
  markup (about 20 ms) and the introspector rebuild over all pages are
  what is left of the per-key cost.
