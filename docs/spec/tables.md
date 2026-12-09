# Isonomic Editor: Tables, part 1: model, store, operations, limits, selection and keys

This part and [part 2](tables-view.md) are the design of the table block of milestone M3. They fill in the Tables paragraph of B4, the islands of B7 and B9 and the table row of B19; where the sketches there differ, these parts hold. Nothing here is built yet; B44 is the order to build it in.

**The shape in one paragraph.** A table is one block of the standard type `table`. It holds an ordered list of row IDs, an ordered list of column IDs, a few settings per column, and the text of its cells, keyed by row ID and column ID. Rows and columns are not blocks and a cell holds one inline text, never blocks: the table stays a simple table (B18). Adding, moving or removing a row or a column edits one list and touches no cell, so edits to rows, columns and cells made at once on different replicas merge without any repair. A cell's text is created the first time anyone types in it, as an object two replicas find under the same key, so two people who start the same cell at once both keep their text.

## B32. The table in the model

```rust
// editor-model
pub struct RowId(pub u128);                    // was 64 bits; never exposed before
pub struct ColumnId(pub u128);
pub struct CellKey { pub row: RowId, pub column: ColumnId }

pub enum Content { Inline(InlineText), Plain(String), None, Table(Arc<Table>) }

pub struct Table { /* opaque; read through methods */ }
impl Table {
    pub fn rows(&self) -> &[RowId];                      // in order
    pub fn columns(&self) -> &[Column];                  // in order
    pub fn cell(&self, key: CellKey) -> Option<&InlineText>;   // None: an empty cell
    pub fn revision(&self, key: CellKey) -> u64;         // changes when the cell's text does
    pub fn row_revision(&self, row: RowId) -> u64;       // changes when any of its cells does
    pub fn filled(&self) -> usize;                       // cells whose text is not empty
    pub fn held_back(&self, key: CellKey) -> bool;       // B35
}
pub struct Column { pub id: ColumnId, pub width: Option<f64>, pub align: Option<Align> }
pub enum Align { Left, Center, Right }
```

- **IDs.** Row and column IDs come from the same source as block IDs (`IdSource`), so they are unique in the document, stable, and never reused. They are written as 32 hex digits, like a block ID. A row keeps its ID when it moves, and through copy within a document; a pasted table keeps its row and column IDs (they only need to be unique inside their table) and gets a new block ID.
- **Cells.** A cell is `InlineText`: text, marks and inline atoms, with the invariants of B4. A line break inside a cell is a character of its text, as in a paragraph. A cell that has no text object and one whose text is empty are the same cell: empty.
- **Column settings.** `width` is in multiples of the root text size, from 2 to 60, so it follows the text size; absent means the view decides (B38). `align` is how the column's cells are aligned; absent follows the text direction. A stored value that does not fit reads as absent (reading is total, B23).
- **Headers are properties of the table,** not of a row or a column: `header_row` (`Bool`, default `true`) and `header_column` (`Bool`, default `false`). The header is whichever row is first and whichever column is first, so moving a row to the top makes it the header, as in every text form of a table. They are ordinary properties: `SetProp`, last writer wins.
- **Schema.** `ContentKind` gains `Table`. The table's schema is `{ kind: table, content: Table, children: None, props: [header_row, header_column], tunes: Only([background]) }`. Only the standard set may declare `ContentKind::Table`; `Extensions::build` refuses it for an app's type (B23: blocks that lay out their own content are not in 1.x).
- **An empty table** (no rows, or no columns) is a valid document state: concurrent removals can produce it and nothing repairs it. The view draws it as one row that offers to add a row and a column (B38). The commands never make one: removing the last row or the last column removes the table block.
- **Snapshots.** `Table` sits behind an `Arc` and keeps its cells in shared pieces, as the node table of a document does, so a snapshot after a keystroke in a table of 50,000 filled cells copies one piece. A change in a cell bumps that cell's revision, its row's, the table block's and the block's ancestors'.
- **Reading other content.** For a table, `Content::text()` is empty and `has_text()` is false: every command that works on a block's own text leaves a table alone, and code that knows nothing of tables treats one as a block without text.
- **The stable surface.** `Content` and `Selection` each gain a case (B37). `docs/api.md` already says enums may; step 1 marks both `#[non_exhaustive]`. `Position` and `Block` keep their fields. `RowId`, `ColumnId`, `CellKey`, `Table`, `Column` and `Align` are added to the `model` re-exports.

## B33. The replicated form, and why it merges

All of this is inside `editor-store`. A table block is a tree node like any block; its map holds, beside `id`, `kind`, the (unused, empty) text object and the prefixed properties and tunes:

| Key | Object | Holds |
|---|---|---|
| `rows` | A movable list | Row IDs, as text |
| `cols` | A movable list | Column IDs, as text |
| `cells` | A map | Under the key `<row>:<column>`, a text object |
| `col:<column>:width`, `col:<column>:align` | Plain values on the block's own map | Column settings, last writer wins per key, like properties (B5) |

- **Created with the block.** `rows`, `cols` and `cells` are created in the operation that inserts the block, with its first rows, columns and cell texts (rule 12). They stay with the block whatever its type becomes; a block that is not a `table` does not read them.
- **Cells are created lazily, as mergeable objects.** The first edit of a cell asks the `cells` map for the text object under the cell's key in the form the replication library derives from the map and the key alone, not from the operation that asked. Two replicas that fill the same empty cell at once get the same object, and their text merges as text typed into one paragraph does. This is the one lazy creation rule 12 allows.
- **A cell is never taken out.** Clearing a cell deletes its text and keeps the object. Removing a row or a column leaves its cells in the map. A cell key that names a row or column no longer in its list is ignored when the document is read (B36) and is not written to any format.

**Why no repair is needed.** Each kind of edit touches exactly one object, and no object's validity depends on another's:

| Concurrent edits | Result |
|---|---|
| A row inserted here, a column inserted there | Both lists grow. The cell where they cross has no object: an empty cell. Nothing has to be filled in |
| A row removed here, text typed in one of its cells there | The row leaves the list; the text arrives in an object nothing reads. If the removal is undone, the row comes back with that text |
| A column removed here, a row inserted there | The new row never had a cell in that column to remove |
| The same row moved to two places | A movable list keeps one element per row, so it ends in one of the two places, the same on every replica, and is never doubled |
| A row moved here, removed there | One outcome, chosen by the list, the same on every replica; either way its cells need no change |
| The same row removed on both | Removed once |
| The same empty cell filled on both | One object; both texts are in it |
| A width set on both | Last writer wins for that key |
| A row moved here, a column moved there | Independent lists |

Rows held as lists of cells would not have these properties: a column inserted while a row is inserted leaves the new row one cell short, and something would have to repair it on every replica without two replicas' repairs colliding.

- **Undo** is the store's own (B5): a step's changes to the lists, settings and cell texts are taken back and nothing else. Undoing a removal puts the element back in its list; the cells were never gone.
- **Reading.** `refresh` reads a table's lists and the cells of its present rows and columns. After a transaction or a merge it re-reads only the lists, settings and cells the change named, so a remote keystroke in one cell reads one text.
- **Anchors.** An anchor may name a cell: block ID and cell key, then as today. `Anchor::encode` writes such an anchor as version 2: version byte `2`; block ID (16 bytes); row ID (16); column ID (16); then the fields of version 1 from the affinity on. Anchors in a block's own text are still written as version 1. A reader that knows only version 1 gives `None` for version 2, as for any other version. A cell anchor whose row or column has left its list resolves to `None`; it resolves again if the row comes back.

## B34. Operations

Today's nine operations (B5) stay. Six are added, two existing ones extend, and nothing else may change a table:

```rust
pub enum Op {
    // ... the nine of today, with these two changes:
    // InsertBlock: BlockDraft gains `table: Option<TableDraft>`
    // ReplaceText, AddMark, RemoveMark: gain `cell: Option<CellKey>`; None is the block's own text

    InsertRow    { table: BlockId, index: usize, row: RowId },
    RemoveRow    { table: BlockId, row: RowId },
    MoveRow      { table: BlockId, row: RowId, index: usize },   // index counted after the row has left
    InsertColumn { table: BlockId, index: usize, column: Column },
    RemoveColumn { table: BlockId, column: ColumnId },
    MoveColumn   { table: BlockId, column: ColumnId, index: usize },
}
pub struct TableDraft { pub rows: Vec<RowId>, pub columns: Vec<Column>, pub cells: Vec<(CellKey, InlineText)> }
```

- **Column settings** need no operation of their own: `SetProp { id: table, key: "col:<column>:width" | "col:<column>:align", value }`. The model routes a key of that shape on a table to the column, and the store writes it under the same key. A key that names no column of the table is refused locally.
- **Cell text.** `ReplaceText { id: table, cell: Some(key), range, with }` edits a cell; the store creates the cell's object on the first one. Ranges are UTF-8 bytes on grapheme boundaries of the cell's text. `AddMark` and `RemoveMark` likewise.
- **What the model refuses,** whole and unchanged, as for any operation: a table that is not there or is not a `table`; a row or column ID that is not in the list (remove, move, cell text), or is already in it (insert); an index past the end; a range off a boundary; anything past a limit (B35); `SetKind` to or from `table` (a table is not turned into anything, and nothing into a table); a `TableDraft` with a repeated ID, a cell that names no row or column of the draft, or on a block that is not a `table`; a local write of the reserved property `$table` (B40).
- **`Op::target`** is the table block for all of them.
- **Changes.** A table whose lists, settings or cells changed is in `Changes::changed`. `Changes` gains `cells: Vec<(BlockId, CellKey, Range<usize>)>`, one span per changed cell, as `Changes::text` has one per changed block, and `rows: Vec<BlockId>`, the tables whose row or column list changed (the view lists their rows again, B38).
- **`Edit`** (B26), the stable builder, gains the same: `insert_row`, `remove_row`, `move_row`, `insert_column`, `remove_column`, `move_column`, `set_column`, `replace_cell_text`, `add_cell_mark`, `remove_cell_mark`, and `insert_table` beside `insert`. `CommandCx`'s source of new IDs gives row and column IDs too.

## B35. Limits

These join B19 and are enforced in the ways it gives. Nothing here panics.

| Limit | Default |
|---|---|
| Rows per table | 10,000 |
| Columns per table | 200 |
| Filled cells per table | 50,000 |
| Filled cells per document | 200,000 |
| Text per cell | 64 KiB |
| Marks per cell | 1,000 |
| Nesting of an atom attribute value inside a cell | 32 levels |

A table of 10,000 by 200 may exist; it may not be full. The cell limits are what bounds the cost of opening a document, as the block limit does for blocks: every filled cell is a text object.

- **Edits made here.** An operation that would take a table or a cell past a limit is refused whole: a row past 10,000, a column past 200, the first text in a cell when the table or the document is at its cell limit, text or marks past the cell's limits.
- **Paste.** A paste that would pass a limit is refused whole, as a paste past the block limit is.
- **Import.** Canonical JSON: rows, columns and cells past a limit are left out, in the order below, and the rest of the table is kept. Markdown and plain text: a cell's text is cut to the limit on a grapheme boundary; a pipe table with too many rows or columns is read as a code block that holds its lines, so nothing is dropped (B40).
- **Load and remote update.** The document is always what a fresh load of the same bytes gives, so what is left out is decided by order alone:
  - Rows after the 10,000th in list order, and columns after the 200th, are left out of the document with their cells. They stay in the replica and come in as soon as an edit, here or elsewhere, makes room.
  - Cells count in document order, then row order, then column order. A filled cell past either cell limit is *held back*: it reads as empty, `Table::held_back` says so, and the view marks it. Its text stays in the replica. No edit of a held-back cell is accepted, since its offsets would not be the replica's. It comes in when room is made.
  - A cell whose text or marks another replica took past the cell's limits is held exactly as the replica holds it and flagged; it can be changed in place, cut down or cleared, not grown. Past four times a limit it is held back.
  - An atom attribute nested too deep is left out alone, as in B19.
  - A list entry that is not an ID, or an ID that is already earlier in the list, is passed over (B36).
- `Document::over_limit` flags the table block with `table rows`, `table columns` or `table cells`.

## B36. Normalization and read rules

**Normalization adds no rule that writes.** A table needs no repair after any merge (B33), so there is nothing for two replicas to fight over. The rules that already exist apply: a table has no children, so a block that ends up under one is lifted out after it; a document that ends with a table gets a paragraph after it. B8's sentence on cell keys is a read rule, below.

**Read rules** decide what the document shows of what the replica holds. They are pure functions of the replica's state, the same on every replica, used alike by `refresh`, the canonical JSON reader and the typed clipboard payload:

1. An entry of `rows` or `cols` that is not 32 hex digits is passed over. An ID that appears again later in the same list counts only at its first place.
2. A cell key that does not name a present row and a present column is ignored. So is a column setting for a column that is not there.
3. A setting that does not fit (a width that is not a number from 2 to 60, an unknown alignment) reads as absent. `header_row` and `header_column` read as any property does (B23).
4. A cell's text is read as any block's text is; an empty text is no cell.
5. A block of type `table` without the lists (its type was set by a damaged or hostile update) reads as an empty table. A block of another type ignores table objects it carries.
6. A `table` block that carries the property `$table` in the replica reads as an unknown block (B42).

## B37. Selection, keys and undo

```rust
pub enum Selection {
    Text { anchor: Position, head: Position },
    Blocks(Vec<BlockId>),
    Cells { table: BlockId, rows: Vec<RowId>, columns: Vec<ColumnId> },   // whole cells
    CellText { table: BlockId, cell: CellKey, anchor: usize, head: usize, affinity: Affinity },   // new
}
```

- **A caret or a range inside a cell** is `CellText`: offsets in the cell's text, in UTF-8 bytes on grapheme boundaries. A text selection in a table never leaves its cell, which is why it needs no pair of positions and why `Position` does not change. The view holds its two ends as cell anchors (B33), so remote edits and row moves carry it along.
- **Whole cells** are `Cells`: every cell where a listed row crosses a listed column. The first row and first column listed are the anchor cell's and the last are the head's; the others are in table order. One cell is a `Cells` of one row and one column. A whole row lists every column; a whole column every row.
- **When rows or columns go away** (here or on another replica): a `CellText` whose cell is gone moves to the start of the nearest cell that is left, in the same row if it is still there, else the same column; `Cells` drops the IDs that are gone; a selection left with nothing selects the table as a block.
- **Islands** (B7). A text selection that starts outside a table never ends inside it: extending or dragging across a table takes it whole, and deleting such a selection removes the table with the blocks around it. A selection that starts in a cell and is dragged or extended to another cell becomes `Cells`; dragged out of the table it becomes a block selection of the table and the blocks up to the pointer.
- **Escape** lifts one level: `CellText` to that cell as `Cells`, `Cells` to the table as a block. Enter on a `Cells` selection puts the caret at the end of the head cell.

**Keys with the caret in a cell.** Every key not listed works as in a paragraph (typing, marks, word and line motion, deletion inside the text, links, find).

| Key | Does |
|---|---|
| Tab | Caret to the end of the next cell, in row order then down. In the last cell: appends a row and goes to its first cell (one undo step) |
| Shift-Tab | Caret to the end of the cell before. In the first cell: nothing |
| Enter | Caret to the cell below, same column. In the last row: appends a row when the row has any text; when the last row is empty and is not the only row, removes it and puts the caret in the block after the table (leaving a container, B8) |
| Shift-Enter | A line break in the cell |
| Left, Right | At the start or end of the cell's text: to the end of the cell before or the start of the next. From the first cell Left goes to the end of the block before the table; from the last cell Right goes to the block after |
| Up, Down | On the cell's first or last visual line: to the cell above or below, at the same horizontal place. From the first row Up goes to the block above the table; from the last row Down goes below |
| Shift with an arrow | Extends inside the cell. Where the caret would leave the cell: the selection becomes `Cells` of this cell and the next one that way; from then on it grows and shrinks the rectangle and stops at the table's edge |
| Backspace at the start, Delete at the end | Nothing: cells never join, and a key never removes a row, a column or the table from inside a cell |
| Select all | The cell's text; again, every cell; again, the document |

**Keys with cells selected.** Arrows move the selection to the neighbouring cell; Backspace and Delete clear the text of the selected cells and leave rows and columns in place (one undo step); typed text replaces the anchor cell's text and leaves the caret there; a mark key toggles the mark over all text of the selected cells in one transaction; copy and cut are in B41. Tab and Shift-Tab go to the next and previous cell.

**Keys around a table.** Right at the end of the block before goes to the start of the first cell, Left at the start of the block after to the end of the last cell, Down and Up into the first and last row at the caret's horizontal place. Backspace at the start of the block after a table selects the table as a block, as before any block without text. Tab indents nothing inside a table. A compact editor (B11) offers no table; one pasted there becomes a paragraph per row, its cells joined by tabs.

**Undo.** Each of these is one step: inserting a table; adding rows or columns (also by Tab or Enter); removing the selected rows or columns; a row or column move, by key, menu or drag; one drag of a column border (the widths written on the way are grouped, B26); setting an alignment or a header; clearing cells; a paste into cells; a mark over cells. Typing in a cell is a typing run like any other; moving to another cell ends the run. Undo restores the selection the step started from, also a `CellText` or `Cells`. Undo is local (B5): it takes back this actor's step and keeps what others typed since, including text typed elsewhere into a row whose removal is undone.
