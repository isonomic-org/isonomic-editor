# Features: Store and transactions

Specification: B5. Strategy: [strategy/store-and-transactions.md](../strategy/store-and-transactions.md). Test plan: [qa/store-and-transactions.md](../qa/store-and-transactions.md). References: [references/store-and-transactions.md](../references/store-and-transactions.md).

| ID | Feature or interaction | Status | In our code |
|---|---|---|---|
| STO-01 | One replicated document per page | done | `crates/editor-store/src/store.rs` (`Store`) |
| STO-02 | All change goes through `Store::apply` | done | `Store::apply`; commands only return a `Transaction` |
| STO-03 | A transaction is atomic: all of it and its repairs, or nothing | done | `Store::apply`; test `a_failed_transaction_changes_nothing` in `crates/editor-store/tests/store.rs` |
| STO-04 | The normalize pass runs inside the transaction | done | `Store::set_normalizer`, `Store::normalize` (at most four passes); test `the_normalizer_runs_inside_the_transaction` |
| STO-05 | One change summary per transaction (added, removed, moved, changed) | done | `crates/editor-model/src/ops.rs` (`Changes`) |
| STO-06 | Text ranges changed, in the summary | missing | `Changes` names blocks, not ranges within them |
| STO-07 | The snapshot always equals what the replicated bytes hold | done | Test `every_primitive_matches_the_replicated_bytes` |
| STO-08 | A block's text object is created with the block, in the same operation | done | `crates/editor-store/src/write.rs` |
| STO-09 | Props and tunes are plain values under prefixed keys, last writer wins per key | done | `write.rs`, `crates/editor-store/src/convert.rs` |
| STO-10 | Marks declared to the replication library with their expand rule | done | `Store::blank` (`MarkKind::expands`) |
| STO-11 | Inserted text takes exactly the marks it was given | done | Test `inserted_text_takes_exactly_the_marks_it_was_given` |
| STO-12 | Atoms stored as a placeholder character under a non-expanding mark | done | `convert.rs` (`ATOM_KEY`, `atom_value`) |
| STO-13 | Unit conversion (bytes to Unicode indices) only inside the store | done | `Store::anchor`, `Store::resolve`, `write.rs` |
| STO-14 | Intent recorded on every transaction | done | `Intent` (typing, delete, paste, command, input rule, agent) |
| STO-15 | Actor recorded on every transaction | partial | Only the local replica number; no named actors |
| STO-16 | Origin tag for system repairs, kept out of undo | done | `SYSTEM_ORIGIN` in `store.rs` |
| STO-17 | Anchors: a position that follows edits | done | `crates/editor-store/src/anchor.rs`, `Store::anchor`, `Store::resolve`; test `anchors_follow_edits` |
| STO-18 | Anchor to a block with no text | done | `Anchor` with no cursor resolves to offset 0 |
| STO-19 | Anchor whose block was deleted resolves to none | done | `Store::resolve` returns `None` |
| STO-20 | Open from saved bytes without a change event per block | done | `Store::open` |
| STO-21 | Export the whole document with history | done | `Store::export_snapshot` |
| STO-22 | Undo, redo and import refresh only the blocks that changed | done | `Store::observe`, `Store::full_reads`; test `text_changes_from_outside_refresh_only_their_blocks` |
| STO-23 | A change the library did not report falls back to a full read | done | `Store::observe`, `Store::rebuild` |
| STO-24 | Limits passed to the store and enforced on load | done | `Store::with_limits`; test `limits_degrade_on_load` |
| STO-25 | Appended update per transaction for saving | missing | The host saves whole snapshots (`EditorState::save`) |
| STO-26 | Background snapshot, never on the main thread | partial | Loading is in the background (`EditorState::load`); saving is the caller's to schedule |
| STO-27 | Shallow snapshot and history compaction | missing | M5 |
| STO-28 | Version checkpoints, read-only checkout, diff | missing | M5 |
| STO-29 | Change feed for engine-side consumers | missing | M5; `Changes` is the seed |
