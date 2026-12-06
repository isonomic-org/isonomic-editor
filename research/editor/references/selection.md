# References: Positions and selection

How the best editors build what [features/selection.md](../features/selection.md) lists. Links are to each project's default branch as of 2026-12-06.

## Positions, order and affinity (SEL-01 to SEL-07)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/resolvedpos.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/resolvedpos.ts) | A flat integer position resolved once into a path with depth, parent and offsets; every command asks the resolved form. |
| ProseMirror | [`src/map.ts`](https://github.com/ProseMirror/prosemirror-transform/blob/master/src/map.ts) | Mapping a position through a change with a bias (which side an insert at the position goes), the same idea as affinity. |
| Lexical | [`caret/LexicalCaret.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/caret/LexicalCaret.ts) | A caret type with an explicit direction and origin node, built to remove edge-case code from selection handling. |
| Lexical | [`caret/LexicalCaretUtils.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/caret/LexicalCaretUtils.ts) | Converting between carets and selection points, and normalizing a caret to the nearest valid place. |
| Slate | [`interfaces/point.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/interfaces/point.ts) | A point is a path plus an offset; comparison and transform by operation are defined on it. |
| Slate | [`editor/unhang-range.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/editor/unhang-range.ts) | Pulling a range's end back when it hangs at offset 0 of the next block, the triple-click defect every editor meets. |
| Zed | [`src/display_map.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/display_map.rs) | Layers of coordinate spaces (buffer, folds, wraps, blocks) with clipping and a bias at each layer. |
| Zed | [`display_map/wrap_map.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/display_map/wrap_map.rs) | Soft-wrap rows as their own coordinate space; where a wrap boundary belongs is answered with a bias. |
| Zed | [`src/offset_utf16.rs`](https://github.com/zed-industries/zed/blob/main/crates/rope/src/offset_utf16.rs) | Typed offsets per unit so a UTF-16 offset can never be passed as bytes. |
| cosmic-text | [`src/cursor.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/cursor.rs) | A cursor is a line, a byte index and an affinity; the affinity picks the visual side at a wrap or a direction change. |
| Floem | [`editor/visual_line.rs`](https://github.com/lapce/floem/blob/main/src/views/editor/visual_line.rs) | Mapping buffer lines to visual lines and back, with the wrap boundary cases written out. |

## Text selection model (SEL-03 to SEL-05, SEL-15, SEL-22)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/selection.ts`](https://github.com/ProseMirror/prosemirror-state/blob/master/src/selection.ts) | A selection class hierarchy (text, node, all) with bookmarks that map through changes and resolve again. |
| ProseMirror | [`src/selection.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/selection.ts) | Reading and writing the platform selection, and where the two disagree. |
| Lexical | [`src/LexicalSelection.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalSelection.ts) | Range and node selections; anchor and focus points typed as text or element points. |
| Lexical | [`src/range-selection.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-selection/src/range-selection.ts) | Helpers over a range: wrap, set block type, move by unit. |
| Slate | [`interfaces/range.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/interfaces/range.ts) | Anchor and focus, direction, intersection and transform. |
| Slate | [`transforms-selection/move.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/transforms-selection/move.ts) | Moving either edge by distance and unit, forward or reverse. |
| BlockNote | [`selections/textCursorPosition.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/blockManipulation/selections/textCursorPosition.ts) | A block-level view of the caret: the block, its previous, next and parent. |
| BlockNote | [`managers/SelectionManager.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/editor/managers/SelectionManager.ts) | The public selection interface a block editor gives its host. |
| Zed | [`src/selections_collection.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/selections_collection.rs) | Selections held as anchors, resolved lazily to offsets or points; pending and disjoint sets kept sorted and merged. |
| Zed | [`src/selection.rs`](https://github.com/zed-industries/zed/blob/main/crates/text/src/selection.rs) | A selection with start, end, reversed flag and goal column. |
| Floem | [`editor-core/src/selection.rs`](https://github.com/lapce/floem/blob/main/editor-core/src/selection.rs) | Regions with start, end and a remembered horizontal position; merging overlapping regions. |
| Floem | [`editor-core/src/cursor.rs`](https://github.com/lapce/floem/blob/main/editor-core/src/cursor.rs) | Cursor modes and the affinity that goes with an offset. |

## Block, node and cell selection (SEL-08 to SEL-14, SEL-26 to SEL-28)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/selection.ts`](https://github.com/ProseMirror/prosemirror-state/blob/master/src/selection.ts) | Node selection: one node selected whole, and how arrows enter and leave it. |
| ProseMirror | [`src/gapcursor.ts`](https://github.com/ProseMirror/prosemirror-gapcursor/blob/master/src/gapcursor.ts) | A caret at places with no text position, such as between two blocks with no text. |
| ProseMirror | [`src/cellselection.ts`](https://github.com/ProseMirror/prosemirror-tables/blob/master/src/cellselection.ts) | Cell selection as anchor cell and head cell, with rectangular normalization and row or column tests. |
| ProseMirror | [`src/input.ts`](https://github.com/ProseMirror/prosemirror-tables/blob/master/src/input.ts) | Turning a drag or Shift-arrow across cells into a cell selection, and leaving the table with arrows. |
| ProseMirror | [`src/commands.ts`](https://github.com/ProseMirror/prosemirror-commands/blob/master/src/commands.ts) | Select parent node, select all, select node backward and forward. |
| Lexical | [`src/LexicalTableSelection.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-table/src/LexicalTableSelection.ts) | A table selection kept by node keys. |
| Lexical | [`src/useLexicalNodeSelection.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/useLexicalNodeSelection.ts) | Per-node "am I selected" state for blocks that draw their own selection. |
| Tiptap | [`helpers/NodeRangeSelection.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-node-range/src/helpers/NodeRangeSelection.ts) | A selection of a range of whole sibling nodes, the closest match to a block selection. |
| Tiptap | [`commands/selectAll.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/commands/selectAll.ts) | Select all as a command. |
| BlockNote | [`SideMenu/MultipleNodeSelection.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/SideMenu/MultipleNodeSelection.ts) | A multiple-block selection used while dragging. |
| BlockNote | [`NodeSelectionKeyboard/NodeSelectionKeyboard.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/NodeSelectionKeyboard/NodeSelectionKeyboard.ts) | What keys do while a whole block is selected. |
| BlockNote | [`selections/selection.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/blockManipulation/selections/selection.ts) | Reading and setting a selection as a list of blocks. |
| Zed | [`src/columnar_selection.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/columnar_selection.rs) | A rectangular selection built from a drag, for comparison with cell selection. |

## Painting, blink and scrolling into view (SEL-16 to SEL-21, SEL-32)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/decoration.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/decoration.ts) | Decorations as the one mechanism for anything drawn that is not in the document. |
| ProseMirror | [`src/domcoords.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/domcoords.ts) | Coordinates at a position, position at coordinates, and scrolling a rectangle into view through nested scrollers. |
| Lexical | [`src/markSelection.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-utils/src/markSelection.ts) | Drawing a selection with positioned rectangles instead of the platform highlight. |
| Lexical | [`src/selectionAlwaysOnDisplay.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-utils/src/selectionAlwaysOnDisplay.ts) | Keeping the selection visible while focus is elsewhere. |
| BlockNote | [`ShowSelection/ShowSelection.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/ShowSelection/ShowSelection.ts) | Showing the selection as a decoration while a menu has focus. |
| Tiptap | [`selection/selection.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extensions/src/selection/selection.ts) | The same, as a small extension. |
| Tiptap | [`commands/scrollIntoView.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/commands/scrollIntoView.ts) | Scroll into view as an explicit command a transaction can ask for. |
| Zed | [`src/blink_manager.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/blink_manager.rs) | Blink state with an epoch counter: pause on any edit, resume after a delay, stop when unfocused. |
| Zed | [`scroll/autoscroll.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/scroll/autoscroll.rs) | Autoscroll strategies (fit, center, top, newest) requested by the action and resolved at layout. |
| Zed | [`src/element.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/element.rs) | Painting selections as rounded line ranges and carets per selection. |
| Zed | [`src/cursor_animation.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/cursor_animation.rs) | Caret motion animation, to weigh against reduced motion. |
| cosmic-text | [`src/buffer.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/buffer.rs) | Hit testing and highlight rectangles for a selection over shaped, wrapped lines. |

## Anchors and remote selections (SEL-23, SEL-24, SEL-29)

| Project | Source | What to take from it |
|---|---|---|
| Yjs | [`src/utils/RelativePosition.js`](https://github.com/yjs/yjs/blob/main/src/utils/RelativePosition.js) | A position tied to an item ID with an association side; resolves to an index in any later state. |
| Yjs | [`src/cursor-plugin.js`](https://github.com/yjs/y-prosemirror/blob/master/src/cursor-plugin.js) | Local selection published through awareness as two relative positions; remote ones drawn as decorations. |
| Yjs | [`src/positions.js`](https://github.com/yjs/y-prosemirror/blob/master/src/positions.js) | Converting between editor positions and relative positions in a tree-shaped document. |
| Yjs | [`src/awareness.js`](https://github.com/yjs/y-protocols/blob/master/src/awareness.js) | Presence state per client with a clock and a timeout. |
| Yrs | [`yrs/src/sticky_index.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/sticky_index.rs) | The same in Rust, with an explicit association (before or after). |
| Loro | [`src/cursor.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/cursor.rs) | A stable cursor: an operation ID and a side; resolving reports whether the target was deleted and where it moved. |
| Loro | [`src/cursor/common.ts`](https://github.com/loro-dev/loro-prosemirror/blob/main/src/cursor/common.ts) | Mapping an editor selection to stable cursors and back for a block tree. |
| Automerge | [`src/cursor.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/cursor.rs) | A cursor on a sequence element, with a move policy for deleted elements. |
| Lexical | [`src/SyncCursors.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-yjs/src/SyncCursors.ts) | Syncing carets through relative positions and drawing them with names. |
| Tiptap | [`src/collaboration-caret.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-collaboration-caret/src/collaboration-caret.ts) | The host-facing options for remote carets: name, color, render hooks. |
| BlockNote | [`extensions/RelativePositionMapping.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/yjs/extensions/RelativePositionMapping.ts) | Keeping positions valid across remote changes for menus and comments. |
| Zed | [`src/anchor.rs`](https://github.com/zed-industries/zed/blob/main/crates/text/src/anchor.rs) | An anchor is a timestamp, an offset and a bias; comparison needs the buffer. |
| Zed | [`src/anchor.rs`](https://github.com/zed-industries/zed/blob/main/crates/multi_buffer/src/anchor.rs) | Anchors across several buffers shown as one, for comparison with a block tree. |
