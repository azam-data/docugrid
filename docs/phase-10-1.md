# Phase 10 part 1: typing in table cells on the pages

A table on the pages shows a Calc table, so its cells are now edited in
place: click a cell and type, or press `F2` or double-click to edit what it
holds (a formula with its `=`). A small box over the cell takes the typing,
as Excel's cell editor does; `Enter`, `Tab` or a click elsewhere puts it into
Calc, and the table on the pages follows. `Escape` leaves the cell as it
was, `Delete` empties it, `Tab` and `Enter` step from cell to cell, and
`Ctrl+Z` undoes a cell change in Calc. Empty cells now hold a no-break
space (in the PDF too) so they can be clicked.

**How:** the live compile records each cell's text as a run of the table
block (`Slot::Cell`), so clicks and arrows find cells; the new `live_cell`
request gives the Calc cell behind it.

**Not changed:** typing in text; the layout path (one `live_layout` per
change), so no new speed test.

Plan and details: [phase-10-notes.md](phase-10-notes.md). Checks on the
owner's PC: [phase-10-manual-checks.md](phase-10-manual-checks.md).
