# Strategy: Store and transactions

## What it is

`editor-store` holds the one replicated document behind a page and the current snapshot of it. It is the only crate that names the replication library. Everything that changes a document is a `Transaction` handed to `Store::apply`.

## Where we stand

Transactions, atomicity, the normalize pass, change summaries by block, anchors, open and export are done (STO-01 to STO-05, STO-07 to STO-14, STO-16 to STO-24). Named actors, range-level summaries, appended updates, compaction, checkpoints and the change feed are not (STO-06, STO-15, STO-25 to STO-29). See [features/store-and-transactions.md](../features/store-and-transactions.md).

## Design

1. **One door.** Commands are pure functions that return a transaction; only `Store::apply` runs one. There is no second way to change a document, so undo, sync, limits and normalization cannot be skipped by accident.
2. **The snapshot is applied first, the replicated document second, and they are compared.** `apply_ops` applies each operation to the model snapshot (which enforces limits and schema), writes it to the replicated document, then reads the text back and adopts what the library holds if it differs. The snapshot is therefore never a guess about what was stored.
3. **Atomic or nothing.** If any operation or repair fails, the store rebuilds from the replicated document and reports an error; no partial transaction is visible or undoable.
4. **Normalization inside the transaction, bounded.** The normalizer is given the snapshot and the change summary and returns operations. It runs at most four passes; a valid document yields none. Repairs after a local transaction ride in the same undo step. Repairs after an import are committed under a system origin that undo ignores.
5. **Sub-objects are born with their block.** The text object is created in the operation that inserts the block. If it were created on first use, two replicas typing into the same new block would each create one and the merge would keep only one of them, losing text.
6. **Props and tunes are values, not objects.** They sit on the block's own map under prefixed keys. Two replicas setting different props both win; the same prop is last writer wins. One nested object per block keeps documents small and opening fast.
7. **Units stop at the store's edge.** The model speaks UTF-8 bytes. The library's cursors and mark removal speak Unicode indices. Conversion lives in `write.rs`, `read.rs`, `Store::anchor` and `Store::resolve`, and nowhere else in the workspace.
8. **Change summaries drive everything above.** `Changes` lists blocks added, removed, moved and changed. The view re-projects only those; the search refreshes only those; the change feed will stream them. Local, undo, redo and remote changes all produce the same summary, so the view has one code path.
9. **Incremental reads, with a safe fallback.** During undo, redo and import the store listens to the library's events and refreshes only the blocks named. If the tree's shape changed, or nothing was reported for an act that did something, it re-reads the whole document. `full_reads` is a counter tests hold at zero for text-only changes.
10. **Anchors, not offsets, for anything that outlives an edit.** Selection ends, find matches kept across edits, comment ranges, remote carets and an agent's insertion point are anchors resolved through the store. An anchor whose block is gone resolves to none and the holder decides what to do.
11. **Intent and actor on every transaction.** Intent groups undo steps today. The actor (user, named agent, remote peer) is the next field: attribution, per-actor undo and suggestion mode all read it.
12. **Saving is appended updates plus a background snapshot.** After each transaction the host appends `export_since(last_saved_version)`; now and then a full snapshot is written off the main thread and the log is cut. Until the documents interface exists the window holds the only replica and saves through blobs.
13. **Range-level changes are worth adding.** A summary that says which byte ranges of a block changed lets the search, the spell-check source and the accessibility layer avoid re-reading whole blocks. It is cheap to produce: the operations already carry the ranges.

## What we take from the references

Sources are in [references/store-and-transactions.md](../references/store-and-transactions.md).

- A small closed set of invertible operations and a single apply function, as every reference editor has. With IDs as addresses we need no position maps.
- Bounded fixed-point normalization inside the update, rather than a pass that may loop or throw.
- Bindings that keep an editor tree and a replicated tree in step are the largest source of bugs in the reference stack (diffing on remote change, selection restore, duplicate IDs). Owning both sides in one store removes the binding.
- Anchors with a side or bias for everything long-lived, as the reference code editor does for selections, folds and diagnostics.
- Snapshots that load state before history, and shallow snapshots for compaction, are in the replication library already; we need to call them, not build them.

## Order of work

1. Actor on `Transaction` and in the commit metadata (M2, small). Unblocks per-actor undo and attribution.
2. Text ranges in `Changes` (M2).
3. Appended update per transaction, with a test that replaying the log equals the snapshot (M2).
4. A read-only `Store` opened at a version, and a diff of two snapshots as `Changes` (M5; `read::diff` already compares two documents).
5. Checkpoints and compaction behind the documents interface (M5, waits on S1).
6. Change feed as a stream of `Changes` (M5).

## Open questions

- Should a failed transaction return the error to the command's caller with the operation that failed, for diagnostics? Today it is an error value without an index.
- Four normalize passes are enough for today's three rules. Table and column rules may need a stated bound per rule instead of a global one.
- Where is the last saved version kept when the window crashes between an append and a snapshot? The answer belongs with S1.
