# Status

Newest first.

## 2026-12-09: nested and adjacent bold and italic survive Markdown (#59)

- `to_markdown` keeps a mark open across neighbouring runs that share it, so each marked stretch is written as one pair of delimiters and the pairs nest (`**a *b* c**`), instead of closing and reopening every mark at each run. Italic is written as `_` where its `*` would touch the `**` of bold (`**_a_**`, `_a_**b**`), and as `*` elsewhere, so the writer never writes three or more asterisks in a row. The reader is unchanged; the golden files do not change. New tests in `editor-blocks/tests/markdown_emphasis.rs`: the issue's cases, and every combination of bold, italic, strike, underline, highlight and links on three runs (in two sets of four marks) read back with the same text and marks.

## 2026-12-09: empty headings and list items survive Markdown (#63, #64)

- `from_markdown` takes a line of one or more `#` with nothing after them as an empty heading of that level, and a list marker with nothing after it (`-`, `*`, `+`, `1.`, `- [ ]`, `- [x]`) as an empty item of its type. The writer writes an empty heading as `## ` and an empty item as `- `, and trims the trailing space at the end of the document, so these used to read back as paragraphs `##` or `-`, or, for a to-do, a bulleted item `[ ]`. A `#` or marker followed by text with no space (`#tag`, `-1`) is still text. A line holding only a marker now ends a paragraph above it rather than continuing it. The golden files do not change. New tests in `editor-blocks/tests/markdown_empty.rs`.

## 2026-12-09: Markdown escapes a block marker at the start of a paragraph (#61)

- `to_markdown` escapes a `-`, `+`, `#` or `>` at the start of each line of a paragraph (after any leading spaces) and the `.` after leading digits, so a paragraph whose text starts with `- `, `1. `, `# `, `> ` or is `---` reads back as the same paragraph. The reader already turned these escapes back into the plain character. Other text is written as before; the golden files do not change. New tests in `editor-blocks/tests/markdown_markers.rs`; two view tests that type `> ` and `# ` into a paragraph now expect the marker escaped.

## 2026-12-09: remote text past the local limit is held as the replica holds it (BUG-08, #50)

- A remote edit that takes a block's text, marks or properties past a limit of this replica is taken in as the replica holds it, as the specification (B19) now says: the snapshot and the replica, and every replica that holds the block, show the same text, so offsets mean the same everywhere. `Document::over_limit` names the limit; an edit made here that would grow the block is refused; past the ceiling of four times the limit the block is left out until another replica cuts it down. This was built with the store-correctness change below; the stress test that asked for the text to be cut to the local limit now checks this behaviour and is no longer ignored. Cutting the text instead would leave this replica's text different from the others' and every later offset wrong.
- `stress::limits::remote_text_past_the_local_limit` checks the block is held whole, flagged and equal on both replicas, refuses to grow here, is left out past the ceiling and comes back once cut down.

## 2026-12-09: remote edits to blocks left out for the block or depth limit

- An edit from another replica to a block this replica leaves out for the limit on blocks or on depth, or to a block under one that is left out, changes nothing here and no longer re-reads the whole document (BUG-07, #90): ten remote keystrokes in such a block cost no full read instead of ten. The last full read remembers which blocks it left out whatever they hold. Once a block is removed, added or moved here while blocks are left out, one of them may fit again, so the next remote edit to it reads the document again and brings it in. A change to the tree from another replica while blocks are left out still reads the whole document, as before.
- A block inserted here after a block that is left out lands where it was put, in the replica as in the snapshot (#51; the store already placed it so, and now has the reported case as a test).
- New tests: `editor-store/tests/left_out.rs` (edits past the depth limit, a left-out block coming in once there is room, an insert after a left-out block). `integration::remote::remote_edits_past_the_block_limit_do_not_re_read_everything` is no longer ignored.

## 2026-12-09: nested pastes past the depth limit are lifted (BUG-15, #94)

- `editor_commands::insert_fragment` and `duplicate_blocks` put a pasted block that would go past the depth limit at the deepest level allowed, after the blocks already pasted there, so the paste keeps its order and drops nothing. The whole paste used to be dropped. The specification (B19) said only that a block past the depth limit is left out; it now says that holds for load and remote update, and that a paste lifts such blocks instead.
- Tests: `integration::paste::pasting_nested_blocks_near_the_depth_limit` (un-ignored, and now checks every block went in and none passes the limit) and `integration::paste::pasting_nested_blocks_at_the_depth_limit`.

## 2026-12-09: copying a block with its child selected (BUG-14, #93)

- `editor_commands::copy_fragment` drops a selected block whose ancestor is selected too, as other block commands do, so copying or duplicating a selection that names a block and one of its children copies the block once, with the child under it. It used to give nothing.
- Un-ignored test: `integration::paste::copying_a_parent_and_its_child`, which now also checks the copy's shape.

## 2026-12-09: release candidate 1.0.0-rc.2

- Version 1.0.0-rc.2, tagged `v1.0.0-rc.2` on its merge commit. Since 1.0.0-rc.1: the five defects of high severity and the three found in the window are fixed, undo, redo and imports follow changes block by block, a block's properties have a byte limit, and `editor-store` pins the replication crate's parts so a host resolves a working set without the editor's lock file. `CHANGELOG.md` lists the changes; `docs/integration.md` and `docs/api.md` now speak of 1.0.0-rc.2.

## 2026-12-09: undo reads and property limits marked fixed

- The tests for BUG-06 (undo of a structural change re-reads the whole document) and BUG-09 (property values have no size limit) pass since the store-correctness change above, and run with the others. Both entries move to `docs/qa/bugs-fixed.md` and say what changed; the known issues of `docs/integration.md` and the changelog follow.

## 2026-12-09: store correctness

- Structural undo and redo, and imports of remote changes, no longer re-read the whole document: the store follows the replica's changes block by block (added, removed, moved, changed) and keeps the old document's shared parts. Removing every block finds each sibling from either end instead of walking the list.
- A transaction the store refuses (over a limit, or failing to apply) leaves nothing in the replica's history: it is staged and only committed once it is accepted, so undo, export and sync never see it.
- The snapshot always holds a block as the replica holds it. The limits on what one block holds (text, runs of marks, properties) bind edits made on this replica, not what other replicas send: a remote change, an undo or loaded bytes that leave a block past one are taken in as they are, `Document::over_limit` names the limit, and the block stays where it is. Edits made here to such a block land at the offsets they were made at; one that would leave it past the limit and larger than it was is refused, so the block can be changed in place, cut down and removed, and takes typing again once it is back under the limit. The limits on blocks and on depth still leave out what is past them. A block taken past four times a content limit (`Limits::ceiling`; 4 MiB of text, 40,000 runs or 1,024 properties by default, or properties and tunes holding more than 4 MiB together) is left out of the snapshot with what is under it, as a block past the depth limit is, so neither the snapshot nor the view takes in more than that; it stays in the replica, its text is not decoded, another replica typing in it costs no full read here, and it comes back whole once another replica cuts it down. The snapshot never truncates a block, so offsets for edits made here are always the replica's. **Not built yet:** the view does not mark a block past a content limit, and draws all of one under the ceiling. While any block is left out, for the ceiling as for depth or a malformed node, a change to the tree from another replica, an undo or a redo still reads the whole document (at most 50,000 blocks); following the tree around left-out blocks is follow-up work. The specification gave the limit on properties as 64 KiB; the code counts 256 properties and bounds their bytes with the tunes', and the specification now says so. The specification (B19) now says this; it used to allow refusing the remote change, which left the snapshot and the replica with different text.
- A block's properties and tunes together hold no more bytes than its text may (1 MiB by default). Setting a property or a tune here counts their bytes and is refused when it would take them past that and make them larger, so an edit made here can no longer give a block more than the ceiling and have a fresh load of the same bytes, or another replica, leave it out; `Document::over_limit` names the limit when a block another replica sent is past it. A new block from another replica that is past the ceiling on runs or property bytes, or under such a block, is now left out without reading the whole document when the snapshot held every node of the tree; the ceiling is measured the same way there as on a full read.
- Merged with the linear-time edits and the block ID and undo-step fixes: a transaction is still staged before anything is written, a staged one that writes nothing is no undo step and keeps the redo history, and a refused write is taken back only when it wrote something. After a transaction, only the stretch of each block's text that its edits wrote is read back from the replica (one stretch per block, covering all of its edits). Limits on runs are checked from a count of the runs an edit covers, copying the text only when that count could be past the limit.
- The order of the blocks reported after an undo, a redo or an import is the same on every run. A block added and moved in one change is reported as added only, after an import or a redo as after the edit itself.
- A remote change that rewrites a block's ID or replaces or removes its text object is read again in full, so the snapshot matches a fresh read of the bytes. Where the snapshot leaves out a malformed node, blocks inserted or moved here go before the block they were put before, or after the last one, in the replica as in the snapshot; they used to be placed by an index that counted the left-out node.
- Follow-up: a block moved within its parent is reported by an import or a redo as the block the replica moved, which can differ from the one the edit named; a block that an import adds and its repairs remove is reported as both added and removed.
- Undo and redo make the repairs they call for the same way imports do, now that both run normalization. When the repairs an import, an undo or a redo calls for are refused, the change is still taken in, nothing is written for them, and `Store::repair_error` gives the reason. The store keeps what that import changed and shows it to the repairs of every later import until they are made, so a later import that touches other blocks still repairs the ones left behind; the blocks are reported once, by the import that changed them. A local edit does not retry them. A repair that stays refused holds back no other block's repairs: the import's own repairs are then made without it.
- When the replica refuses the very first write of a transaction, the store no longer undoes the previous step while taking back what was written.
- The move-up and move-down keys move every selected block, keeping their order, as one undo step. A block at the edge stays, and so does one held back by a selected neighbour that stayed. They used to move only the first.
- The benchmark (`cargo run --release -p editor-blocks --example bench -- 10000`) times undo and redo of a move, importing a remote split, deleting every block and its undo, and prints how many whole-document reads those steps needed (none). At 10,000 blocks on the Linux machine: undo a move 0.8 ms, import a remote split 32 ms, delete every block 157 ms, undo it 534 ms.
- New tests: `editor-store/tests/refresh.rs` (block-by-block undo, redo and import, refused transactions, the order of reports, refused repairs), a case in `editor-blocks/tests/normalization.rs` (a refused repair made by a later import that touches other blocks), `editor-store/tests/malformed.rs` (remote changes to a block's ID and text object, edits around a node the snapshot left out), `editor-store/tests/limits.rs` (a block taken past a limit by another replica: edits at several offsets, undo, redo, sync, marks, properties, loading), `editor-store/tests/ceiling.rs` (a block past the ceiling from another replica or from loaded bytes, `Store::open` included: left out with its children, typing in it and around it, undo and redo, marks and properties, coming back), a case in `editor-blocks/tests/block_selection.rs`, and `editor-gpui/tests/compose_rules.rs` (input rules and the insert menu wait for composed text, and the move keys).

## 2026-12-09: the caret follows its text through a remote split

- When another replica splits the block the caret is in before the caret, the caret now follows its text into the new block instead of staying behind in the first half (UI-03, #96). The same holds for both ends of a text selection, for a composition's start and for every other anchor, also through several splits and with text put in before the split point. An anchor keeps its block's text and the block after it as they were when it was taken; `Store::resolve` looks for that text in the new blocks that now follow, up to the block that followed (so a block that was there before is never taken for split-off text), and leaves the anchor where its cursor is when the text was edited as well.
- `Store::anchor` and `Store::resolve` moved from `store.rs` to `anchor.rs`. The earlier 8 December entries move to `status-2026-12-08.md`, as this file reached its size limit. New tests in `editor-store/tests/anchors.rs`; the end-to-end scenario `a_remote_split_before_the_caret` is no longer ignored.

## 2026-12-09: blocks pasted at the start of a block go before it (UI-04, #97)

- `editor_commands::insert_fragment` puts pasted blocks before the block the caret is in when the caret is at the start of its text, and after it when the caret is further on, as before. An empty paragraph is still replaced by them. So cutting blocks and pasting them at the start of the block that follows puts back what was cut. The caret ends at the end of the last pasted block with text.
- New tests: `editor-blocks/tests/paste_place.rs` (a cut and paste back, the start, the middle and the end of a block, an empty paragraph, a selection from the start of a block). The end-to-end scenario `cut_and_paste_whole_blocks` is no longer ignored. The specification now says where pasted blocks go (`docs/spec/view.md`, Clipboard).

## 2026-12-09: hosts that link the component library by path

- `editor-store` pins the parts of the replication crate (`loro-common`, `loro-delta`, `loro-internal`, `loro-kv-store`) at the versions the editor is tested with. The crate names them with open ranges, and a host resolving afresh got newer parts that do not build with it; such a host now resolves a working set with no lock pins of its own.
- `docs/integration.md` setup gains a step for an app that takes the component library from a local copy: the patch that makes the editor use the same copy, and the oldest commit of it the editor builds with.

## 2026-12-08: the format toolbar leaves the search bar clear

- While the search is open and the selection is its current match, the format toolbar does not show, so it no longer opens over the search field and the match count while typing a query or stepping through matches (UI-02, #95). Escape closes the search with the match still selected, and the toolbar then shows for it; text selected some other way while the search is open still gets the toolbar. New: `EditorState::selection_is_found`. The scenario `the_toolbar_leaves_the_search_field_clear` is no longer ignored, and now also steps to the next match and closes the search.

## 2026-12-08: large edits in about linear time

- Replace-all, many mark operations in one transaction, and commands on a large block selection no longer take time growing with the square of their size (BUG-01, BUG-02 in `docs/qa/bugs.md`, now marked fixed, and the speed line of the known issues in `docs/integration.md`).
- Replace-all keeps one edit per match and gives them middle first, then the middles of each half, which the replicated text takes in about linear time; from one end it took time growing with the square of their number. Text between matches is never put back, so edits another replica makes there at the same time stay. 4,000 matches in a 24 KiB block now take about 55 ms instead of 4.4 s.
- The store reads back only the text an operation wrote, and copies a block's text only when that stretch differs from the model; the model checks limits and edits runs without copying the block's text. 4,000 bold ranges on a 1 MiB block in one transaction take about 55 ms instead of 9 s.
- Commands on a block selection find the blocks to act on in one walk of the document instead of comparing each block with every other; deleting them removes the last first. Converting or deleting every one of 10,000 blocks takes milliseconds for the command instead of 2.6 s, and applying it grows about linearly.
- The fixed high-severity entries of the defect log move to `docs/qa/bugs-fixed.md`, as `bugs.md` reached its size limit.
- New tests: `tests/integration/large_edits.rs`; `scale::commands_on_every_block_at_scale` and `scale::replace_all_and_many_marks_in_a_mebibyte`; unit tests for which matches share an edit and for the order edits are given in.
- Still open: replace-all of 100,000 matches and more in a block near 1 MiB (seconds, as the model shifts the text for each edit), indenting tens of thousands of siblings at once (about 1 s at 80,000), and undoing thousands of marks in one block (most of a second).

## 2026-12-08: block IDs and undo steps (BUG-03, BUG-04, BUG-05)

- A replica that opens its saved bytes, or imports bytes that hold its own earlier edits, no longer hands out the ID of a block it deleted: the ID source skips every ID the tree ever held, deleted blocks included.
- A transaction that writes nothing to the replicated document (a property set to the value it has) records no undo step and keeps the redo history, so undo stays in step with the edits. A refused transaction is rolled back only when it wrote something, so it no longer undoes part of the edit before it.
- The test for BUG-04 asked for the property to stay after one undo, which no fix that records no step can give; it now checks that each undo takes back one real step and none is left over. New tests: reusing a deleted ID through an import, and the redo history kept after a change that changes nothing (`tests/integration/`).
- `StoreError` moved to its own file in `editor-store`, to keep `store.rs` under the size limit. The 6 and 7 December entries move to `status-2026-12-07.md`, as this file reached its size limit.

## 2026-12-08: known issues of 1.0.0-rc.1 tracked as issues

- Each known issue of 1.0.0-rc.1 now has a public issue, and the known-issues table in `docs/integration.md` names it, so an app can follow a fix: #84 to #98, with #50 for remote edits past the text limit. The release is tagged `v1.0.0-rc.1` on its merge commit.
- `CHANGELOG.md` says the undo issue as `docs/integration.md` does: a transaction that changes nothing makes the next undo take back one step too many.

Earlier entries: [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-04.md`](status-2026-12-04.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).
