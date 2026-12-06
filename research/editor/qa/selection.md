# Test plan: Positions and selection

## Scope

Positions, carets, text selections within and across blocks, block selections, select-all, painting, blink, reveal, anchors and how a selection survives edits: features SEL-01 to SEL-32 in [features/selection.md](../features/selection.md). Design: [strategy/selection.md](../strategy/selection.md). Pointer gestures that make selections are in [qa/pointer-and-drag.md](pointer-and-drag.md); key bindings in [qa/keyboard-and-input-rules.md](keyboard-and-input-rules.md).

## Setup

- Fixtures: `corpus/tour.md`; a four-block document as in `crates/editor-blocks/tests/block_selection.rs` (`four`); a nested list three deep; a document with a collapsed toggle holding two children; a 10,000-block document from `crates/editor-blocks/examples/bench.rs`.
- Presets: Document, plus ReadOnly where a case says so (ReadOnly must still select).
- Platforms for `hand`: Intel Mac, Apple Silicon Mac, Linux on both backends.
- Window for `view` cases: narrow enough that the long paragraph of the fixture wraps to at least three lines.

## Cases

### Positions and order

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-SEL-01 | Build positions at 0, mid and end of a block; ask `valid`. | All valid. | headless |
| QA-SEL-02 | Offset one past the end; offset inside a multi-byte character; a block ID not in the document. | `valid` is false; every command returns `None`. | headless |
| QA-SEL-03 | `ordered` with anchor after head in the same block. | Returns (head, anchor). | headless |
| QA-SEL-04 | `ordered` with anchor in a child and head in its parent; in a later sibling's grandchild; in the first and last blocks. | Start is whichever comes first in document order (parent before child). | headless |
| QA-SEL-05 | `block_ranges` over a selection from mid block 1 to mid block 4, blocks 2 and 3 nested. | Four entries: tail of 1, all of 2 and 3, head of 4. Blocks with no text contribute an empty range or none, as the function states. | headless |
| QA-SEL-06 | A selection whose two ends are equal. | `is_caret` is true; `ordered` returns equal positions. | headless |

### Caret and affinity

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-SEL-10 | Caret on line 1 of a wrapped paragraph. Press End. | The caret is drawn at the end of line 1, not the start of line 2; the offset is the wrap offset. | view |
| QA-SEL-11 | After QA-SEL-10, type a character. | It is inserted at the wrap offset; the caret follows it wherever layout puts it. | view |
| QA-SEL-12 | Caret at the start of line 2. Press Home. | Stays; drawn at the start of line 2. | view |
| QA-SEL-13 | Click past the end of line 1. | Caret drawn at the end of line 1 (`a_click_past_the_end_of_a_line_lands_at_its_end`). | view |
| QA-SEL-14 | After End at a wrap, press Down. | Moves to line 2 at the same horizontal aim, not line 3. | view |
| QA-SEL-15 | After End at a wrap, press Right. | Moves one cluster into line 2 (offset plus one cluster), not to the start of line 2 at the same offset twice. | view |
| QA-SEL-16 | Caret in an empty block of each text type. | A caret is drawn with a line's height (`every_empty_text_block_has_a_line_and_a_caret`). | view |

### Text selection

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-SEL-20 | Shift-Right three times from offset 0. | Anchor 0, head 3; three clusters shaded. | view |
| QA-SEL-21 | Then Shift-Left four times. | Head passes the anchor; selection is reversed, one cluster. | view |
| QA-SEL-22 | Shift-Right at a block's end. | Head enters the next block at 0; the selection spans two blocks; the shading shows the end of line in block 1, to decide whether a line-end marker is drawn. | view |
| QA-SEL-23 | Shift-Down from mid block 1 through a divider to block 3. | The selection covers the divider; copy includes it; delete removes it. | view |
| QA-SEL-24 | Left with a selection; Right with a selection. | Collapses to the start; to the end. No motion beyond that. | view |
| QA-SEL-25 | Up or Down with a selection. | Collapses and moves from the head. | view |
| QA-SEL-26 | Select across blocks, press Escape, then Escape again. | First: the blocks the text selection is in are selected. Second: to decide (stays, or clears to a caret). | view |
| QA-SEL-27 | Select text, toggle a mark, check the selection. | Unchanged anchor and head. | headless |
| QA-SEL-28 | Select text, type, undo. | The selection from before typing is restored. Redo: the caret after the typed text. | headless |

### Block selection

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-SEL-30 | Caret in block 2 of four. Escape. | `Blocks([2])`; halo on row 2; no caret drawn. | view |
| QA-SEL-31 | Down. | `Blocks([3])`. Up twice: `Blocks([1])`. Up again at the first block: stays. | view |
| QA-SEL-32 | From `Blocks([2])`, Shift-Down twice. | `[2,3,4]`. Shift-Up once: `[2,3]`. Twice more: `[1,2]` (past the anchor it grows the other way). | view |
| QA-SEL-33 | Text selection from a parent into its child. Escape. | Only the parent is listed (top-most rule); `targets` gives the parent. | headless |
| QA-SEL-34 | Block selection inside a toggle; collapse the toggle. | The hidden blocks leave the selection. | view |
| QA-SEL-35 | A selection whose first block is hidden; Down. | Steps from its first block drawn; with none drawn nothing moves. | headless |
| QA-SEL-36 | Block selection, then type a letter. | To decide (see QA-TXT-07). | view |
| QA-SEL-37 | Block selection, Enter. | To decide: the specification is silent; the reference editors place a caret in the block. | view |
| QA-SEL-38 | Block selection, apply bold from the keys. | Bold toggles on the text of every selected block, or `None`; assert `toggle_mark` and write it down. | headless |
| QA-SEL-39 | Block selection, copy, paste. | The blocks are pasted after the selection with fresh IDs. | view |
| QA-SEL-40 | Arrow Down from the block before a divider. | Today the caret steps over the divider. When SEL-28 lands: `Blocks([divider])`. | view |

### Select all

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-SEL-45 | Caret in a nested item. Command-A. | The item's text is selected. | headless |
| QA-SEL-46 | Again. | The block. Again: more each time (its siblings or parent), ending at every top-level block. | headless |
| QA-SEL-47 | Once more after everything is selected. | `None`; nothing changes. | headless |
| QA-SEL-48 | Command-A in an empty block. | Skips the empty text step and selects the block. Assert `select_all`. | headless |
| QA-SEL-49 | Command-A with the search bar's field focused. | Selects the field's text, not the document. | view |

### Painting, blink and reveal

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-SEL-50 | Select across three blocks, one of them a heading, one code. | Background ranges in each leaf; no gap or double shade where leaves meet; colors from tokens only. | hand |
| QA-SEL-51 | Select blocks nested at two depths. | One halo per row; a parent's halo does not hide the child's text. | hand |
| QA-SEL-52 | Leave the caret idle past one blink period (test clock). | Hidden, then shown. Type: shown at once and the period restarts. | view |
| QA-SEL-53 | Caret on the last block; press Command-Up. | The first block is scrolled into view. | view |
| QA-SEL-54 | Jump the caret to an unmeasured row far below. | Revealed within two frames (`reveal_again`); no blank frame. | view |
| QA-SEL-55 | Scroll with the wheel so the caret leaves the view; do not type. | The view does not jump back. Type: it does. | view |
| QA-SEL-56 | Undo an edit made far above the view. | The restored selection is revealed. | view |
| QA-SEL-57 | Find lands a match inside a collapsed toggle. | The toggle opens and the match is selected and in view. | view |
| QA-SEL-58 | Light and dark themes, selection over highlighted and colored text. | Text stays readable; contrast per [qa/accessibility-and-languages.md](accessibility-and-languages.md). | hand |

### Anchors

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-SEL-60 | Anchor at offset 5. Insert 3 bytes at 2. Resolve. | Offset 8. | headless |
| QA-SEL-61 | Anchor at 5. Insert at exactly 5. | Resolves per the anchor's side; assert and document which side selection ends use. | headless |
| QA-SEL-62 | Anchor at 5. Delete 3..7. | Resolves to 3. | headless |
| QA-SEL-63 | Anchor in a block. Move the block. | Same block, same offset. | headless |
| QA-SEL-64 | Anchor in a block. Delete the block. | `resolve` returns `None`; the view falls to the block before. | headless |
| QA-SEL-65 | Anchor in a block. Split the block before the anchor. | Assert where it resolves (the head, clamped, since the tail is new text) and record it; this decides caret behaviour under a remote split. | headless |
| QA-SEL-66 | Anchor bytes saved, document exported and opened, anchor resolved. | Same position. | headless |

## Edge cases

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-SEL-70 | A document with one empty paragraph: every motion and every select key. | Selection stays valid; nothing panics. | view |
| QA-SEL-71 | Shift-Right across a family emoji, a flag, `e` with two accents. | One press per cluster; the shaded range covers the whole cluster. | view |
| QA-SEL-72 | Selection ends placed by hand inside a cluster. | Rejected by `valid`; the view never produces one (fuzz in `any_document_takes_every_key_and_click`). | headless |
| QA-SEL-73 | A block of 1 MiB of text: click at the end, Shift-Home. | Works; shading is built only for visible lines. | view |
| QA-SEL-74 | Depth 32 nesting: select from the deepest block to the root's last block. | `ordered` and `block_ranges` are correct; no recursion overflow. | headless |
| QA-SEL-75 | A block of an unknown type between two paragraphs: Shift-Down across it. | It is covered; it is drawn as text and selectable as such. | view |
| QA-SEL-76 | ReadOnly: click, drag, Shift-arrows, Command-A, copy. | All select and copy; nothing edits. | view |
| QA-SEL-77 | Compact: Escape. | To decide: Compact has no handle or block menu; whether Escape still lifts to blocks is unstated. | view |
| QA-SEL-78 | Swap a preview for the whole document while a selection exists. | Kept when its blocks exist, else a caret at the document's start (`crates/editor-gpui/tests/open.rs`). | view |
| QA-SEL-79 | Selection in text with CRLF inside a code block. | Offsets never fall between CR and LF if both are kept; see QA-TXT-64. | headless |
| QA-SEL-80 | Right-to-left paragraph: Shift-Right. | Logical order today; visual order waits on R4. Record what is seen. | hand |

## IME

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-SEL-85 | Start a composition with a selection inside one block. | The selection is replaced by the marked text; `selected_text_range` reports UTF-16 units within the block. | view |
| QA-SEL-86 | Start a composition with a selection across blocks. | The cross-block selection is deleted first; the marked range is in the head's block. | hand |
| QA-SEL-87 | During composition, the input method moves its inner selection (Japanese clause selection). | Our selection is that inner range; the marked range is unchanged. | hand |
| QA-SEL-88 | Start a composition with a block selection. | To decide: ignore, or place a caret first. No panic. | hand |

## Collaboration conflicts

| ID | Concurrent edits | Expected | Level |
|---|---|---|---|
| QA-SEL-90 | A has a caret at offset 10; B inserts 4 bytes at 2 in the same block. | With SEL-24: A's caret is at 14. Today: at 10, valid but shifted; record as known. | headless |
| QA-SEL-91 | A selects 5..10; B deletes 0..20. | A's selection collapses to a caret at 0. | headless |
| QA-SEL-92 | A has a caret in block X; B deletes X. | A's caret falls to the block before X; never a dangling ID. | view |
| QA-SEL-93 | A has `Blocks([X, Y])`; B deletes Y. | A's selection is `Blocks([X])`. | view |
| QA-SEL-94 | A has `Blocks([X])`; B moves X under a collapsed toggle on A's side. | X leaves A's selection (it is hidden) or the toggle opens; to decide; no crash. | view |
| QA-SEL-95 | A has a caret in X; B converts X to a divider (no text). | A's selection becomes `Blocks([X])` or moves to a neighbour; never a text position in a block without text. | view |
| QA-SEL-96 | A undoes while B's edits sit between A's steps. | The restored selection is clamped to valid positions. | headless |
| QA-SEL-97 | Three replicas; each holds a selection; random edits and delivery (fixed seed). | After sync each replica's selection is valid on its own document. | headless |

## Performance budgets

- `ordered` and `block_ranges` cost is proportional to depth and to the blocks spanned, never to document size. Counter: no full-document walk for a selection inside one block.
- Shift-Down held across 10,000 blocks: each step re-projects at most the two leaves whose selection range changed; rows measured stay within view plus overscan.
- Select all in a 10,000-block document: one frame within the keystroke budget (p95 under 8 ms at 5,000 blocks, B16); the halo is drawn for visible rows only.
- Resolving the two selection anchors after a remote update of 100 operations fits in the 4 ms budget for applying it.

## Automation

- Covered today: QA-SEL-10, 13 by `crates/editor-gpui/tests/wrap.rs` and `pointer.rs`; 16 by `empty.rs`; 30 to 32 by `keyboard.rs`; 33, 35 by `crates/editor-blocks/tests/block_selection.rs`; 45 to 47 by `editing.rs`; 52 by `pointer.rs`; 53 by `view.rs`; 60 to 62 by `crates/editor-store/tests/store.rs` (`anchors_follow_edits`); 70, 72 by the fuzz in `pointer.rs`; 78 by `open.rs`; 85 by `view.rs` (`platform_text_input_composes_in_place`).
- To add: a headless `positions.rs` for QA-SEL-01 to 06 and 74; `anchors.rs` for 63 to 66; view tests for 14, 15, 22 to 25, 54 to 57; conflict cases 90 to 97 once the view holds anchors.
