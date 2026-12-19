# DocuGrid

A Windows desktop app for building corporate reports, from data to a
finished, accessible PDF. Write in English, Bangla and Arabic; add tables
that calculate, charts that follow their numbers, and data from CSV, Excel
and Parquet files; export PDF/A and PDF/UA files that print and archive
well. Files (`.dgd`) can be protected with a passphrase, and the data and
layout engines run in a sandbox with no network.

## Download

Get `DocuGrid-<version>-portable-win64.zip` from the
[Releases](../../releases) page, check it against its `.sha256` file, unzip
it anywhere and run `docugrid.exe`. Nothing is installed. You need Windows
10 or 11 (64-bit) with the WebView2 Runtime, which most PCs already have.

The programs are not code-signed yet, so Windows SmartScreen may warn the
first time: click **More info**, then **Run anyway**.

## Learn it

- **In the app:** press F1 for the guide (23 pages), or open
  `DocuGrid User Guide.pdf` in the folder.
- **Templates:** click **From template** to start a letter, memo or report.
  `templates/TEMPLATE-GUIDE.md` explains how to write your own, by hand or
  with an AI model.
- **Agents and scripts:** `dgd.exe` offers every command without a window,
  and as a local tool server for AI apps (MCP). Run `dgd --help`.
- **What's in this release, and its known limits:**
  [packaging/RELEASE-NOTES.md](packaging/RELEASE-NOTES.md).

## Licence

MIT ([LICENSE](LICENSE)). The software DocuGrid is built with is listed in
`THIRD-PARTY-NOTICES.txt` in the download; the spellcheck dictionaries have
their own licences.

## For developers

DocuGrid is built in Rust with Tauri 2 (WebView2) and Typst, following the
*DocuGrid Master Technical Blueprint v2.2*, one pull request per part.

- What was built in each phase, with decisions, limits and Windows test
  steps: the `docs/phase-*.md` files, starting with
  [docs/phase-0.md](docs/phase-0.md).
- What is left, and what waits for later versions:
  [docs/roadmap.md](docs/roadmap.md).
- The full test before a release: [docs/release-checklist.md](docs/release-checklist.md).
- Making a release: push a tag `v<version>` that matches the version in
  `apps/desktop/tauri.conf.json`. CI runs every check and makes a draft
  release with the portable zip; publish it from the Releases page.
