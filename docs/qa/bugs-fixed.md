# Fixed defects

The entries of `bugs.md` that are fixed, with their reports as found and what changed. The five of high severity are in [`bugs-fixed-high.md`](bugs-fixed-high.md); the fixed ones of medium and of low severity are here.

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

### BUG-18: `from_markdown` and `from_plain_text` take no limits

- **Crate and place:** `editor-formats`, `crates/editor-formats/src/markdown_in.rs` (`from_markdown`), `crates/editor-formats/src/plain.rs` (`from_plain_text`).
- **Repro:** read the API: both build with `Document::new`, while `from_json` takes `Limits`.
- **Expected:** an import is held to the caller's limits, including the import size.
- **Actual:** the defaults always; the size check is left to each caller.
- **Suggested fix:** take `Limits` as `from_json` does and refuse input past `paste_bytes`.
- **Fixed:** `from_markdown_with_limits` and `from_plain_text_with_limits` take the caller's `Limits`, refuse input longer than `paste_bytes` with `FormatError::TooLarge`, build the document under those limits, and return an `Imported` that also names the blocks whose text was cut to the text limit. `from_markdown` and `from_plain_text` read as before, under the default limits. Paste in the view now reads Markdown and plain text under the document's own limits. Tests: `editor-formats/tests/import_limits.rs`.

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

### BUG-17: The change summary carries no text ranges

- **Crate and place:** `editor-model`, `crates/editor-model/src/ops.rs` (`Changes`).
- **Repro:** read the API: `Changes` lists blocks only.
- **Expected:** the specification (B5) says a transaction emits blocks added, removed, moved and changed, and text ranges changed.
- **Actual:** no ranges; a host that wants to redraw or re-index only the edited span cannot.
- **Suggested fix:** add the ranges or change the specification.
- **Fixed:** `Changes::text` lists, for each changed block whose text differs, one span of its new text that covers everything that changed (the text before and after it is as it was), with grapheme-boundary ends; an empty span is where text was only taken out. The store fills it for transactions, undo, redo and merges by trimming what the old and new text share at each end. The embedding crate does not expose it yet. The specification (B5) now says what the span means. Tests: `editor-store/tests/text_spans.rs` and unit tests in `editor-store/src/store/spans.rs` (#162).

### BUG-13: Anchors cannot be serialized

- **Crate and place:** `editor-store`, `crates/editor-store/src/anchor.rs` (`Anchor`).
- **Repro:** read the API: `Anchor` has no encode or decode.
- **Expected:** the specification (B5) has presence travel as events that carry anchors, so a window needs to send one and the receiver to resolve it.
- **Actual:** an anchor lives only in the store that made it.
- **Suggested fix:** `Anchor::encode` and `Anchor::decode` over the library's cursor encoding and the block ID.
- **Fixed:** `Anchor::encode` gives a versioned byte form (version 1: block ID, affinity, offset and the replicated text's position marker, no text) and `Store::decode_anchor` reads it on any replica: the receiving store takes the block's text and the block after it from its own document, so the anchor follows edits and splits from there on. Damaged bytes, an unknown version, extra bytes, a block the receiver lacks or a marker from another block give `None`. The specification (B5) gives the layout. Tests: `editor-store/tests/anchor_bytes.rs` (round trips at every boundary, two replicas, a split, seeded damaged bytes) (#163).

- **Fixed:** Markdown and plain-text import cut a block's text that is past the text limit to the limit, on a grapheme boundary, and keep the block; the specification (B19) now says so. Nothing told the caller that a block was cut, and the readers took no limits; both are fixed with BUG-18. A block past the limit on runs of marks is still left out. Tests: `integration::formats::an_over_long_paragraph_is_truncated_not_dropped` (no longer ignored) and `integration::formats::an_over_long_paragraph_is_cut_on_a_grapheme_boundary`.

### BUG-16: Concurrent trailing-paragraph repairs leave two empty paragraphs

- **Crate and place:** `editor-commands`, `crates/editor-commands/src/normalize.rs` (the trailing-paragraph repair in `normalize`).
- **Repro:** `integration::remote::concurrent_trailing_repairs_add_one_paragraph`.
- **Expected:** after both replicas turn the last block into a divider and sync, one paragraph to type in follows it.
- **Actual:** two, one from each replica's repair. The document stays valid; it just grows an extra block each time this happens.
- **Suggested fix:** let the repair remove a second empty trailing paragraph it did not create, deterministically (for example the one with the higher ID), after an import.
- **Fixed:** the commit in which a repair adds the trailing paragraph names it in its commit message, which travels with the commit. After an import, an undo or a redo, when the document ends with more than one empty, plain paragraph made that way, each replica removes the ones it added itself, except the one with the lowest ID, and only while they are still empty there. Text typed into a repair paragraph before the replicas sync is kept, and a paragraph a person made is never removed. Tests: `integration::remote::concurrent_trailing_repairs_add_one_paragraph` (no longer ignored), `three_concurrent_trailing_repairs_add_one_paragraph`, `text_typed_into_a_repair_paragraph_is_kept` and `empty_paragraphs_a_person_adds_at_the_end_stay`.
