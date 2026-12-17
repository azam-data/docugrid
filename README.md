# DocuGrid (`.dgd`)

A security-first Windows desktop app for building corporate reports: data ingestion,
Excel-grade calculation tables, multilingual (Latin, Bangla, Arabic) long-report
typesetting, live vector charts and auditable PDF export.

Built in Rust with Tauri 2 (WebView2), following the *DocuGrid Master Technical
Blueprint v2.2*. Work lands phase by phase (Phase 0 to Phase 6), one pull request per
phase; see the repository milestones.

Phase 0 notes, version checks and the Windows test checklist: [docs/phase-0.md](docs/phase-0.md).
Phase 1 (vault, encryption, document model) notes, file format and Windows checklist: [docs/phase-1.md](docs/phase-1.md).
Phase 2 (sandboxed DuckDB data engine, IronCalc calc tables) notes, decisions and Windows checklist: [docs/phase-2.md](docs/phase-2.md).
Phase 3 (render engines: Typst compiler, charts, images, math, spellcheck) notes, licences and Windows checklist: [docs/phase-3.md](docs/phase-3.md).
Phase 4 (desktop UI: four workspaces, formatting layers, Chart Creator, Applied Steps, Trust and encryption screens) notes and Windows checklist: [docs/phase-4.md](docs/phase-4.md).
Phase 5, part 1 (switchable PDF layers, editable Word copy) notes and Windows checklist: [docs/phase-5.md](docs/phase-5.md).
Phase 5, part 2a (sign-back engine and the `signback` command-line tool) notes, limits and Windows checklist: [docs/phase-5-2a.md](docs/phase-5-2a.md).
Phase 5, part 2b (Smart Sign-Back Review Studio in Publish) notes, limits and Windows checklist: [docs/phase-5-2b.md](docs/phase-5-2b.md).
What is left before v1.0, in order, including the must-haves before release: [docs/roadmap.md](docs/roadmap.md).
