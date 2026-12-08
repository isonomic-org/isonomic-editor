# Status

Newest first.

## 2026-12-08: replacements and typed text that join the text next to them

- Replace-all works when matches touch and a replacement joins the start of the next one into one grapheme (a combining mark, a joiner, a regional indicator). Before, the earlier match's end fell inside that grapheme and the whole replace was refused. Matches that touch go in as one change only where they must; every other match is still its own change.
- Text typed, pasted or composed that joins with the text after it puts the caret past the joined grapheme, so Enter and further typing work there. A composition whose range starts or ends inside a grapheme (it joined the text before or after it) has no further update applied until it ends: the text stays as first composed, nothing goes in twice, and the marks and atoms next to it are kept. Letting such a composition change after all is left for later.
- Converting a block and input rules share one rule for the properties a type change keeps (`retype_props`): none of the old ones.
- The 4 December entries move to `status-2026-12-04.md`, as this file reached its size limit.
- New tests: `editor-blocks/tests/{replace_graphemes,joining}.rs` (matches that touch, combining marks, emoji, flags, CJK and Hangul, marks, a remote edit between matches, undo and redo), unit tests in `editor-commands/src/find.rs` (including ranges that fit no grouping), `editor-gpui/tests/compose.rs` (compositions that join the text before or after them, next to bold text and after an atom, a platform range that splits a grapheme, and Hangul on grapheme boundaries), and in `editor-blocks/tests/undo.rs` a repair after undo that keeps the redo, with redo, undo and redo again.

## 2026-12-07: undo keeps the document valid, offsets stay on graphemes

- Undo and redo end with the normalization pass, as a transaction and an import do; the repairs are no undo step. Undoing a new document's first block leaves a block to type in, and an undo or redo after a merge no longer puts a block under a parent that refuses it; it is lifted out (issue #52). What a new, read or previewed document starts with is applied with `Store::apply_unrecorded`, so undo no longer empties it. Such a change stays out of the undo history wherever it comes: run after recorded steps, the next undo still takes back the user's last step.
- Fixed: after an import that needed no repair, the next local change was not its own undo step, and undo took back the step before it. The repair origin is now set only when a repair is committed.
- Text operations refuse a range with an end inside a grapheme (a letter and its combining mark, an emoji sequence, a flag, CR LF), and `Store::anchor` gives no anchor there (issue #48). `editor_model::is_grapheme_boundary` and `grapheme_floor` are new. A caret that a change leaves inside a grapheme, as when a combining mark arrives after it from another replica, or past the end of its text, moves back to the boundary before it instead of to the start of the document.
- Replacing puts the caret past a grapheme the replacement joins with the text after it into (issue #54), and in a code block counts no atom placeholders, which plain text drops (issue #55). An input rule that turns a to-do into another list item clears its `checked` property in the same undo step (issue #44); like converting the block, it keeps none of the old block's properties, which the new kind would not read.
- Frames start the projection again after any change from outside the state, so a store swapped in whole through `store_mut` whose revisions happen to match is not drawn from kept nodes.
- A text selection whose two ends a change leaves inside graphemes moves both back to their boundaries.
- New tests: `editor-blocks/tests/undo.rs`, `editor-store/tests/{mid_grapheme,unrecorded}.rs`, new cases in `editor-blocks/tests/{replace,editing}.rs`, `editor-gpui/tests/{open,cursor}.rs`, and in `editor-gpui/tests/projection.rs` blocks moved by dragging (in the seeded sequence and between parents) and a swapped store. The specification (B5, B8, offsets) now says undo and redo normalize, starting content is no undo step, and what happens to an offset inside a grapheme.

**Not fixed yet:** the other open defects in the store (#50, #51), find (#53), inline text (#57) and the formats (#43, #45 to #47, #49, #59, #61, #63, #64, #67, #68, #70, #71). **Not built yet:** scrolling while a block drag is held. **Not checked:** on macOS.

## 2026-12-07: frames keep rows and block nodes

- A frame no longer lists every block from the document, nor builds again the node of each row it draws (`editor-gpui/src/projection.rs`). Each block's node is kept by its ID and revision, with its leaf key, its number in a run, its hint and the highlight colors; the rows in document order are reused while no change made here added, removed or moved a block, and after one are listed again reusing the rows under every block whose revision is unchanged. A change from outside the state, or a toggle collapsing or opening, lists the rows again; a full re-read of the store empties both. What is drawn does not change.
- Measured on the Linux machine at 10,000 blocks (`cargo run --release -p editor-gpui --example frames`): typing a character a frame went from 2.79 ms to 2.18 ms, and moving the caret down a row from 2.90 ms to 2.31 ms. The new `examples/projection.rs` counts the work per frame: typing projects about one node and lists no rows; Enter lists the rows once (0.7 ms at this size), again under only one parent.
- New tests: `editor-gpui/tests/projection.rs` (typing projects only the block typed in, and a frame with nothing changed projects nothing; a new block lists again only under its parent; 120 seeded edits, collapses, undos and changes from outside, after each of which the rows are the state's). The specification's projection cache said nodes were kept by width and font metrics as well; a node depends on neither, and the list keeps each row's height, so the specification is changed.

**Not built yet:** keeping the rows when a block is added or removed without listing them again; at 10,000 top-level blocks that listing is most of what Enter costs. **Not checked:** on macOS.

## 2026-12-06: tests for normalization

- New tests, no behavior or format changes, and no milestone changes state. `editor-commands/tests/normalize.rs` runs the pass on hand-built documents: an empty document, a valid one (no repairs and no ID taken), a document that ends without text, illegal children lifted in order with what they hold, a lift through several parents, unknown types, changes that name missing blocks, a document at its block limit, the deepest allowed block, and 200 seeded trees that must be valid after one pass and unchanged by a second.
- `editor-blocks/tests/normalization.rs` runs it through the store: an empty store, a valid transaction and a repeated import (no repairs), removing every block, converting a parent with undo, and two replicas that edit concurrently (a child added under a parent that stops taking children, both ending or emptying the document, a removed last block that the other side types in, a move into a removed parent, blocks moved into each other, an update from a replica that makes no repairs). Each pair must settle in a bounded number of exchanges on the same valid document.

**Known defect:** undo and redo do not run normalization, so undoing a new document's first block leaves it empty, and an undo or redo after a merge can put a block under a parent that refuses it (issue #52).

## 2026-12-06: wording in the documents

- The plan, the formats section and two status headings are reworded. No behavior or format changes, and no milestone changes state.

Earlier entries: [`status-2026-12-04.md`](status-2026-12-04.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).
