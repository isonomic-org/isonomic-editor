# Defects found by reading the code and by stress testing

Found on main as of 8 December 2026 by reading the headless crates and by the tests under `tests/stress/` and `tests/integration/` (crate `editor-qa`). A test that shows a defect is marked `#[ignore = "BUG-NN"]`; run them with `cargo test -p editor-qa --test stress --test integration --no-fail-fast -- --ignored`, a run that fails while the defects stand. The large-document checks are a separate target that shows no defect and passes: `cargo test -p editor-qa --test scale -- --ignored`. Costs come from `cargo run --release -p editor-qa --example scale -- 10000 20000 50000 100000` and are given as growth with size, or as a ratio to a comparable operation, because absolute times depend on the machine.

Entries are sorted by severity; as found: 0 critical, 5 high, 7 medium, 8 low. Where an entry repeats an issue already filed it says so. Fixed: BUG-01 to BUG-11, BUG-13 to BUG-15 and BUG-17 to BUG-19; the tests of BUG-03 to BUG-10, BUG-14 and BUG-15 run with the others and are no longer ignored. Open: 3 (0 high, 1 medium, 2 low). A fixed entry keeps its report and says what changed.

| ID | Severity | Title |
|---|---|---|
| BUG-01 | high | Many text or mark operations on one block take quadratic time (replace-all, bulk marks) (fixed) |
| BUG-02 | high | Commands on a large block selection take quadratic time (`targets`) (fixed) |
| BUG-03 | high | A replica that reopens its saved document hands out IDs of blocks it deleted (fixed) |
| BUG-04 | high | A transaction that changes nothing records an undo step that undoes the step before it (fixed) |
| BUG-05 | high | A refused transaction can roll back part of the user's previous edit (fixed) |
| BUG-06 | medium | Undo and redo of any structural change re-read the whole document (fixed) |
| BUG-07 | medium | Each remote edit to a block left out for a limit re-reads the whole document (fixed) |
| BUG-08 | medium | A remote edit can grow a block's text past the local limit (issue #50) (fixed) |
| BUG-09 | medium | Property values have no size limit; `Limits::props` counts keys (fixed) |
| BUG-10 | medium | Markdown and plain-text import drop an over-long paragraph without a trace (fixed) |
| BUG-11 | medium | `Store::open` always uses the default limits (fixed) |
| BUG-20 | medium | An undo or a redo after a seeded run of table edits never returns |
| BUG-12 | low | Building or pasting many blocks in one transaction grows faster than linear |
| BUG-13 | low | Anchors cannot be serialized, so they cannot travel as presence (fixed) |
| BUG-14 | low | Copying or duplicating a block selection that names a block and its child does nothing (fixed) |
| BUG-15 | low | A nested paste near the depth limit is dropped whole (fixed) |
| BUG-16 | low | Concurrent trailing-paragraph repairs leave two empty paragraphs |
| BUG-17 | low | The change summary carries no text ranges, which the specification promises (fixed) |
| BUG-18 | low | `from_markdown` and `from_plain_text` take no limits (fixed) |
| BUG-19 | low | Every recorded change sums the whole undo history (fixed) |

## High

All five, BUG-01 to BUG-05, are fixed; their entries are in [`bugs-fixed-high.md`](bugs-fixed-high.md).

## Medium

BUG-11 is fixed too; its entry is in [`bugs-fixed.md`](bugs-fixed.md).

### BUG-20: An undo or a redo after a seeded run of table edits never returns

- **Crate and place:** `editor-store`, `Store::undo` and `Store::redo` (`crates/editor-store/src/store.rs`). The store's own loop is bounded by the step's commits; the call that does not return is the replication library's undo or redo of one commit. The store's own code is not on the path while it spins.
- **Repro:** `editor-store/tests/tables/history_hang.rs`, ignored: `cargo test -p editor-store --test tables -- --ignored history_hang`. Each test replays a seed of `tables/seeded.rs` (two replicas, two tables, small limits; cell, row, column and block edits, undo, redo and syncs) for 150 steps: seed 12972 hangs in the redo at step 139, seed 2949 in the undo at step 126, both on the second replica. The same happens without the table limits of step 2b. Each test runs the replay in a thread and fails after 120 s instead of hanging.
- **Expected:** undo and redo return, with the step taken back or redone, or nothing to do.
- **Actual:** the call loops for ever; an editor that met it would stop responding.
- **Suggested fix:** narrow each replay to the fewest steps that still hang, report them to the library with those sequences, and take its fix; until then, nothing in the store can stop a call that does not return. A newer release of the replication library is out; moving to it also means moving the test that reads the saved bytes of 1.0.0-rc.1 (`tests/`, the `earlier-store` dependency), which pins the release in use now, since the build can hold only one of them. Not fixed for 1.0.0; listed in the known issues of `docs/integration.md`.

## Low

BUG-13 to BUG-15 and BUG-17 to BUG-19 are fixed; their entries are in [`bugs-fixed.md`](bugs-fixed.md).

### BUG-12: Building or pasting many blocks in one transaction grows faster than linear

- **Crate and place:** `editor-model`, `crates/editor-model/src/ops.rs` (`Changes::record` checks `list.contains` for every operation); insertion into a long child list is a `Vec::insert`.
- **Repro:** `scale` example ("build in one transaction": 5 times the blocks of 10,000 cost about 8 times as much, 10 times cost about 20 times).
- **Expected:** roughly linear.
- **Actual:** grows about as the square of the count for large transactions (paste, import, select-all delete).
- **Suggested fix:** keep a `HashSet` beside each list in `Changes` while recording.

### BUG-16: Concurrent trailing-paragraph repairs leave two empty paragraphs

- **Crate and place:** `editor-commands`, `crates/editor-commands/src/normalize.rs` (the trailing-paragraph repair in `normalize`).
- **Repro:** `integration::remote::concurrent_trailing_repairs_add_one_paragraph`.
- **Expected:** after both replicas turn the last block into a divider and sync, one paragraph to type in follows it.
- **Actual:** two, one from each replica's repair. The document stays valid; it just grows an extra block each time this happens.
- **Suggested fix:** let the repair remove a second empty trailing paragraph it did not create, deterministically (for example the one with the higher ID), after an import.


## Checked and found sound

Random edit sequences (typing, deletes, Enter, indent, moves, marks, conversions, copy and paste, undo and redo) with combining marks, joined emoji, flags, CJK, Hangul and right-to-left text keep the document valid after every step; saved bytes open to the same document; undo of every step returns the starting document and redo of every step the edited one; two and three replicas with random syncs and long partitions converge; damaged snapshots and updates are refused or read without a panic; anchors follow remote typing; the canonical JSON form reads back random documents exactly.
