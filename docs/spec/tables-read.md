# Isonomic Editor: Tables, part 2a: read rules and reading cells

Continues [part 1](tables.md) (B32 to B35); [part 2](tables-view.md) has selection, keys and the view (B37 to B39).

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

**Cold opens, measured in step 2b** (`cargo run --release -p editor-store --example table_open`, on a machine where 10,000 paragraphs open in 166 ms against their 150 ms budget): one table of 50,000 filled cells opened in about 450 ms against 150 ms, and four such tables, 200,000 cells, in about 2.2 s against 1 s, every cell read at open. Reading every cell's text object from the saved bytes took about 300 ms of the first. Neither budget can be met while every cell is read at open (the limits would have to come down to about 15,000 filled cells per table and 90,000 per document). The limits and budgets stay, and cells are read after opening, as below.

### Reading cells after opening (decision, accepted)

**Decision.** Opening a document reads no cell's text. Of each table it reads the rows, the columns, the column settings and the keys of the cell map; the cells of a row are read later. The limits of B35 and the budgets they must meet are kept, as they are: none is lowered.

**Why.** Measured at 50,000 filled cells: decoding the keys of the cell map takes about 30 ms, reading the cells of the first 100 rows on demand about 24 ms, but making a handle for every cell about 146 ms and reading every cell's length about 70 ms more. Exact counts of filled cells at open would so take the whole budget before any text is read; reading rows as they are needed is the only way to meet it.

**Design.** In `editor-store`:

- A table whose cells are not all read is *pending*. For each row that holds cell objects and is not read yet, the store keeps the columns of those objects, from the keys alone. A row not read shows no cells in the snapshot; a row with no cell object is always read. `Store::pending`, `Store::table_pending(table)` and `Store::row_pending(table, row)` say what is not read yet.
- `Store::read_rows(table, rows)` reads the cells of the given rows, as for the rows on screen, and returns the change it made. `Store::read_table(table)` reads one table whole, `Store::read_more(budget)` reads about `budget` cell objects more, whole rows, in document and row order and at least one row while any is left, for reading in the background slice by slice, and `Store::read_all` reads the rest.
- **Held-back cells read are exact.** A row not read can hold at most as many filled cells as it holds cell objects. Walking the cells read in the order of B35 and counting each row not read at that most, a cell still under both limits is taken and one with no such row before it is decided. For any other cell, every row not read before it, in its table and in earlier tables, is read first, so it is held back or not exactly as a fresh load that reads every cell gives. When the most the rows not read can hold keeps every count under its limit, nothing is read to count.
- **Edits read what they touch.** A transaction reads the rows whose cells it edits before the model checks it, so ranges are checked against the cell's text. One that fills a cell when the rows not read could take the table or the document to a cell limit reads every row first, so the limit is refused exactly. A row or column inserted here reads the cells its ID already has in rows that are read; a row that comes in, here or from another replica, is read whole.
- **Changes from elsewhere** to a row not read are not read: a cell object they make there is noted, so the most that row can hold stays right, and the text comes with the row's read. A table that is new to the store after opening, and a full read of the whole document, read every cell, except that a full read leaves pending the rows of a table that were pending before it.
- **Anchors.** A cell anchor in a row not read is taken and resolved against the text in the replica, when no count can hold the cell back; otherwise it waits for the row's read.
- Copying, duplicating, finding in and exporting a whole table read the table first (`Store::read_table`), or the document (`Store::read_all`). Until the view reads the rows it shows (the rest of step 2c), it reads every cell after opening, in the background as before.

**Semantic change.** Until the background read finishes, a table's over-limit flag (`Document::over_limit`) and which of its cells below the screen are held back are not yet known: cells in rows not read show as no cells, and a cell past a cell's limits in such a row does not flag the table yet. Once every row is read, the snapshot, its flags and its counts are what a fresh load that reads every cell gives, as before. Accepted.

**Measured** (the same example, which now opens, reads the first 50 rows of the first table, then reads the rest; this machine): one table of 50,000 filled cells to the first screen in about 61 ms against 150 ms, the rest read in about 0.36 s; four tables, 200,000 cells, to the first screen in about 241 ms against 1 s, the rest in about 1.8 s. Both budgets are met. A counter test shows that opening 50,000 cells looks at no cell object.
