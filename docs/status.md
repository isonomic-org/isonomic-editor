# Status

Newest first.

Earlier entries: [`status-2026-12-10-rc9.md`](status-2026-12-10-rc9.md), [`status-2026-12-09-media.md`](status-2026-12-09-media.md), [`status-2026-12-09-tables.md`](status-2026-12-09-tables.md), [`status-2026-12-09-rc8.md`](status-2026-12-09-rc8.md), [`status-2026-12-09-rc7.md`](status-2026-12-09-rc7.md), [`status-2026-12-09-m4.md`](status-2026-12-09-m4.md), [`status-2026-12-09-rc6.md`](status-2026-12-09-rc6.md), [`status-2026-12-09-rc5.md`](status-2026-12-09-rc5.md), [`status-2026-12-09-rc4.md`](status-2026-12-09-rc4.md), [`status-2026-12-09-rc3.md`](status-2026-12-09-rc3.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-04.md`](status-2026-12-04.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).

## 2026-12-10: Tables, selecting cells (step 9)

- A drag from a cell selects its text while it stays in the cell, the cells from there to the one under the pointer once it reaches another, and the table and the blocks up to the pointer once it leaves the table; back in the first cell it is a text selection again. A Shift-click grows the selection to the cell clicked; a double click in a cell selects the word there, a triple click the cell's text.
- Shift with an arrow, a word move, Home and End grow a cell's text; where the caret would leave the cell they select this cell and the next one that way, and then grow and shrink the rectangle, stopping at the table's edge. Home and End go to the edges of the caret's line in a cell, where before they did nothing.
- A text selection that starts outside a table, by Shift with an arrow or a drag onto a cell, ends past the table and takes it whole (`editor_commands::text_over_table`); deleting it removes the table with the text around it.
- With cells selected, typing through the platform's input replaces the anchor cell's text, as typed keys did. Escape, clearing, marks, Tab and Enter over selected cells are tested in the view, each one undo step where it edits.
- Selected cells, and every cell of a table a text or block selection takes whole, are drawn on the selection fill (`EditorView::cell_shown_selected`). Selected cells keep their place through another replica's row moves; rows and columns removed there leave the selection, and with none left the table is selected as a block.
- Tests: `crates/editor-gpui/tests/tables/selection.rs` and `pointer.rs`, and the helpers in `crates/editor-commands/tests/tables/around.rs`. Spec: B37 now says what a Shift-click and a drag back into the first cell do.
