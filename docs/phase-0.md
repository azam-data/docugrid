# Phase 0: Foundation & Multilingual Spike

Blueprint v2.2, Phase 0. This phase proves the two riskiest foundations before
any vault or editor code is written:

1. Typst can produce **tagged PDF/A-2a + PDF/UA-1** with **Bangla** and
   **Arabic (RTL)** text whose copied/extracted text is correct.
2. A **locked-down Tauri 2 shell** builds and runs on Windows with a strict CSP
   and a single allow-listed IPC command.

## What is in the repository

| Path | Purpose |
|---|---|
| `Cargo.toml`, `rust-toolchain.toml` | Workspace, Rust 1.97.0 pinned, edition 2024, strict lints |
| `deny.toml`, `.cargo/audit.toml` | Licence, source, ban and RustSec advisory policy |
| `crates/docugrid-typeset` | Sandboxed Typst world, bundled Noto fonts, PDF export, tagged-text read-back |
| `vendor/typst-layout` | Typst 0.15.1 layout crate with one small fix (see below) |
| `apps/desktop` | Tauri 2 shell (`docugrid.exe`) and its static UI |
| `.github/workflows/ci.yml` | Windows build/tests + supply-chain checks |

## Versions checked (2026-12-12)

| Blueprint | Pinned | Note |
|---|---|---|
| Typst 0.15.1 | 0.15.1 | Exists and is the latest release. |
| Tauri 2.12+ | 2.13.0 | Latest 2.x. Tauri 3.0 is alpha only, so not used. |
| Rust stable | 1.97.0 | Pinned for reproducible builds. |

## Typst finding and patch

With unpatched Typst 0.15.1, Bangla and Arabic **looked** right but copying
text out of the PDF doubled characters (for example `التتققريير`,
`প্রপ্রতিবেদন`). `pdftotext` showed the same fault, so it was in the PDF, not
in our reader. Cause: `typst-layout` split one shaped cluster into two text
runs when its glyphs had different vertical offsets (common in Bangla
conjuncts and Arabic marks), and each run carried the cluster's full text.

`vendor/typst-layout` is the crates.io release with a ~10-line change in
`src/inline/shaping.rs` that keeps a cluster in one run and moves the vertical
offset onto each glyph. The rendered pages are pixel-identical to the
unpatched output (checked with `pdftoppm` at 110 dpi), and the read-back is now
exact. Details and the diff are in `vendor/typst-layout/DOCUGRID-PATCH.md`.
This should be reported upstream; the patch is removed once Typst ships a fix.

## Security decisions in the shell

- CSP exactly as the blueprint states, including `connect-src 'none'`.
  Tauri's custom-protocol IPC is blocked by that rule, so Tauri falls back to
  its `postMessage` channel. This works, but **must be confirmed on Windows**
  (checklist item 2).
- `freezePrototype`, no dev CSP, asset CSP modification not disabled.
- The window is built in Rust (`create: false`) so navigation, new windows,
  downloads and permission prompts are all denied in code.
- Only one command (`app_info`) is exposed, via the `allow-app-info`
  capability. Tests fail if the config or UI weakens any of this.
- No remote code, inline scripts, inline styles or `innerHTML` in the UI.

## Licence notes

Allowed: MIT, Apache-2.0, BSD-3-Clause (blueprint) plus Unicode-3.0.
Per-crate exceptions, each explained in `deny.toml`:

- **MPL-2.0**: `cssparser`, `cssparser-macros`, `dtoa-short`, `selectors`
  (via Tauri), `option-ext`. File-level copyleft: fine to use unmodified.
- **BSD-2-Clause**, **Zlib**, **0BSD/CC0**: permissive.
- **Apache-2.0 WITH LLVM-exception**: `ar_archive_writer`, build-time only.
- **Fonts**: Noto Sans, Noto Sans Bengali, Noto Naskh Arabic under SIL OFL 1.1
  (`crates/docugrid-typeset/fonts/OFL.txt`).
- **resvg (MPL-2.0)**, mozjpeg, spellbook and Bangla Hunspell are **not** in
  Phase 0; they get checked when the phase that adds them lands.

## Advisory exceptions

`quick-xml 0.38.4` (RUSTSEC-2026-0194, RUSTSEC-2026-0195) comes only through
`citationberg 0.7.0`, which Typst uses for CSL bibliography styles. There is no
fixed release yet. It is not reachable with untrusted input: the sandbox
refuses all file reads and documents never supply raw Typst markup. Phase 3's
AST compiler must not emit `bibliography` with a custom style. Revisit when
citationberg updates.

## Windows gate checklist (on your PC)

Download the `docugrid-phase0-windows-unsigned` artifact from the pull
request's CI run. It holds `docugrid.exe` and
`docugrid-phase0-multilingual.pdf`. The exe is unsigned, so SmartScreen may
warn; choose "More info" then "Run anyway".

1. **Launch**: `docugrid.exe` opens as a normal (non-admin) user on your
   Windows 10/11 PC. WebView2 is already part of Windows 11.
2. **IPC under strict CSP**: the status bar at the bottom says
   **"Secure core connected"** and shows version 0.0.1.
3. **Lockdown**: right-click shows no "Inspect"; F12 and Ctrl+Shift+I do
   nothing; Ctrl+P, Ctrl+S, dragging a file or link onto the window do not
   open anything new.
4. **Shell**: the four left-rail workspaces switch; the "Dark Chrome" toggle
   switches light/dark while the page stays white; check at 100%, 125% and
   150% display scaling.
5. **Bangla typing (IME)**: not wired into an editor yet (Phase 4). For now,
   confirm Bangla and Arabic letters in the PDF below look right.
6. **PDF**: open `docugrid-phase0-multilingual.pdf` in Edge and in Acrobat
   Reader. Bangla conjuncts (ক্ষ জ্ঞ ত্র শ্র স্ত্র ন্দ্র) and vowel signs
   (কি কী কে কৈ কো কৌ) look correct; Arabic reads right to left.
7. **Copy text**: select a Bangla and an Arabic line, paste into Notepad: no
   doubled letters, Arabic in correct order.
8. **Accessibility**: Acrobat > View > Zoom > Reflow keeps reading order;
   File > Properties shows the title "DocuGrid Phase 0 multilingual spike".
9. **Optional**: run veraPDF on the PDF with the PDF/A-2A and PDF/UA-1 profiles.

## How to run locally

```
cargo test --workspace
cargo run -p docugrid-typeset --example render_fixture -- out.pdf
cargo run -p docugrid-desktop
cargo deny check
```
