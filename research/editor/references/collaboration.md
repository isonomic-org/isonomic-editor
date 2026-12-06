# References: Collaboration and sync

How the best editors build what [features/collaboration.md](../features/collaboration.md) lists. Links are to each project's default branch as of 2026-12-06.

## Sync by version (COL-01 to COL-05, COL-21 to COL-24)

| Project | Source | What to take from it |
|---|---|---|
| Loro | [`loro-internal/src/version.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/version.rs), [`version/frontiers.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/version/frontiers.rs) | Version vectors and frontiers: the two ways to say "what I have". `Store::version` is the first. |
| Loro | [`loro-internal/src/encoding.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/encoding.rs), [`oplog/pending_changes.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/oplog/pending_changes.rs) | Export modes (snapshot, updates since, shallow) and the queue for updates whose dependencies have not arrived. |
| Yjs | [`utils/encoding.js`](https://github.com/yjs/yjs/blob/main/src/utils/encoding.js), [`utils/updates.js`](https://github.com/yjs/yjs/blob/main/src/utils/updates.js) | State vectors, `encodeStateAsUpdate` against a vector, and merging updates without a document. |
| y-protocols | [`src/sync.js`](https://github.com/yjs/y-protocols/blob/master/src/sync.js) | The two-step handshake: send my state vector, receive what I lack, then stream. The exact shape S1 asks for. |
| Yrs | [`yrs/src/sync/protocol.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/sync/protocol.rs), [`yrs/src/state_vector.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/state_vector.rs) | The same protocol in Rust, as a trait a server implements. |
| Automerge | [`sync.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/sync.rs), [`sync/state.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/sync/state.rs), [`sync/bloom.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/sync/bloom.rs) | A sync protocol with per-peer state and Bloom filters, built for unreliable, at-most-once channels like our SDK events. |
| ProseMirror | [`src/collab.ts`](https://github.com/ProseMirror/prosemirror-collab/blob/master/src/collab.ts) | The central-authority alternative: a version counter, unconfirmed steps, rebase on receive. What we avoid needing a server for. |
| Zed | [`text/src/network.rs`](https://github.com/zed-industries/zed/blob/main/crates/text/src/network.rs), [`text/src/operation_queue.rs`](https://github.com/zed-industries/zed/blob/main/crates/text/src/operation_queue.rs) | A test network that delays, reorders and duplicates messages between replicas, and a queue for deferred operations. The harness for COL-05 and COL-13. |
| Zed | [`collab/src/rpc.rs`](https://github.com/zed-industries/zed/blob/main/crates/collab/src/rpc.rs), [`project/src/buffer_store.rs`](https://github.com/zed-industries/zed/blob/main/crates/project/src/buffer_store.rs) | A host and guests exchanging buffer operations with catch-up on join. |

## Merging text, marks and trees (COL-06 to COL-11)

| Project | Source | What to take from it |
|---|---|---|
| Loro | [`container/richtext/fugue_span.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/container/richtext/fugue_span.rs), [`container/richtext/tracker.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/container/richtext/tracker.rs) | The sequence algorithm for text (no interleaving of concurrent runs) and the tracker that replays concurrent edits. |
| Loro | [`container/richtext.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/container/richtext.rs) | Rich text styles as anchor pairs with per-key expand rules; how concurrent bold and unbold resolve. |
| Loro | [`diff_calc/tree.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/diff_calc/tree.rs), [`container/tree/tree_op.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/container/tree/tree_op.rs) | Concurrent moves in a tree: a move that would make a cycle is skipped on every replica alike. |
| Loro | [`state/movable_list_state.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/state/movable_list_state.rs) | A list whose items can be moved and set concurrently without duplication. The structure for table rows and columns. |
| Yjs | [`structs/Item.js`](https://github.com/yjs/yjs/blob/main/src/structs/Item.js) | The integration rule for concurrent inserts at one position, in about a hundred lines. |
| Yrs | [`yrs/src/block.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/block.rs), [`yrs/src/types/weak.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/types/weak.rs) | The same rule in Rust, and weak links (quotations of ranges) as a way to reference content without copying it. |
| Automerge | [`marks.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/marks.rs), [`text_value.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/text_value.rs) | Marks with expand policies in a second library; text indexed in a configurable unit. |
| automerge-prosemirror | [`src/maintainSpans.ts`](https://github.com/automerge/automerge-prosemirror/blob/main/src/maintainSpans.ts), [`src/amToPm.ts`](https://github.com/automerge/automerge-prosemirror/blob/main/src/amToPm.ts) | Blocks as markers inside one text sequence: splits and joins merge well, moves do not. The trade we made the other way. |
| y-prosemirror | [`src/sync-plugin.js`](https://github.com/yjs/y-prosemirror/blob/master/src/sync-plugin.js), [`src/sync-utils.js`](https://github.com/yjs/y-prosemirror/blob/master/src/sync-utils.js) | What a schema-checked editor must do when a merge yields content its schema forbids. Our answer is the deterministic normalize pass. |
| Lexical | [`lexical-yjs/src/SyncEditorStates.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-yjs/src/SyncEditorStates.ts), [`CollabElementNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-yjs/src/CollabElementNode.ts) | A second binding design: a parallel tree of collaboration nodes mirrored both ways. |
| BlockNote | [`yjs/extensions/YSync.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/yjs/extensions/YSync.ts), [`yjs/extensions/FixUpSchema.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/yjs/extensions/FixUpSchema.ts) | A block editor's repair of documents that arrive invalid after a merge. |
| Slate | [`site/examples/ts/collaboration.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/collaboration.tsx) | A minimal collaborative setup over operations, useful as a contrast. |

## Presence and remote carets (COL-15 to COL-19)

| Project | Source | What to take from it |
|---|---|---|
| y-protocols | [`src/awareness.js`](https://github.com/yjs/y-protocols/blob/master/src/awareness.js) | Presence as a small last-writer-wins map per client with a clock and a timeout; not part of the document. |
| Yrs | [`yrs/src/sync/awareness.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/sync/awareness.rs) | The same in Rust. |
| Loro | [`loro-internal/src/awareness.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/awareness.rs) | Ephemeral state with expiry beside the document. We do not depend on it; our presence rides SDK events. |
| y-prosemirror | [`src/cursor-plugin.js`](https://github.com/yjs/y-prosemirror/blob/master/src/cursor-plugin.js), [`src/positions.js`](https://github.com/yjs/y-prosemirror/blob/master/src/positions.js) | Remote carets as decorations built from relative positions carried in presence. |
| loro-prosemirror | [`src/cursor/ephemeral.ts`](https://github.com/loro-dev/loro-prosemirror/blob/main/src/cursor/ephemeral.ts), [`src/cursor/common.ts`](https://github.com/loro-dev/loro-prosemirror/blob/main/src/cursor/common.ts) | The same over the library we use: cursors encoded into presence and resolved on each peer. |
| Lexical | [`lexical-yjs/src/SyncCursors.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-yjs/src/SyncCursors.ts) | Drawing remote selections as positioned rectangles, and keeping the local selection right after a remote change. |
| Tiptap | [`collaboration-caret.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-collaboration-caret/src/collaboration-caret.ts) | The caret with a name label and color, as configuration. |
| BlockNote | [`yjs/extensions/YCursorPlugin.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/yjs/extensions/YCursorPlugin.ts), [`user/userColors.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/user/userColors.ts) | Label shown on hover or activity, and a color assigned per user. |
| Zed | [`editor/src/selections_collection.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/selections_collection.rs), [`editor/src/element.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/element.rs) | Local selections held as anchors and resolved against each snapshot; remote selections painted per collaborator, and following a collaborator. |

## Attribution, suggestions, history (COL-25 to COL-28)

| Project | Source | What to take from it |
|---|---|---|
| BlockNote | [`y/extensions/AttributionExtension.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/y/extensions/AttributionExtension.ts), [`y/extensions/Suggestions.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/y/extensions/Suggestions.ts) | Who-wrote-what and suggestions built on the replicated document's own history. |
| BlockNote | [`comments/threadstore/ThreadStore.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/comments/threadstore/ThreadStore.ts), [`yjs/comments/YjsThreadStore.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/yjs/comments/YjsThreadStore.ts) | Threads stored beside the document behind a store interface, with an authorization layer. |
| y-prosemirror | [`src/suggestion-caret.js`](https://github.com/yjs/y-prosemirror/blob/master/src/suggestion-caret.js), [`src/transformers/rendered-attributions.js`](https://github.com/yjs/y-prosemirror/blob/master/src/transformers/rendered-attributions.js) | Rendering attributed and suggested ranges. |
| Lexical | [`CommentPlugin/index.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/CommentPlugin/index.tsx), [`lexical-mark/src/MarkNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-mark/src/MarkNode.ts) | Comments anchored by mark nodes in the document. The design we chose against: resolving a thread edits the text. |
| Loro | [`encoding/shallow_snapshot.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/encoding/shallow_snapshot.rs) | Trimming history at a version, and what a trimmed document can no longer merge. |
| Yjs | [`utils/Snapshot.js`](https://github.com/yjs/yjs/blob/main/src/utils/Snapshot.js) | Snapshots for version history; needs garbage collection off, a cost to know. |
