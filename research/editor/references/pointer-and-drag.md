# References: Pointer and drag and drop

How the best editors build what [features/pointer-and-drag.md](../features/pointer-and-drag.md) lists. Links are to each project's default branch as of 2026-12-06.

## Clicks and drag selection (PTR-01 to PTR-08, PTR-40)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/input.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/input.ts) | Mouse down handling: click counting for double and triple clicks, a "mouse down" object that decides between selecting, dragging a node and leaving it to the platform. |
| ProseMirror | [`src/domcoords.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/domcoords.ts) | Position at coordinates: the hard cases at line ends, between blocks and in empty blocks. |
| Lexical | [`src/LexicalEvents.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalEvents.ts) | Click, pointer down and selection change handling; triple click fixed up so it does not spill into the next block. |
| Lexical | [`src/caretFromPoint.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-clipboard/src/caretFromPoint.ts) | Getting a caret from a point across browsers. |
| Slate | [`components/editable.tsx`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate-react/src/components/editable.tsx) | Click on a void node selects it; triple click selects the block. |
| Slate | [`editor/unhang-range.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/editor/unhang-range.ts) | Trimming a triple-click range that ends at the start of the next block. |
| Zed | [`element/mouse.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/element/mouse.rs) | The editor's mouse handlers: down, drag, up, move; click count to selection mode (character, word, line); modifiers for adding and extending. |
| Zed | [`src/element.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/element.rs) | Position for a point over the display map, with clipping to valid columns and an "exact" flag for clicks past the line end. |
| Zed | [`src/editor.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/editor.rs) | Begin, update and end selection with a mode, so a double-click drag extends by words. |
| Zed | [`scroll/autoscroll.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/scroll/autoscroll.rs) | Autoscroll during a drag past the edge. |
| Zed | [`src/interactive.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/interactive.rs) | Mouse event types with click count, modifiers and pressed button, as the UI framework delivers them. |
| Floem | [`editor/view.rs`](https://github.com/lapce/floem/blob/main/src/views/editor/view.rs) | Pointer down, move and up for an editor view, including double and triple click. |
| cosmic-text | [`src/edit/editor.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/edit/editor.rs) | Click, double click, triple click and drag as editor actions over a shaped buffer. |
| cosmic-text | [`src/buffer.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/buffer.rs) | Hit testing a point to a cursor with affinity. |

## Controls inside content (PTR-09 to PTR-16)

| Project | Source | What to take from it |
|---|---|---|
| Lexical | [`src/checkList.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-list/src/checkList.ts) | Check list clicks: hit test on the marker area only, toggle, keep focus; also Space on a focused item. |
| Lexical | [`src/LexicalCheckListPlugin.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/LexicalCheckListPlugin.tsx) | Wiring it into the editor. |
| Tiptap | [`task-item/task-item.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-list/src/task-item/task-item.ts) | A to-do item with a real checkbox control and a read-only guard on toggling. |
| Slate | [`ts/check-lists.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/check-lists.tsx) | The smallest check list. |
| Lexical | [`src/ClickableLinkExtension.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-link/src/ClickableLinkExtension.ts) | Opening links on click, with a modifier requirement while editable and scheme checks. |
| Tiptap | [`helpers/clickHandler.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-link/src/helpers/clickHandler.ts) | Link click handling as a small plugin with an "open on click" switch. |
| BlockNote | [`LinkToolbar/protocols.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/LinkToolbar/protocols.ts) | The list of link schemes considered safe. |
| Zed | [`src/hover_links.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/hover_links.rs) | Links that become clickable while a modifier is held: underline on hover, the pointing hand, and navigation on click. |
| Tiptap | [`src/details.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-details/src/details.ts) | A collapsible block whose toggle is a control inside content. |
| Tiptap | [`src/tableOfContents.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-table-of-contents/src/tableOfContents.ts) | A table of contents with entries that scroll to their heading. |

## Block handle and dragging blocks (PTR-17 to PTR-29)

| Project | Source | What to take from it |
|---|---|---|
| BlockNote | [`SideMenu/SideMenu.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/SideMenu/SideMenu.ts) | The side menu: which block the pointer is beside, when the handle shows and hides, freezing it while a menu is open. |
| BlockNote | [`SideMenu/sideMenuHover.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/SideMenu/sideMenuHover.ts) | Finding the hovered block from the pointer's vertical position, including the gutter outside the text. |
| BlockNote | [`SideMenu/dragging.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/SideMenu/dragging.ts) | Starting a drag from the handle: the dragged selection, the drag image, the data put on the drag. |
| BlockNote | [`SideMenu/blockDropHandling.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/SideMenu/blockDropHandling.ts) | What a drop does, in one place. |
| BlockNote | [`SideMenu/blockGeometry.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/SideMenu/blockGeometry.ts) | Block rectangles used for hover and drop. |
| BlockNote | [`DropCursor/DropCursor.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/DropCursor/DropCursor.ts) | The drop line, with depth. |
| BlockNote | [`DropCursor/dropIntoChildren.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/DropCursor/dropIntoChildren.ts) | Deciding between "after this block" and "into it as a child" from the pointer's horizontal position. |
| BlockNote | [`moveBlocks/moveBlocks.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/blockManipulation/commands/moveBlocks/moveBlocks.ts) | The move itself as a command. |
| Tiptap | [`src/drag-handle-plugin.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-drag-handle/src/drag-handle-plugin.ts) | A drag handle positioned beside the hovered node, hidden while typing. |
| Tiptap | [`helpers/dragHandler.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-drag-handle/src/helpers/dragHandler.ts) | Building the dragged range and drag image. |
| Tiptap | [`helpers/findBestDragTarget.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-drag-handle/src/helpers/findBestDragTarget.ts) | Choosing which nested node a handle stands for. |
| Tiptap | [`helpers/edgeDetection.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-drag-handle/src/helpers/edgeDetection.ts) | Edge detection near the top and bottom of a node. |
| Tiptap | [`drop-cursor/drop-cursor.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extensions/src/drop-cursor/drop-cursor.ts) | The drop cursor as an extension. |
| ProseMirror | [`src/dropcursor.ts`](https://github.com/ProseMirror/prosemirror-dropcursor/blob/master/src/dropcursor.ts) | The original drop cursor: a line at the drop position, removed on a timeout or drag end. |
| ProseMirror | [`src/input.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/input.ts) | Drag start, drag over and drop for content: the dragged slice, move versus copy by modifier, and mapping the drop position through the deletion. |
| Lexical | [`src/LexicalDraggableBlockPlugin.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/LexicalDraggableBlockPlugin.tsx) | A draggable block plugin: handle placement, target line, and distance thresholds. |
| Lexical | [`DraggableBlockPlugin/index.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/DraggableBlockPlugin/index.tsx) | Its use in a full editor. |
| Zed | [`elements/div.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/elements/div.rs) | The UI framework's drag support on elements: on drag with a payload and a dragged view, drop targets by payload type, drag-over styling. |
| Zed | [`examples/drag_drop.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/examples/drag_drop.rs) | A minimal drag and drop in that framework. |
| Floem | [`src/event/drag_state.rs`](https://github.com/lapce/floem/blob/main/src/event/drag_state.rs) | Drag state tracking in a Rust UI library: thresholds, the dragged view, release. |

## Files and content from outside (PTR-31 to PTR-33)

| Project | Source | What to take from it |
|---|---|---|
| BlockNote | [`fromClipboard/fileDropExtension.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/clipboard/fromClipboard/fileDropExtension.ts) | Handling a file drop on the editor. |
| BlockNote | [`fromClipboard/handleFileInsertion.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/clipboard/fromClipboard/handleFileInsertion.ts) | One path for pasted and dropped files: pick the block type by media type, insert a placeholder, upload through the host, update the block. |
| Tiptap | [`src/FileHandlePlugin.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-file-handler/src/FileHandlePlugin.ts) | Drop and paste callbacks with allowed media types, leaving storage to the host. |
| Tiptap | [`extensions/drop.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/extensions/drop.ts) | A drop event surfaced to extensions. |
| Lexical | [`DragDropPasteExtension/index.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/DragDropPasteExtension/index.ts) | Files dragged or pasted in, validated by type, turned into image nodes. |
| ProseMirror | [`src/clipboard.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/clipboard.ts) | Parsing dropped or pasted content into a slice, the shared path for both. |
| Zed | [`src/interactive.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/interactive.rs) | File drop events from the platform (entered, pending, submit, exited) with paths. |
| Floem | [`src/event/dropped_file.rs`](https://github.com/lapce/floem/blob/main/src/event/dropped_file.rs) | The dropped-file event of a Rust UI library. |

## Cursors, scrolling and context menus (PTR-15, PTR-25, PTR-34 to PTR-37)

| Project | Source | What to take from it |
|---|---|---|
| Zed | [`src/platform.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/platform.rs) | The cursor style list of the UI framework. |
| Zed | [`elements/list.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/elements/list.rs) | A list with variable row heights, measured lazily, that keeps the scroll anchor on a row. This is the list state our row index uses. |
| Zed | [`src/scroll.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/scroll.rs) | Scroll position as an anchor plus an offset, so remote edits above do not move the view. |
| Zed | [`components/scrollbar.rs`](https://github.com/zed-industries/zed/blob/main/crates/ui/src/components/scrollbar.rs) | A draggable scrollbar with auto-hide. |
| Zed | [`src/mouse_context_menu.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/mouse_context_menu.rs) | A context menu at the click, built from the selection's state. |
| Lexical | [`src/LexicalNodeContextMenuPlugin.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/LexicalNodeContextMenuPlugin.tsx) | A context menu per node. |
| Tiptap | [`utilities/preserveCellSelectionOnContextMenu.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-table/src/table/utilities/preserveCellSelectionOnContextMenu.ts) | Keeping the selection when the secondary button is pressed inside it. |
| Floem | [`src/views/scroll.rs`](https://github.com/lapce/floem/blob/main/src/views/scroll.rs) | A scroll view with bars, wheel handling and "ensure visible". |
| Floem | [`src/views/virtual_stack.rs`](https://github.com/lapce/floem/blob/main/src/views/virtual_stack.rs) | Virtualized rows in a Rust UI library, for comparison with the list state. |
