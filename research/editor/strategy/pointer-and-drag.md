# Strategy: Pointer and drag and drop

## What it is

What the pointer does: placing the caret, selecting by click and drag, pressing controls that live inside content (a to-do's box, a toggle's triangle, a link), dragging blocks by their handle, dropping files and content from outside, the cursor shown, and scrolling. Features: [features/pointer-and-drag.md](../features/pointer-and-drag.md).

## Where we stand

Clicks, drag selection with edge scrolling, the to-do box, links, cursors and scrolling are done (PTR-01 to PTR-07, PTR-09, PTR-12, PTR-14, PTR-15, PTR-17, PTR-18, PTR-25, PTR-34, PTR-35, PTR-38, PTR-40). Dragging blocks by the handle is built and tested in headless windows and waits for a check by hand (PTR-19 to PTR-24, PTR-28). Not built: scrolling during a block drag (PTR-26), a picture of what is dragged (PTR-27), word and block granularity while dragging (PTR-08), the hand on a link (PTR-16), anything crossing the app's edge (PTR-31 to PTR-33), a context menu (PTR-36) and middle-click paste (PTR-37).

## Design

1. **A point becomes a position through leaf geometry, never through guesses.** `position_at` asks the leaf under the point for the byte index and affinity; between rows it takes the nearest row; left or right of the text it clamps to the line's start or end. Reason: B9; the text seam is the only thing that knows where glyphs are.
2. **Handlers change state; paint only reads.** Mouse down, move and up update the selection or drag state and ask for a frame. Hit testing uses the geometry of the last frame. Reason: the frame contract (B9, rule B2.6).
3. **Click count sets the selection's granularity for the whole gesture.** One click: character. Two: word. Three: the block's text. A drag after a double click extends by words, after a triple click by blocks (PTR-08). The anchor is the first unit selected, so dragging back over it keeps it selected. Reason: this is what every platform's text fields do.
4. **A triple click never reaches into the next block.** The selection ends at the block's last offset, not at offset 0 of the next block. Reason: the hanging range is the classic defect in the references; a delete after it would join two blocks.
5. **Edge scrolling is driven by frames, not timers.** While a drag is held past the top or bottom, each frame scrolls by a step that grows with distance and extends the selection to the row now under the pointer. Reason: rule 10; a test advances frames.
6. **Controls inside content are hit tested before text.** A to-do's box, a toggle's triangle, the handle, a table of contents entry and the code language button take the press; the text does not also move the caret. Each control is an element of the component library with its cursor, hover and press states. Reason: B9 says block chrome is ordinary UI; rule 12 and the cursor rule keep them consistent.
7. **A link opens only with Command held, and only through an allow-list.** A plain click edits. With Command: a link to a block of this document moves the caret there; a web or mail address is handed to the host (the platform today). Anything else does nothing. While Command is held over a link the cursor is the pointing hand (PTR-16). Reason: B13 and B19; an editor that opens links on a plain click cannot be edited, and one that opens any scheme is a security defect.
8. **A press on a handle is undecided until it moves a quarter of a rem.** Released before: the block menu opens. Moved past: a drag of the block, or of the whole block selection if the block is in it. Reason: one affordance, two uses, and no accidental drags.
9. **The drag is view state; the drop is one command.** While dragging, nothing in the document changes. The view computes a `DropPlace` (before a row, after it, or into it as first children) from the pointer's row and horizontal position, asks `can_drop`, and draws a line only if it can. Release calls `move_blocks`, which yields one transaction; Escape discards the state. Reason: rule 5; cancel needs no undo, and collaboration sees one atomic move.
10. **Depth is chosen by the pointer's horizontal position.** Over a row that shows children, or with the pointer a level further in than the row's text, the drop goes inside; below the last row and left of its text, the drop goes after its top-level block. Reason: B10; a flat list of rows otherwise gives no way to choose between "after the last child" and "after the parent".
11. **A move keeps IDs.** Dragged blocks are moved, never deleted and re-created. Reason: rule 2; anchors, comments and links to those blocks survive, and a concurrent edit inside a moved block is kept.
12. **Edge scrolling applies to block drags too, with the same frame-driven step (PTR-26).** The drop place is recomputed after each scroll step.
13. **What is dragged is shown as a dimmed original plus the line; a floating picture is optional.** If added (PTR-27), it is the UI framework's dragged view, built from the first dragged row and a count. Reason: the line carries the information; the picture is polish and costs a render of rows.
14. **Everything that crosses the app's edge goes through `Host`.** Dropped files are offered to `Host::store_file`; the editor inserts a placeholder block at the drop place at once and fills it when the host answers. Dropped text is a paste at the drop position. Dragging out waits on clipboard flavors (R5). Reason: rule B2.8, the host denies by default.
15. **Scrolling belongs to the owner's scroll handle.** The editor never creates its own. The first visible row stays put while heights above it settle. Reason: B9.
16. **Read-only keeps selection and link following, and drops everything else.** No handle, no ticking, no drags in.

## What we take from the references

See [references/pointer-and-drag.md](../references/pointer-and-drag.md).

- The block editors among the references split the handle into hover detection, drag start, drop line and drop handling. We have the same four parts in `rows.rs`, `drag.rs` and `editor-commands/src/drop.rs`.
- Their "drop into children" rule is horizontal position, as ours is. We also take their detail of freezing the handle while its menu is open.
- The native editor's selection modes (character, word, line) set at mouse down and used by the drag are the model for PTR-08.
- The same editor shows links as clickable only while a modifier is held, with the hand and an underline. We take that for PTR-16.
- The web editors remove the dragged content and insert it at the mapped position, which re-creates nodes. We move by ID instead.
- Files dropped or pasted share one path in the references: validate type, insert a placeholder, hand to the host, update. We take the single path.

## Order of work

1. M2: check PTR-10, PTR-11, PTR-13, PTR-19 to PTR-24, PTR-28 and PTR-39 by hand on the Intel Mac.
2. M2: PTR-26, scrolling during a block drag.
3. M2: PTR-08 and PTR-16.
4. M3: PTR-31 with `Host` and the image and file blocks; PTR-32 for text.
5. M3: decide PTR-27, PTR-29 and PTR-36.
6. Later: PTR-33 after R5; PTR-37 if the component library exposes the primary selection.

## Open questions

- Should dragging a handle with Option held duplicate (PTR-29)? The block menu already has Duplicate.
- Is dragging selected text (PTR-30) wanted at all in a block editor? The references differ.
- A context menu (PTR-36): the block menu at the pointer, the platform's text menu, or none?
- When blocks are dragged over a collapsed toggle, does hovering open it after a delay? A delay needs a clock the tests control.
- Should a drop that would exceed depth 32 show no line, or flatten? `can_drop` should refuse.
