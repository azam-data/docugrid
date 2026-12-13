# Phase 4: Desktop UI

Blueprint v2.2, Phase 4 (sessions S33–S44). This phase puts the screens on
top of the engines from Phases 1–3: the four workspaces, the three formatting
layers, Split Typst Preview, Data Pills, the Chart Creator, Applied Steps, and
the encryption and Trust modals. The layout and class names follow the UI
prototype v2.1.

## What is in the repository

| Path | Purpose |
|---|---|
| `crates/docugrid-core` | The app core behind the UI: one `Session` holds the open report, its undo history, the Calc workbook, the data worker and the vault key. Every screen talks to it through one typed request/answer protocol (`ipc.rs`). Answers carry file names only, never folders or full paths |
| `apps/desktop/src/lib.rs`, `host.rs` | The Tauri shell: one `ipc` command (run off the UI thread), native open/save dialogs, links opened in the default browser only after a check, an InPrivate web view with the zero-network CSP |
| `apps/desktop/frontend/src/` | The UI sources (plain JavaScript modules): `editor.js` (ProseMirror editor, formatting layers, pills, equations, embeds, outline), `calc.js`, `data.js`, `charts.js`, `publish.js`, `main.js` (top bar, files, Trust, encryption, preview), `paste.js` (paste sanitizer), `ast.js` (editor ↔ document commands) |
| `apps/desktop/ui/` | What the app loads: `index.html`, `app.css`, and `app.js`, the bundle esbuild builds from `frontend/src` (committed; CI rebuilds it and fails if it differs) |
| `apps/desktop/frontend/scripts/` | `check-sources.mjs` (no network calls, no `innerHTML`, `eval`, storage or `window.open` in our code) and `check-licences.mjs` (every npm package MIT, Apache-2.0, ISC or BSD) |
| `apps/desktop/harness` | A test-only stand-in for the Tauri shell: serves the same UI over loopback and runs the same app core, with scripted file dialogs. Never shipped |
| `apps/desktop/frontend/tests/` | Unit tests for the editor ↔ document bridge, and the Playwright end-to-end tests |

## The screens

- **Document:** the editor with three formatting layers. Layer A is the
  format strip (style, font, size, bold/italic/underline/strike, colour,
  highlight, link, direction, language, insert menu). Layer B is the bubble
  menu on a selection. Layer C is the `+` on an empty line (heading, list,
  table, chart, equation, image, page break). Markdown shortcuts: `#`, `##`,
  `###`, `-`, `1.`. Typing `=` opens the value picker for a **Data Pill**,
  `$$` opens inline math. The outline on the left lists sections with their
  Master Page. **Split Typst Preview** (Ctrl+P) shows the first pages as Typst
  draws them, refreshed a moment after typing stops.
- **Tables & Calc:** sheets (shown and hidden), the grid with a formula bar,
  and the impact panel: where a table's data comes from and which charts and
  pills use it.
- **Data Panel:** linked files (CSV, Parquet, Excel) and pasted tables, the
  **Applied Steps** list (filter, keep or drop columns, rename, calculated
  column, group, sort, keep first rows, distinct) with a live preview, and
  Send to Calc (stopped above 50,000 rows).
- **Publish:** the problems that block export, a page preview, and PDF export
  (Print or Digital preset). The Sign-Back tab is a placeholder for Phase 5.
- **Chart Creator:** a side panel opened from a Calc selection, the Data
  Panel or the insert menu: table, category column, value columns (right axis
  for combo charts), chart type thumbnails, title, caption, data labels, and
  a live preview drawn by the Rust chart engine.
- **Trust Banner:** a report that reads files from the computer shows the
  banner after opening. Nothing is read, previewed or refreshed until the user
  allows each file (or all).
- **Encryption:** the lock in the top bar shows whether the file is
  protected. Protect asks for a passphrase of at least 80 bits (with a
  strength meter and an 8-word generator) and an optional keyfile; opening a
  protected file asks for it.

## How the exit gate is met

| Gate | Where it is proven |
|---|---|
| Paste XSS / tracking-pixel strip | `paste.js` rebuilds pasted HTML from an allow-list in an inert document (no scripts run, nothing loads). `tests/e2e/safety.spec.mjs` pastes scripts, event handlers, a 1×1 tracking image, `javascript:` links, an iframe, SVG, a form and CSS `url()`s, then checks the editor and the stored document hold only the text and the one safe link, and that **no request left the app** (every test checks this) |
| Frontend has zero raw paths | The core answers with file names only. Every end-to-end test records every answer from the core and fails if one contains the test's folder. `docugrid-core/tests/session.rs` checks the same in Rust |
| Trust Banner enforced | The core refuses to read a linked file until it is allowed (`data_preview`, Refresh All, Send to Calc). `tests/e2e/files.spec.mjs` saves a report that links a CSV, reopens it, checks the banner, the blocked preview and the blocked core call, then allows it |
| Playwright E2E | 16 tests in `apps/desktop/frontend/tests/e2e`, run in CI on Linux Chromium against the real app core through the harness |

## Decisions and honest notes

- **Rust stays the source of truth.** The editor never saves anything itself.
  Each change is turned into document commands (insert, move, replace,
  remove block or section) and checked by Rust; if Rust refuses one, the
  editor reloads the document from Rust. Undo and redo are Rust's, so they
  cover data steps and chart changes too, not only typing.
- **ProseMirror** (MIT) is the editor. It is bundled; nothing is loaded at
  run time. Its own code uses `innerHTML` for clipboard parsing; we replace
  that step with our own sanitizer, and the CSP blocks scripts and remote
  loads anyway.
- **The end-to-end tests run in Chromium on Linux**, not in WebView2.
  WebView2 is Chromium too, but the Windows-only parts (InPrivate profile,
  native dialogs, Bangla IME) are in the checklist below.
- **Spelling underlines in the editor** come from WebView2's own offline
  checker (Windows spell checking). Showing the bundled DocuGrid dictionaries
  (including Bangla) as underlines is not wired in yet. The Bangla
  dictionary's GPL-2.0 question from Phase 3 is still open.
- **Still for later phases:** the DuckDB sandbox does not yet block network
  access or user-readable files, and the Typst render time limit cannot
  force-stop a compile; both move to Phase 6. Sign-Back is Phase 5. Inline
  sparklines and citations have no editor node yet.
- **Known PDF limit carried over:** in Foxit, a space can appear inside a
  few Bangla words when copying (শক্তিশালী, অনুমোদিত).

## Windows gate checklist (on your PC)

Download the `docugrid-phase4-windows-unsigned` artifact from the pull
request's CI run, unzip it, and start `docugrid.exe` (keep
`docugrid-dataworker.exe`, `duckdb.dll` and `dictionaries/` next to it). The
files are unsigned, so SmartScreen may warn.

1. **It starts offline:** with Wi-Fi off, the app opens on the Document
   workspace with an empty report. Click each icon in the left rail; all four
   workspaces open.
2. **Bangla typing:** switch to your Bangla keyboard (Avro or the Windows
   Bangla layout) and type a sentence with conjuncts, for example
   ব্যাংকের তারল্য অবস্থান শক্তিশালী ছিল. Letters should join correctly and the
   cursor should not jump.
3. **Arabic:** click the direction button (⇄) until it says RTL and type a
   line of Arabic; it should run right to left.
4. **Paste from Word and Edge:** copy a formatted paragraph with a picture
   and a link from Word, and a part of a web page from Edge, and paste both.
   Bold, italic and headings should stay; pictures and page styling should
   not come in.
5. **Preview:** press Ctrl+P. The real pages appear beside the editor and
   update a moment after you stop typing.
6. **Data to chart:** in Data Panel, click `+ CSV` and pick a small CSV
   (the native Windows dialog should open). Add a Sort step, click Send to
   Calc, then in Tables & Calc select the table and click Chart from
   selection. Insert the chart; it appears in the report.
7. **Protect and reopen:** click the lock, choose Protect, click Generate,
   note the passphrase, apply, then Save As. Close the app, start it again,
   open the file: it asks for the passphrase, refuses a wrong one, and opens
   with the right one.
8. **Trust Banner:** open the report from step 6 after saving it. The yellow
   banner names the CSV, and the Data Panel says the file is waiting to be
   allowed until you click Review and Allow.
9. **Export:** in Publish, click Export PDF and save it. The PDF opens in
   Acrobat or Edge with your text, chart and Bangla.
10. **Links:** select a word, press Ctrl+K and add a `https://` link. Clicking
    it shows the address and opens it in your browser only when you click
    Open.

If any step fails, tell me which one and what you saw.
