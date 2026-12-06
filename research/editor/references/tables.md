# References: Tables

How the best editors build what [features/tables.md](../features/tables.md) lists. Links are to each project's default branch as of 2026-12-06.

## Table model (TBL-01 to TBL-06, TBL-12, TBL-32, TBL-33)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror tables | [`src/schema.ts`](https://github.com/ProseMirror/prosemirror-tables/blob/master/src/schema.ts) | Table, row, cell and header-cell nodes; `colspan`, `rowspan` and `colwidth` as cell attributes. |
| ProseMirror tables | [`src/tablemap.ts`](https://github.com/ProseMirror/prosemirror-tables/blob/master/src/tablemap.ts) | `TableMap`: a cached rectangular map from grid position to cell, needed because spans make the tree irregular. |
| ProseMirror tables | [`src/fixtables.ts`](https://github.com/ProseMirror/prosemirror-tables/blob/master/src/fixtables.ts) | The repair step after every transaction: rows of unequal width, overlapping spans. The cost our keyed-cell model is meant to avoid. |
| Lexical | [`LexicalTableNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-table/src/LexicalTableNode.ts), [`LexicalTableRowNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-table/src/LexicalTableRowNode.ts), [`LexicalTableCellNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-table/src/LexicalTableCellNode.ts) | Rows of cells with header state as a bit field per cell; cells hold blocks. |
| Tiptap | [`table.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-table/src/table/table.ts), [`table-cell.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-table/src/cell/table-cell.ts), [`table-header.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-table/src/header/table-header.ts) | The command surface a table needs, as a list. |
| BlockNote | [`Table/block.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/blocks/Table/block.ts), [`util/table.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/util/table.ts) | A table as one block whose content is rows of inline-content cells: a simple table inside a block editor, as ours. |
| BlockNote | [`tables.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/blockManipulation/tables/tables.ts) | Working with occupancy grids when cells may be merged. |
| Slate | [`tables.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/tables.tsx) | The minimum: keeping Backspace, Delete and Enter from breaking out of a cell. |
| Loro | [`movable_list_state.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/state/movable_list_state.rs) | An ordered list whose elements can move: the shape for row and column order. |
| Loro | [`map_state.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/state/map_state.rs), [`mergeable.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/state/mergeable.rs) | Map entries with last-writer-wins, and child containers that two replicas can create under the same key and still merge. |
| Yrs | [`types/map.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/types/map.rs), [`types/array.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/types/array.rs) | The same pair of structures in the other Rust replication library; what happens when two replicas set a nested type under one key (one is kept). |

## Row and column commands (TBL-07 to TBL-11, TBL-21, TBL-22)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror tables | [`src/commands.ts`](https://github.com/ProseMirror/prosemirror-tables/blob/master/src/commands.ts) | Add, delete, merge, split, toggle header, go to next cell. The full list to match. |
| ProseMirror tables | [`src/utils/move-row.ts`](https://github.com/ProseMirror/prosemirror-tables/blob/master/src/utils/move-row.ts), [`src/utils/move-column.ts`](https://github.com/ProseMirror/prosemirror-tables/blob/master/src/utils/move-column.ts) | Moving a row or column in a tree model is a rewrite of the table; in ours it is one list move. |
| ProseMirror tables | [`src/columnresizing.ts`](https://github.com/ProseMirror/prosemirror-tables/blob/master/src/columnresizing.ts), [`src/tableview.ts`](https://github.com/ProseMirror/prosemirror-tables/blob/master/src/tableview.ts) | Resize as view state while dragging, written once on release. |
| Lexical | [`LexicalTableUtils.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-table/src/LexicalTableUtils.ts), [`LexicalTableCommands.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-table/src/LexicalTableCommands.ts) | Insert and delete relative to the selection, including with merged cells. |
| Lexical | [`TableActionMenuPlugin`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/TableActionMenuPlugin/index.tsx), [`TableCellResizer`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/TableCellResizer/index.tsx), [`TableHoverActionsV2Plugin`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/TableHoverActionsV2Plugin/index.tsx) | The cell menu, the resizer and the hover buttons that add a row or column. |
| BlockNote | [`TableHandles.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/TableHandles/TableHandles.ts), [`TableHandle.tsx`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/react/src/components/TableHandles/TableHandle.tsx) | Grips on the hovered row and column, drag to reorder with a drop line, extend buttons at the edges. |
| Tiptap | [`TableView.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-table/src/table/TableView.ts), [`createTable.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-table/src/table/utilities/createTable.ts) | Default size and header row on insert. |

## Cell selection and keys (TBL-13 to TBL-19, TBL-24)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror tables | [`src/cellselection.ts`](https://github.com/ProseMirror/prosemirror-tables/blob/master/src/cellselection.ts) | `CellSelection` as anchor cell and head cell, drawn as a rectangle; row and column selections as special cases. |
| ProseMirror tables | [`src/input.ts`](https://github.com/ProseMirror/prosemirror-tables/blob/master/src/input.ts) | Arrow keys at a cell's edge, Shift-arrows turning a text selection into a cell selection, drag across cells, Backspace clearing cells. |
| Lexical | [`LexicalTableSelection.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-table/src/LexicalTableSelection.ts), [`LexicalTableSelectionHelpers.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-table/src/LexicalTableSelectionHelpers.ts), [`LexicalTableObserver.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-table/src/LexicalTableObserver.ts) | A table selection type and the large set of key and pointer cases around it. |
| Tiptap | [`keepCursorInTable.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-table/src/table/utilities/keepCursorInTable.ts), [`deleteTableWhenAllCellsSelected.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-table/src/table/utilities/deleteTableWhenAllCellsSelected.ts) | Two rules worth copying as they are. |
| ProseMirror | [`src/gapcursor.ts`](https://github.com/ProseMirror/prosemirror-gapcursor/blob/master/src/gapcursor.ts) | A caret before or after a table that is first or last in the document. |
| Tiptap | [`NodeRangeSelection.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-node-range/src/helpers/NodeRangeSelection.ts) | Selecting whole blocks as a range, the behavior for a text selection crossing an island. |

## Copy, paste and formats (TBL-25 to TBL-29)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror tables | [`src/copypaste.ts`](https://github.com/ProseMirror/prosemirror-tables/blob/master/src/copypaste.ts) | Pasting a rectangle of cells into a cell selection: clipping, repeating and growing the table. |
| BlockNote | [`normalizeSpreadsheetHTML.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/clipboard/fromClipboard/normalizeSpreadsheetHTML.ts), [`normalizeImportedTables.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/blocks/Table/normalizeImportedTables.ts) | Cleaning tables that come from spreadsheets and other apps. |
| Lexical | [`TableImportExtension.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-table/src/TableImportExtension.ts) | HTML table import rules. |
| Tiptap | [`markdown.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-table/src/table/utilities/markdown.ts) | Pipe tables with alignment, in and out. |
| Zed | [`html_rendering.rs`](https://github.com/zed-industries/zed/blob/main/crates/markdown/src/html/html_rendering.rs), [`parser.rs`](https://github.com/zed-industries/zed/blob/main/crates/markdown/src/parser.rs) | Parsing Markdown and HTML tables in Rust and laying them out in a GPU element tree. |

## Collaboration (TBL-31)

| Project | Source | What to take from it |
|---|---|---|
| Loro | [`undo/movable_list.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/undo/movable_list.rs) | Undo of a move in a movable list while others edit. |
| Yjs binding | [`sync-plugin.js`](https://github.com/yjs/y-prosemirror/blob/master/src/sync-plugin.js) | A tree-shaped table synced node by node: a concurrent row insert and column insert leaves rows of unequal width that the editor must repair. |
| Automerge binding | [`patchesToTr.ts`](https://github.com/automerge/automerge-prosemirror/blob/main/src/patchesToTr.ts) | Turning replicated patches into editor transactions, the path every remote table edit takes. |
| BlockNote | [`YSync.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/y/extensions/YSync.ts) | Where a block editor hooks its table block into sync. |
