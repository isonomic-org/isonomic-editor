# Features: Collaboration and sync

Specification: B5 (sync, replicas, presence, compaction, wire), B9 (remote carets as decorations), B17 (convergence), B20. Strategy: [strategy/collaboration.md](../strategy/collaboration.md). Test plan: [qa/collaboration.md](../qa/collaboration.md). References: [references/collaboration.md](../references/collaboration.md).

| ID | Feature or interaction | Status | In our code |
|---|---|---|---|
| COL-01 | An opaque version marker to hand to another replica | done | `Store::version` in `crates/editor-store/src/store.rs` |
| COL-02 | Export everything a replica at a version lacks | done | `Store::export_since` |
| COL-03 | Import bytes from another replica, reporting what changed | done | `Store::import` returns `Changes` |
| COL-04 | Importing the same bytes twice changes nothing | done | `Store::import` compares frontiers before and after |
| COL-05 | Updates may arrive in any order and still merge | partial | The replication library holds updates whose dependencies are missing; only the two-peer random run covers it |
| COL-06 | Concurrent text edits in one block merge | done | Test `concurrent_edits_converge` in `crates/editor-store/tests/store.rs` |
| COL-07 | Concurrent mark edits merge, with expand rules agreed by both sides | done | Marks are declared with their expand rule in `Store::blank`; covered by `crates/editor-blocks/tests/convergence.rs` |
| COL-08 | Concurrent block inserts, moves and deletes merge with no cycle | done | The replicated movable tree; `convergence.rs` asserts equal order and a valid tree |
| COL-09 | Concurrent prop and tune edits: last writer wins per key | done | Plain values under prefixed keys (`crates/editor-store/src/write.rs`) |
| COL-10 | Two replicas typing in the same new block lose nothing | done | The text object is created with the block (rule 6) |
| COL-11 | Normalization after import, deterministic, so replicas do not fight | done | `Store::import` runs the normalizer under a system origin; `convergence.rs` syncs until settled |
| COL-12 | Convergence fuzzing, two peers | done | `random_concurrent_editing_converges`: 12 seeds, 160 steps each |
| COL-13 | Convergence fuzzing, three peers and random delivery order | missing | B17 asks for it |
| COL-14 | Remote changes reach the view by the same path as local ones | partial | `Changes` is the same type; no transport delivers remote updates to a window yet |
| COL-15 | The local selection follows remote edits | partial | Anchors exist (`Store::anchor`, `Store::resolve`); the view holds plain positions between transactions |
| COL-16 | A remote edit never moves the local scroll position | partial | The row index keeps the first visible row (B9); not tested with a remote update |
| COL-17 | Presence: remote carets and selections with a name and color | missing | M5; travels as SDK events that carry anchors |
| COL-18 | Presence expiry when a peer goes away | missing | M5 |
| COL-19 | Follow a collaborator's view | missing | Not in the specification; listed for completeness |
| COL-20 | Engine replica, window replica and agent actors | missing | Waits on S1; the window holds the only replica |
| COL-21 | Catch-up on connect: each side sends what the other lacks, then streams | missing | Waits on S1; `version` and `export_since` are the two halves |
| COL-22 | Offline editing, merged on reconnect | partial | Works between two stores in tests; no transport |
| COL-23 | Updates over 1 MiB chunked across SDK frames | missing | Waits on S1 |
| COL-24 | Full snapshots through the blob interface | partial | `Store::export_snapshot` and `Store::open`; the host moves the bytes |
| COL-25 | History compaction only when every known replica is past the cut | missing | M5 |
| COL-26 | Attribution: who wrote what | missing | Needs named actors (M5) |
| COL-27 | Synced block: its own replicated document, referenced by ID | missing | M5 |
| COL-28 | Comments and suggestions as anchored ranges beside the document | missing | M5 |
| COL-29 | A remote update that breaks a limit degrades and never panics | partial | Limits are enforced when the snapshot is read (`limits_degrade_on_load`); no test sends an oversized remote update |
| COL-30 | A stale view state (collapsed toggle, open menu, drag in progress) survives a remote change | partial | A collapsed toggle turned into another kind by a remote change shows its children (status of 2026-12-04); menus and drags are untested |
