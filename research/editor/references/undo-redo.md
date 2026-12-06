# References: Undo and redo

How the best editors build what [features/undo-redo.md](../features/undo-redo.md) lists. Links are to each project's default branch as of 2026-12-06.

## History and grouping (UND-01 to UND-13)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/history.ts`](https://github.com/ProseMirror/prosemirror-history/blob/master/src/history.ts) | The reference design for selective undo: a branch of inverted steps with position maps, so local steps can be undone under remote ones. Groups by a time gap (`newGroupDelay`) and by adjacency of the changed range; `closeHistory` forces a boundary. |
| ProseMirror | [`src/inputrules.ts`](https://github.com/ProseMirror/prosemirror-inputrules/blob/master/src/inputrules.ts) | `undoInputRule`: Backspace right after a rule fired gives back the typed text. A second route to UND-12. |
| Lexical | [`lexical-history/src/index.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-history/src/index.ts) | Classifies each change (insert character after selection, delete backward, composing, other) and merges runs of the same class within a delay. A clear table of when to merge; includes the composition case. |
| Lexical | [`LexicalUpdateTags.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalUpdateTags.ts) | `history-merge` and `history-push` tags let any caller force a join or a boundary, as `Store::join_next` does. |
| Slate | [`slate-history/src/with-history.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate-history/src/with-history.ts), [`slate-history/src/history.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate-history/src/history.ts) | Batches of operations with the selection before; merges consecutive text inserts and removes at adjacent offsets. `withoutSaving` and `withoutMerging` scopes. |
| Slate | [`slate-history/src/rebase.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate-history/src/rebase.ts) | Rebasing saved batches over later operations. |
| Tiptap | [`undo-redo/undo-redo.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extensions/src/undo-redo/undo-redo.ts), [`commands/undoInputRule.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/commands/undoInputRule.ts) | The key bindings per platform, including the second redo key. |
| Zed | [`text/src/text.rs`](https://github.com/zed-industries/zed/blob/main/crates/text/src/text.rs), [`text/src/undo_map.rs`](https://github.com/zed-industries/zed/blob/main/crates/text/src/undo_map.rs) | Undo in a replicated buffer as an operation of its own: each edit has an undo count, odd means undone. Transactions group by a time interval and carry the selections before and after. |
| Zed | [`multi_buffer/src/transaction.rs`](https://github.com/zed-industries/zed/blob/main/crates/multi_buffer/src/transaction.rs) | One undo step spanning several buffers. The analog of one step spanning a page and a synced block. |
| Lapce | [`editor-core/src/buffer/mod.rs`](https://github.com/lapce/floem/blob/main/editor-core/src/buffer/mod.rs), [`editor-core/src/editor.rs`](https://github.com/lapce/floem/blob/main/editor-core/src/editor.rs) | Revision-based undo groups over a rope, with edit types that decide grouping. |
| cosmic-text | [`src/edit/editor.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/edit/editor.rs), [`src/edit/vi.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/edit/vi.rs) | A change list an editor can start and finish, which the modal layer feeds to an undo tree. |

## Undo under collaboration (UND-14 to UND-16, UND-24)

| Project | Source | What to take from it |
|---|---|---|
| Loro | [`loro-internal/src/undo.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/undo.rs) | The undo manager we use: local-only, merge interval, excluded origin prefixes, on-push and on-pop hooks for selections, and a maximum number of steps. |
| Loro | [`undo/remap.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/undo/remap.rs), [`undo/tree_revive.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/undo/tree_revive.rs), [`undo/text_styles.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/undo/text_styles.rs) | How an undo is transformed over remote changes, how a deleted tree node is brought back, and how style changes are inverted. The cases UND-16 must test. |
| Yjs | [`utils/UndoManager.js`](https://github.com/yjs/yjs/blob/main/src/utils/UndoManager.js) | Tracked origins decide whose changes are undoable; `captureTimeout` merges; stack items carry metadata for selection restore. Scoping by origin is per-actor undo. |
| Yrs | [`yrs/src/undo.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/undo.rs) | The same manager in Rust. |
| y-prosemirror | [`src/undo-plugin.js`](https://github.com/yjs/y-prosemirror/blob/master/src/undo-plugin.js) | Storing and restoring the selection as relative positions around each stack item. |
| loro-prosemirror | [`src/undo-plugin.ts`](https://github.com/loro-dev/loro-prosemirror/blob/main/src/undo-plugin.ts) | The same over the library we use, with cursors saved on push and restored on pop. |
| Lexical | [`lexical-yjs/src/index.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-yjs/src/index.ts), [`useYjsCollaboration.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/shared/useYjsCollaboration.tsx) | Swapping the local history for the replicated undo manager when collaboration is on. |
| Tiptap | [`collaboration.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-collaboration/src/collaboration.ts), [`helpers/getUndoManager.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-collaboration/src/helpers/getUndoManager.ts) | The same swap, and the warning that both histories must never be on at once. |
| BlockNote | [`yjs/extensions/YUndo.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/yjs/extensions/YUndo.ts), [`extensions/History/History.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/History/History.ts) | A block editor choosing between the two histories. |
| Automerge | [`change_graph.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/change_graph.rs) | No built-in undo: applications invert changes themselves. A reminder of what the library saves us. |
