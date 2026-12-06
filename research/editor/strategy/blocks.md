# Strategy: Standard blocks

## What it is

The standard set of blocks and what can be done to a block as a whole: paragraph, heading, quote, divider, code, callout, toggle, table of contents; turn into, duplicate, move, delete; placeholders, unknown types and tunes. Features: [features/blocks.md](../features/blocks.md). Lists, tables and embeds have their own strategies.

## Where we stand

Tier 1 is built and tested headless (BLK-01 to BLK-13, BLK-30 to BLK-40). Tier 2 text blocks draw and wait for a check by hand (BLK-16, BLK-19, BLK-22 to BLK-29). Gaps: the keyboard inside a code block (BLK-14, BLK-15), code coloring (BLK-17), the callout's icon and frame (BLK-20, BLK-21), a placeholder for unknown types (BLK-38), prop migration (BLK-41) and tunes (BLK-43).

## Design

1. **A block type is data: content kind, child policy, prop schema.** The headless `BlockSpec` holds it; the view has a separate `BlockView`. Reason: headless crates stay headless (rule 3) and the same registry serves formats, commands and agents.
2. **Variants are props, not types.** Heading has `level`, toggle has `level`, to-do has `checked`. Reason: turning a heading 1 into a heading 2 is one `SetProp`, merges per key, and keeps the menu, Markdown and conversions in one spec.
3. **Turn into is `SetKind` plus prop changes on the same block.** The ID, text and children stay (rule 2). Props the new type does not declare are removed in the same transaction. Children the new type does not accept are lifted by normalization, never deleted.
4. **Converting between rich and plain text.** Rich to plain drops marks and turns atoms into their label text; plain to rich keeps the text. The command does this explicitly in the transaction so the result does not depend on the store. This needs a test (BLK-32).
5. **What Enter makes is decided by the type.** List kinds continue; everything else is followed by a paragraph. Enter at offset 0 of a block with text inserts above, so the ID stays with the text and links to the block keep pointing at it.
6. **A code block is plain text with its own keys.** Enter inserts a line break. To add: Tab and Shift-Tab indent the selected lines by the block's indent unit; Enter on an empty last line that follows another empty line leaves the block (removing the two line breaks); Command-Enter leaves it at once. Reason: without this a document that ends in code has no way out but the pointer.
7. **Code coloring is a decoration, computed in the view.** The component library's code highlighter takes the text and the `language` prop and gives foreground ranges for the leaf. Nothing about tokens is stored. Cached by block revision, so a keystroke re-colors one block.
8. **Collapsing is view state.** It is not an edit, not undone, not synced (B9). The view keeps a set of collapsed block IDs and prunes IDs that are gone or no longer toggles. Remembering the set per person is the host's: the view exposes get and set of the collapsed IDs.
9. **Containers draw per row and join.** A quote bar or a callout background is drawn on each row of the container and its descendants, and consecutive rows join. This keeps rows flat for virtualization and fixes the callout's children drawing outside it (BLK-21).
10. **A block without text is a block selection target.** Arrow keys into a divider select it; Backspace or Delete then removes it; typing replaces nothing. Normalization keeps a text block at the end of the document.
11. **Unknown types are untouched and visible.** Normalization skips them; formats round-trip them. The view draws a placeholder row with the type's name and, if it has text, the text read-only. Reason: an older build must never damage a newer document.
12. **Tunes are per-key values on the block, last writer wins.** A tune declares which content kinds it applies to. Alignment and background color come first. They show in the block menu and are ignored, but kept, by a view that does not know them.
13. **Prop migration runs on read, never on load.** The block keeps the schema version its props were written at; a pure function maps old props to new when read. Nothing is written until a person edits, so opening an old document on two machines makes no edits.
14. **The table of contents has no content of its own.** It reads the outline, which later comes from the change feed. Pressing an entry is navigation, not an edit.

## What we take from the references

See [references/blocks.md](../references/blocks.md).

- The flat "every block is a container with optional children" shape is proven for this kind of editor and avoids list wrapper nodes.
- Persistent IDs bolted on by a plugin produce duplicate IDs after split and paste. We make the ID part of the block and decide the split side in the command.
- Folding as a display layer over unchanged content, with anchors, is how the GPU code editors do it; our collapsed set is the same idea at block level.
- Code blocks need an explicit exit rule and line-wise Tab; every reference editor that omitted them added them later.
- Coloring by decorations, recomputed only for changed blocks, keeps typing cost flat.
- A trailing text block is enforced by normalization in all of them.

## Order of work

1. Check tier 2 by hand on macOS; fix what it finds (M2).
2. Callout frame around children; icon picker from the block menu (M2).
3. Code block keys: Tab, Shift-Tab, exit rules (M2).
4. Code coloring through the component library's highlighter (M2).
5. Marks on conversion between rich and plain text, with tests (M2).
6. `move_up` and `move_down` for a whole block selection (M2).
7. Placeholder row for unknown types (M3).
8. Tunes: alignment and background, block menu rows (M3).
9. Props version and migration on read (M4, before the registries freeze).
10. Collapsed set exposed to the host (M4).

## Open questions

- Heading levels 4 to 6: add them, or map on import as today?
- Should a callout hold children by default, or be a single text block?
- Does a collapsed toggle hide its children from find, or open on a hit (today it opens)?
- Should copy of a collapsed toggle include its hidden children? Proposed: yes.
- Is the code block's indent unit a prop, a tune or fixed by language?
