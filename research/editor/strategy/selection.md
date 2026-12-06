# Strategy: Positions and selection

## What it is

How the editor names a place in a document, what can be selected (text, whole blocks, table cells), how a selection is ordered, painted, kept in view, and kept correct while the document changes under it. Features: [features/selection.md](../features/selection.md).

## Where we stand

Positions, text selections across blocks, select-all in steps, word and block selection by click, painting, blink and scrolling into view are done (SEL-01 to SEL-08, SEL-12 to SEL-19, SEL-22, SEL-23, SEL-25). Block selection from the keys is built and waits for a check by hand (SEL-09 to SEL-11, SEL-20, SEL-21). The store has anchors, but the view does not hold its selection as anchors yet (SEL-24). Cells, islands, remote carets, bidirectional order and a selection shown without focus are not built (SEL-26, SEL-27, SEL-29, SEL-30, SEL-32).

## Design

1. **A position is `(BlockId, byte offset, affinity)`.** The offset is UTF-8 bytes on a grapheme boundary (rule 7). Reason: block IDs are stable (rule 2), so a position needs no path and survives moves of its block; bytes are what the replication library and the text seam both speak.
2. **Affinity exists only to choose a side where one offset has two drawn places.** That is a soft wrap today and a direction boundary later (R4). It never changes which character an edit touches. Reason: without it End at a wrapped line jumps to the next line; with more meaning than this it leaks into commands.
3. **Commands validate, the model does not trust.** `valid` and `ordered` return `None` for a missing block, an offset past the end or inside a cluster. Reason: rule 1; selections come from tests, agents and remote peers.
4. **Order comes from document paths.** Comparing two positions walks from each block to the root. The row index answers pixels and rows, not order. Reason: B9; commands are headless and have no row index.
5. **Three kinds of selection and no more: `Text`, `Blocks`, `Cells`.** One selection per document view (B2.5). `Blocks` is a list of IDs, kept in document order by the commands that make it; `Cells` names rows and columns by ID so it survives reordering. Reason: each kind maps to what delete, copy and convert mean for it. Several carets are out of scope.
6. **A block selection is top-most only.** If a block and its descendant would both be selected, only the ancestor is listed; `targets` gives the blocks commands act on. Reason: moving or deleting an ancestor already carries its subtree, and listing both would move a child twice.
7. **Growing a block selection is head and anchor over the rows as drawn.** `BlockRange` keeps the anchor in the view while the selection it produced is still current. Reason: B7; shrink-back needs an anchor, and "as drawn" skips rows hidden by a collapsed toggle.
8. **Select all escalates.** Text of the block, the block, its siblings and so on to the document. Reason: one key that is always safe to press once more; it matches the reference block editors.
9. **Blocks with no text are selected as blocks.** Arrowing onto a divider, an image or a table of contents should give `Blocks([id])`, not skip it. This is SEL-28 and is not done. Reason: otherwise such a block cannot be deleted or copied from the keys. We do not add a gap caret; an empty paragraph is always insertable with Enter on the selected block.
10. **Islands select whole from outside.** A text selection that would end inside a table or column layout it did not start in becomes a block selection covering the island. Inside a table, a drag across cells becomes `Cells`. Reason: B7; a ragged selection through a table has no sensible delete.
11. **The view holds anchors, and resolves them once per change.** `EditorState` will keep `(Anchor, Anchor)` beside the resolved `Selection`. After every local transaction and every import it resolves again. A deleted anchor resolves to the nearest surviving place; a deleted block falls to the block before it. Reason: B5 and B7; raw offsets are wrong the moment a remote insert lands before them.
12. **The selection after a transaction is part of the transaction.** Undo and redo restore the selection recorded with the step, then clamp it through `valid`. Reason: an undo that leaves the caret elsewhere is disorienting; clamping keeps it safe after remote edits.
13. **Painting never reads the model.** Text selection is background ranges handed to leaves; block selection is a halo per row; the caret is one quad placed from leaf geometry. Reason: the frame contract (B9).
14. **Reveal is requested by handlers and done at layout.** A handler sets "the head changed"; layout scrolls the head's row into view, and asks for one more frame if the row was not measured yet. Reason: row heights are only known at layout.
15. **Blink is view state on a test-controlled clock.** Any change restarts it with the caret shown. Reason: rule 10; it also honours reduced motion later by not blinking.
16. **Remote selections are decorations fed by presence events that carry anchors.** The store does not depend on the replication library's presence support (B5). Reason: transport belongs to the SDK.

## What we take from the references

See [references/selection.md](../references/selection.md).

- The structured editors resolve a flat position into a path once and pass the resolved form around. Our positions are already block-relative, so we need no resolution step; we keep the idea of one `ordered` helper that every command calls first.
- The "hanging range" defect (a triple click that ends at offset 0 of the next block and then deletes the block boundary) is fixed in the references with a dedicated helper. Our triple click selects within one block by construction; a Shift-Down that ends at offset 0 of the next block needs the same care in delete and convert.
- The native code editor among the references keeps every selection as anchors and resolves lazily. We take that for SEL-24, with one selection instead of many.
- The replication libraries all offer a stable cursor with a side. Ours is wrapped by `Store::anchor` and `Store::resolve` so no other crate names the library (rule 4).
- Blink with an epoch counter and autoscroll as a request resolved at layout are both taken as they are.
- A node-range selection in the references confirms that "whole sibling blocks" deserves its own kind rather than a text selection that happens to cover them.

## Order of work

1. M2: check SEL-09 to SEL-11, SEL-20 and SEL-21 by hand on the Intel Mac.
2. M2: SEL-28, arrows select a block with no text; Enter on it adds a paragraph after; typing replaces nothing.
3. M3: `Cells` and islands (SEL-26, SEL-27) with the table block.
4. M5: anchors in the view (SEL-24), then remote carets (SEL-29) once S1 carries presence.
5. M6: bidirectional order (SEL-30) after R4; decide SEL-32.

## Open questions

- When the head's anchor is deleted by a remote edit, does the caret go to the start of the deleted range's surviving neighbour or stay at the same visual place? The strategy says nearest surviving place before.
- Should a text selection across blocks that covers every block entirely be turned into a block selection automatically on copy? Today it stays text.
- Does a selection in a preview (the saved top) carry over to the whole document by block ID only, or also by offset? Today both, if the block exists.
- SEL-32: dim the selection when unfocused, or hide it? The component library may already decide this for its inputs; follow it.
