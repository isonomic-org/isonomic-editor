# Defects found by reading the code and by stress testing

Found on main as of 8 December 2026 by reading the headless crates and by the tests under `tests/stress/` and `tests/integration/` (crate `editor-qa`). A test that shows a defect is marked `#[ignore = "BUG-NN"]`; run them with `cargo test -p editor-qa --test stress --test integration --no-fail-fast -- --ignored`, a run that fails while the defects stand. The large-document checks are a separate target that shows no defect and passes: `cargo test -p editor-qa --test scale -- --ignored`. Costs come from `cargo run --release -p editor-qa --example scale -- 10000 20000 50000 100000` and are given as growth with size, or as a ratio to a comparable operation, because absolute times depend on the machine.

Entries are sorted by severity; as found: 0 critical, 5 high, 6 medium, 8 low. Where an entry repeats an issue already filed it says so. Fixed: BUG-01 to BUG-05; the tests of BUG-03 to BUG-05 run with the others and are no longer ignored. Open: 14 (0 high, 6 medium, 8 low). A fixed entry keeps its report and says what changed.

| ID | Severity | Title |
|---|---|---|
| BUG-01 | high | Many text or mark operations on one block take quadratic time (replace-all, bulk marks) (fixed) |
| BUG-02 | high | Commands on a large block selection take quadratic time (`targets`) (fixed) |
| BUG-03 | high | A replica that reopens its saved document hands out IDs of blocks it deleted (fixed) |
| BUG-04 | high | A transaction that changes nothing records an undo step that undoes the step before it (fixed) |
| BUG-05 | high | A refused transaction can roll back part of the user's previous edit (fixed) |
| BUG-06 | medium | Undo and redo of any structural change re-read the whole document |
| BUG-07 | medium | Each remote edit to a block left out for a limit re-reads the whole document |
| BUG-08 | medium | A remote edit can grow a block's text past the local limit (issue #50) |
| BUG-09 | medium | Property values have no size limit; `Limits::props` counts keys |
| BUG-10 | medium | Markdown and plain-text import drop an over-long paragraph without a trace |
| BUG-11 | medium | `Store::open` always uses the default limits |
| BUG-12 | low | Building or pasting many blocks in one transaction grows faster than linear |
| BUG-13 | low | Anchors cannot be serialized, so they cannot travel as presence |
| BUG-14 | low | Copying or duplicating a block selection that names a block and its child does nothing |
| BUG-15 | low | A nested paste near the depth limit is dropped whole |
| BUG-16 | low | Concurrent trailing-paragraph repairs leave two empty paragraphs |
| BUG-17 | low | The change summary carries no text ranges, which the specification promises |
| BUG-18 | low | `from_markdown` and `from_plain_text` take no limits |
| BUG-19 | low | Every recorded change sums the whole undo history |

## High

All five, BUG-01 to BUG-05, are fixed; their entries are in [`bugs-fixed.md`](bugs-fixed.md).

## Medium

### BUG-06: Undo and redo of any structural change re-read the whole document

- **Crate and place:** `editor-store`, `crates/editor-store/src/store.rs` (`observe` falls back to `rebuild` when the tree changed).
- **Repro:** `integration::remote::undo_of_enter_does_not_re_read_everything`; `scale` example ("undo enter", "undo the paste").
- **Expected:** undo of Enter costs about what Enter costs.
- **Actual:** a full read, about 300 times the cost of Enter at 10,000 blocks and growing with the document (about 6 times as long at 50,000 and 15 times at 100,000); the same for undo of a paste. The same path runs for a remote update that moves, adds or removes a block.
- **Suggested fix:** read the tree events' diffs (created, moved, deleted nodes) and apply them to the snapshot, keeping `rebuild` for what cannot be mapped.

### BUG-07: Each remote edit to a block left out for a limit re-reads the whole document

- **Crate and place:** `editor-store`, `crates/editor-store/src/store.rs` (`observe`, for a block not in `by_node`).
- **Repro:** `integration::remote::remote_edits_past_the_block_limit_do_not_re_read_everything`; `scale` example at 100,000 blocks, where the receiver is opened with the default 50,000-block limit ("remote key" makes 101 full reads).
- **Expected:** an edit to a block the snapshot does not hold changes nothing locally and costs little.
- **Actual:** the block is not in `by_node`, so every such update re-reads the whole document. Ten remote keystrokes give ten full reads. Related to issue #51.
- **Suggested fix:** remember the nodes left out on load and ignore their events (or re-read only when the left-out set may change).

### BUG-08: A remote edit can grow a block's text past the local limit

- **Crate and place:** `editor-store`, `crates/editor-store/src/store.rs` (`observe` and `Document::refresh` apply no limits). Already filed as issue #50.
- **Repro:** `stress::limits::remote_text_past_the_local_limit`.
- **Expected:** a block held to 64 bytes when the local limit is 64.
- **Actual:** it holds 100 bytes.
- **Suggested fix:** as in issue #50: check limits in `Document::refresh` and truncate or keep the old text.

### BUG-09: Property values have no size limit

- **Crate and place:** `editor-model`, `crates/editor-model/src/limits.rs` (`Limits::props`), `crates/editor-model/src/doc.rs` (`check_props`).
- **Repro:** `stress::limits::a_huge_property_value_is_refused`. Steps: `SetProp` with a 4 MiB text value.
- **Expected:** refused; the specification (B19) sets 64 KiB of properties per block.
- **Actual:** accepted. `Limits::props` is 256 and counts keys only; neither the bytes of a value nor nesting inside a list or map is bounded, on any path (local, load or remote).
- **Suggested fix:** add a byte measure of props and tunes (encoded size) to `Limits` and check it in `Document::check` and on load; fix the specification or the code so both say the same unit.

### BUG-10: Markdown and plain-text import drop an over-long paragraph

- **Crate and place:** `editor-formats`, `crates/editor-formats/src/markdown_in.rs` (`Reader::add`), `crates/editor-formats/src/plain.rs` (`from_plain_text`).
- **Repro:** `integration::formats::an_over_long_paragraph_is_truncated_not_dropped`. Steps: Markdown "before", a paragraph of 1 MiB + 10 bytes, "after".
- **Expected:** three blocks, the long one cut to the limit (B19: exceeding a limit degrades by truncating, a placeholder or refusing the update).
- **Actual:** two blocks; the long paragraph is gone and nothing reports it.
- **Suggested fix:** truncate the text to the limit on a grapheme boundary before inserting, or insert a placeholder, and let the caller know.

### BUG-11: `Store::open` always uses the default limits

- **Crate and place:** `editor-store`, `crates/editor-store/src/store.rs` (`Store::open`).
- **Repro:** steps: create a store with `Store::with_limits(.., Limits { blocks: 100_000, .. })`, save 60,000 blocks, `Store::open` the bytes: 10,000 blocks are left out. The `scale` example at 100,000 blocks shows it.
- **Expected:** an embedder that raises or lowers a limit can open saved bytes with it.
- **Actual:** there is no way to pass limits when opening; the opened store also refuses edits the saving store allowed.
- **Suggested fix:** add `Store::open_with_limits` (and make `open` call it with the defaults).

## Low

### BUG-12: Building or pasting many blocks in one transaction grows faster than linear

- **Crate and place:** `editor-model`, `crates/editor-model/src/ops.rs` (`Changes::record` checks `list.contains` for every operation); insertion into a long child list is a `Vec::insert`.
- **Repro:** `scale` example ("build in one transaction": 5 times the blocks of 10,000 cost about 8 times as much, 10 times cost about 20 times).
- **Expected:** roughly linear.
- **Actual:** grows about as the square of the count for large transactions (paste, import, select-all delete).
- **Suggested fix:** keep a `HashSet` beside each list in `Changes` while recording.

### BUG-13: Anchors cannot be serialized

- **Crate and place:** `editor-store`, `crates/editor-store/src/anchor.rs` (`Anchor`).
- **Repro:** read the API: `Anchor` has no encode or decode.
- **Expected:** the specification (B5) has presence travel as events that carry anchors, so a window needs to send one and the receiver to resolve it.
- **Actual:** an anchor lives only in the store that made it.
- **Suggested fix:** `Anchor::encode` and `Anchor::decode` over the library's cursor encoding and the block ID.

### BUG-14: Copying or duplicating a block selection that names a block and its child does nothing

- **Crate and place:** `editor-commands`, `crates/editor-commands/src/paste.rs` (`copy_fragment`, `duplicate_blocks`).
- **Repro:** `integration::paste::copying_a_parent_and_its_child`.
- **Expected:** the parent is copied once, with the child under it.
- **Actual:** `copy_fragment` returns `None` (the child is visited twice and the second insert fails with a duplicate ID), and `duplicate_blocks` does nothing.
- **Suggested fix:** pass the blocks through `targets` first, or skip a block already copied.

### BUG-15: A nested paste near the depth limit is dropped whole

- **Crate and place:** `editor-commands`, `crates/editor-commands/src/paste.rs` (`place_copies`, called by `insert_fragment`).
- **Repro:** `integration::paste::pasting_nested_blocks_near_the_depth_limit`.
- **Expected:** the paste goes in, with the blocks that would pass the depth limit lifted to fit.
- **Actual:** `insert_fragment` returns `None`; nothing is pasted and nothing says why.
- **Suggested fix:** clamp each block's parent to the deepest allowed ancestor when placing copies.

### BUG-16: Concurrent trailing-paragraph repairs leave two empty paragraphs

- **Crate and place:** `editor-commands`, `crates/editor-commands/src/normalize.rs` (the trailing-paragraph repair in `normalize`).
- **Repro:** `integration::remote::concurrent_trailing_repairs_add_one_paragraph`.
- **Expected:** after both replicas turn the last block into a divider and sync, one paragraph to type in follows it.
- **Actual:** two, one from each replica's repair. The document stays valid; it just grows an extra block each time this happens.
- **Suggested fix:** let the repair remove a second empty trailing paragraph it did not create, deterministically (for example the one with the higher ID), after an import.

### BUG-17: The change summary carries no text ranges

- **Crate and place:** `editor-model`, `crates/editor-model/src/ops.rs` (`Changes`).
- **Repro:** read the API: `Changes` lists blocks only.
- **Expected:** the specification (B5) says a transaction emits blocks added, removed, moved and changed, and text ranges changed.
- **Actual:** no ranges; a host that wants to redraw or re-index only the edited span cannot.
- **Suggested fix:** add the ranges or change the specification.

### BUG-18: `from_markdown` and `from_plain_text` take no limits

- **Crate and place:** `editor-formats`, `crates/editor-formats/src/markdown_in.rs` (`from_markdown`), `crates/editor-formats/src/plain.rs` (`from_plain_text`).
- **Repro:** read the API: both build with `Document::new`, while `from_json` takes `Limits`.
- **Expected:** an import is held to the caller's limits, including the import size.
- **Actual:** the defaults always; the size check is left to each caller.
- **Suggested fix:** take `Limits` as `from_json` does and refuse input past `paste_bytes`.

### BUG-19: Every recorded change sums the whole undo history

- **Crate and place:** `editor-store`, `crates/editor-store/src/store.rs` (the step trimming in `apply_recorded`).
- **Repro:** read the code: `total` sums every step's commits on each recorded change, and trimming removes from the front of a `Vec`.
- **Expected:** constant work per change.
- **Actual:** linear in the history (up to 100,000 commits).
- **Suggested fix:** keep a running total and a `VecDeque`.

## Checked and found sound

Random edit sequences (typing, deletes, Enter, indent, moves, marks, conversions, copy and paste, undo and redo) with combining marks, joined emoji, flags, CJK, Hangul and right-to-left text keep the document valid after every step; saved bytes open to the same document; undo of every step returns the starting document and redo of every step the edited one; two and three replicas with random syncs and long partitions converge; damaged snapshots and updates are refused or read without a panic; anchors follow remote typing; the canonical JSON form reads back random documents exactly.
