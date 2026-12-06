# Test plan: Lists

Features: [features/lists.md](../features/lists.md). Strategy: [strategy/lists.md](../strategy/lists.md).

## Scope

Bulleted, numbered and to-do items: creation, numbering, ticking, Enter, Backspace, Delete, Tab, Shift-Tab, moves, conversion, paste, formats, and concurrent edits.

## Setup

- Fixtures: `corpus/tour.md` (nested lists of each kind); an empty document; a generated list of 10,000 items; a chain nested to depth 32.
- Presets: Document; Compact (lists and to-dos are offered there); ReadOnly.
- Platforms: Intel Mac and Apple Silicon by hand; Linux on both backends for `view` cases.
- Notation: `A > B` means B is a child of A.

## Cases

### Creating

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-LST-01 | Type `- ` at the start of an empty paragraph. | A bulleted item. The prefix is gone. Own undo step; undo shows `- `. | headless |
| QA-LST-02 | Type `* `. | A bulleted item. | headless |
| QA-LST-03 | Type `1. `. | A numbered item showing 1. | headless |
| QA-LST-04 | Type `2. `. | No rule today. With LST-12: a numbered item that starts at 2. | headless |
| QA-LST-05 | Type `[] `, `[ ] `, `[x] `. | A to-do; the last one ticked. | headless |
| QA-LST-06 | Type `- ` at the start of a paragraph that already has text after the caret. | A bulleted item with that text. | headless |
| QA-LST-07 | Type `1. ` at the start of a bulleted item. | It becomes numbered. Same ID. | headless |
| QA-LST-08 | Type `- ` at the start of a bulleted item. | No rule (already that kind). The text `- ` stays. | headless |
| QA-LST-09 | Type `- ` in a heading or a quote. | No rule. | headless |
| QA-LST-10 | Type `- ` after other text in a paragraph. | No rule. | headless |
| QA-LST-11 | Command-Option-4, 5, 6. | To-do, bulleted, numbered. | view |
| QA-LST-12 | Insert each kind from the insert menu (`/bullet`, `/number`, `/todo`). | The block converts. | view |
| QA-LST-13 | Undo right after a rule fired, then type a space. | The rule does not fire again on the restored text until the prefix is retyped. To confirm. | headless |

### Numbering

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-LST-14 | Three numbered siblings. | 1, 2, 3. | view |
| QA-LST-15 | Insert a numbered item between 1 and 2. | 1, 2, 3, 4 with no edit to the others (their revisions unchanged). | view |
| QA-LST-16 | Numbered, paragraph, numbered as siblings. | 1, then 1 again after the paragraph. | view |
| QA-LST-17 | Numbered item with numbered children. | Children number from 1. The parent run continues after them. | view |
| QA-LST-18 | Numbered, bulleted, numbered as siblings. | 1, bullet, 1. | view |
| QA-LST-19 | Delete item 2 of 3. | 1, 2. | view |
| QA-LST-20 | Move item 3 above item 1. | Numbers follow position, not identity. | view |
| QA-LST-21 | A run of 10,000 numbered items; scroll to the end. | The last shows 10000. Numbers are worked out once per frame. | view |
| QA-LST-22 | Collapse a toggle between two numbered siblings. | Numbering does not change (the toggle is still a sibling). | view |
| QA-LST-23 | Export a run to Markdown. | `1.`, `2.`, `3.`; re-import gives the same blocks. | headless |

### To-do

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-LST-24 | Click the checkbox. | `checked` flips. One undo step. The caret does not move. | view |
| QA-LST-25 | Click just right of the box, on the text. | The caret is placed. Nothing is ticked. | view |
| QA-LST-26 | Click the box of a to-do while a text selection exists elsewhere. | Ticked. The selection stays. | view |
| QA-LST-27 | `toggle_todo` on a block that is not a to-do. | No transaction. | headless |
| QA-LST-28 | Enter at the end of a ticked to-do. | The new to-do is unticked. | headless |
| QA-LST-29 | Split a ticked to-do in the middle. | The first half stays ticked; the new one is unticked. | headless |
| QA-LST-30 | Turn a ticked to-do into a bullet and back. | `checked` is removed, then default (unticked). | headless |
| QA-LST-31 | ReadOnly: click the box. | Nothing changes. | view |
| QA-LST-32 | Hover and press the box. | The pointing hand; hover and press wash. | hand |
| QA-LST-33 | Tick from the keyboard (when LST-08 is built). | Same as a click. | view |

### Enter, Backspace, Delete

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-LST-34 | Enter at the end of a bulleted item. | A new empty bulleted sibling below, caret in it. | headless |
| QA-LST-35 | Enter in the middle of an item. | Text after the caret moves to the new item, with its marks. | headless |
| QA-LST-36 | Enter at the start of an item with text. | An empty item above; the text keeps its block ID. | headless |
| QA-LST-37 | Enter at the end of an item that has children. | The new item is the first child. | headless |
| QA-LST-38 | Enter in an empty nested item. | It lifts one level. Same ID. | headless |
| QA-LST-39 | Enter again at the top level. | It becomes a paragraph. | headless |
| QA-LST-40 | Enter in an empty item in the middle of its siblings, nested. | Today: it moves after its parent, below its later siblings. With LST-23: later siblings become its children. Record which. | headless |
| QA-LST-41 | Backspace at the start of an item with text, top level. | It becomes a paragraph with the same text. | headless |
| QA-LST-42 | Backspace again. | It joins the block above; the caret is at the join. | headless |
| QA-LST-43 | Backspace at the start of a nested item. | Paragraph first; again, lifted one level; again, joined. | headless |
| QA-LST-44 | Backspace at the start of an item with children, after it became a top-level paragraph. | Its text joins the block above; its children are lifted to follow. None is lost. | headless |
| QA-LST-45 | Delete at the end of an item followed by a nested child. | The child's text joins; the child's children are lifted. | headless |
| QA-LST-46 | Delete at the end of the last item, followed by a divider. | The divider is removed. | headless |
| QA-LST-47 | Select from the middle of item 1 to the middle of item 3 and type "x". | One item with head of 1, "x", tail of 3. Children of removed items are kept (lifted). | headless |
| QA-LST-48 | Shift-Enter in an item (Document preset). | Splits the block as Enter does. | view |

### Tab and Shift-Tab

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-LST-49 | Tab on the second of two sibling items. | It becomes the last child of the first. Same ID. | headless |
| QA-LST-50 | Tab on the first sibling. | Nothing. No undo step. Focus stays in the editor. | view |
| QA-LST-51 | Tab on an item whose previous sibling is a code block or divider. | Nothing (that sibling takes no children). | headless |
| QA-LST-52 | Tab on an item with children. | The subtree moves; relative depth is kept. | headless |
| QA-LST-53 | Tab with three sibling items selected (2nd to 4th). | All three become children of the 1st, in order. One undo step. | headless |
| QA-LST-54 | Tab with a selection from a parent into its child. | Each is tried in order; the result has no block lost. Record the shape. | headless |
| QA-LST-55 | Shift-Tab on a nested last child. | It follows its parent. | headless |
| QA-LST-56 | Shift-Tab on a nested middle child. | Today it lands after the parent, below its later siblings. With LST-23 they become its children. | headless |
| QA-LST-57 | Shift-Tab at the top level. | Nothing. No undo step. | headless |
| QA-LST-58 | Tab then Shift-Tab. | The tree is as before (for a last sibling). | headless |
| QA-LST-59 | Tab at depth 32. | Refused. | headless |
| QA-LST-60 | Tab with the caret in the middle of text. | Indents the block; no tab character is inserted; the caret offset is unchanged. | view |
| QA-LST-61 | Tab while the insert menu is open. | To decide. Record what happens. | view |

### Moves, conversion, paste, formats

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-LST-62 | Option-Shift-Down on an item with children. | Moves below its next sibling with its children. | headless |
| QA-LST-63 | Drag an item by its handle onto the lower half of a nested item, a level further in. | Dropped as that item's first child. One undo step. | view |
| QA-LST-64 | Drag a parent onto its own child. | No line shows. Nothing drops. | view |
| QA-LST-65 | Turn three selected bullets into numbered. | 1, 2, 3. One undo step. | headless |
| QA-LST-66 | Turn a bullet with children into a heading. | Children stay as children (headings take any, to confirm from the registry) or are lifted. No loss. | headless |
| QA-LST-67 | Paste a three-item Markdown list into an empty paragraph. | Three items. | headless |
| QA-LST-68 | Paste a nested Markdown list at the end of an item. | Items follow as siblings with their nesting. To pin by a test. | headless |
| QA-LST-69 | Paste a list as plain text. | One paragraph per line; markers are literal. | view |
| QA-LST-70 | Copy two nested items and paste elsewhere. | Structure and ticks kept; fresh IDs. | view |
| QA-LST-71 | Markdown export of mixed nested kinds, then import. | Same tree. `- [x]` for ticked. | headless |
| QA-LST-72 | HTML export. | Nested `ul` and `ol`; to-dos as checkbox items. Text escaped. | headless |
| QA-LST-73 | Compact: paste a list with a nested table of contents. | The list stays; the block Compact does not offer is left out and its children take its place. | view |

## Edge cases

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-LST-74 | A document that is a single empty bulleted item. Backspace twice. | A paragraph; then nothing more. One block remains. | headless |
| QA-LST-75 | The last block is a list item. Delete its text. | Still a valid document (an item holds text, so it may be last). | headless |
| QA-LST-76 | An item whose text is one flag emoji. Backspace at offset 0, then Backspace after it. | Becomes a paragraph; the whole cluster is removed. | headless |
| QA-LST-77 | Load a list nested to depth 40. | Flattened at 32 by lifting. Every item present. | headless |
| QA-LST-78 | An item with 1 MiB of text; press Enter in the middle. | Splits. No panic. | headless |
| QA-LST-79 | A to-do with `checked` as text `"yes"` in JSON. | Treated as default. No panic. | headless |
| QA-LST-80 | A list item under an unknown block type. | Left where it is (unknown types are untouched). | headless |
| QA-LST-81 | Items inside a collapsed toggle; Tab on the row after the toggle. | It becomes the toggle's last child and is hidden; the selection opens the toggle. | view |
| QA-LST-82 | 50,000 sibling items. | Opens within the limit; numbering does not walk all siblings per row. | hand |

## IME

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-LST-83 | Compose Japanese in an empty bulleted item; press Enter to commit. | The commit does not split the item. A second Enter does. | hand |
| QA-LST-84 | Compose, then press Tab during the composition. | The input method takes Tab or the block indents after commit. No lost text. Record. | hand |
| QA-LST-85 | With a Chinese input method, type `1.` and space at a paragraph's start. | The rule fires on committed text only. Full-width digits or dots do not fire it. | hand |
| QA-LST-86 | Compose Korean at the start of an item, Backspace during composition. | Backspace edits the composition; the item is not turned into a paragraph. | hand |
| QA-LST-87 | Compose in a to-do, then click its checkbox. | The composition commits; the box ticks. | hand |

## Collaboration conflicts

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-LST-88 | A indents item X. B types in X. Sync. | X is nested and holds B's text. | headless |
| QA-LST-89 | A indents X under W. B deletes W. Sync. | X survives: to confirm against the store whether a child of a deleted parent is kept; the specification says an illegal child is lifted, not deleted. | headless |
| QA-LST-90 | A indents X. B outdents X's old parent chain. Sync. | Same tree on both. No cycle. | headless |
| QA-LST-91 | A moves X under Y. B moves Y under X. Sync. | No cycle. Both present. | headless |
| QA-LST-92 | A ticks, B unticks the same to-do. Sync. | Same state on both. | headless |
| QA-LST-93 | A ticks a to-do. B turns it into a bullet. Sync. | A bullet on both; a leftover `checked` is ignored by drawing. | headless |
| QA-LST-94 | A and B both press Enter at the end of the same item. Sync. | Two new items, in the same order on both. | headless |
| QA-LST-95 | A inserts a numbered item at the top. B inserts one at the bottom. Sync. | Numbers run 1..n on both with no edits to other items. | view |
| QA-LST-96 | A splits an item in the middle. B types at its end. Sync. | B's text is at the end of the second half or the first: same on both. Record. | headless |
| QA-LST-97 | A indents, B types, A undoes. | The indent is undone; B's text stays in X. | headless |
| QA-LST-98 | Three replicas indent, outdent, move and tick at random, 500 steps. | Equal after sync. Depth never above 32 after normalization. | headless |

## Performance budgets

- Enter, Tab and a tick re-project only the rows they touch (counter test). Inserting a numbered item re-draws the numbers of visible rows only.
- Numbers are worked out once per frame for visible rows; cost does not grow with the length of the run above the viewport by more than one sibling scan per run. To measure at 10,000 siblings.
- Indenting a subtree of 5,000 blocks is one move operation, under 4 ms to apply remotely.

## Automation

- Covered today: QA-LST-01 to 03, 34, 38, 39 (`editing.rs` `a_document_can_be_written_with_the_keyboard_alone`), 41 to 43 (`backspace_at_the_start_unwraps_before_it_joins`), 49, 51, 59 in part (`structure_commands_respect_the_schema`), 63, 64 (`drop.rs`, `drag.rs`), 67 (`formats.rs` `pasting_markdown_inserts_text_or_blocks`), 71 (`markdown_round_trips`), 73 (`presets.rs`), 98 in part (`convergence.rs`).
- To add headless: 04 to 10, 13, 27 to 30, 35 to 37, 40, 44 to 47, 52 to 58, 62, 65, 66, 68, 72, 74 to 80, 88 to 94, 96, 97.
- To add in the view: 14 to 22, 24 to 26, 31, 50, 60, 61, 81, 95.
- By hand: 32, 82, 83 to 87.
