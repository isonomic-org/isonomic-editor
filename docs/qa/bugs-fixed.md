# Fixed defects

The entries of `bugs.md` that are fixed, with their reports as found and what changed. All five of high severity are here, then the fixed ones of medium and of low severity.

### BUG-01: Many text or mark operations on one block take quadratic time

- **Crate and place:** `editor-store`, `crates/editor-store/src/store.rs` (`apply_ops`), `crates/editor-store/src/write.rs` (`insert_rich`); `editor-model`, `crates/editor-model/src/doc.rs` (`check` on `ReplaceText` and `AddMark` calls `Content::to_inline`).
- **Repro:** `cargo run --release -p editor-qa --example scale` ("replace all 4000 matches", "add 4,000 marks at once"). Steps: put `"ab cd ".repeat(4000)` (24 KiB) in one paragraph, `find_text(doc, "cd")`, `replace_matches(.., "XY")`, apply.
- **Expected:** replace-all of 4,000 matches in a 24 KiB block well under a frame or two.
- **Actual:** several seconds for 4,000 matches in 24 KiB; five times the matches in five times the text costs about 25 times as much; adding 4,000 bold ranges in one transaction to a 1 MiB block is about twice as slow again. Each operation clones the block's whole text several times (`content.clone()`, `to_inline()` in `apply_ops` and in `Document::check`) and reads the whole replicated text back twice (`text_of` in `insert_rich` and after the operation), so cost per operation is linear in the block and the transaction is quadratic.
- **Suggested fix:** read back only the edited span (slice the delta or track the run boundaries next to the range), skip the read-back when the inserted text is plain and the neighbours lend no marks, and make `check` count runs without cloning. For replace-all, one `ReplaceText` per block built from the replaced text would also do.
- **Fixed:** an operation reads back only the stretch it wrote, and copies the block's text only when that differs; `check` counts runs without copying; `InlineText` slices, appends and edits without re-normalizing the whole text. The replicated text takes an edit in time that grows with the unbroken stretch it falls in, so edits from one end stay quadratic: replace-all keeps one `ReplaceText` per match (touching ones share one), so concurrent edits and anchors between matches stay, and gives them middle first, then the middles of each half, which it takes in about linear time. Replace-all of the 4,000 matches in 24 KiB now takes about 55 ms (was 4.4 s), about three frames, most of it in the replicated text, and grows about linearly to 40,000 matches; 4,000 bold ranges on 1 MiB in one transaction about 55 ms (was 9 s). Tests: `integration::large_edits` (exact result and marks, replica equal to snapshot, undo, concurrent edits and an anchor between matches kept) and `scale::replace_all_and_many_marks_in_a_mebibyte`. Still open: the model shifts the block's text and scans its runs for each edit, so replace-all of 100,000 matches and more in a block near 1 MiB takes seconds (170,000 matches: about 5 s), and many mark operations on one block grow somewhat faster than linear, inside the runs limit (10,000 runs a block); undoing 4,000 marks takes about 0.9 s.

### BUG-02: Commands on a large block selection take quadratic time

- **Crate and place:** `editor-commands`, `crates/editor-commands/src/build.rs` (`targets`); `crates/editor-model/src/doc.rs` (`index_in_parent` is a linear scan, so `path` costs the sibling count).
- **Repro:** `scale` example ("convert every block, cmd", "delete every block, cmd"). Steps: 10,000 top-level paragraphs, `Selection::Blocks(doc.root().to_vec())`, call `delete_selection`, `convert_block` or `indent`.
- **Expected:** the command returns in milliseconds; select-all then Delete is an ordinary action.
- **Actual:** the command alone takes seconds at 10,000 blocks, and the cost grows as the square of the count: about 4 times as long at 20,000, 26 times at 50,000 and 100 times at 100,000. `targets` sorts by `doc.path` (each a linear `index_in_parent`) and then checks every block against every other with `is_ancestor`.
- **Suggested fix:** order the blocks by one walk of `flat()` (or a position map built once), and drop descendants with a `HashSet` of the selected IDs while walking up each block's ancestors.
- **Fixed:** `targets` drops a block whose ancestor is selected by walking up its ancestors against a set of the selected IDs, and orders more than 16 blocks by one walk of the document. Deleting a block selection removes the blocks last first, the model finds a child in its parent's list from both ends, and `Changes` are recorded in linear time, so applying the delete grows linearly as well. At 10,000 blocks converting every block takes about 20 ms for the command (was 2.6 s) and deleting every block about 3 ms (was 2.6 s); both grow about linearly to 100,000 blocks. Tests: `integration::large_edits` (outermost blocks once, in order, on both the short and the long path; convert, indent, delete and undo with every block selected) and `scale::commands_on_every_block_at_scale`. Still open: indenting tens of thousands of siblings at once shifts the parent's list for each block (about 35 ms at 10,000 blocks, about 1 s at 80,000); undo of the delete is BUG-06.

### BUG-03: A replica that reopens its saved document hands out IDs of blocks it deleted

- **Crate and place:** `editor-store`, `crates/editor-store/src/store.rs` (`assemble` and `rebuild`); `editor-model`, `crates/editor-model/src/ids.rs` (`SeqIds::observe`).
- **Repro:** `integration::ids::reopening_does_not_reuse_a_deleted_blocks_id`, `integration::ids::a_reused_id_collides_on_another_replica`. Steps: replica 5 creates blocks 5:1 and 5:2, deletes 5:2, saves, opens the bytes again as replica 5, asks for a new ID.
- **Expected:** a new ID never used before (rule 2: block IDs are stable and never reused).
- **Actual:** it gets 5:2 again. The ID source starts at the highest live ID it sees on open; blocks deleted earlier are not live, so their IDs are handed out again. Links, comments or presence that still name the old block now point at the new one.
- **Suggested fix:** keep the replica's next sequence number in the replicated document (a per-replica counter in a map) or derive it from every block ever created in the history, not only live ones.
- **Fixed:** opening saved bytes reads the IDs of every block the tree ever held, deleted ones included, and the ID source starts past the highest of this replica's; an import that brings back this replica's own earlier edits does the same. Test also: `integration::ids::importing_own_bytes_does_not_reuse_a_deleted_blocks_id`.

### BUG-04: A transaction that changes nothing records an undo step that undoes the step before it

- **Crate and place:** `editor-store`, `crates/editor-store/src/store.rs` (`apply_recorded`).
- **Repro:** `integration::history::a_change_that_changes_nothing_keeps_undo_in_step`. Steps: type, set `level` to 2, set `level` to 2 again (one `SetProp` with the value it has), undo once.
- **Expected:** the property is still 2 (the undo took back the step that changed nothing, or there was no such step).
- **Actual:** the property is gone. The second change writes nothing to the replicated document, so no undo entry exists for it, yet the store pushes a step of one commit; the undo then pops the previous real commit, and every later undo is one step off. Commands avoid such no-op operations, but `Store::apply` takes any transaction, so an embedder or an agent can produce one.
- **Suggested fix:** compare the document's version before and after the commit and record no step when it did not move.
- **Fixed:** the store compares the document's version before and after the commit; a transaction that wrote nothing records no undo step and leaves the redo history as it was. The test now checks that one undo takes back the real change, the second the typing, and that no step is left over (with no step, a single undo cannot leave the property at 2, as the test first asked). Test also: `integration::history::a_change_that_changes_nothing_keeps_redo`.

### BUG-05: A refused transaction can roll back part of the user's previous edit

- **Crate and place:** `editor-store`, `crates/editor-store/src/store.rs` (the rollback in `apply_recorded`).
- **Repro:** `integration::history::a_refused_transaction_after_a_no_op_keeps_the_step_before`. Steps: type "kept", apply a transaction whose first operation sets a property to the value it has and whose second removes an unknown block.
- **Expected:** the transaction is refused and the document is as it was.
- **Actual:** the text is "kep". The rollback commits and calls the undo manager's undo once whenever an earlier operation was accepted; the accepted operation made no change in the replicated document, so the undo takes back the last typed character instead. The step list still counts that character, so later undos are off as well.
- **Suggested fix:** roll back only when the commit changed the version (as for BUG-04), or keep the transaction uncommitted and revert it from the operations applied, without the undo manager.
- **Fixed:** a refused transaction is rolled back with the undo manager only when its commit moved the document's version, so a refusal after operations that wrote nothing undoes nothing.

### BUG-06: Undo and redo of any structural change re-read the whole document

- **Crate and place:** `editor-store`, `crates/editor-store/src/store.rs` (`observe` falls back to `rebuild` when the tree changed).
- **Repro:** `integration::remote::undo_of_enter_does_not_re_read_everything`; `scale` example ("undo enter", "undo the paste").
- **Expected:** undo of Enter costs about what Enter costs.
- **Actual:** a full read, about 300 times the cost of Enter at 10,000 blocks and growing with the document (about 6 times as long at 50,000 and 15 times at 100,000); the same for undo of a paste. The same path runs for a remote update that moves, adds or removes a block.
- **Suggested fix:** read the tree events' diffs (created, moved, deleted nodes) and apply them to the snapshot, keeping `rebuild` for what cannot be mapped.
- **Fixed:** undo, redo and imports apply what the replica reports (blocks added, removed, moved, changed) to the snapshot block by block; a full read is kept for what cannot be mapped. The test runs with the others.

### BUG-09: Property values have no size limit

- **Crate and place:** `editor-model`, `crates/editor-model/src/limits.rs` (`Limits::props`), `crates/editor-model/src/doc.rs` (`check_props`).
- **Repro:** `stress::limits::a_huge_property_value_is_refused`. Steps: `SetProp` with a 4 MiB text value.
- **Expected:** refused; the specification (B19) sets 64 KiB of properties per block.
- **Actual:** accepted. `Limits::props` is 256 and counts keys only; neither the bytes of a value nor nesting inside a list or map is bounded, on any path (local, load or remote).
- **Suggested fix:** add a byte measure of props and tunes (encoded size) to `Limits` and check it in `Document::check` and on load; fix the specification or the code so both say the same unit.
- **Fixed:** an edit made on this replica counts the bytes of a block's properties and tunes together and is refused when it would take them past the limit (`text_bytes`, 1 MiB by default) and make them larger; `Document::over_limit` reports it, and a block from elsewhere is held up to a ceiling of four times the limits. Properties are bounded both by count (256) and by bytes; the limits table in `docs/spec/integration.md` gives the bound. The test runs with the others.

### BUG-14: Copying or duplicating a block selection that names a block and its child does nothing

- **Crate and place:** `editor-commands`, `crates/editor-commands/src/paste.rs` (`copy_fragment`, `duplicate_blocks`).
- **Repro:** `integration::paste::copying_a_parent_and_its_child`.
- **Expected:** the parent is copied once, with the child under it.
- **Actual:** `copy_fragment` returns `None` (the child is visited twice and the second insert fails with a duplicate ID), and `duplicate_blocks` does nothing.
- **Suggested fix:** pass the blocks through `targets` first, or skip a block already copied.
- **Fixed:** `copy_fragment` takes a block selection through `targets` first, so a selected block under another selected block is copied once, under its parent; `duplicate_blocks` works on the same blocks. Test: `integration::paste::copying_a_parent_and_its_child` (no longer ignored), which checks that the parent is copied once with its child under it.

### BUG-15: A nested paste near the depth limit is dropped whole

- **Crate and place:** `editor-commands`, `crates/editor-commands/src/paste.rs` (`place_copies`, called by `insert_fragment`).
- **Repro:** `integration::paste::pasting_nested_blocks_near_the_depth_limit`.
- **Expected:** the paste goes in, with the blocks that would pass the depth limit lifted to fit.
- **Actual:** `insert_fragment` returns `None`; nothing is pasted and nothing says why.
- **Suggested fix:** clamp each block's parent to the deepest allowed ancestor when placing copies.
- **Fixed:** `place_copies` puts a copy that would go past the depth limit at the deepest level allowed, after the blocks already placed under its nearest copied ancestor that may still take children (or after the other top-level copies when there is none), so the paste goes in in document order with nothing dropped. The specification (B19) now says so for paste. Tests: `integration::paste::pasting_nested_blocks_near_the_depth_limit` (no longer ignored; checks every block went in and none passes the limit) and `integration::paste::pasting_nested_blocks_at_the_depth_limit` (pasting at the limit itself: the nested blocks follow the copy at that level, in order).

### BUG-07: Each remote edit to a block left out for a limit re-reads the whole document

- **Crate and place:** `editor-store`, `crates/editor-store/src/store.rs` (`observe`, for a block not in `by_node`).
- **Repro:** `integration::remote::remote_edits_past_the_block_limit_do_not_re_read_everything`; `scale` example at 100,000 blocks, where the receiver is opened with the default 50,000-block limit ("remote key" makes 101 full reads).
- **Expected:** an edit to a block the snapshot does not hold changes nothing locally and costs little.
- **Actual:** the block is not in `by_node`, so every such update re-reads the whole document. Ten remote keystrokes give ten full reads. Related to issue #51.
- **Suggested fix:** remember the nodes left out on load and ignore their events (or re-read only when the left-out set may change).
- **Fixed:** the full read remembers the blocks it left out whatever they hold: past the limit on blocks or on depth, or under a block that is left out. A remote edit to one of them changes nothing in the snapshot and costs no full read; ten remote keystrokes in a block past the block limit now make none. A block removed, added or moved here while blocks are left out forgets that list, since a left-out block may fit again, and the next remote edit to one reads the document and brings it in. A block left out past the ceiling was already passed over the same way. Tests: `integration::remote::remote_edits_past_the_block_limit_do_not_re_read_everything` (no longer ignored) and `editor-store/tests/left_out.rs`. Still open: a change to the tree from another replica while any block is left out reads the whole document.

### BUG-08: A remote edit can grow a block's text past the local limit

- **Crate and place:** `editor-store`, `crates/editor-store/src/store.rs` (`observe` and `Document::refresh` apply no limits). Already filed as issue #50.
- **Repro:** `stress::limits::remote_text_past_the_local_limit`.
- **Expected:** a block held to 64 bytes when the local limit is 64.
- **Actual:** it holds 100 bytes.
- **Suggested fix:** as in issue #50: check limits in `Document::refresh` and truncate or keep the old text.
- **Fixed:** by design, with the store-correctness change: the specification (B19) now holds a block that another replica took past a content limit exactly as the replica holds it, so no replica's text differs from another's and offsets mean the same in all of them. Cutting it to 64 bytes, as this entry first asked, would have left this replica with other text than the rest. The block is flagged by `Document::over_limit`, an edit here that would grow it is refused, and past the ceiling (four times the limit) it is left out until another replica cuts it down. The same holds for marks and properties (issue #50). The test now checks this: `stress::limits::remote_text_past_the_local_limit` (no longer ignored), with the store's cases in `editor-store/tests/limits.rs` and `editor-store/tests/ceiling.rs`.

### BUG-10: Markdown and plain-text import drop an over-long paragraph

- **Crate and place:** `editor-formats`, `crates/editor-formats/src/markdown_in.rs` (`Reader::add`), `crates/editor-formats/src/plain.rs` (`from_plain_text`).
- **Repro:** `integration::formats::an_over_long_paragraph_is_truncated_not_dropped`. Steps: Markdown "before", a paragraph of 1 MiB + 10 bytes, "after".
- **Expected:** three blocks, the long one cut to the limit (B19: exceeding a limit degrades by truncating, a placeholder or refusing the update).
- **Actual:** two blocks; the long paragraph is gone and nothing reports it.
- **Suggested fix:** truncate the text to the limit on a grapheme boundary before inserting, or insert a placeholder, and let the caller know.
- **Fixed:** Markdown and plain-text import cut a block's text that is past the text limit to the limit, on a grapheme boundary, and keep the block; the specification (B19) now says so. Nothing tells the caller that a block was cut; `from_markdown` and `from_plain_text` still return a document only, and still take no limits (BUG-18). A block past the limit on runs of marks is still left out. Tests: `integration::formats::an_over_long_paragraph_is_truncated_not_dropped` (no longer ignored) and `integration::formats::an_over_long_paragraph_is_cut_on_a_grapheme_boundary`.

### BUG-11: `Store::open` always uses the default limits (issue #133)

- **Crate and place:** `editor-store`, `crates/editor-store/src/store.rs` (`Store::open`).
- **Repro:** steps: create a store with `Store::with_limits(.., Limits { blocks: 100_000, .. })`, save 60,000 blocks, `Store::open` the bytes: 10,000 blocks are left out. The `scale` example at 100,000 blocks shows it.
- **Expected:** an embedder that raises or lowers a limit can open saved bytes with it.
- **Actual:** there is no way to pass limits when opening; the opened store also refuses edits the saving store allowed.
- **Suggested fix:** add `Store::open_with_limits` (and make `open` call it with the defaults).
- **Fixed:** `Store::open_with_limits` opens saved bytes under the limits it is given: blocks past them are left out of the snapshot and edits are held to them, as in a store made with `Store::with_limits`. `Store::open` calls it with the default limits. The `isonomic-editor` crate still opens under the default limits; it has no option for limits. Tests: `editor-store/tests/open_limits.rs`.

### BUG-19: Every recorded change sums the whole undo history (issue #135)

- **Crate and place:** `editor-store`, `crates/editor-store/src/store.rs` (the step trimming in `apply_recorded`).
- **Repro:** read the code: `total` sums every step's commits on each recorded change, and trimming removes from the front of a `Vec`.
- **Expected:** constant work per change.
- **Actual:** linear in the history (up to 100,000 commits).
- **Suggested fix:** keep a running total and a `VecDeque`.
- **Fixed:** the store keeps the count of commits in its undo steps as steps are recorded, joined, undone, redone and trimmed, and holds the steps in a `VecDeque`, so recording a change takes the same work whatever the history holds. The history is trimmed as before: the oldest steps go once it holds more commits than the replication library keeps. Tests: unit tests in `editor-store/src/store/tests.rs` (trimming with a small maximum, with undo, redo and joined steps; the count always equals the sum).
