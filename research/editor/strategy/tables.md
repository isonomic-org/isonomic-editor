# Strategy: Tables

## What it is

A simple table as one block: rows, columns and cells of rich inline text, with cell selection, grips, resize, and copy and paste of ranges. Features: [features/tables.md](../features/tables.md). The grid engine is a different block and is not this.

## Where we stand

Not built (M3). The model has `RowId`, `ColumnId` and `Selection::Cells` (TBL-01, TBL-13). Everything below is design.

## Design

1. **Order and content are separate.** The table block holds an ordered list of row IDs, an ordered list of column IDs, and a map of cells keyed by (row ID, column ID). Reason: inserting, moving or deleting a row or column edits one list. A row insert on one replica and a column insert on another merge to a full rectangle with no repair step, because a missing cell is an empty cell (B4).
2. **The two order lists are movable lists created with the block.** They are sub-objects made in the operation that creates the table (rule 6). A move is a move, not delete and insert, so a cell typed concurrently in a moved row stays with it.
3. **A cell's text is the one lazily created object, and it is created as a mergeable one.** Two replicas typing first into the same empty cell must end with one text holding both insertions. The key is derived from the row and column IDs, so both replicas address the same object. If the replication library cannot guarantee this, the fallback is to create all cells with the row or column, bounded by the size limit; decide by a spike before M3 starts.
4. **Row and column IDs are generated like block IDs and never reused.** `Selection::Cells` holds IDs, so a selection survives a concurrent reorder.
5. **Deleting a row or column removes its ID from the order list only.** Cell entries that name it are ignored, not removed (B8). Reason: removal would be a second edit that can conflict with a concurrent undo of the delete; ignoring is free and deterministic. Compaction may drop them later.
6. **Column settings live in a map keyed by column ID** on the block: width, alignment, header. Header row is a block prop. Last writer wins per key.
7. **No merged cells and no blocks in cells at M3.** The specification says a cell is inline text. Spans are what force the repair pass in the reference editors. Revisit after M4 if the importer needs them.
8. **Primitive operations stay the whole set.** Table edits are expressed with new primitives added once: insert, remove and move in a block's named list; replace text and add or remove mark with a cell address. Commands compose them; all go through `Store::apply` (rule 5).
9. **Positions inside cells.** `Position` gains an optional cell address (row ID, column ID); offsets remain UTF-8 bytes on grapheme boundaries (rule 7). Anchors resolve through the store as for block text.
10. **The table is an island.** One row in the flat row list; it lays out its own cells and reports each cell's leaf geometry to the view. A text selection that starts outside and crosses it selects the table whole as a block. One that starts in a cell and leaves the cell becomes a cell selection (B7).
11. **Keys.** Tab and Shift-Tab move to the next and previous cell and select its content; Tab in the last cell appends a row. Arrows at a cell's edge go to the neighbor; Up and Down keep the column and the horizontal aim. Enter inserts a line break in the cell (to confirm); Command-Enter goes to the cell below. Backspace on a cell selection clears text; on a selection of all cells it deletes the table.
12. **Grips are chrome.** A grip on the hovered row and column opens a menu (insert, duplicate, delete, header, align) and drags to move with a drop line. Edge buttons add a row or column. Resizing a column is view state while dragging and one transaction on release.
13. **Clipboard.** A cell selection copies as tab-separated text, a Markdown pipe table and the typed payload. Pasting a range into a cell fills from that cell and grows the table within limits. Pasting tabular text outside a table makes a table.
14. **Limits.** 10,000 rows and 200 columns, enforced on load, paste, import and remote update (rule 9). Over the limit, extra rows and columns are not drawn and are kept in the bytes; a paste is clipped.
15. **Virtualized inside.** A table draws only the rows of its own that intersect the viewport, and measures row heights like the outer list, so a 10,000-row table costs what its visible part costs.

## What we take from the references

See [references/tables.md](../references/tables.md).

- The tree-shaped table needs a rectangular map cache and a fix-up pass after every transaction, and under sync it produces ragged rows. Keyed cells remove both.
- Cell selection as anchor cell and head cell, drawn as a rectangle, with row and column selection as special cases.
- The list of commands and key cases is long and well known; copy the list, not the code.
- Resize is view state during the drag.
- Deleting the table when every cell is selected and Backspace is pressed is expected.
- Tables pasted from spreadsheets need cleaning; that belongs to the HTML importer (R5).

## Order of work

1. Spike: mergeable lazy cell text in the store; convergence fuzz with two and three replicas (M3, first).
2. Model, primitives, JSON, limits, normalization rule for stale keys (M3).
3. Headless commands: insert, delete, move, duplicate rows and columns; cell text edits; cell selection (M3).
4. Island row in the view with cell leaves, caret and IME inside cells (M3).
5. Keys, cell selection painting, island selection rule (M3).
6. Grips, edge buttons, resize (M3).
7. Markdown pipe tables, HTML export, clipboard ranges (M3).
8. Table convergence fuzzing green: the M3 exit criterion.
9. Roles for assistive technology (M6).

## Open questions

- Enter in a cell: line break, or move down as in a spreadsheet?
- Can the replication library create a mergeable text under a derived key? If not, decision 3's fallback applies.
- Should undo of "delete row" restore the cell text? It does for free under decision 5.
- Does find and replace search cells in row order or column order? Proposed: row order.
- Is a per-cell background a tune or a cell attribute?
