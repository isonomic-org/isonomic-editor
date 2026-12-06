# References: Store and transactions

How the best editors build what [features/store-and-transactions.md](../features/store-and-transactions.md) lists. Links are to each project's default branch as of 2026-12-06.

## Transactions and the single entry point (STO-01 to STO-06)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/transaction.ts`](https://github.com/ProseMirror/prosemirror-state/blob/master/src/transaction.ts), [`src/state.ts`](https://github.com/ProseMirror/prosemirror-state/blob/master/src/state.ts) | A transaction is steps plus selection plus metadata; `apply` gives a new state. Plugins may append transactions, which is the same idea as our normalize pass inside the transaction. |
| ProseMirror | [`src/step.ts`](https://github.com/ProseMirror/prosemirror-transform/blob/master/src/step.ts), [`src/replace_step.ts`](https://github.com/ProseMirror/prosemirror-transform/blob/master/src/replace_step.ts), [`src/map.ts`](https://github.com/ProseMirror/prosemirror-transform/blob/master/src/map.ts) | A small closed set of steps, each invertible and each with a position map. Our primitive operations are the same idea with IDs in place of positions, so no map is needed. |
| Lexical | [`LexicalUpdates.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalUpdates.ts), [`LexicalUpdateTags.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalUpdateTags.ts) | Updates batched into one commit, node transforms run to a fixed point inside it, and tags (history-merge, paste, collaboration) that say what an update is for. Compare our `Intent` and the bounded normalize passes. |
| Slate | [`interfaces/operation.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/interfaces/operation.ts), [`core/apply.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/core/apply.ts) | Nine low-level operations and one `apply`; everything else composes them. |
| Slate | [`core/normalize-node.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/core/normalize-node.ts), [`editor/normalize.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/editor/normalize.ts) | Dirty-path normalization with an iteration cap that throws. We cap and stop instead of throwing. |
| BlockNote | [`api/getBlocksChangedByTransaction.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/getBlocksChangedByTransaction.ts) | Turns a transaction into a per-block change list (inserted, deleted, moved, updated). The shape of our `Changes`. |
| Zed | [`text/src/text.rs`](https://github.com/zed-industries/zed/blob/main/crates/text/src/text.rs), [`language/src/buffer.rs`](https://github.com/zed-industries/zed/blob/main/crates/language/src/buffer.rs) | A replicated text buffer whose edits are operations with timestamps, grouped into transactions, with subscriptions that report edited ranges. The range-level summary STO-06 lacks. |
| Zed | [`text/src/patch.rs`](https://github.com/zed-industries/zed/blob/main/crates/text/src/patch.rs), [`text/src/subscription.rs`](https://github.com/zed-industries/zed/blob/main/crates/text/src/subscription.rs) | Composable patches of old-range to new-range edits handed to each layer above the buffer. |

## The replicated document (STO-07 to STO-13)

| Project | Source | What to take from it |
|---|---|---|
| Loro | [`loro/src/lib.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro/src/lib.rs), [`loro-internal/src/loro.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/loro.rs) | The document interface: containers, commit with origin, import and export, subscriptions. |
| Loro | [`loro-internal/src/txn.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/txn.rs) | How a commit groups operations and carries an origin and message. |
| Loro | [`loro-internal/src/handler.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/handler.rs), [`handler/tree.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/handler/tree.rs) | Text, map and tree handlers; which calls take bytes, Unicode or UTF-16 indices. |
| Loro | [`container/richtext/config.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/container/richtext/config.rs) | The style configuration: which marks expand at which edge. |
| Loro | [`loro-internal/src/event.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/event.rs), [`diff_calc.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/diff_calc.rs) | Events as per-container diffs; what is and is not reported, which is why we keep a full-read fallback. |
| Yjs | [`utils/Transaction.js`](https://github.com/yjs/yjs/blob/main/src/utils/Transaction.js), [`utils/Doc.js`](https://github.com/yjs/yjs/blob/main/src/utils/Doc.js) | Transactions with an origin, observers called once per transaction, cleanup and merge of structs afterwards. |
| Yrs | [`yrs/src/transaction.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/transaction.rs), [`yrs/src/types/text.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/types/text.rs) | The Rust form: read and write transactions as borrow-checked guards; formatted text with attributes. |
| Automerge | [`autocommit.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/autocommit.rs), [`transaction/inner.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/transaction/inner.rs) | Implicit and manual transactions over one document; rollback on failure. |
| Automerge | [`patches/patch_log.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/patches/patch_log.rs) | A patch log that turns any change, local or remote, into the same list of patches for the view. |
| y-prosemirror | [`src/sync-plugin.js`](https://github.com/yjs/y-prosemirror/blob/master/src/sync-plugin.js) | A binding that keeps an editor tree and a replicated tree equal in both directions; the hard cases are in how it diffs on a remote change. Our store owns both sides, so it never diffs. |
| loro-prosemirror | [`src/sync-plugin.ts`](https://github.com/loro-dev/loro-prosemirror/blob/main/src/sync-plugin.ts), [`src/lib.ts`](https://github.com/loro-dev/loro-prosemirror/blob/main/src/lib.ts) | The same binding over the library we use: how a tree of nodes maps to containers. |
| automerge-prosemirror | [`src/pmToAm.ts`](https://github.com/automerge/automerge-prosemirror/blob/main/src/pmToAm.ts), [`src/patchesToTr.ts`](https://github.com/automerge/automerge-prosemirror/blob/main/src/patchesToTr.ts) | Steps to replicated changes and patches back to steps; a block marker inside one text sequence instead of a tree. |

## Anchors (STO-17 to STO-19)

| Project | Source | What to take from it |
|---|---|---|
| Loro | [`loro-internal/src/cursor.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/cursor.rs) | A cursor is the ID of a neighboring element plus a side; it resolves after any edit, and reports when its element was deleted. |
| Yjs | [`utils/RelativePosition.js`](https://github.com/yjs/yjs/blob/main/src/utils/RelativePosition.js) | Relative positions with an association (before or after), encodable for presence. |
| Yrs | [`yrs/src/sticky_index.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/sticky_index.rs) | The same in Rust, named for what it does. |
| Automerge | [`cursor.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/cursor.rs) | Cursors by operation ID, with a move policy at a deleted element. |
| Zed | [`text/src/anchor.rs`](https://github.com/zed-industries/zed/blob/main/crates/text/src/anchor.rs), [`multi_buffer/src/anchor.rs`](https://github.com/zed-industries/zed/blob/main/crates/multi_buffer/src/anchor.rs) | Anchors with a bias (left or right) used for every selection, diagnostic and fold. The proof that "everything long-lived is an anchor" scales. |
| Slate | [`interfaces/point-ref.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/interfaces/point-ref.ts), [`interfaces/range-ref.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/interfaces/range-ref.ts) | Refs transformed by each operation, with an affinity. The local-only version of an anchor. |
| ProseMirror | [`src/map.ts`](https://github.com/ProseMirror/prosemirror-transform/blob/master/src/map.ts) | Position mapping with an association and "was deleted" results. |

## Saving, snapshots and history (STO-20, STO-21, STO-25 to STO-29)

| Project | Source | What to take from it |
|---|---|---|
| Loro | [`encoding/fast_snapshot.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/encoding/fast_snapshot.rs), [`encoding/shallow_snapshot.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/encoding/shallow_snapshot.rs) | A snapshot that stores state and history apart so state loads first, and a shallow snapshot that cuts history at a version. |
| Loro | [`oplog/change_store.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/oplog/change_store.rs), [`fork.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/fork.rs) | History kept in compressed blocks loaded on demand; fork and checkout at a version for read-only history. |
| Yjs | [`utils/Snapshot.js`](https://github.com/yjs/yjs/blob/main/src/utils/Snapshot.js), [`utils/updates.js`](https://github.com/yjs/yjs/blob/main/src/utils/updates.js) | Snapshots as a state vector plus a delete set; merging and diffing updates without loading a document. |
| Automerge | [`change_graph.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/change_graph.rs) | The graph of changes behind "the document at these heads". |
| BlockNote | [`extensions/Versioning/Versioning.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/Versioning/Versioning.ts), [`y/extensions/snapshotPreview.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/y/extensions/snapshotPreview.ts) | Version history as a product feature: list, preview read-only, restore. |
| ProseMirror | [`src/changeset.ts`](https://github.com/ProseMirror/prosemirror-changeset/blob/master/src/changeset.ts) | Building a readable diff between two versions from the steps between them. |
| Zed | [`collab/src/db/queries/buffers.rs`](https://github.com/zed-industries/zed/blob/main/crates/collab/src/db/queries/buffers.rs) | A server that stores operations per buffer with periodic snapshots: the engine replica's job. |
