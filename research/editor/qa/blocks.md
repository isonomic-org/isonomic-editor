# Test plan: Standard blocks

Features: [features/blocks.md](../features/blocks.md). Strategy: [strategy/blocks.md](../strategy/blocks.md).

## Scope

Paragraph, heading, quote, divider, code, callout, toggle, table of contents; turn into, duplicate, move, delete; placeholders; unknown types; props and tunes. Lists, tables and embeds are in their own plans.

## Setup

- Fixtures: `corpus/tour.json` and `corpus/tour.md`; an empty document; a document with one block of every standard type; a document with a block of type `acme.poll` (unknown).
- Presets: Document unless a case names Compact or ReadOnly.
- Platforms: Intel Mac and Apple Silicon by hand; Linux on both backends for `view` cases.

## Cases

### Paragraph and heading

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-BLK-01 | Open an empty document. | One empty paragraph with the caret and the invitation text. | view |
| QA-BLK-02 | Type `# ` at the start of a paragraph. | A heading 1. The typed prefix is gone. Its own undo step; undo gives back `# ` as text. | headless |
| QA-BLK-03 | Type `## ` and `### ` likewise. | Heading 2 and 3. | headless |
| QA-BLK-04 | Type `#### `. | No rule fires. The text stays. | headless |
| QA-BLK-05 | Type `# ` in the middle of a paragraph. | No rule fires. | headless |
| QA-BLK-06 | Command-Option-1, 2, 3, 0 on a paragraph. | Heading 1, 2, 3, then text. The block ID is the same throughout. | view |
| QA-BLK-07 | Enter at the end of a heading. | A new paragraph below with the caret. | headless |
| QA-BLK-08 | Enter in the middle of a heading. | The heading keeps the first part; a paragraph holds the rest. | headless |
| QA-BLK-09 | Enter at the start of a heading with text. | An empty paragraph above. The heading keeps its ID and text. | headless |
| QA-BLK-10 | Enter in an empty heading at the top level. | It becomes a paragraph. Same ID. | headless |
| QA-BLK-11 | Backspace at the start of a heading with text. | It becomes a paragraph first. A second Backspace joins it to the block above. | headless |
| QA-BLK-12 | Heading with bold and a link, turned into a paragraph. | Marks are kept. | headless |

### Quote and divider

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-BLK-13 | Type `> ` at the start of a paragraph. | A quote. | headless |
| QA-BLK-14 | Enter at the end of a quote with text. | A paragraph below (quotes do not continue). | headless |
| QA-BLK-15 | Tab on a paragraph that follows a quote. | It becomes the quote's last child. The bar runs beside both rows. | view |
| QA-BLK-16 | Type `---` in an empty paragraph. | A divider, then an empty paragraph with the caret. | headless |
| QA-BLK-17 | Type `---` at the start of a paragraph that has more text. | No rule fires. | headless |
| QA-BLK-18 | Insert a divider from the menu in an empty block; in a block with text. | It replaces the empty block; it follows the block with text. | headless |
| QA-BLK-19 | Delete everything after a divider at the end of the document. | A paragraph is still last. | headless |
| QA-BLK-20 | Right arrow from the end of the block before a divider. | To decide: the caret skips the divider or selects it. Record what happens. | view |
| QA-BLK-21 | Backspace at the start of the paragraph after a divider. | The divider is removed; the paragraph stays. | headless |
| QA-BLK-22 | Click a divider. | It is selected as a block. | view |

### Code

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-BLK-23 | Type ```` ``` ```` at the start of a paragraph. | A code block. | headless |
| QA-BLK-24 | Enter inside code. | A line break in the same block. Typing undo step. | headless |
| QA-BLK-25 | Command-B inside code. | Nothing changes. | headless |
| QA-BLK-26 | Paste Markdown with `**bold**` into code. | To decide: pasted as literal text. Record what happens. | view |
| QA-BLK-27 | Press the language button. Choose Rust. | `language` is `rust`. One undo step. The list closes. | view |
| QA-BLK-28 | Open the list. Press Escape; press the button again. | The list closes each time. Nothing changes. | view |
| QA-BLK-29 | ReadOnly: look at the code block. | The language name shows. Nothing to press. | view |
| QA-BLK-30 | Load code with `language` `brainfuzz` (not in the list). | The name is kept and shown. Plain coloring. | view |
| QA-BLK-31 | Turn a paragraph with bold text and a link into code, then back. | To decide and then pin: marks are dropped going in (strategy decision 4). | headless |
| QA-BLK-32 | Down arrow from the last line of code at the document's end. | The caret reaches the paragraph normalization keeps after it. | view |
| QA-BLK-33 | Tab inside code (when BLK-15 is built). | The line is indented. The block does not move. | view |
| QA-BLK-34 | Enter twice on an empty last line (when BLK-14 is built). | The caret leaves to a paragraph below; the empty lines are removed. | headless |
| QA-BLK-35 | Export code with a language to Markdown and back. | A fence with the language; round-trips. | headless |
| QA-BLK-36 | Code containing a fence of three backticks. | The exporter uses a longer fence. Round-trips. | headless |

### Callout, toggle, table of contents

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-BLK-37 | Insert a callout from the menu. | Muted background, the default icon, the hint "Callout". | view |
| QA-BLK-38 | Type in the callout, press Enter. | A paragraph below, outside the callout. | headless |
| QA-BLK-39 | Indent a paragraph under a callout. | It is a child. Today it draws outside the background (known gap BLK-21). | hand |
| QA-BLK-40 | Insert a toggle. Type a title. Indent a paragraph under it. | The child shows. The triangle points down. | view |
| QA-BLK-41 | Press the triangle. | The child row is hidden. No undo step. The document bytes are unchanged. | view |
| QA-BLK-42 | Command-Enter with the caret in the toggle. | It opens; again, it closes. | view |
| QA-BLK-43 | Collapse, then press Down from the toggle's title. | The caret lands on the row after the hidden children. | view |
| QA-BLK-44 | Collapse a toggle whose child holds a find match. Step to the match. | The toggle opens and the match is selected. | view |
| QA-BLK-45 | Collapse, then undo an earlier edit inside it. | The toggle opens and the selection is inside. | view |
| QA-BLK-46 | Select two blocks, one inside a toggle. Collapse it. | The hidden block leaves the selection. | view |
| QA-BLK-47 | Collapse a toggle. Turn it into a paragraph. | Children show. Turn it back: it is open. | view |
| QA-BLK-48 | Toggle heading levels 1 to 3. | Drawn at heading sizes, with a triangle. Listed in the outline. | view |
| QA-BLK-49 | Insert a table of contents in a document with headings. | It lists headings and toggle headings, indented by level, in order. | view |
| QA-BLK-50 | Press an entry. | The caret goes to that heading's start; the view scrolls to it. | view |
| QA-BLK-51 | Press an entry whose heading is inside a collapsed toggle. | The toggle opens. | view |
| QA-BLK-52 | Edit a heading's text. | The entry updates in the same frame. | view |
| QA-BLK-53 | A table of contents as the last block. | A paragraph follows it. | headless |
| QA-BLK-54 | Reload the document after collapsing toggles. | Every toggle is open. | view |

### Turn into, duplicate, move, delete

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-BLK-55 | Block menu, Turn into, Quote. | The type changes; ID, text, marks and children are kept. | view |
| QA-BLK-56 | Turn a to-do (checked) into a paragraph. | `checked` is removed from props. | headless |
| QA-BLK-57 | Turn a heading 2 into a toggle heading. | `level` is 2 on the toggle. To decide if level carries over; record. | headless |
| QA-BLK-58 | Turn into, with three blocks selected. | All three change in one undo step. | headless |
| QA-BLK-59 | Turn a parent with children into code (no children allowed). | Children are lifted to follow it. None is deleted. | headless |
| QA-BLK-60 | Turn into in a document with a custom registry. | Only that registry's text types are offered. | view |
| QA-BLK-61 | Duplicate a block with nested children. | A copy follows it with fresh IDs for all. One undo step. | headless |
| QA-BLK-62 | Option-Shift-Up on the first sibling; Down on the last. | Nothing moves. No undo step. | headless |
| QA-BLK-63 | Option-Shift-Down on a block with children. | It moves below its next sibling with its children. | headless |
| QA-BLK-64 | Option-Shift-Down with two blocks selected. | To decide: both move. Today only the first does (see features BLK-34). | view |
| QA-BLK-65 | Delete from the block menu. | The block and what is nested in it are removed. Undo restores them with the same IDs. | view |
| QA-BLK-66 | Delete the only block. | One empty paragraph remains. | headless |

### Placeholders, props, unknown types

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-BLK-67 | Put the caret in an empty heading, quote, callout, toggle. | Each shows its type's name, muted. Moving the caret away hides it. | view |
| QA-BLK-68 | Copy an empty heading. | The hint is not in the copied text. | view |
| QA-BLK-69 | `set_prop` with an undeclared key; with a wrong type; with the current value. | No transaction each time. | headless |
| QA-BLK-70 | Load a document with `acme.poll`. Edit around it. Save. | The block's props, tunes and children are byte-equal in JSON. | headless |
| QA-BLK-71 | Draw the unknown block. | Text if it has any; a placeholder with the type's name when BLK-38 is built. | view |
| QA-BLK-72 | Turn into, with the unknown block selected. | To decide: refused, or allowed to text types. Record. | view |
| QA-BLK-73 | Export the unknown block to Markdown and back. | A fenced block tagged with its type; round-trips. | headless |
| QA-BLK-74 | A block with a tune `align: center` the view does not know. | Kept on save. Drawn as if absent. | headless |

## Edge cases

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-BLK-75 | A heading with 1 MiB of text. | Loads and draws. Typing in another block stays in budget. | hand |
| QA-BLK-76 | Load a block with text over 1 MiB. | Truncated on a grapheme boundary. No panic. | headless |
| QA-BLK-77 | Nest toggles to depth 32, then indent once more. | Refused. No panic. | headless |
| QA-BLK-78 | Load a document nested to depth 40. | Degraded to the limit. Every block is still present. | headless |
| QA-BLK-79 | A heading whose text is one family emoji. Backspace. | The whole cluster is removed. | headless |
| QA-BLK-80 | A heading with `level` 9 or a text value in JSON. | Drawn as the default level. The value is kept or reset: to decide. No panic. | headless |
| QA-BLK-81 | Props over 64 KiB on one block. | Refused or truncated per B19. No panic. | headless |
| QA-BLK-82 | Compact: type `# ` and `---`. | No rule fires for types Compact does not offer. | view |
| QA-BLK-83 | ReadOnly: every key in this plan. | Nothing changes. Toggles still collapse (view state). To confirm. | view |
| QA-BLK-84 | 10,000 collapsed toggles, then delete them all remotely. | The collapsed set is pruned. No leak. | view |

## IME

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-BLK-85 | Compose Japanese in an empty heading. | The hint hides while composing. One undo step on commit. | hand |
| QA-BLK-86 | With a Chinese input method active, type `#` and space at a paragraph's start. | The rule fires only on committed text. No stray composition. | hand |
| QA-BLK-87 | Compose Korean inside a code block across a line break. | Composition stays in the one leaf. | hand |
| QA-BLK-88 | Compose in a toggle's title, then Command-Enter. | The composition commits or cancels cleanly before collapsing. | hand |

## Collaboration conflicts

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-BLK-89 | A turns a block into a heading. B types in it. Sync. | A heading with B's text. | headless |
| QA-BLK-90 | A turns a block into a heading, B into a quote. Sync. | Both replicas show the same type. | headless |
| QA-BLK-91 | A sets heading level 2, B level 3. Sync. | Same level on both (last writer per key). | headless |
| QA-BLK-92 | A turns a parent into code. B indents a block under it. Sync. | Normalization lifts the child on both, with no extra edits exchanged. | headless |
| QA-BLK-93 | A deletes a block. B types in it. Sync. | The block is gone on both. To confirm against the store: B's text does not reappear. | headless |
| QA-BLK-94 | A moves a block down. B moves the same block up. Sync. | One position on both. No duplicate. | headless |
| QA-BLK-95 | A moves X under Y. B moves Y under X. Sync. | No cycle. Both blocks present on both. | headless |
| QA-BLK-96 | A deletes the last text block. B does too. Sync. | Exactly one trailing paragraph after normalization; if both add one, to decide how duplicates are avoided. | headless |
| QA-BLK-97 | A collapses a toggle. B types in its child. | A's toggle stays collapsed (no selection moved into it). B's text is there when opened. | view |
| QA-BLK-98 | A duplicates a block while B edits the original. Sync. | The copy has the text as A saw it; the original has B's edit. | headless |
| QA-BLK-99 | A undoes a turn-into after B typed in the block. | Type reverts; B's text stays. | headless |

## Performance budgets

- Turn into, a prop change or a collapse re-projects only the rows touched (counter test).
- Collapsing a toggle with 5,000 descendants: one frame inside the scroll budget; rows hidden are not measured.
- The outline for 10,000 blocks is not rebuilt on a keystroke outside a heading (counter on outline builds, once it reads the change feed).
- Code coloring: one block re-colored per keystroke, none on scroll for cached rows.

## Automation

- Covered today: QA-BLK-02, 03, 07 to 11 in part (`editing.rs`), 16 to 18 (`editing.rs`), 27 to 29 (`code_language.rs`), 41 to 47 (`tier_two.rs` in the view), 49 to 53 (`tier_two.rs`), 55, 60, 65 (`block_menu.rs`), 61 (`editing.rs`), 67 (`empty.rs`), 69 (`tier_two.rs` headless), 70, 73 (`formats.rs`), 82, 83 in part (`presets.rs`).
- To add headless: 04, 05, 12, 14, 19, 21, 31, 36, 56 to 59, 62 to 64, 66, 74, 76 to 81, 89 to 96, 98, 99.
- To add in the view: 15, 20, 22, 30, 32, 54, 68, 71, 72, 84, 97.
- By hand at each milestone: 39, 75, 85 to 88, and the look of every block in light and dark.
