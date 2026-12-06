# Strategy: Collaboration and sync

## What it is

Several replicas of one document (the engine's, each window's, each agent actor's) edit at once, online or not, and end identical. The store merges; the SDK moves bytes; the view shows other people's carets. No server decides an order.

## Where we stand

The store can say its version, export what another replica lacks and import bytes; text, marks, tree and props merge; a two-peer random run converges (COL-01 to COL-04, COL-06 to COL-12). There is no transport, no presence, no named actors, no compaction (COL-17 to COL-28). See [features/collaboration.md](../features/collaboration.md).

## Design

1. **State-based merge, no central order.** Every replica holds the full replicated document. Any two that have seen the same updates hold the same document, whatever order the updates came in. A window can therefore edit with the engine unreachable and merge later.
2. **Sync is three calls.** `version()`, `export_since(version)` and `import(bytes)`. On connect each side sends its version, receives what it lacks, then streams each transaction's update. The interface carries opaque bytes, so the SDK and the engine never parse a document.
3. **Delivery may be lossy; versions repair it.** SDK events are at most once. A replica that sees a gap (an import that leaves updates pending) asks again by version. No update needs to be acknowledged one by one.
4. **One replicated document per page.** Cross-block transactions, moves and one undo history need a single document. A synced block is its own document, referenced by ID; it syncs and compacts on its own.
5. **Structure that merges without repair where we can choose it.** Blocks live in a movable tree (concurrent moves cannot form a cycle). Props are last writer wins per key. Text objects are created with their block. Table rows and columns are ordered ID lists with cells keyed by both IDs, so a row insert and a column insert never conflict.
6. **Where merges can break a rule, repair is deterministic.** After every import the normalizer runs. It is a pure function of the document, a no-op on a valid one, and never deletes content (an illegal child is lifted out). Two replicas that repair the same merged state produce the same operations, so repairs converge instead of fighting. Repairs are committed under a system origin and are not undoable.
7. **The view has one path for all change.** An import returns the same `Changes` as a local transaction. The view re-projects the named blocks, keeps the first visible row where it is, and re-resolves the selection. There is no "remote mode".
8. **Everything a person is in the middle of survives a remote change.** The selection is held as anchors and re-resolved. A composition keeps its marked range by anchors. An open menu re-reads its query from the document or closes. A drag re-validates its drop place on drop. A collapsed toggle that a peer turned into another kind stops hiding rows.
9. **Presence is beside the document.** Carets, selections, names and colors travel as SDK events that carry encoded anchors, with a clock and a timeout. They are never in the document, never in undo, and cost nothing to drop. The view draws them as decorations: a caret with a name label, a tinted range, a block halo for block selections.
10. **Identity is (device, process, actor).** The replica number must be unique among everything that ever edits the document. The engine assigns it on open. An agent session is its own actor so its edits are attributed and undone apart.
11. **Limits hold for remote input.** A remote update is input from another person. After import the snapshot is read under the same limits as a load; what exceeds one is truncated or shown as a placeholder locally, and the update itself is never rejected halfway, because a half-applied update would fork the replicas. See [strategy/limits-and-robustness.md](limits-and-robustness.md).
12. **Compaction waits for everyone.** History is trimmed at a checkpoint with a shallow snapshot only when every known replica is past the cut, since a trimmed document cannot merge older edits. A replica that returns from before the cut is offered a reload plus its local changes as a new edit.
13. **Large payloads are chunked or sent as blobs.** Updates over the 1 MiB frame are split with a sequence number and reassembled before import; full snapshots go through the blob interface.

## What we take from the references

Sources are in [references/collaboration.md](../references/collaboration.md).

- The two-step sync handshake by state vector, proven in the reference replication libraries.
- A test network that delays, drops, duplicates and reorders messages between in-process replicas, as the reference code editor uses. Our three-peer fuzz should be built on one.
- Presence as an ephemeral map with expiry, and remote carets as decorations from relative positions.
- The reference bindings show what goes wrong when the editor's schema and the replicated document disagree after a merge. A normalizer that is deterministic and non-destructive is the lesson.
- Comments as marks inside the text make resolving a thread an edit. Ours stay beside the document.
- Blocks as markers inside one long text merge splits well and moves badly. We chose a tree for moves, and accept that a concurrent split and edit of the same block needs care (see open questions).

## Order of work

1. Three-peer convergence fuzz over a lossy test network, with random delivery order (M1 exit criterion).
2. Selection held as anchors between transactions in the view (M2).
3. Targeted conflict tests for every pair in [qa/collaboration.md](../qa/collaboration.md) (M2).
4. Named actors on transactions (M2, with the store work).
5. The adapter to the documents interface, catch-up and streaming (M5, waits on S1).
6. Presence events and remote caret decorations (M5).
7. Chunking, checkpoints, compaction (M5).
8. Attribution, comments, suggestions, synced blocks (M5).

## Open questions

- **Concurrent split.** A split today inserts a new block and moves the tail text into it. If a peer types in the tail at the same time, their text stays in the first block. Is that acceptable, or should a split be modeled so the tail's identity survives?
- **Concurrent join and edit.** A join copies the second block's text into the first and removes the second. A peer's concurrent edit to the second block is lost with it. The reference editors that model blocks as markers in one text do not have this problem.
- **Concurrent convert.** Last writer wins on the kind. If one side converts to code (no marks) while the other adds bold, is the bold kept invisibly or stripped by normalization on both sides?
- How is the replica number assigned before S1, when two windows open the same saved bytes?
