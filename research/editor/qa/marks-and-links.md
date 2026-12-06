# Test plan: Marks and links

Features: [features/marks-and-links.md](../features/marks-and-links.md). Strategy: [strategy/marks-and-links.md](../strategy/marks-and-links.md).

## Scope

Every mark, its keys and toolbar buttons, edges and pending marks, links and the link bar, colors, marks through formats and the clipboard, and marks under concurrent edits. Comment and suggestion marks are planned against the specification.

## Setup

- Fixtures: `corpus/tour.json` (to extend until it holds every mark at least once), an empty document, and a generated document with one block of 10,000 runs.
- Presets: Document for all cases; Compact and ReadOnly where a case says so.
- Platforms: Intel Mac and Apple Silicon by hand; Linux on both backends for `view` cases.
- "Command" is Command on macOS and Control elsewhere, as in `docs/keys.md`.

## Cases

### Toggling

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-MRK-01 | Select "world" in "hello world". Press Command-B. | "world" is bold. One undo step. | headless |
| QA-MRK-02 | Press Command-B again on the same selection. | Bold is gone. The run list is one plain run. | headless |
| QA-MRK-03 | Repeat 01 and 02 for Command-I, Command-U, Command-Shift-X, Command-E. | Each mark sets and clears alone. | view |
| QA-MRK-04 | Select text where the first half is bold. Press Command-B. | All of it is bold (not all had it). | headless |
| QA-MRK-05 | Press Command-B again. | None of it is bold. | headless |
| QA-MRK-06 | Bold then italic the same range. | One run with both. Order of pressing does not change the stored runs. | headless |
| QA-MRK-07 | Select from the middle of block 1 to the middle of block 3. Toggle bold. | The three ranges are bold. One undo step restores all three. | headless |
| QA-MRK-08 | Same, with a code block and a divider in between. | The code block and divider are unchanged. The rest is bold. | headless |
| QA-MRK-09 | Select only inside a code block. Press Command-B. | Nothing changes. No undo step is added. | headless |
| QA-MRK-10 | Block selection of two paragraphs. Press Command-B. | To decide: the specification does not say whether a block selection takes marks. Record what happens. | view |
| QA-MRK-11 | Undo after 01, then redo. | Text and selection return each time. | headless |

### Edges and pending marks

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-MRK-12 | Caret at the end of a bold run. Type "x". | "x" is bold. | headless |
| QA-MRK-13 | Caret at the start of a bold run that follows plain text. Type "x". | "x" is plain. | headless |
| QA-MRK-14 | Caret at the end of a link. Type "x". | "x" is not linked. | headless |
| QA-MRK-15 | Caret at the end of inline code. Type "x". | "x" is not code. | headless |
| QA-MRK-16 | Caret at the end of a run that is bold and linked. Type "x". | "x" is bold, not linked. | headless |
| QA-MRK-17 | Caret in plain text. Press Command-B. Type "ab". | "ab" is bold. One typing undo step. | view |
| QA-MRK-18 | Press Command-B at a caret, then move the caret with an arrow, then type. | Typed text is plain. The pending mark was dropped. | view |
| QA-MRK-19 | Press Command-B twice at a caret, then type. | Typed text is plain. | view |
| QA-MRK-20 | Caret inside bold text. Press Command-B. Type. | Typed text is plain, between two bold runs. | view |
| QA-MRK-21 | Pending bold, then Enter, then type. | To decide: whether pending marks cross a split. Record what happens. | view |
| QA-MRK-22 | Split a block in the middle of a bold run. | Both halves are bold up to the split. | headless |
| QA-MRK-23 | Join two blocks where the first ends bold and the second starts bold. | One merged run. No equal neighbors. | headless |

### Links

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-MRK-24 | Select a word. Command-K. Type `https://example.org`. Enter. | The word is linked. The bar closes. Keys return to the text. | view |
| QA-MRK-25 | Caret inside that link. Command-K. | The bar opens with the address. | view |
| QA-MRK-26 | Change the address. Enter. | The whole link has the new address. One undo step. | view |
| QA-MRK-27 | Clear the address. Enter. | The link is removed. The text stays. | view |
| QA-MRK-28 | Caret in an unlinked word. Command-K. Type an address. Enter. | The word is linked. | view |
| QA-MRK-29 | Caret in white space. Command-K. | To decide. Record what happens (no word to link). | view |
| QA-MRK-30 | Open the bar. Press Escape. | The bar closes. Nothing changes. No undo step. | view |
| QA-MRK-31 | Command-click a `https` link. | The link opens once. | hand |
| QA-MRK-32 | Command-click a `mailto:` link. | The mail app is asked to open it. | hand |
| QA-MRK-33 | Command-click links with `javascript:`, `file:`, `data:` and an unknown scheme. | Nothing opens. No panic. | view |
| QA-MRK-34 | Plain click on a link. | The caret is placed. Nothing opens. | view |
| QA-MRK-35 | Command-click `#block-` plus a block ID of this document. | The caret goes to that block's start. Toggles around it open. | view |
| QA-MRK-36 | Command-click `#block-` plus an ID that is not here. | Nothing moves. No panic. | view |
| QA-MRK-37 | Command-click a block link whose block has no text (a divider). | The block is selected. | view |
| QA-MRK-38 | Select across two links and plain text. Command-K. Enter an address. | All of the selection has the one new address. | headless |
| QA-MRK-39 | Link a selection that spans two blocks. | Each block's range is linked. One undo step. | headless |
| QA-MRK-40 | Type `https://example.org` then a space (when MRK-18 is built). | The address is linked. Undo removes the link and keeps the text. | headless |
| QA-MRK-41 | Paste an address over selected text (when MRK-19 is built). | The selected text is linked and not replaced. | headless |
| QA-MRK-42 | In ReadOnly, Command-K and Command-click. | The bar does not open. Command-click still follows. | view |

### Highlight and color

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-MRK-43 | Select text. Command-Shift-H. | Highlighted in `default`. | view |
| QA-MRK-44 | Press again. | The highlight is gone. | view |
| QA-MRK-45 | Select text that has a `red` highlight and plain text. Command-Shift-H. | Plain text gets `default`. The `red` part stays `red`. | headless |
| QA-MRK-46 | Open the toolbar's Color row. Choose Red. | Text is red. The Red swatch shows as on. | view |
| QA-MRK-47 | Choose Blue on the same selection. | Text is blue. One color run, not two. | headless |
| QA-MRK-48 | Choose None. | The color is gone. | view |
| QA-MRK-49 | Select text half red, half blue. Open the row. | No swatch shows as on. | view |
| QA-MRK-50 | At a caret choose Green, then type. | Typed text is green. | view |
| QA-MRK-51 | Load a document with color `teal` (not a known name). | Drawn as ordinary text. The name is still there after save. | view |
| QA-MRK-52 | Switch the theme from light to dark. | Colors and highlights follow the theme. No raw color in the frame. | hand |
| QA-MRK-53 | Colored, highlighted, bold, linked text together. | All four draw. The link is still clickable. | hand |

### Toolbar

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-MRK-54 | Select text. | The toolbar floats over it. A caret shows none. | view |
| QA-MRK-55 | Select bold text. | The Bold button shows as on. | view |
| QA-MRK-56 | Option-F10, Right, Right, Enter. | The third button is pressed. The marked button is visible. | view |
| QA-MRK-57 | Escape in the toolbar. | Keys return to the text. The selection is unchanged. | view |
| QA-MRK-58 | Hover and press each toolbar button. | The pointing hand, hover wash and press wash show. | hand |

### Formats and clipboard

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-MRK-59 | Export `corpus/tour.json` to Markdown and read it back. | Bold, italic, strike, code, link, underline and default highlight survive. Color is dropped. | headless |
| QA-MRK-60 | Copy colored bold text. Paste in this editor. | Color and bold are kept (typed payload). | view |
| QA-MRK-61 | Copy the same. Paste as plain text. | No marks. | view |
| QA-MRK-62 | Export to HTML. | Each mark maps to its tag. Addresses are escaped. | headless |
| QA-MRK-63 | Replace a bold match with find and replace. | The replacement is bold. | headless |

## Edge cases

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-MRK-64 | Toggle bold in an empty document with a caret. Type. | Bold text. | view |
| QA-MRK-65 | Select half of a grapheme cluster by constructing the selection in a test (family emoji, a base with combining marks). | The command returns no transaction. No panic. | headless |
| QA-MRK-66 | Bold a range that ends in the middle of a 4-byte character by offset. | Refused. No panic. | headless |
| QA-MRK-67 | Load a block with 10,001 runs. | Text is kept. Marks past the limit are dropped. No panic. | headless |
| QA-MRK-68 | Toggle a mark over a 1 MiB block. | One transaction. Inside the keystroke budget on the test Mac. | hand |
| QA-MRK-69 | Mark over text that holds an inline atom. | The atom keeps its attributes and is one run. | headless |
| QA-MRK-70 | Link text inside a collapsed toggle through a remote change, then find it. | The toggle opens and the link draws. | view |
| QA-MRK-71 | A block of unknown type with marks in its text. | Marks are kept on save. | headless |
| QA-MRK-72 | An address of 64 KiB in a link. | Kept or refused by the props limit. No panic. To decide which. | headless |
| QA-MRK-73 | Compact preset: every mark key. | Marks work. | view |
| QA-MRK-74 | ReadOnly: every mark key and toolbar. | Nothing changes. The toolbar is hidden. | view |

## IME

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-MRK-75 | Compose Japanese text at the end of a bold run. Commit. | The committed text is bold. One undo step. | hand |
| QA-MRK-76 | Compose at the end of a link. Commit. | The committed text is not linked. | hand |
| QA-MRK-77 | Press Command-B during a composition. | To decide: ignored until commit, or applied to the composed text. Record what happens. No crash. | hand |
| QA-MRK-78 | Set a pending color, then compose Korean text. | The committed text has the color. | hand |
| QA-MRK-79 | Compose Chinese text in the link bar's field. | The bar takes the composition; the document does not change until Enter. | hand |

## Collaboration conflicts

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-MRK-80 | A bolds "hello world". B concurrently types "big " before "world". Sync. | "big " is bold on both. Replicas equal. | headless |
| QA-MRK-81 | A bolds a range. B italics an overlapping range. Sync. | The overlap has both. Runs are normalized the same on both. | headless |
| QA-MRK-82 | A sets color red, B sets blue on the same range. Sync. | Both replicas show the same single color (last writer by the library's order). | headless |
| QA-MRK-83 | A links a word. B deletes the word. Sync. | The word is gone. No empty run remains. | headless |
| QA-MRK-84 | A removes bold. B concurrently adds bold to the same range. Sync. | Both replicas agree. Record which wins; it must be the same on three replicas in any delivery order. | headless |
| QA-MRK-85 | A types at the end of a link while B extends the link's range. Sync. | Replicas equal. A's text is linked only if inside B's range. | headless |
| QA-MRK-86 | A bolds, B types elsewhere, A undoes. | Only A's bold is undone. B's text stays. | headless |
| QA-MRK-87 | A makes text code, B makes it bold (when exclusion is built). Sync. | Normalization leaves code without bold on both, with no further edits exchanged. | headless |
| QA-MRK-88 | Three replicas toggle random marks for 500 steps and sync in random order. | All equal. Invariants hold. | headless |

## Performance budgets

- Toggling a mark re-projects one leaf per touched block (counter test), per B16.
- Keystroke to frame at 5,000 blocks stays under 8 ms p95 with marks on every block (timed on the Intel Mac by hand; CI checks counters only).
- A remote update of 100 mark operations applies under 4 ms.
- 10,000 runs in one block: load, draw and a toggle do not exceed the keystroke budget by more than the block's own layout.

## Automation

- Covered today: QA-MRK-07 (`editing.rs` `marks_toggle_across_blocks`), QA-MRK-24 to 27 and 33 (`link.rs`), QA-MRK-35 (`block_menu.rs`), QA-MRK-45 to 51 (`marks.rs`, `color.rs`), QA-MRK-54, 55 (`toolbar.rs`), QA-MRK-59, 62 (`formats.rs`), QA-MRK-60, 61 (`clipboard.rs`), QA-MRK-63 (`replace.rs`), QA-MRK-88 in part (`convergence.rs`).
- To add headless: QA-MRK-04 to 06, 09, 12 to 16, 22, 23, 38, 39, 65 to 67, 69, 80 to 87.
- To add in the view: QA-MRK-17 to 21, 28 to 30, 36, 37, 42, 56, 57, 73, 74.
- By hand at each milestone: QA-MRK-31, 32, 52, 53, 58, 68, 75 to 79.
