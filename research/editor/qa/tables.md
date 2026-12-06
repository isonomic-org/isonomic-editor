# Test plan: Tables

Features: [features/tables.md](../features/tables.md). Strategy: [strategy/tables.md](../strategy/tables.md).

The table block is not built. This plan is written against the specification (B4, B7, B8, B9, B11, B19) and the strategy. Where the specification is silent the expected result says "to decide".

## Scope

The table model, row and column commands, cell text, cell selection, keys, islands, grips, resize, clipboard, formats, limits and convergence.

## Setup

- Fixtures to add to `corpus/`: a 3 by 3 table with a header row; a table with marks, a link and an inline atom in cells; a 10,000 by 200 table; a table with cell keys that name deleted rows.
- Presets: Document. Compact does not offer tables. ReadOnly.
- Platforms: Intel Mac and Apple Silicon by hand; Linux on both backends for `view` cases.
- Notation: R1..Rn rows, C1..Cn columns, (R2,C3) a cell.

## Cases

### Model and commands

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-TBL-01 | Insert a table from the insert menu. | A 3 by 3 table (size to decide) with a header row. Its order lists exist in the same operation. One undo step. | headless |
| QA-TBL-02 | Read a cell that was never typed in. | Empty text. No entry in the cell map. | headless |
| QA-TBL-03 | Type in (R1,C1). | The cell's text object is created; other cells still have none. | headless |
| QA-TBL-04 | Insert a row below R1. | The row list has a new ID after R1. No cell is created. | headless |
| QA-TBL-05 | Insert a column left of C1. | The column list has a new ID first. | headless |
| QA-TBL-06 | Delete R2 which has text. | R2 leaves the row list. Its cell entries remain in the map and are ignored. | headless |
| QA-TBL-07 | Undo the delete. | R2 is back in place with its text. | headless |
| QA-TBL-08 | Delete every row. | The table block is removed (to confirm) and a paragraph remains if it was last. | headless |
| QA-TBL-09 | Move R3 above R1. | One list move. Cell text follows by ID. | headless |
| QA-TBL-10 | Move C1 to the end. | One list move. | headless |
| QA-TBL-11 | Duplicate R1. | A new row ID after R1 with copies of its cells' text and marks. | headless |
| QA-TBL-12 | Set column C2 alignment to right, width to a value. | Stored in column settings under C2's ID. | headless |
| QA-TBL-13 | Toggle the header row off and on. | A prop on the block. Cell text is untouched. | headless |
| QA-TBL-14 | Normalize a table with stale cell keys. | No operations are produced. | headless |
| QA-TBL-15 | Row and column IDs after delete and re-insert. | IDs are never reused. | headless |
| QA-TBL-16 | Any command on a table, then undo. | The document equals the one before (property test). | headless |

### Typing and marks in cells

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-TBL-17 | Click in a cell and type. | Text appears in that cell only. Typing coalesces to one undo step. | view |
| QA-TBL-18 | Command-B on selected text in a cell. | Bold in that cell. | view |
| QA-TBL-19 | Link text in a cell through the link bar. | Linked. Command-click opens it. | view |
| QA-TBL-20 | Type `# ` at the start of a cell. | No input rule fires (a cell is not a block). | headless |
| QA-TBL-21 | Type `/` in a cell. | To decide: no insert menu, or only inline entries. | view |
| QA-TBL-22 | Text that wraps in a narrow cell; press End, Up, Down. | Motion follows the drawn lines inside the cell. | view |
| QA-TBL-23 | Backspace at the start of a cell. | Nothing. The caret does not leave the cell and cells do not join. | headless |
| QA-TBL-24 | Delete at the end of a cell. | Nothing. | headless |
| QA-TBL-25 | Enter in a cell. | To decide: a line break in the cell (proposed). | headless |

### Keys between cells

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-TBL-26 | Tab in (R1,C1). | Caret in (R1,C2), its content selected. The block is not indented. | view |
| QA-TBL-27 | Tab in the last cell of a row. | First cell of the next row. | view |
| QA-TBL-28 | Tab in the last cell of the table. | A row is appended; the caret is in its first cell. One undo step. | view |
| QA-TBL-29 | Shift-Tab in (R1,C1). | Nothing, or the caret leaves the table upward: to decide. | view |
| QA-TBL-30 | Right at the end of a cell's text. | Start of the next cell. | view |
| QA-TBL-31 | Down on the last line of a cell. | Same column, row below, at the same horizontal aim. | view |
| QA-TBL-32 | Down in the last row. | The caret goes to the block after the table. | view |
| QA-TBL-33 | Up in the first row. | The caret goes to the block before the table. | view |
| QA-TBL-34 | The table is the first block. Up in the first row. | To decide: nothing, or a paragraph is made above. | view |
| QA-TBL-35 | Command-A in a cell, repeatedly. | Cell text, then the cell, then the table as cells, then the block and outward (to confirm the steps). | view |

### Cell selection and islands

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-TBL-36 | Drag from inside (R1,C1) to (R2,C2). | A cell selection of 2 by 2, held by IDs. The text selection is gone. | view |
| QA-TBL-37 | Shift-Right from a caret at a cell's end. | The cell and its neighbor are selected. | view |
| QA-TBL-38 | Shift-click another cell. | A rectangle from the anchor cell to it. | view |
| QA-TBL-39 | Backspace on a cell selection. | The cells' text is cleared. Rows and columns stay. One undo step. | headless |
| QA-TBL-40 | Select all cells, Backspace. | The table is deleted (proposed). | headless |
| QA-TBL-41 | Type with a cell selection. | To decide: replaces the anchor cell's text, or ignored. | view |
| QA-TBL-42 | Command-B on a cell selection. | All text in the selected cells toggles by the usual rule. One undo step. | headless |
| QA-TBL-43 | Start a drag in a paragraph above the table and end inside a cell. | The table is selected whole as a block; the selection does not end inside it. | view |
| QA-TBL-44 | Shift-Down from the paragraph above, across the table. | Same: the table is taken whole, then the block after. | view |
| QA-TBL-45 | Start a drag in a cell and end in a paragraph below. | A cell selection clipped to the table, or the table whole: to decide. Never a text selection that leaves the cell. | view |
| QA-TBL-46 | A cell selection, then another replica moves a column. | The same cells stay selected by ID; the rectangle is redrawn. | view |
| QA-TBL-47 | A cell selection, then another replica deletes one selected row. | The selection drops that row. No panic. | view |
| QA-TBL-48 | Escape with a caret in a cell. | To decide: selects the cell, then the table block. | view |

### Grips, resize, drag

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-TBL-49 | Hover a cell. | The row grip and column grip for it show, with the grab cursor. | hand |
| QA-TBL-50 | Press a row grip without moving. | A menu: insert above, insert below, duplicate, delete, header. | view |
| QA-TBL-51 | Drag a row grip between two rows. | A line shows the place. Letting go moves the row. One undo step. | view |
| QA-TBL-52 | Press Escape during the drag. | The row is back. | view |
| QA-TBL-53 | Drag a column border. | Width follows the pointer as view state. One transaction on release. | view |
| QA-TBL-54 | Drag a border below the minimum width. | Clamped to the minimum (a token). | view |
| QA-TBL-55 | Press the edge button under the last row; right of the last column. | A row or column is appended. | view |
| QA-TBL-56 | Drag the table block by its handle. | It moves as any block. | view |
| QA-TBL-57 | Drop a block onto a table. | Before or after it only; never into it. | view |
| QA-TBL-58 | ReadOnly. | No grips, no edge buttons, no resize. Text can be selected and copied. | view |

### Clipboard and formats

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-TBL-59 | Copy a 2 by 2 cell selection. | The clipboard text is a Markdown pipe table (or tab-separated: to decide which is the text flavor); the typed payload holds the cells. | view |
| QA-TBL-60 | Paste it into (R2,C2) of another table. | Cells fill from there; the table grows if needed; fresh row and column IDs for growth. | headless |
| QA-TBL-61 | Paste tab-separated text of 3 by 3 into a cell. | Fills 3 by 3 from that cell. | headless |
| QA-TBL-62 | Paste tab-separated text into a paragraph. | A table is made (proposed). | headless |
| QA-TBL-63 | Paste a single line of text into a cell. | Inserted as text at the caret. | headless |
| QA-TBL-64 | Paste blocks (a list) into a cell. | Flattened to text with line breaks, or refused: to decide. No blocks in cells. | headless |
| QA-TBL-65 | Paste a range that would pass 200 columns. | Clipped at the limit. No panic. | headless |
| QA-TBL-66 | Markdown export and import of the fixture. | Pipe table with alignment; marks kept; `|` in text escaped. Round-trips. | headless |
| QA-TBL-67 | Import a pipe table with ragged rows. | Missing cells are empty. | headless |
| QA-TBL-68 | JSON round-trip. | Byte-equal; order lists and cell keys deterministic. | headless |
| QA-TBL-69 | HTML export. | `table`, header cells for the header row, text escaped. | headless |
| QA-TBL-70 | Copy the whole table block and paste. | A new table with new block, row and column IDs and the same content. | view |

## Edge cases

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-TBL-71 | A table with 1 row and 1 column. Delete the column. | The table is removed. | headless |
| QA-TBL-72 | Load 10,001 rows or 201 columns. | Degraded per B19. No panic. The bytes are not rewritten on load. | headless |
| QA-TBL-73 | Scroll a 10,000 by 200 table. | 60 fps. Only visible cells are laid out (counter). | hand |
| QA-TBL-74 | A cell with 1 MiB of text. | Loads; over the limit is truncated on a grapheme boundary. | headless |
| QA-TBL-75 | A cell with a family emoji; Backspace. | The whole cluster goes. | headless |
| QA-TBL-76 | A cell key whose row ID never existed. | Ignored. | headless |
| QA-TBL-77 | The same row ID twice in the row list (hostile bytes). | The second is ignored. No panic. | headless |
| QA-TBL-78 | A table as the last block. | A paragraph follows (the last block is a text block). | headless |
| QA-TBL-79 | A table inside a toggle that is collapsed; find a match in a cell. | The toggle opens; the match is selected in the cell. | view |
| QA-TBL-80 | A table nested in a list item. | Allowed if the parent takes any child. Indent and outdent move it whole. | headless |
| QA-TBL-81 | A table wider than the view. | It scrolls sideways inside its row; the page does not. | hand |
| QA-TBL-82 | An older build that does not know tables opens the document. | The block is kept intact as an unknown type. | headless |

## IME

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-TBL-83 | Compose Japanese in an empty cell and commit. | The cell's text object is created once. One undo step. | hand |
| QA-TBL-84 | The candidate window while composing in a cell in the last column. | Placed at the cell's caret from the cell's leaf geometry. | hand |
| QA-TBL-85 | Press Tab during a composition. | The input method takes it, or the composition commits and the caret moves. No lost text. | hand |
| QA-TBL-86 | Compose Korean; another replica moves the row. | The composition continues in the same cell. | hand |
| QA-TBL-87 | Compose Chinese; another replica deletes the row. | The composition ends cleanly. No panic. | hand |

## Collaboration conflicts

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-TBL-88 | A inserts a row. B inserts a column. Sync. | A full rectangle on both with no repair operations. | headless |
| QA-TBL-89 | A and B type first into the same empty cell. Sync. | One text holding both insertions on both replicas. | headless |
| QA-TBL-90 | A types in (R2,C1). B deletes R2. Sync. | R2 is gone. A's text is in an ignored entry. B's undo brings the row back with A's text. | headless |
| QA-TBL-91 | A moves R1 down. B types in R1. Sync. | The moved row holds B's text. | headless |
| QA-TBL-92 | A moves R1 to the end. B moves R1 to the middle. Sync. | One position on both. No duplicate. | headless |
| QA-TBL-93 | A deletes C2. B sets C2's width. Sync. | C2 is gone; the setting is ignored. | headless |
| QA-TBL-94 | A and B both append a row with Tab in the last cell. Sync. | Two new rows, same order on both. | headless |
| QA-TBL-95 | A deletes the table. B types in a cell. Sync. | The table is gone on both. | headless |
| QA-TBL-96 | A sets the header row off, B on. Sync. | Same value on both. | headless |
| QA-TBL-97 | A deletes a row, B edits elsewhere, A undoes. | Only A's delete is undone. | headless |
| QA-TBL-98 | Three replicas run random row, column and cell operations, 1,000 steps, random delivery. | Equal after normalization; normalization produced no operations. This is the M3 exit criterion. | headless |

## Performance budgets

- Typing in a cell re-projects one cell leaf (counter).
- Inserting or moving a row lays out only visible rows of the table (counter).
- A remote update of 100 cell operations applies under 4 ms.
- A 10,000 by 200 table with 1 percent of cells filled: open inside the document budgets of B16; memory counted against the 90 MB budget.
- The table's own rows are measured lazily like the outer list.

## Automation

- Nothing exists today. `crates/editor-model/tests/model.rs` should gain the model cases (QA-TBL-02 to 16) when the block lands.
- Headless in a new `crates/editor-blocks/tests/tables.rs`: 01 to 16, 20, 23 to 25, 39, 40, 42, 60 to 69, 71, 72, 74 to 78, 80, 82.
- Convergence in a new `crates/editor-blocks/tests/table_convergence.rs`: 88 to 98.
- View in a new `crates/editor-gpui/tests/tables.rs`: 17 to 19, 21, 22, 26 to 38, 41, 43 to 48, 50 to 58, 59, 70, 79.
- By hand: 49, 73, 81, 83 to 87.
