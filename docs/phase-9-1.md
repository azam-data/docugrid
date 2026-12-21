# Phase 9 part 1: typing and deleting on the pages

Letters, `Backspace`, `Delete` and typing over a selection now work on
the pages, in a paragraph's or heading's text.

**How:** the page editor edits the classic editor's document (kept
hidden), so each key reaches the app core, the undo history and the pages
the same way a classic edit does. Once the pages are laid out with every
key typed so far, the caret is placed where the edit left it: the new
`live_place` request finds a place in the document (block and offset) on
the pages. Keys that can't be typed on the pages yet (Enter, an input
method, lists, tables and captions) carry the caret over to the classic
editor at the same place, as before.

**Not changed:** the layout itself (each key is one `live_layout`, as in
Phase 8), so no new speed test.

Details and the rest of the phase's plan: [phase-9-notes.md](phase-9-notes.md).
Checks on the owner's PC: [phase-9-manual-checks.md](phase-9-manual-checks.md).
