# Test plan: Pointer and drag and drop

## Scope

Clicks, drag selection, controls inside content, links, cursors, the block handle, dragging and dropping blocks, drops from outside, and scrolling: features PTR-01 to PTR-40 in [features/pointer-and-drag.md](../features/pointer-and-drag.md). Design: [strategy/pointer-and-drag.md](../strategy/pointer-and-drag.md).

## Setup

- Fixtures: `corpus/tour.md`; a document of four paragraphs A to D; a nested list (parent with two children, one with a grandchild); a to-do list; a toggle with children; a table of contents over three headings; a paragraph with a web link, a mail link, a link to a block here, a link to a block not here and a link with a scheme that is not allowed; a 2,000-block document for scrolling.
- Presets: Document; Compact and ReadOnly where stated.
- Platforms for `hand`: Intel Mac and Apple Silicon Mac with a trackpad and with a mouse; Linux on both backends with a mouse.
- `view` cases simulate mouse events through the UI framework's test context, with helpers like `press`, `move_to`, `release` in `crates/editor-gpui/tests/drag.rs` and `pointer.rs`.

## Cases

### Clicks

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-PTR-01 | Click between two letters. | Caret at that boundary. | view |
| QA-PTR-02 | Click on the left half and on the right half of a wide glyph. | Caret before it; after it. | view |
| QA-PTR-03 | Click past the end of the first line of a wrapped paragraph. | Caret at the wrap offset, drawn at the end of line 1. | view |
| QA-PTR-04 | Click left of a line's start, in the indentation of a nested block. | Caret at the line's start. | view |
| QA-PTR-05 | Click in the gap between two rows. | Caret in the nearer row at the nearest offset. | view |
| QA-PTR-06 | Click below the last row; above the first. | Caret at the end of the last block; start of the first. | view |
| QA-PTR-07 | Click in an empty paragraph. | Caret at 0; the hint shows. | view |
| QA-PTR-08 | Click on a divider. | To decide: selects it as a block (SEL-28) or places the caret in a neighbour. Assert today's behaviour. | view |
| QA-PTR-09 | Shift-click after a caret; before it; in another block. | Selection from the old anchor to the click. | view |
| QA-PTR-10 | Shift-click with a block selection. | To decide: extends the block selection to the clicked block. | view |
| QA-PTR-11 | Double click on a word; on a space; on punctuation; on a family emoji. | The word; assert the model's rule for space and punctuation; the whole cluster. | view |
| QA-PTR-12 | Triple click in a paragraph followed by another. | The block's whole text; the head is at the block's end, not at offset 0 of the next block. Backspace then leaves two blocks. | view |
| QA-PTR-13 | Four clicks. | To decide: stays as triple or cycles. | view |
| QA-PTR-14 | Two clicks far apart in time (test clock) or in place. | Two single clicks. | view |
| QA-PTR-15 | Click while the insert menu, block menu, link bar or toolbar color row is open. | The menu closes; whether the click also places the caret: record and make consistent. | view |

### Drag selection

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-PTR-20 | Press at offset 2, move to offset 8, release. | Selection 2..8; shading follows the pointer each frame. | view |
| QA-PTR-21 | Drag backwards. | Reversed selection (head before anchor). | view |
| QA-PTR-22 | Drag from block A into block C. | Selection spans A to C with B whole. | view |
| QA-PTR-23 | Drag from a parent's text into its child and on to the next top-level block. | Document order respected; shading correct at every depth. | view |
| QA-PTR-24 | Press in text and hold below the viewport. | The view keeps scrolling down each frame and the head follows (`a_drag_held_past_the_bottom_keeps_scrolling`). | view |
| QA-PTR-25 | Same above the viewport; then move back inside. | Scrolls up; stops when inside. | view |
| QA-PTR-26 | Hold further past the edge. | Scrolls faster (to decide the curve; assert monotonic). | view |
| QA-PTR-27 | Release outside the window. | The drag ends; no stuck drag state on the next move. | hand |
| QA-PTR-28 | Double click and drag. | Today extends by character (PTR-08 missing). When built: by word, the first word always kept. | view |
| QA-PTR-29 | Drag across a collapsed toggle. | Hidden rows are covered by the selection in document order; the toggle does not open. | view |
| QA-PTR-30 | Drag across a divider and a table of contents. | Both are inside the selection; copy includes them. | view |
| QA-PTR-31 | Start a drag on a link's text. | Selects text; never opens the link. | view |

### Controls inside content

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-PTR-35 | Click a to-do's box. | Ticks; one undo step; the caret does not move. Click again: unticks. | view |
| QA-PTR-36 | Click just beside the box, on the text's first glyph. | Caret, no tick. | view |
| QA-PTR-37 | Press on the box, move off, release. | To decide: no tick (as buttons behave). | view |
| QA-PTR-38 | Click a toggle's triangle. | Children hide; not an edit; no undo step; bytes unchanged. Again: they show. | view |
| QA-PTR-39 | Click a table of contents entry. | Caret at the start of that heading; revealed; toggles around it open. | view |
| QA-PTR-40 | Click the code block's language button; choose a language. | List opens; choosing sets it as one undo step and closes. | view |
| QA-PTR-41 | Command-click the web link; the mail link. | Opened through the platform; the document is unchanged. | view |
| QA-PTR-42 | Command-click the link to a block here. | Caret at that block's start; revealed; toggles opened; a block with no text is selected. | view |
| QA-PTR-43 | Command-click the link to a block not here. | Left to the host; nothing opens today. | view |
| QA-PTR-44 | Command-click the link with a scheme that is not allowed (a script or file address). | Nothing opens. | view |
| QA-PTR-45 | Plain click on each link. | Caret only. | view |
| QA-PTR-46 | Hold Command and hover a link. | Missing (PTR-16). When built: pointing hand. | hand |

### Cursors

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-PTR-50 | Hover text; a to-do's box. | I-beam; pointing hand (`text_shows_the_i_beam_and_a_to_do_box_the_hand`). | view |
| QA-PTR-51 | Hover every control: handle, menu rows, toolbar buttons, swatches, triangle, contents entry, language button and list, search buttons, link bar. | Open hand on the handle; pointing hand on all others; hover wash on each; press wash on press. | hand |
| QA-PTR-52 | Drag a handle over the text and over the chrome. | Closed hand throughout. | hand |
| QA-PTR-53 | Hover the gutter, the gaps between rows, below the last row. | I-beam or arrow: record and make it one rule. | hand |

### Handle and block drag

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-PTR-60 | Move the pointer over rows of every type and depth. | One handle beside the row under the pointer, aligned with its first line. | hand |
| QA-PTR-61 | Press and release the handle without moving. | Block menu opens for that block. | view |
| QA-PTR-62 | Press, move less than a quarter of a rem, release. | Still a press: menu opens; no drag. | view |
| QA-PTR-63 | Press A's handle, move over the bottom half of C, release. | Order B, C, A; one undo step; A's ID unchanged. | view |
| QA-PTR-64 | Move over the top half of C. | Line above C; drop gives B, A, C. | view |
| QA-PTR-65 | Move over a row a level further in than its text. | Line indented one level; drop makes A its first child. | view |
| QA-PTR-66 | Move over a row that shows children, bottom half. | Drop goes in as its first child. | view |
| QA-PTR-67 | Drag a parent over its own child or grandchild. | No line; release changes nothing; no undo step. | view |
| QA-PTR-68 | Drag to where the block already is (before itself, after itself, after its previous sibling). | No line or a line with a no-op drop; no undo step (`a_drop_that_changes_nothing_or_cannot_be_made_is_none`). | headless |
| QA-PTR-69 | Drag a block under a parent whose child policy refuses it. | No line; nothing drops. | headless |
| QA-PTR-70 | Select B and C as blocks; drag C's handle after D. | Both move, in order: A, D, B, C. | view |
| QA-PTR-71 | Select B and C; drag A's handle. | Only A moves (it is not in the selection). | view |
| QA-PTR-72 | Drag a block with children. | Children travel with it; their IDs unchanged. | headless |
| QA-PTR-73 | Press Escape mid drag. | State cleared; document unchanged; no undo step; the handle works again. | view |
| QA-PTR-74 | Drop, then undo, then redo. | Back, then moved again; selection restored each time. | headless |
| QA-PTR-75 | Drag below the last row, pointer under its text; pointer left of its text when the last row is nested. | After the last row at its depth; after its top-level block. | view |
| QA-PTR-76 | Drag above the first row. | Before the first row. | view |
| QA-PTR-77 | Hold a block drag past the bottom edge. | Missing (PTR-26): no scroll today. When built: scrolls and the line updates. | view |
| QA-PTR-78 | Drag a block out of a toggle; into a collapsed toggle's row. | Out: it leaves. Onto a collapsed toggle: to decide between "after" only and "into, opening it". | view |
| QA-PTR-79 | Release the button outside the window during a drag. | Drag cancelled or dropped at the last place; never stuck. | hand |
| QA-PTR-80 | Start a drag while the document is in ReadOnly or Compact. | No handle exists. | view |
| QA-PTR-81 | Drop a to-do into a numbered list, a heading under a list item. | Types are kept; numbering recomputed at render; child policy respected. | headless |

### Scrolling

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-PTR-85 | Wheel through 2,000 blocks top to bottom and back. | 60 fps, no blank frames; rows measured only as they come into view. | hand |
| QA-PTR-86 | Scroll while rows above settle their heights. | The first visible row stays put. | view |
| QA-PTR-87 | Drag the scrollbar thumb; click the track. | Follows; pages. | hand |
| QA-PTR-88 | Trackpad momentum scroll, then type. | The view jumps to the caret only when the caret moves or text is typed. | hand |
| QA-PTR-89 | Scroll with a menu or the toolbar open. | The floating element follows its anchor or closes; never detached. | hand |

## Edge cases

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-PTR-90 | Seeded random clicks, drags and keys on documents with odd text (NUL, lone joiners, overrides, CRLF). | Always a valid selection and document (`any_document_takes_every_key_and_click`). | view |
| QA-PTR-91 | Click inside a combining sequence, a flag, a family emoji. | Caret on a cluster boundary. | view |
| QA-PTR-92 | Click in a 1 MiB paragraph near its end. | Correct offset; hit test time bounded by the visible lines. | view |
| QA-PTR-93 | Click at depth 32. | Works; indentation does not push text out of the window to zero width (to decide a cap on drawn indent). | view |
| QA-PTR-94 | Click on a block of an unknown type. | Caret in its text. | view |
| QA-PTR-95 | A document with one empty paragraph: click everywhere. | Caret at 0. | view |
| QA-PTR-96 | Click during the first frame of a preview, then after the whole document is swapped in. | The selection carries over by block. | view |
| QA-PTR-97 | ReadOnly: click the to-do box, drag, Command-click links. | No tick; selection works; links follow. | view |
| QA-PTR-98 | Window resized narrower mid selection. | Shading follows the new wrap. | hand |
| QA-PTR-99 | Two displays with different scale; drag the window between them mid session. | Hit testing stays exact. | hand |
| QA-PTR-100 | Drop a file from the file manager on the editor. | Missing (PTR-31): ignored without a crash. | hand |
| QA-PTR-101 | Drag text from another app onto the editor. | Missing (PTR-32): ignored without a crash. | hand |

## IME

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-PTR-105 | Japanese: with marked text, click inside the marked text. | The input method moves its inner caret, or the composition commits; no duplicate text. | hand |
| QA-PTR-106 | With marked text, click elsewhere. | Commits as it stands; caret at the click. | hand |
| QA-PTR-107 | With marked text, press a handle and drag the composing block. | The composition is committed first; then the block moves. | hand |
| QA-PTR-108 | With marked text, tick a to-do's box in another block. | Composition unaffected or committed; the tick is its own undo step. | hand |
| QA-PTR-109 | Korean: click away mid syllable. | The syllable stays where typed. | hand |

## Collaboration conflicts

| ID | Concurrent edits | Expected | Level |
|---|---|---|---|
| QA-PTR-110 | A drags X after Z; B types inside X. | X is after Z with B's text. | headless |
| QA-PTR-111 | A drags X after Z; B drags X before W. | X is in exactly one place on both replicas; no duplicate, no loss. | headless |
| QA-PTR-112 | A drags X into Y as a child; B drags Y into X as a child. | No cycle: one move wins or both are refused; both blocks still in the tree; convergence fuzz must include this. | headless |
| QA-PTR-113 | A drags X into Y; B deletes Y. | X is not lost: normalization lifts it, or it is deleted with Y by a stated rule. Prefer kept. Record. | headless |
| QA-PTR-114 | A is mid drag of X (not yet dropped); B deletes X. | A's drag is cancelled when the update arrives; release does nothing. | view |
| QA-PTR-115 | A is mid drag; B inserts rows above the viewport. | A's line stays on the same row; the drop lands where the line shows. | view |
| QA-PTR-116 | A ticks a to-do; B unticks it. | One value on both (last writer wins on the prop). | headless |
| QA-PTR-117 | A moves X then undoes after B edited X's text. | X returns to its place with B's text. | headless |
| QA-PTR-118 | A is drag-selecting text; B's edits arrive in the selected blocks. | With anchors (SEL-24) the anchor end stays on its character; no panic today. | view |

## Performance budgets

- A mouse move during drag selection re-projects at most the leaves whose shaded range changed.
- Hit testing reads the last frame's geometry; it lays nothing out.
- A block drag draws one extra element (the line); `can_drop` is proportional to the dragged blocks' depth, not to the document.
- `move_blocks` of 1,000 selected blocks is one transaction and one change summary.
- Scroll: 60 fps with no blank frames at 10,000 blocks (B16); counters in CI assert rows measured stay within view plus overscan per frame.

## Automation

- Covered today: QA-PTR-01, 09 by `crates/editor-gpui/tests/view.rs`; 03, 11, 12 (in part), 24, 35, 41, 90 by `pointer.rs`; 42 by `block_menu.rs`; 38, 39 by `tier_two.rs`; 40 by `code_language.rs`; 50 by `cursor.rs`; 61 to 67, 70, 73 by `drag.rs`; 68, 69, 72, 74 by `crates/editor-blocks/tests/drop.rs`; 80, 97 by `presets.rs`.
- To add: view tests for 02, 04 to 08, 12 (the Backspace check), 21 to 23, 25, 29 to 31, 36, 44, 71, 75, 76; headless conflicts 110 to 113, 116, 117 in `convergence.rs` with moves in the random operation set.
