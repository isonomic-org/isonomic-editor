# References: Rendering and performance

How the best editors build what [features/rendering-and-performance.md](../features/rendering-and-performance.md) lists. Links are to each project's default branch as of 2026-12-06.

## Text shaping, layout and geometry (RND-01, RND-02, RND-42)

| Project | Source | What to take from it |
|---|---|---|
| Zed / GPUI | [`crates/gpui/src/text_system.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/text_system.rs) | The text system of the UI framework under our component library: font resolution, shaping requests, caches of laid-out lines |
| Zed / GPUI | [`crates/gpui/src/text_system/line_layout.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/text_system/line_layout.rs) | Line layouts cached per frame and carried to the next when reused; index for x and x for index, the geometry queries our seam exposes |
| Zed / GPUI | [`crates/gpui/src/text_system/line_wrapper.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/text_system/line_wrapper.rs) | Soft wrapping by measured width with wrap boundaries |
| Zed / GPUI | [`crates/gpui/src/elements/text.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/elements/text.rs) | Styled and interactive text elements: runs, highlights over ranges, hit testing to a byte index |
| cosmic-text | [`src/buffer.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/buffer.rs) | A buffer of lines with shaping and layout done lazily for the visible lines only, and hit testing from a point to a cursor |
| cosmic-text | [`src/shape.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/shape.rs) | Shaping by script run with font fallback, bidirectional reordering, and wrapping into visual lines |
| cosmic-text | [`src/bidi_para.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/bidi_para.rs) | Splitting text into bidirectional paragraphs before shaping |
| cosmic-text | [`src/shape_run_cache.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/shape_run_cache.rs) | A cache of shaped runs keyed by text and attributes, trimmed by age: the model for a projection cache key |
| cosmic-text | [`src/layout.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/layout.rs) | Layout glyphs and lines, the output a caret and a selection are drawn from |
| cosmic-text | [`src/cursor.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/cursor.rs) | A cursor with an affinity, for the two visual places one index can have at a soft wrap |
| cosmic-text | [`src/font/fallback/mod.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/font/fallback/mod.rs) | Font fallback per script and platform |
| Floem | [`src/text/layout.rs`](https://github.com/lapce/floem/blob/main/src/text/layout.rs) | A text layout wrapper with hit testing used by that toolkit's views |
| ProseMirror | [`src/domcoords.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/domcoords.ts) | Position from coordinates and coordinates from position, with the edge cases at line wraps and bidirectional boundaries listed in one place |

## Rows, virtualization and the row index (RND-03 to RND-10, RND-27)

| Project | Source | What to take from it |
|---|---|---|
| Zed / GPUI | [`crates/gpui/src/elements/list.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/elements/list.rs) | The list we use: a tree of item heights, measuring only what is about to show, an overdraw margin, `splice` for changed ranges, and scroll kept as an item and an offset into it |
| Zed / GPUI | [`crates/gpui/src/elements/uniform_list.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/elements/uniform_list.rs) | The cheaper list for rows of one height; the contrast shows why a document needs the measured one |
| Zed | [`crates/sum_tree/src/sum_tree.rs`](https://github.com/zed-industries/zed/blob/main/crates/sum_tree/src/sum_tree.rs) | The balanced tree with summaries behind the list, the rope and every display layer: seek by any summed dimension in O(log n) |
| Zed | [`crates/sum_tree/src/cursor.rs`](https://github.com/zed-industries/zed/blob/main/crates/sum_tree/src/cursor.rs) | Cursors that seek and slice by dimension |
| Zed | [`crates/editor/src/display_map.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/display_map.rs) | Layered maps from buffer to display coordinates (inlays, folds, tabs, wraps, blocks), each updated by the edits of the layer below. The model for a row index of our own if the list's stops being enough |
| Zed | [`crates/editor/src/display_map/fold_map.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/display_map/fold_map.rs) | Folded ranges removed from the display space; our collapsed toggles are the block-level form |
| Zed | [`crates/editor/src/display_map/wrap_map.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/display_map/wrap_map.rs) | Soft wraps computed in the background and interpolated until ready, so a resize never blocks a frame |
| Zed | [`crates/editor/src/display_map/block_map.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/display_map/block_map.rs) | Non-text blocks of any height placed between lines: how an island or an embed takes space in a virtual list |
| Floem | [`src/views/virtual_list.rs`](https://github.com/lapce/floem/blob/main/src/views/virtual_list.rs) | A virtual list in another Rust toolkit |
| Floem | [`src/views/virtual_stack.rs`](https://github.com/lapce/floem/blob/main/src/views/virtual_stack.rs) | Its core: fixed or computed item sizes, visible range from the scroll offset, keyed reuse of views |
| Floem | [`src/views/editor/visual_line.rs`](https://github.com/lapce/floem/blob/main/src/views/editor/visual_line.rs) | Mapping buffer lines to visual lines with wrapping and folding, cached per line and invalidated by edits |
| Slate | [`packages/slate-react/src/chunking/reconcile-children.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate-react/src/chunking/reconcile-children.ts) | Children grouped into a chunk tree so that an edit re-renders a few chunks, and off-screen chunks can skip layout |
| Slate | [`site/examples/ts/huge-document.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/huge-document.tsx) | A stress harness with knobs for block count and chunk size; a good shape for our own `frames` example |
| ProseMirror | [`src/viewdesc.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/viewdesc.ts) | View descriptions matched against the new document so unchanged nodes keep their DOM. No virtualization: the reason large documents are slow there |

## Projection cache and incremental redraw (RND-14, RND-15, RND-33)

| Project | Source | What to take from it |
|---|---|---|
| Lexical | [`packages/lexical/src/LexicalReconciler.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalReconciler.ts) | Reconciliation driven by a set of dirty nodes: only what a transaction marked is touched. Our change summary plays the dirty set |
| Lexical | [`packages/lexical/src/LexicalUpdates.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalUpdates.ts) | Updates batched and committed once per tick |
| Lexical | [`packages/lexical/src/LexicalGC.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalGC.ts) | Dropping state for nodes that left the document |
| ProseMirror | [`src/viewdesc.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/viewdesc.ts) | Identity comparison of immutable nodes: an unchanged subtree is the same object, so it is skipped. Our per-block revision is the same test |
| BlockNote | [`packages/core/src/pm-nodes/createBlockNodeView.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/pm-nodes/createBlockNodeView.ts) | A view per block that updates in place when only attributes change |
| Zed | [`crates/editor/src/element.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/element.rs) | One element that lays out only the visible rows each frame and reuses line layouts from the text system's cache |
| Zed / GPUI | [`crates/gpui/src/window.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/window.rs) | The frame phases (layout, prepaint, paint) and reuse of a view's previous frame when it was not notified. The frame contract we follow |
| Zed | [`crates/rope/src/rope.rs`](https://github.com/zed-industries/zed/blob/main/crates/rope/src/rope.rs) | Text in a tree of chunks so snapshots are cheap and edits are local |
| Lapce | [`lapce-app/src/editor/view.rs`](https://github.com/lapce/lapce/blob/master/lapce-app/src/editor/view.rs) | Painting an editor from cached visual lines for the visible range |
| Floem | [`src/views/editor/layout.rs`](https://github.com/lapce/floem/blob/main/src/views/editor/layout.rs) | Per-line text layouts cached with the font and width they were made for |

## Painting selections, carets and decorations (RND-16 to RND-26)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/decoration.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/decoration.ts) | Decorations (inline, node, widget) in a persistent set mapped through changes, never part of the document. The definition we follow |
| Zed | [`crates/editor/src/element.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/element.rs) | Selections painted as rounded regions per row, carets per selection, remote selections in each peer's color |
| Zed | [`crates/editor/src/blink_manager.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/blink_manager.rs) | Caret blink: paused while typing, resumed after an interval, stopped when unfocused |
| Zed | [`crates/editor/src/display_map/custom_highlights.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/display_map/custom_highlights.rs) | Highlight layers merged while iterating visible text |
| Zed | [`crates/editor/src/display_map/inlay_map.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/display_map/inlay_map.rs) | Text shown that is not in the buffer: how ghost text from an agent is laid out without entering the document |
| Zed / GPUI | [`crates/gpui/src/scene.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/scene.rs) | The primitives a frame is made of (quads, underlines, glyphs), batched for the GPU |
| Lexical | [`packages/lexical-utils/src/selectionAlwaysOnDisplay.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-utils/src/selectionAlwaysOnDisplay.ts) | Keeping the selection painted when the editor loses focus |
| BlockNote | [`packages/core/src/extensions/ShowSelection/ShowSelection.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/ShowSelection/ShowSelection.ts) | The same as a decoration while a menu has focus |
| BlockNote | [`packages/core/src/extensions/SyntaxHighlighting/SyntaxHighlighting.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/SyntaxHighlighting/SyntaxHighlighting.ts) | Code coloring as decorations computed lazily per code block |
| Tiptap | [`packages/extension-code-block-lowlight/src/lowlight-plugin.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-code-block-lowlight/src/lowlight-plugin.ts) | Recomputing code decorations only when a code block changed |
| Yjs binding | [`src/cursor-plugin.js`](https://github.com/yjs/y-prosemirror/blob/master/src/cursor-plugin.js) | Remote carets and selections as decorations built from presence state |
| Loro binding | [`src/cursor/awareness.ts`](https://github.com/loro-dev/loro-prosemirror/blob/main/src/cursor/awareness.ts) | The same over the replication library we use |
| cosmic-text | [`src/edit/editor.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/edit/editor.rs) | Drawing selection rectangles and the caret from layout runs, including right-to-left runs |
| cosmic-text | [`src/edit/syntect.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/edit/syntect.rs) | Syntax highlighting applied as attribute spans with per-line parser state cached |

## Scrolling (RND-10 to RND-13, RND-34)

| Project | Source | What to take from it |
|---|---|---|
| Zed | [`crates/editor/src/scroll.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/scroll.rs) | The scroll position held as an anchor in the text plus an offset, so remote edits above do not move what the user is reading |
| Zed | [`crates/editor/src/scroll/autoscroll.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/scroll/autoscroll.rs) | Strategies for bringing the caret into view: fit, center, top, with margins |
| Zed | [`crates/editor/src/element/mouse.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/element/mouse.rs) | Drag selection that scrolls at the edges at a speed that grows with distance |
| Slate | [`site/examples/ts/scroll-into-view.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/scroll-into-view.tsx) | Scrolling the selection into view inside a nested scroller |
| ProseMirror | [`src/domcoords.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/domcoords.ts) | `scrollRectIntoView` with thresholds and margins, and storing and restoring scroll position around a redraw |

## Opening large documents (RND-29 to RND-32, RND-36, RND-37)

| Project | Source | What to take from it |
|---|---|---|
| Loro | [`crates/loro-internal/src/encoding/fast_snapshot.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/encoding/fast_snapshot.rs) | A snapshot that stores current state apart from history, so opening need not replay operations |
| Loro | [`crates/loro-internal/src/state/container_store.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/state/container_store.rs) | Containers decoded lazily on first access. With one text container per block, this is what could make a 50,000-block open cheap |
| Loro | [`crates/loro-internal/src/encoding/shallow_snapshot.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/encoding/shallow_snapshot.rs) | Snapshots with trimmed history: smaller to read |
| Zed | [`crates/project/src/buffer_store.rs`](https://github.com/zed-industries/zed/blob/main/crates/project/src/buffer_store.rs) | Loading buffers on background tasks and handing them to the view when ready |
| Zed | [`crates/language/src/buffer.rs`](https://github.com/zed-industries/zed/blob/main/crates/language/src/buffer.rs) | Immutable buffer snapshots handed to background work (parsing, search) while the foreground keeps editing |

## Measuring and testing rendering (RND-15, RND-38, RND-39)

| Project | Source | What to take from it |
|---|---|---|
| Zed | [`crates/editor/src/test/editor_test_context.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/test/editor_test_context.rs) | A headless test context for an editor view: simulated keys, assertions on text with selection markers |
| Zed | [`crates/editor/src/editor_tests.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/editor_tests.rs) | Tests of layout-dependent behavior (wrapping, scrolling) with a deterministic executor |
| Zed | [`crates/sum_tree/src/property_test.rs`](https://github.com/zed-industries/zed/blob/main/crates/sum_tree/src/property_test.rs) | Property tests for the index structure |
| Floem | [`src/inspector/profiler.rs`](https://github.com/lapce/floem/blob/main/src/inspector/profiler.rs) | A built-in frame profiler recording time per phase |
