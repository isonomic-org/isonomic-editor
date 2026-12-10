# Isonomic Editor: Tables, part 2: read rules, selection, keys and the view

Continues [part 1](tables.md) (B32 to B35); [part 3](tables-formats.md) has formats, paste, compatibility and the build plan, and [part 4](tables-text.md) the text formats.

## B36. Normalization and read rules

**Normalization adds no rule that writes.** A table needs no repair after any merge (B33), so there is nothing for two replicas to fight over. The rules that already exist apply: a table has no children, so a block that ends up under one is lifted out after it; a document that ends with a table gets a paragraph after it. B8's sentence on cell keys is a read rule, below.

**Read rules** decide what the document shows of what the replica holds. They are pure functions of the replica's state, the same on every replica, used alike by `refresh`, the canonical JSON reader and the typed clipboard payload:

1. An entry of `rows` or `cols` that is not an ID in its written form is passed over. An ID that appears again later in the same list counts only at its first place.
2. A cell key that does not name a present row and a present column is ignored. So is a column setting for a column that is not there.
3. A setting that does not fit (a width that is not a number from 2 to 60, an unknown alignment) reads as absent. `header_row` and `header_column` read as any property does (B23).
4. A cell's text is read as any block's text is; an empty text is no cell.
5. A block of type `table` without the lists (its type was set by a damaged or hostile update) reads as an empty table, and is edited like one (B33). A block of another type ignores table objects it carries.
6. A `table` block that carries the property `$table` in the replica reads as an unknown block (B42).

**Limits on load and remote update** (B35). What is left out is decided by order alone, so every replica reads the same bytes alike:

- Rows after the 10,000th in list order, and columns after the 200th, each counted at its first place, are left out of the document with their cells. They stay in the replica and come in as soon as an edit, here or elsewhere, makes room.
- Cells count in document order, then row order, then column order. A filled cell is taken while both its table and the document are under their cell limits; the rest are *held back*: a held-back cell reads as empty, `Table::held_back` says so, and the view marks it. It counts toward neither limit, so the cells read never pass one. Its text stays in the replica. No edit of a held-back cell is accepted, since its offsets would not be the replica's. It comes in when room is made.
- The store keeps a count of filled cells per table and for the document as it reads and re-reads (the snapshot's and the held-back ones, so counting walks no cell), and works out anew which cells are held back only when a count, or the order of rows, columns or blocks, changes while a count is past a limit or cells are held back. A cell cleared in one table can so release a held-back cell in a later one; a keystroke in a filled cell works nothing out.
- A table whose replica holds more than twice `table_cell_objects` (400,000) cell objects is left out of the document, as a block past the ceiling is (B19), and stays in the replica; changes to it cost no full read. Replicas that keep the limit pass it only by working apart for long: each adds at most the difference between 200,000 and the count they last shared.
- A cell whose text or marks another replica took past the cell's limits is held exactly as the replica holds it and flagged; it can be changed in place, cut down or cleared, not grown. Past four times a limit (`Limits::ceiling`) it is held back; past four times the limit on text, its text is not even decoded.
- An atom attribute nested too deep in a cell is left out alone, as in B19, and the table is flagged.
- `Document::over_limit` flags the table block with `table rows` or `table columns` while its replica lists more than the document holds, and `table cells` while cells are held back, a cell is past a cell's limits, or the replica holds `table_cell_objects` cell objects or more.

**Cold opens, measured in step 2b** (`cargo run --release -p editor-store --example table_open`, on a machine where 10,000 paragraphs open in 166 ms against their 150 ms budget): one table of 50,000 filled cells opens in about 450 ms against 150 ms, and four such tables, 200,000 cells, in about 2.2 s against 1 s. Reading every cell's text object from the saved bytes takes about 300 ms of the first; the store adds the rest. Neither budget can be met while every cell is read at open (with eager reading, the limits would have to come down to about 15,000 filled cells per table and 90,000 per document). The limits and budgets stay: before tables ship (step 6), the cells of rows off screen are read later.

## B37. Selection, keys and undo

```rust
pub enum Selection {
    Text { anchor: Position, head: Position },
    Blocks(Vec<BlockId>),
    Cells { table: BlockId, rows: Vec<RowId>, columns: Vec<ColumnId> },   // whole cells
    CellText { table: BlockId, cell: CellKey, anchor: usize, head: usize, affinity: Affinity },   // new
}
```

- **A caret or a range inside a cell** is `CellText`: offsets in the cell's text, in UTF-8 bytes on grapheme boundaries; `affinity` is the head's, the only end that is drawn as a caret. A text selection in a table never leaves its cell, which is why it needs no pair of positions and why `Position` does not change. The view holds its two ends as cell anchors (B33), so remote edits and row moves carry it along.
- **Whole cells** are `Cells`: every cell where a listed row crosses a listed column. The first row and first column listed are the anchor cell's and the last are the head's; the others are in table order. One cell is a `Cells` of one row and one column. A whole row lists every column; a whole column every row.
- **When rows or columns go away** (here or on another replica): a `CellText` whose cell is gone moves to the start of the nearest cell that is left, in the same row if it is still there, else the same column; `Cells` drops the IDs that are gone; a selection left with nothing selects the table as a block.
- **Islands** (B7). A text selection that starts outside a table never ends inside it: extending or dragging across a table takes it whole, and deleting such a selection removes the table with the blocks around it. A selection that starts in a cell and is dragged or extended to another cell becomes `Cells`; dragged out of the table it becomes a block selection of the table and the blocks up to the pointer.
- **Escape** lifts one level: `CellText` to that cell as `Cells`, `Cells` to the table as a block. Enter on a `Cells` selection puts the caret at the end of the head cell.

**Keys with the caret in a cell.** Every key not listed works as in a paragraph (typing, marks, word and line motion, deletion inside the text, links, find).

| Key | Does |
|---|---|
| Tab | Caret to the end of the next cell, in row order then down. In the last cell: appends a row and goes to its first cell (one undo step) |
| Shift-Tab | Caret to the end of the cell before. In the first cell: nothing |
| Enter | Caret to the end of the cell below, same column. In the last row: appends a row when the row has any text or is the only row; when the last row is empty and is not the only row, removes it and puts the caret in the block after the table, in a new paragraph when that block has no text (leaving a container, B8) |
| Shift-Enter | A line break in the cell |
| Left, Right | At the start or end of the cell's text: to the end of the cell before or the start of the next. From the first cell Left goes to the end of the block before the table; from the last cell Right goes to the block after |
| Up, Down | On the cell's first or last visual line: to the cell above or below, at the same horizontal place. From the first row Up goes to the block above the table; from the last row Down goes below |
| Shift with an arrow | Extends inside the cell. Where the caret would leave the cell: the selection becomes `Cells` of this cell and the next one that way; from then on it grows and shrinks the rectangle and stops at the table's edge |
| Backspace at the start, Delete at the end | Nothing: cells never join, and a key never removes a row, a column or the table from inside a cell |
| Select all | The cell's text; again, every cell; again, the document |

**Keys with cells selected.** Arrows move the selection to the neighbouring cell; Backspace and Delete clear the text of the selected cells and leave rows and columns in place (one undo step); typed text replaces the anchor cell's text and leaves the caret there; a mark key toggles the mark over all text of the selected cells in one transaction; copy and cut are in B41. Tab and Shift-Tab go to the next and previous cell.

Commands that act on whole blocks (turn into, indent, move, tunes) do nothing while the selection is in a table: Escape, twice, selects the table as a block for them.

**Keys around a table.** Right at the end of the block before goes to the start of the first cell, Left at the start of the block after to the end of the last cell, Down and Up into the first and last row at the caret's horizontal place. Backspace at the start of the block after a table selects the table as a block, as before any block without text. Tab indents nothing inside a table. A compact editor (B11) offers no table; one pasted there becomes a paragraph per row, its cells joined by tabs.

**Undo.** Each of these is one step: inserting a table; adding rows or columns (also by Tab or Enter); removing the selected rows or columns; a row or column move, by key, menu or drag; one drag of a column border (the widths written on the way are grouped, B26); setting an alignment or a header; clearing cells; a paste into cells; a mark over cells. Typing in a cell is a typing run like any other; moving to another cell ends the run. Undo restores the selection the step started from, also a `CellText` or `Cells`. Undo is local (B5): it takes back this actor's step and keeps what others typed since, including text typed elsewhere into a row whose removal is undone.

## B38. The view

**A table is an island that is drawn as many rows.** To the selection a table is one unit (B37). To the row index (B9) it is one flat row per table row, so the index that already virtualizes 50,000 blocks virtualizes 10,000 table rows with no second mechanism: it measures only the table rows about to be shown, keeps the scroll position as a row and a distance into it, and updates one row in O(log n) when a cell grows. A flat row is now a block, or a block and one of its table rows. An empty table is one flat row that offers to add a row and a column. B9's sentence that a table is a single row is changed to this.

- **Listing rows.** The rows of a table are listed again only when `Changes::rows` names it or the table is added, removed or moved; typing in a cell lists nothing. The block handle, the block selection's halo and the frame of a container the table sits in join across the table's rows as they do across a block and its children.
- **Cells are text leaves.** Each cell that is drawn is a leaf of the text seam with its own 64-bit leaf key, which the view gives out per cell and keeps while the cell is in its cache. Caret, selection background, marks, links, inline atoms, find hits, remote carets and decorations are drawn in a cell as in a paragraph, by the same code. An empty cell is a leaf with no text, so a click puts a caret in it; nothing is written to the document until text is typed.
- **Input methods.** A composition is confined to one leaf (B10), here one cell. It reports its bounds from the cell's geometry, is one undo step, and is held by a cell anchor, so a row inserted above on another replica moves it along. A composition whose cell leaves the table ends with nothing marked.
- **Projection cache.** A cell's node is cached by table, cell key and the cell's revision; a table row's by the row's revision, the column list and the widths. A keystroke in a cell bumps the table block's revision too; that revision never invalidates the table's rows or cells. Its flat rows are compared by row revision and its cells by cell revision, and the frame's cache is keyed per row and per cell, not per block. So a keystroke in a cell projects one leaf and lists no rows, whatever the table's size. A remote keystroke does the same.
- **Column widths.** A column with a `width` is that wide. The columns without one share what is left of the row's width equally, and are never narrower than the default column width, a token. When the columns together are wider than the row, the table scrolls sideways. Each column's place is the sum of the widths before it, so finding the columns in view is one pass over at most 200 numbers and needs no measuring.
- **Scrolling a wide table.** One sideways offset per table, shared by its rows; it is the view's, not the document's (not saved, synced or undone). It follows a horizontal wheel or swipe over the table, the caret when it moves to a cell out of view, and a scrollbar drawn along the bottom of the part of the table in view. The vertical scroll stays the editor's one scroll handle (B9). Row grips stay at the left edge while the table scrolls sideways.
- **Only the cells in view are built.** A table row in view builds the cells of the columns that cross the visible width, plus one column of overscan each side. At 10,000 by 200 a frame builds about (rows in view) × (columns in view) cells.
- **Row height** is that of the row's tallest cell at its column's width, with a minimum of one line. The view keeps each cell's measured height by cell revision and width, so scrolling sideways measures nothing twice. A cell that has not been built yet counts as one line until it is; a row can therefore grow when a tall cell first scrolls into view, and the row index keeps the first row in view where it is, as it does for any row whose height settles. M3 accepts this; measuring the unbuilt cells of rows in view at idle is the way to remove it later.
- **Header row and column** are drawn in the header text style on a header fill, both tokens. They are edited like any cell. Keeping the header row in view while a long table scrolls is not in M3.
- **Held-back and flagged cells** (B35) are drawn with a muted mark; a held-back cell takes no caret.
- **Borders, padding, fills, grip sizes and the durations of their fades** are tokens (rule 7).
- **Read-only and preview** editors draw tables, select text and cells, copy, and show no grips, bars or menus.
- **Accessibility.** The table's rows carry the roles table, row and cell, with the row and column numbers, the table's size, and header cells named as such; a cell's name is its text. Moves of rows and columns are announced like block moves (B15).

**Budgets** (B16), enforced as counters:

| Measure | Budget |
|---|---|
| Leaves projected per keystroke in a cell, 10,000-row table | 1 |
| Table rows listed per keystroke | 0 |
| Cells built in a frame of a 10,000 × 200 table | At most (rows in view + overscan) × (columns in view + 2) |
| Cells measured while scrolling sideways over rows already measured | 0 for cells already built once |
| A row inserted in a 10,000-row table | Rows listed again for that table only; one row measured |
| A remote update that changes one cell | 1 text read by the store, 1 leaf projected |

## B39. Grips, menus and commands

**Grips** (B11). A row grip sits at the left edge of each row and a column grip above each column; one shows for the row and column under the pointer, and for those of the caret's cell. Column grips are drawn over the top edge of the table, or of the viewport when the table's top has scrolled out. The table's block handle sits beside its first row, as for any block.

- A press on a grip selects its row or column (`Cells`); with Shift it extends from the selected ones.
- Moving a quarter of a rem makes it a drag: the selected rows or columns move, a line shows where they will land, the view scrolls at its edges, Escape cancels, and the drop is one transaction of `MoveRow` or `MoveColumn` and one undo step. Rows drop only among rows of the same table and columns among its columns.
- Letting go without moving opens the row or column menu (as the block handle does, B10).
- **Add bars.** A bar under the last row appends a row and one right of the last column appends a column; they show when the pointer is over the table.
- **Column borders.** Dragging the border between two columns sets the width of the column on its left, held to 2 to 60; a double click clears the width. One undo step per drag.

**Menus.** All rows are `MenuItem`s that run a registered command with the table as the target (B24, B26); Up, Down and Enter work as in the block menu.

| Menu | Rows |
|---|---|
| Row | Insert above, insert below, move up, move down, duplicate, clear, delete |
| Column | Insert left, insert right, move left, move right, align left, center, right (checked), duplicate, clear, delete |
| Block menu of the table | Header row and header column (switches), then the standard rows: background, duplicate, copy link, delete. No turn-into rows |
| Insert menu | Table: a new block of three rows and three columns, a header row, the caret in the first cell; in place of the block typed in when that is otherwise empty, of any type, as the menu does for a divider (`table_insert` replaces only an empty paragraph) |

**Commands.** The table's commands are `BlockCommand`s of the standard set (B26): pure functions of the snapshot, the selection, the target and their arguments to an `Edit`. Standard names have no dot; every editor's command set holds them (B26). Arguments are one map; IDs are 32 hex digits; a command with no `rows` or `columns` argument acts on those of the selection. With no `at`, the first selected row or column is taken for `before` and the last for `after` (the default side); `count` is 1. In a table with no rows, or no columns, the new ones are the first, as the view offers for an empty table (B38). `table_set_column` with no `column` sets every selected column; `table_clear` without one of `rows` and `columns` takes the selection's, or all when the selection is not in the table. The table is the command's target, else the selection's.

| Command | Arguments | Does |
|---|---|---|
| `table_insert` | `rows`, `columns`, `header_row` | Inserts a table after the caret's block, or in place of an empty paragraph |
| `table_insert_rows` | `at` (a row), `side` (`before`, `after`), `count` | New empty rows |
| `table_insert_columns` | `at`, `side`, `count` | New columns, with the alignment of `at` and no width |
| `table_remove_rows`, `table_remove_columns` | `rows` or `columns` | Removes them; removes the table when none would be left |
| `table_move_rows`, `table_move_columns` | `rows` or `columns`, `to` (an index among the others) or `by` (-1, 1, from the first of them) | Moves them together, keeping their order |
| `table_duplicate_rows`, `table_duplicate_columns` | `rows` or `columns` | Copies with new IDs, after the last of them |
| `table_clear` | `rows`, `columns` | Empties the cells where they cross |
| `table_set_column` | `column`, `width`, `align` (null clears) | Column settings, one `SetColumn` for each given |
| `table_next_cell`, `table_previous_cell`, `table_cell_below` | none | The moves of Tab, Shift-Tab and Enter, with the rows they add or remove |

An app runs them with `editor.run(Command::Custom { name, args }, cx)` or writes its own with the table methods of `Edit` (B34). A move of Tab, Shift-Tab or Enter that adds or removes no row is an edit that only selects: `Command::Custom` moves the selection and makes no undo step (B26). The header switches are `set_prop`. Every command returns `None`, and changes nothing, when its target is not a table, an ID is not in the table, or the result would pass a limit.

**The spec.** `TableSpec` is a `BlockSpec` of the standard set (B23): the schema of B32, one insert-menu row, no input rule, no migration, and `forms` for the readable Markdown, HTML and plain text of B40. Its view is the editor's own: a `BlockView` draws one row (B24), and a table is many.
