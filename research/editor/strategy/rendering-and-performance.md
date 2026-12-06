# Strategy: Rendering and performance

## What it is

How a document becomes frames: the text seam, flat rows, the row index, drawing only what is in view, caching, painting selections and decorations, scrolling, opening large documents, and the budgets of B16 with the way each is measured.

## Where we stand

Rows are flat and virtualized on the UI framework's list state, geometry is read back from the seam, scrolling and caret reveal work, and a saved top gives a first frame in about 8 ms (RND-01 to RND-13, RND-29, RND-30). Typing at 10,000 blocks is inside its budget for the editor's share. Not built: the projection cache and its counter (RND-14, RND-15), the report and screenshot tasks (RND-38, RND-39), most decoration sources (RND-23, RND-24), islands and embeds (RND-27). Over budget: opening without a saved top, and 50,000 blocks (RND-31, RND-32).

## Design

1. **Three phases, one direction.** Handlers change the model through `Store::apply`. Render reads one immutable snapshot, builds rows for the visible range plus overscan, and collects geometry in prepaint. Paint reads that frame's data and writes nothing. Geometry from frame N is used by handlers before frame N+1; anything that needs geometry not yet collected (a caret scrolled into a row not drawn) asks for another frame instead of guessing.
2. **One row per block, in document order.** The view flattens the visible tree to a list of `(BlockId, depth)`. Nesting is indentation plus gutter decoration, never nested layout, so the cost of a frame depends on rows in view and not on depth. Islands (tables, columns) and embeds are single rows that own their inside.
3. **The row list is updated by difference.** After each change the view compares old and new row lists from both ends and splices the span between. With the change summary the span can be found without a full compare; that is the next step when 50,000 rows make the compare show.
4. **The row index is the UI framework's until it is not enough.** It gives offset to row, row to offset, lazy measuring and a scroll anchor in O(log n). We replace it with a tree of our own only if collapsed toggles or counting rows between positions need it (B9). Order of two positions comes from block paths.
5. **Estimates are cheap and corrected silently.** An unmeasured row takes one estimated height. Measuring happens only for rows about to show. Because the scroll position is a row and an offset into it, corrections above the viewport do not move what the user reads; only the scrollbar thumb adjusts. A better estimate from text length and width is worth building only if the thumb visibly jumps.
6. **A projection cache keyed by revision.** Building a block's node from the model is pure in (block revision, width, font metrics, theme, decorations on that block). The cache holds the node for each row in view and overscan and drops rows that leave. A keystroke bumps one block's revision, so one leaf is rebuilt. A counter of leaves projected per frame is asserted in CI (B16). The component library caches shaping under the stable identity we give it; our cache saves the conversion and makes the counter true.
7. **Decorations are a separate input to projection.** Selection, search matches, composition, remote presence, spell-check and comments are ranges keyed by block that never enter the document. Each source says which blocks it touched since the last frame; only those leaves re-project. A decoration change is not a revision bump.
8. **The caret and selection are painted from geometry.** The caret is a quad the surface paints over the leaf, so blinking repaints without re-projecting anything. Blink timing comes from the theme and stops while the window is inactive. The caret's width becomes a token.
9. **Scrolling has one owner.** The host passes the scroll handle; the editor never keeps a second offset. Reveal uses the smallest movement that shows the caret with a margin. Auto-scroll during drags is driven by the frame clock of the framework so tests control it.
10. **Open in three steps.** (a) If the host saved a top, show it at once as a read-only preview. (b) Read the snapshot on a background task. (c) Swap the state in one frame, keeping scroll and selection where they map. Without a saved top a skeleton stands in. No reader runs on the drawing thread (B2 rule 16).
11. **Budgets are counters in CI and timings on the test machines.** CI asserts deterministic counts: leaves projected per keystroke, rows built per frame, rows measured per scroll step, blocks searched per edit, full reads of the store. Timings are taken on the Intel Mac in release builds by one task, written to `docs/status.md`, and compared with the last run.
12. **Screenshots are part of the contract.** Every corpus fixture is rendered light and dark on both backends at a fixed size and scale. A changed image is looked at by a person before it is accepted.
13. **Tokens only.** Colors, sizes, radii and durations come from the theme. The two raw pixel constants in the view today (caret width, overdraw) move to tokens or to a multiple of the line height.
14. **Limits bound the worst frame.** A 1 MiB block is one leaf; the seam must lay it out without the editor adding work in proportion to the document. Marks per block are capped at 10,000 so a leaf's run list is bounded.

## What we take from the references

See [references/rendering-and-performance.md](../references/rendering-and-performance.md).

- The code editor built on our UI framework lays out only visible rows, reuses line layouts between frames, and does wrapping in the background with interpolation. The first two we have or plan; the third is the escape if resizing a large document ever costs a frame.
- Its display layers show how to add folds and non-text blocks to a virtual list without losing O(log n) seeks. That is the design to copy if we own the row index.
- The reference editors in the browser that stay fast reconcile from a dirty set; the one with no virtualization is the slow one at size. A change summary and a revision per block give us both properties.
- One of them now groups children into chunks to cut re-render cost. Flat rows over a height tree is the same idea taken to its end.
- A shaped-run cache keyed by text and attributes and trimmed by age is the pattern for our projection cache.
- Scroll position as an anchor in the content plus an offset is what makes remote edits above the viewport invisible.
- The replication library decodes containers lazily. Whether that helps a 50,000-block open with one text container per block is the first thing to measure.

## Order of work

1. Projection cache and the one-leaf counter test (M2).
2. `cargo xtask report` wrapping the `frames` and `bench` examples; record all B16 rows whole, view included (M2 exit).
3. `cargo xtask screenshots` over the corpus, light and dark (M2).
4. Row list splice from the change summary; counter for rows compared (M2).
5. Decoration sources as an interface; search moved onto it (M2).
6. Skeleton for opening without a saved top; measure lazy container decoding for 50,000 blocks (M2).
7. Gutter decoration that joins across rows (quote bar, callout background around children) (M2).
8. Islands and embeds as rows (M3). Code coloring through the component library's highlighter (M3).
9. Remote presence decorations (M5).
10. Performance pass on Intel and Apple Silicon (M6).

## Open questions

- Is the 150 ms open budget to be met without a saved top, or is the saved top the answer and the budget reworded?
- Does the projection cache live across width changes (keep two widths during a resize drag) or drop on any width change?
- Should collapsed state survive a reload as view state the host saves, beside the saved top?
- Who owns blink and animation timing for tests on the second backend?
