# Features: Tables

Specification: B4 (table model), B7 (cell selection, islands), B8 (normalization of cell keys), B9 (islands as one row), B11 (table grips), B19 (table size), B21 (M3). Strategy: [strategy/tables.md](../strategy/tables.md). Test plan: [qa/tables.md](../qa/tables.md). References: [references/tables.md](../references/tables.md).

The table block is not built. The model has the identifiers and the selection shape the specification names; everything else waits on M3. The editor's own table is a simple table; the grid engine is a separate block ([features/embeds-and-atoms.md](embeds-and-atoms.md)).

| ID | Feature or interaction | Status | In our code |
|---|---|---|---|
| TBL-01 | Row and column identifiers that survive reordering | partial | `RowId`, `ColumnId` in `crates/editor-model/src/ids.rs`; nothing makes or stores them yet |
| TBL-02 | Table block: an ordered list of row IDs and an ordered list of column IDs | missing | M3; `docs/FEATURES.md` 20, 50 |
| TBL-03 | Cells in a map keyed by row ID and column ID; a missing cell is an empty cell | missing | M3 |
| TBL-04 | A cell is rich inline text, created as a mergeable object on first typing | missing | M3; rule 6 and specification B2 rule 12 name this as the one lazy case |
| TBL-05 | Column settings: width, alignment, header | missing | M3 |
| TBL-06 | Header row and header column | missing | M3 |
| TBL-07 | Insert a table from the insert menu, with a default size | missing | M3; no `table` kind in `crates/editor-blocks/src/lib.rs` |
| TBL-08 | Insert a row above or below; a column left or right | missing | M3 |
| TBL-09 | Delete rows and columns; deleting the last one deletes the table | missing | M3 |
| TBL-10 | Move a row or column by its grip | missing | M3; `docs/FEATURES.md` 90 |
| TBL-11 | Duplicate a row or column | missing | M3 |
| TBL-12 | Cell keys that name a deleted row or column are ignored, not removed | missing | Specification B8; no rule in `crates/editor-commands/src/normalize.rs` yet |
| TBL-13 | Cell selection by row and column IDs | partial | `Selection::Cells` in `crates/editor-model/src/position.rs`; no command reads it (`docs/FEATURES.md` 38) |
| TBL-14 | Dragging across cells becomes a cell selection | missing | M3 |
| TBL-15 | Shift with arrows extends a cell selection | missing | M3 |
| TBL-16 | Tab and Shift-Tab move between cells; Tab in the last cell adds a row | missing | M3; Tab runs `indent` today |
| TBL-17 | Arrow keys leave a cell at its edge into the neighbor cell; Up and Down keep the column | missing | M3 |
| TBL-18 | Enter in a cell | missing | M3; to decide: a line break in the cell or the cell below |
| TBL-19 | A text selection never ends inside a table it did not start in; crossing selects the table whole | missing | `docs/FEATURES.md` 39 |
| TBL-20 | The table is one row of the flat row list and lays out its own cells | missing | Specification B9 |
| TBL-21 | Column resize by dragging a border | missing | M3 |
| TBL-22 | Row and column grips with a menu (insert, delete, move, header, align) | missing | `docs/FEATURES.md` 90 |
| TBL-23 | Marks, links and inline atoms inside cells | missing | M3; follows from cells being inline text |
| TBL-24 | Delete or Backspace on a cell selection clears the cells | missing | M3 |
| TBL-25 | Copy a cell selection as tab-separated text, Markdown and the typed payload | missing | M3 |
| TBL-26 | Paste tabular text or a typed cell range into cells, growing the table | missing | M3; HTML tables wait on R5 |
| TBL-27 | Markdown pipe tables in and out, with alignment | missing | `crates/editor-formats/src/markdown_in.rs` has no table reader |
| TBL-28 | HTML export of tables | missing | `crates/editor-formats/src/html.rs` |
| TBL-29 | Canonical JSON for the table block | missing | M3 |
| TBL-30 | Limits: 10,000 rows, 200 columns | missing | Not in `Limits` (`crates/editor-model/src/limits.rs`) |
| TBL-31 | Concurrent row and column edits merge with no repair step; convergence fuzzing | missing | M3 exit criterion |
| TBL-32 | Merged cells (row span, column span) | missing | Not in the specification |
| TBL-33 | Blocks inside cells (lists, images) | missing | Not in the specification: a cell is inline text |
| TBL-34 | Find and replace inside cells | missing | M3; `find_text` walks blocks' own text only |
| TBL-35 | Wide tables scroll sideways inside their row | missing | M3 |
| TBL-36 | Roles for table, row, column header and cell | missing | B15, M6 |
