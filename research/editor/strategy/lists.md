# Strategy: Lists

## What it is

Bulleted, numbered and to-do items, how they nest, and what Enter, Backspace, Tab and Shift-Tab do in them. Features: [features/lists.md](../features/lists.md).

## Where we stand

The model and the keyboard chain are built and tested headless (LST-01 to LST-03, LST-06, LST-07, LST-10, LST-11, LST-13 to LST-22, LST-24 to LST-29). Missing: a start value (LST-04, LST-12), styles by depth (LST-05), a key to tick (LST-08), adopting following siblings on outdent (LST-23), guide lines (LST-33) and roles (LST-34).

## Design

1. **A list item is a block; a nested item is its child. There is no list container.** Reason: indent, outdent, drag and turn-into are then the same operations as for any block, and a move keeps the item's ID and its text object (rules 2 and 6). Wrapper lists need a merge pass after every edit, and two replicas wrapping concurrently create two wrappers.
2. **Numbers are drawn, never stored.** An item's number is its place in the run of numbered siblings before it under the same parent. A sibling of another type ends the run. Reason: storing numbers makes every insert an edit to all later items and makes concurrent inserts conflict.
3. **A run may start at a chosen value through a `start` prop on its first item.** The prop is read only on the first item of a run and ignored elsewhere, so moving an item never renumbers by accident. `7. ` typed at the start of a paragraph sets it. Markdown import keeps the first number; export writes it.
4. **Marker style follows depth and is the view's choice.** Decimal, then letters, then roman for numbers; three bullet shapes for bullets; cycling. Nothing is stored. A tune can override it later.
5. **Enter continues the kind with default props.** A new to-do is unticked whatever the one before was. In an item with children, the new item becomes the first child so that the visual order is kept. Reason: the new row must appear directly below the caret's row.
6. **Leaving a list is by steps, and each step is one undo step.** Enter in an empty nested item lifts it one level; at the top level it becomes a paragraph. Backspace at the start of an item first makes it a paragraph, then lifts, then joins. This is built and stays.
7. **Outdent adopts the siblings that followed.** When an item in the middle of its siblings moves out, the siblings after it become its last children, so no row changes its place on screen. Today the item jumps below them. Reason: the reference behavior, and the one people expect from outliners. This is a change to `lift` used by Shift-Tab only; Enter and Backspace in an empty item keep lifting the single block when it is last, and use the same adoption when it is not.
8. **Tab is indent only where it can be.** Under the sibling before, if that sibling accepts children and depth stays within 32. Otherwise nothing happens and focus does not leave the editor. With several blocks selected, each is tried in document order and those that cannot move are skipped.
9. **Ticking is a prop change and has a key.** Command-Enter is taken by toggles, so the key is Command-Shift-Enter in a to-do (to confirm). The checkbox is chrome in the row: a click on it never moves the caret. In ReadOnly a tick is refused unless the host allows it through a policy on the preset.
10. **Rows carry roles.** Each row is a list item with its position in the run and its depth; a to-do carries its checked state (B15). The numbers computed for drawing feed the names.
11. **Paste of a list into a list.** The first pasted item's text joins the caret's item when that item is empty, else pasted items become following siblings; their own nesting is kept, capped at depth 32 by lifting.
12. **Limits.** Depth 32. An indent that would pass it returns no transaction. A loaded or pasted tree deeper than that is flattened at the limit by lifting, never by deleting.

## What we take from the references

See [references/lists.md](../references/lists.md).

- The editors with wrapper lists carry three special commands and a merge-adjacent-lists pass. The flat model removes all of them.
- Numbers as decorations computed from neighbors, with a `start` on the first item, is the working design in the flat-model editor.
- Lift with adoption of following siblings is the long-standing reference behavior.
- New items never inherit `checked`.
- A binding without a move operation loses concurrent edits to an indented item. Our store moves the block, so text typed by another replica stays with it; keep a convergence test for exactly that.
- Lists pasted from a word processor arrive as styled paragraphs; that belongs to the HTML importer (waits on R5).

## Order of work

1. Outdent with adoption, with headless tests for Shift-Tab, Enter and Backspace in the middle of siblings (M2).
2. A key to tick, and Space on a block-selected to-do (M2).
3. `start` prop, the `N. ` rule, Markdown in and out (M2).
4. Marker styles by depth and guide lines (M2).
5. Paste into a list pinned by tests (M2).
6. Roles and names on rows (M1 for roles per B15, full pass M6).
7. Tick policy for ReadOnly (M4, with presets as configuration).

## Open questions

- Should a paragraph between two numbered items end the run, as now, or should a run continue across a nested child of another type?
- Should Tab on the first item of a list indent it under the block before it when that block is not a list item? Today any sibling that accepts children takes it.
- Does a ticked to-do draw struck through? The specification is silent.
- Should ticking a parent tick its children? Proposed: no.
- Which key ticks on macOS and elsewhere.
