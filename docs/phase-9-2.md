# Phase 9 part 2: Enter, empty lines, undo, cut and paste on the pages

`Enter`, `Shift+Enter`, `Ctrl+Z`, `Ctrl+Y` (and `Ctrl+Shift+Z`),
`Ctrl+X` (and `Shift+Delete`) and `Ctrl+V` now work on the pages.

**Empty lines:** an empty paragraph or heading, or a paragraph whose last
line is empty (after `Shift+Enter`), holds an invisible no-break space so that it
takes a line, on the pages and in the PDF alike (before, the PDF left
empty paragraphs out). In the page layout it is a place of no length where
the caret can stand.

**Clicks** go to the nearest line first, then the nearest letter on it,
so a click to the right of a short or empty line stays on that line.

**Undo and redo** are the report's own (as in the classic editor); on the
pages the caret goes to the end of what changed.

**Not changed:** the layout per key, so no new speed test.

Details: [phase-9-notes.md](phase-9-notes.md). Checks on the owner's PC:
[phase-9-manual-checks.md](phase-9-manual-checks.md).
