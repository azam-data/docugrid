# Phase 6, part 1: the render worker

Part 1 starts the hardening phase. Layout, live preview and PDF export no
longer run inside the app: they run in a separate, sandboxed program,
`docugrid-renderworker.exe`, that DocuGrid starts by itself.

## What's new

- **A stuck render is stopped for real.** Before, a document that never
  finished laying out kept a background thread busy after its time limit,
  and the app could only stop waiting for it. Now the whole render worker
  is ended at the time limit (60 s for preview, 180 s for export), the
  preview or export says it took too long, and the next one starts a fresh
  worker.
- **The render worker has its own sandbox,** like the data worker: its own
  AppContainer with no network and no access to your files, a Job Object
  with a 1.5 GB memory cap, one process only, no child programs, and no
  clipboard. A document that needs more memory than that is stopped with
  a message that says so, and the app keeps running.
- **Older Windows 10.** Some sandbox settings are newer than older
  Windows 10 builds: the IME lock in the Job Object, the CPU cap, and three
  process protections (blocking non-system fonts, image-load rules,
  System32 first). If Windows refuses one, DocuGrid now leaves just that
  one out and keeps everything else, for both workers. This extends the
  IME fix from part 4b-6 to every newer setting.
- **Shield popover.** The shield now shows a **Render worker** line beside
  the **Data worker** line, and both list any setting this Windows version
  refused, for example "(this Windows version refused, so left out: IME UI
  restriction)".
- **Same output.** Fonts and pictures are sent to the worker once and
  reused; previews and PDFs are byte-for-byte the same as layout in the
  app (tested).
- Under the hood, the sandbox moved out of the data worker into its own
  crate (`dgd-sandbox`) so both workers share it.

## Limits, written down honestly

- **Up to two renders run at once.** A third waits for one to finish.
- **First preview after start-up is a little slower** (the worker starts
  and loads fonts once, under a second on a normal PC).
- **If `docugrid-renderworker.exe` is missing** from the app folder, layout
  runs inside the app as before, without the force-stop; the shield says
  "layout runs inside the app".
- **RAM and speed targets are not checked yet.** They come in part 6-2 with
  the Windows benchmarks.
- The memory cap is the same for every document. A very large report with
  many big pictures could hit it; tell me if you see the "needs more
  memory" message on a real file.

## Windows test steps (on your PC)

Download the **`docugrid-phase6-1-windows-unsigned`** artifact from the
pull request's checks and unzip it. Keep the folder layout: `docugrid.exe`,
`docugrid-dataworker.exe`, `docugrid-renderworker.exe`, `duckdb.dll` and
`dictionaries/` stay together under `target\release`.

1. **Gate check:** open a Command Prompt in the unzipped folder and run
   `target\release\examples\rendercheck.exe`. Every line should say
   `PASS`, ending with "All render worker checks passed." The lines at the
   top show how the worker is sandboxed on your PC; on your older
   Windows 10 the "left out" line may list one or more settings. Please
   send me that line.
2. **Data worker too:** run `target\release\examples\datacheck.exe`. It
   should pass as before (this also checks the older Windows 10 fallback
   for the data worker, which you had not retested since part 4b-6).
3. **Shield:** start `docugrid.exe`, open any report, click the shield in
   the rail. It shows **✓ Render worker sandboxed: no network, no access to
   your files**, and the data worker line once you open the Data panel.
4. **Preview and export:** open the split preview, type a few words, and
   export a PDF from Publish. Both work as before; the PDF looks the same.
5. **Task Manager:** while the preview is open, Task Manager ▸ Details
   shows `docugrid-renderworker.exe` (one or two). Ending it there makes
   the next preview start a new one; the app keeps running.

Step 1 is the test of a stuck render: the app itself cannot make one from a
normal document.
