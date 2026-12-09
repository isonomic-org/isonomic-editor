# Status

Newest first.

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
