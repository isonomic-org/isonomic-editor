# Isonomic Editor: Tables, part 1: model, store, operations and limits

This part, [part 2](tables-view.md) (read rules, selection, keys, view) and [part 3](tables-formats.md) (formats, paste, compatibility, build plan) are the design of the table block of milestone M3. They fill in the Tables paragraph of B4, the islands of B7 and B9 and the table row of B19; where the sketches there differ, these parts hold. Nothing here is built yet; B44 is the order to build it in.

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

- **IDs.** A row or column ID is unique in its table, stable, and never reused. Commands draw them from `IdSource`, as they draw block IDs. In canonical JSON and in command arguments they are written as 32 hex digits, like a block ID. A row keeps its ID when it moves, and through copy within a document; a pasted table keeps its row and column IDs (they only need to be unique inside their table) and gets a new block ID. A replica that opens saved bytes skips every ID its tables' lists and cell keys name; the ID of a removed row or column that never had a cell may be drawn again. That is harmless unless an edit made in that row elsewhere arrives later, which then shows in the new row; every replica still converges.
- **Cells.** A cell is `InlineText`: text, marks and inline atoms, with the invariants of B4. A line break inside a cell is a character of its text, as in a paragraph. A cell that has no text object and one whose text is empty are the same cell: empty.
- **Column settings.** `width` is in multiples of the root text size, from 2 to 60, so it follows the text size; absent means the view decides (B38). `align` is how the column's cells are aligned; absent follows the text direction. A stored value that does not fit reads as absent (reading is total, B23).
- **Headers are properties of the table,** not of a row or a column: `header_row` (`Bool`, default `true`) and `header_column` (`Bool`, default `false`). The header is whichever row is first and whichever column is first, so moving a row to the top makes it the header, as in every text form of a table. They are ordinary properties: `SetProp`, last writer wins.
- **Schema.** `ContentKind` gains `Table`. The table's schema is `{ kind: table, content: Table, children: None, props: [header_row, header_column], tunes: Only([background]) }`. Only the standard set may declare `ContentKind::Table`; `Extensions::build` refuses it for an app's type (B23: blocks that lay out their own content are not in 1.x).
- **An empty table** (no rows, or no columns) is a valid document state: concurrent removals can produce it and nothing repairs it. The view draws it as one row that offers to add a row and a column (B38). The commands never make one: removing the last row or the last column removes the table block.
- **Snapshots.** `Table` sits behind an `Arc` and keeps its cells in shared pieces, as the node table of a document does, so a snapshot after a keystroke in a table of 50,000 filled cells copies one piece. A change in a cell bumps that cell's revision, its row's, the table block's and the block's ancestors'.
- **Reading other content.** For a table, `Content::text()` is empty and `has_text()` is false: every command that works on a block's own text leaves a table alone, and code that knows nothing of tables treats one as a block without text.
- **The stable surface.** `Content` and `Selection` each gain a case (B37). `docs/api.md` says enums may, but neither is marked `#[non_exhaustive]` today, and `Selection::Cells` reaches the 64-bit `RowId` and `ColumnId`. Step 0 of B44 marks both enums and widens both IDs; it is a change of its own that lands in 1.0.0. `Position` and `Block` keep their fields. `RowId`, `ColumnId`, `CellKey`, `Table`, `Column` and `Align` are added to the `model` re-exports.

## B33. The replicated form, and why it merges

All of this is inside `editor-store`. A table block is a tree node like any block; its map holds, beside `id`, `kind`, the (unused, empty) text object and the prefixed properties and tunes:

| Key | Object | Holds |
|---|---|---|
| `rows` | A movable list | Row IDs, each 22 characters (the 16 bytes in URL-safe base 64) |
| `cols` | A movable list | Column IDs, likewise |
| `cells` | A map | Under a 44-character key, the row ID then the column ID, a text object |
| `col:<column>:width`, `col:<column>:align` | Plain values on the block's own map | Column settings, last writer wins per key; the column's ID in its 22 characters. Not properties: they carry no property prefix |

- **Every table object is a mergeable one:** an object the replication library derives from its parent map and its key alone, not from the operation that made it, so two replicas that make it at once make the same object. `rows`, `cols` and `cells` are such children of the block's map, and every cell text is such a child of `cells`, also the cells a `TableDraft` carries (a plain object under a cell key would make the later mergeable request fail).
- **Created with the block.** The operation that inserts a table makes the three objects with its first rows, columns and cell texts (rule 12). They stay with the block whatever its type becomes; a block that is not a `table` does not read them. A `table` block that has none (its type was set by a damaged update) gets them from the first edit made to it; being mergeable, edits made at once on two replicas land in the same lists.
- **Entries and undo.** The entries a `TableDraft` brings belong to the step that inserts the block: undoing it removes the block. Every entry made later (a cell's on its first edit, the three objects of a table that had none) is written in a commit of its own, under the origin undo passes over, after the model and the store's limit checks accept the edit and before the edit that needed it; an edit that is refused makes no entry, and undo never takes such an entry back.
- **Cells are created lazily.** The first edit of a cell makes its text. Two replicas that fill the same empty cell at once get the same object, and their text merges as text typed into one paragraph does. This is the one lazy creation rule 12 allows.
- **Reading a cell** takes the keys of `cells` and, for each, the text object derived from the map and that key; it never reads the object through the entry's value. Undoing the first edit of a cell so takes back that text and leaves the entry, and with it whatever another replica typed there meanwhile. An entry that a damaged update removed hides its text until the next edit of that cell makes the entry again, which brings the text back. A cell key that holds anything other than the mergeable text (a plain value, a plain object, a mergeable object of another kind) reads as a held-back cell (B35) and takes no edit. The store looks at what the key holds before it asks for the mergeable text, since asking over a mergeable object of another kind would replace it; and it reaches every table object through calls that give nothing for a missing object, never one that panics.
- **A cell is never taken out.** Clearing a cell deletes its text and keeps the object. Removing a row or a column leaves its cells in the map. A cell key that names a row or column no longer in its list is ignored when the document is read (B36) and is not written to any format.
- **The cell key's form is fixed here,** before any table is saved: the key is part of every cell's identity in saved bytes, so it is short and of one width. A filled cell of one word takes about 60 saved bytes, its text included (measured over 200 by 5).

**Why no repair is needed.** Each kind of edit touches exactly one object, and no object's validity depends on another's:

| Concurrent edits | Result |
|---|---|
| A row inserted here, a column inserted there | Both lists grow. The cell where they cross has no object: an empty cell. Nothing has to be filled in |
| A row removed here, text typed in one of its cells there | The row leaves the list; the text arrives in an object nothing reads. If the removal is undone, the row comes back with that text |
| A column removed here, a row inserted there | The new row never had a cell in that column to remove |
| The same row moved to two places | A movable list keeps one element per row, so it ends in one of the two places, the same on every replica, and is never doubled |
| A row moved here, removed there | One outcome, chosen by the list, the same on every replica; either way its cells need no change |
| The same row removed on both | Removed once |
| The same row removed on both, and both removals undone | The list holds its ID twice. It counts at its first place (B36). `RemoveRow` and `RemoveColumn` delete every entry with the ID; `MoveRow` and `MoveColumn` move the first and delete the rest, so the next edit of that row leaves one |
| The same empty cell filled on both | One object; both texts are in it |
| A width set on both | Last writer wins for that key |
| A row moved here, a column moved there | Independent lists |

Rows held as lists of cells would not have these properties: a column inserted while a row is inserted leaves the new row one cell short, and something would have to repair it on every replica without two replicas' repairs colliding.

- **Undo** is the store's own (B5): a step's changes to the lists, settings and cell texts are taken back and nothing else. Undoing a removal puts the element back in its list; the cells were never gone. Undoing the removal of the table block brings it back as it was removed: typing from elsewhere that reached this replica in between is taken back with it, as in any block's text (B42).
- **Reading.** `refresh` reads a table's lists and the cells of its present rows and columns. After a transaction or a merge it re-reads only the lists, settings and cells the change named, so a remote keystroke in one cell reads one text.
- **Anchors.** An anchor may name a cell: block ID and cell key, then as today. `Anchor::encode` writes such an anchor as version 2: version byte `2`; block ID (16 bytes); row ID (16); column ID (16); then the fields of version 1 from the affinity on. Anchors in a block's own text are still written as version 1. A reader that knows only version 1 gives `None` for version 2, as for any other version. A cell anchor whose row or column has left its list resolves to `None`; it resolves again if the row comes back.

## B34. Operations

Today's nine operations (B5) stay. Ten are added, `InsertBlock` extends, and nothing else may change a table:

```rust
pub enum Op {
    // ... the nine of today, with this change:
    // InsertBlock: BlockDraft gains `table: Option<TableDraft>`, set with `BlockDraft::table(draft)`

    InsertRow    { table: BlockId, index: usize, row: RowId },
    RemoveRow    { table: BlockId, row: RowId },
    MoveRow      { table: BlockId, row: RowId, index: usize },   // index counted after the row has left
    InsertColumn { table: BlockId, index: usize, column: Column },
    RemoveColumn { table: BlockId, column: ColumnId },
    MoveColumn   { table: BlockId, column: ColumnId, index: usize },
    SetColumn    { table: BlockId, column: ColumnId, set: ColumnSetting },
    ReplaceCellText { table: BlockId, cell: CellKey, range: Range<usize>, with: InlineText },
    AddCellMark     { table: BlockId, cell: CellKey, range: Range<usize>, mark: Mark },
    RemoveCellMark  { table: BlockId, cell: CellKey, range: Range<usize>, kind: MarkKind },
}
pub struct TableDraft { pub rows: Vec<RowId>, pub columns: Vec<Column>, pub cells: Vec<(CellKey, InlineText)> }
pub enum ColumnSetting { Width(Option<f64>), Align(Option<Align>) }   // None clears
```

- **Column settings** are not properties: they are set only by `SetColumn`, one setting at a time, so a width set here and an alignment set there both hold. They do not count toward the property limits, are not in `props`, and `SetProp` and `set_prop` cannot reach them. A value out of range is refused locally.
- **`BlockDraft`** has public fields, so its new field breaks struct literals inside this repository; step 1 changes them to `BlockDraft::new` and the builders.
- **Cell text.** `ReplaceCellText { table, cell, range, with }` edits a cell; the store creates the cell's object on the first one. Ranges are UTF-8 bytes on grapheme boundaries of the cell's text; an empty cell's text is empty. `AddCellMark` and `RemoveCellMark` likewise. They are operations of their own rather than a cell field on the text operations, so code that handles a block's text cannot apply a cell's edit to the block by mistake. The text operations on a table are refused, as on any block without text.
- **What the model refuses,** whole and unchanged, as for any operation: a table that is not there or is not a `table`; a row or column ID that is not in the list (remove, move, cell text), or is already in it (insert); an index past the end; a range off a boundary; anything past a limit (B35); `SetKind` to or from `table` (a table is not turned into anything, and nothing into a table); a `TableDraft` with a repeated ID, a cell that names no row or column of the draft, or on a block that is not a `table`; a local write of the reserved property `$table` (B40).
- **`Op::target`** is the table block for all of them. `Op::is_table_edit`, `changes_lists` and `cell` tell them apart.
- **Errors.** `ModelError` gains `NotTable`, `TableKind` (the `SetKind` refused, which binds edits made here only: from elsewhere it is taken, B36 rule 5), `UnknownRow`, `UnknownColumn`, `UnknownCell`, `DuplicateRow`, `DuplicateColumn` and `DuplicateCell`; a width out of range is `Unfit("column width")`.
- **Changes.** A table whose lists, settings or cells changed is in `Changes::changed`. `Changes` gains `cells: Vec<(BlockId, CellKey, Range<usize>)>`, one span per changed cell, as `Changes::text` has one per changed block, and `rows: Vec<BlockId>`, the tables whose row or column list changed (the view lists their rows again, B38). A consumer of the change feed (B20) that indexes text reads `cells` beside `text`.
- **`Edit`** (B26), the stable builder, gains the same: `insert_row`, `remove_row`, `move_row`, `insert_column`, `remove_column`, `move_column`, `set_column` (`SetColumn`), `replace_cell_text`, `add_cell_mark`, `remove_cell_mark`, and `insert_table` beside `insert`. `CommandCx`'s source of new IDs gives row and column IDs too.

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
| Cell objects a table's replica holds, empty and orphaned ones included | 200,000 for edits made here; 400,000 before the table is left out |

A table of 10,000 by 200 may exist; it may not be full: 10,000 rows of five filled columns reach the table's cell limit. The cell limits are what bounds the cost of opening a document, as the block limit does for blocks: every filled cell is a text object. **The cell limits are provisional.** The budgets they must meet are: a cold open of one table with 50,000 filled cells to its first frame in 150 ms, as for 10,000 blocks, and a document with 200,000 filled cells in 1 s behind a skeleton, as for 50,000 blocks (B16). Step 2b measures both, and the limits come down before tables ship if they are not met.

- **Edits made here.** An operation that would take a table or a cell past a limit is refused whole: a row past 10,000, a column past 200, the first text in a cell when the table or the document is at its cell limit, a cell's first edit when the table's replica holds 200,000 cell objects, text or marks past the cell's limits. Cells of removed rows and columns keep counting toward that last limit; a duplicate of the table copies only the cells in it and starts again. Cell objects are never removed, and two replicas can each make one at 199,999, so this limit only stops new cells: a table with 200,000 cell objects or more, up to 400,000, reads and is edited as usual, takes no first edit of a further cell, and is flagged.
- **Paste.** A paste that would pass a limit is refused whole, as a paste past the block limit is.
- **Import.** Canonical JSON: rows, columns and cells past a limit are left out, in the order below, and the rest of the table is kept. Markdown and plain text: a cell's text is cut to the limit on a grapheme boundary; a pipe table with too many rows or columns, or whose cells would take the table or the document past a cell limit, is read as code blocks that hold its lines, so nothing is dropped (B40).
- **Load and remote update.** The document is always what a fresh load of the same bytes gives, so what is left out is decided by order alone:
  - Rows after the 10,000th in list order, and columns after the 200th, are left out of the document with their cells. They stay in the replica and come in as soon as an edit, here or elsewhere, makes room.
  - Cells count in document order, then row order, then column order. A filled cell past either cell limit is *held back*: it reads as empty, `Table::held_back` says so, and the view marks it. Its text stays in the replica. No edit of a held-back cell is accepted, since its offsets would not be the replica's. It comes in when room is made.
  - The store keeps a count of filled cells per table and for the document as it reads and re-reads, and works out anew which cells are held back only when a count crosses a limit, either way. A cell cleared in one table can so release a held-back cell in a later one.
  - A table whose replica holds more than 400,000 cell objects is left out of the document, as a block past the ceiling is (B19), and stays in the replica. Replicas that keep the limit pass it only by working apart for long: each adds at most the difference between 200,000 and the count they last shared.
  - A cell whose text or marks another replica took past the cell's limits is held exactly as the replica holds it and flagged; it can be changed in place, cut down or cleared, not grown. Past four times a limit it is held back.
  - An atom attribute nested too deep is left out alone, as in B19.
  - A list entry that is not an ID, or an ID that is already earlier in the list, is passed over (B36).
- `Document::over_limit` flags the table block with `table rows`, `table columns` or `table cells`.
- **In `Limits`:** `table_rows`, `table_columns`, `table_cells`, `document_cells`, `cell_text_bytes`, `cell_runs`, `cell_value_depth` (cell objects are the store's, step 2b). `Document::filled_cells` is the document's count.
