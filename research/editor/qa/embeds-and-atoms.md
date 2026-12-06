# Test plan: Embeds and inline atoms

Features: [features/embeds-and-atoms.md](../features/embeds-and-atoms.md). Strategy: [strategy/embeds-and-atoms.md](../strategy/embeds-and-atoms.md).

Atoms in the model, store and formats are built and tested today. Everything drawn, inserted or hosted is not built; those cases are written against the specification (B4 to B6, B9, B10, B13) and the strategy.

## Scope

Inline atoms; typeahead for mentions, page links, dates and emoji; `Host`; image, file, bookmark and equation blocks; columns; view, grid and canvas blocks.

## Setup

- Fixtures: `corpus/tour.json` (it holds no atom today); to add: a document with each atom kind, each media block, a two-column layout, and an embed of an unknown type.
- Hosts: a null host (denies everything); a test host with canned images, a mention list of 1,000 names, a store that can be told to fail or to wait.
- Presets: Document; Compact (no media blocks; atoms allowed, to confirm); ReadOnly.
- Platforms: Intel Mac and Apple Silicon by hand; Linux on both backends for `view` cases.
- Hermetic: no network. The test host serves everything from memory with no real timers.

## Cases

### Atoms in the model and formats

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-EMB-01 | Build text with an atom between two words. | Three runs; the atom is one placeholder character and one run. | headless |
| QA-EMB-02 | Two atoms side by side with equal marks. | Two runs, not merged. | headless |
| QA-EMB-03 | Bold a range that includes the atom. | The atom keeps kind and attributes and gains bold. | headless |
| QA-EMB-04 | Split the block right before and right after the atom. | The atom is whole on one side each time. | headless |
| QA-EMB-05 | Delete a range covering the atom. | The atom is gone; neighbors' runs merge if equal. | headless |
| QA-EMB-06 | Backspace right after the atom. | The atom is removed as one character. | headless |
| QA-EMB-07 | Find text that spans the atom's placeholder. | The placeholder never matches typed queries. | headless |
| QA-EMB-08 | Replace a match next to an atom. | The atom is untouched. | headless |
| QA-EMB-09 | JSON, Markdown, HTML and plain text export, then import where there is one. | JSON is lossless. Markdown and HTML show the label. An unknown kind survives JSON. | headless |
| QA-EMB-10 | Store round-trip: apply, export snapshot, open. | The atom's attributes are equal. | headless |
| QA-EMB-11 | Copy text with an atom; paste in this editor. | The atom is kept through the typed payload. | view |
| QA-EMB-12 | Paste the same as plain text. | The label as text. | view |
| QA-EMB-13 | An atom with attributes over 64 KiB. | Degraded per the props limit. No panic. | headless |

### Atoms in the view

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-EMB-14 | Draw a mention atom. | A chip with its label, inline, on the text baseline. | view |
| QA-EMB-15 | Draw an atom of an unknown kind. | Its label, or its kind, as a plain chip. | view |
| QA-EMB-16 | Left and Right across an atom. | One key press crosses it. | view |
| QA-EMB-17 | Shift-Right across an atom, then type. | The atom is replaced. | view |
| QA-EMB-18 | Click an atom. | To decide: selects it, or opens its target through `Host`. Command-click opens. | view |
| QA-EMB-19 | Double-click a word next to an atom. | The word only. | view |
| QA-EMB-20 | An atom at the end of a soft-wrapped line; press End, then Right. | The caret is drawn on the right line each time. | view |
| QA-EMB-21 | An atom as the only content of a block. | A caret can be placed before and after it. The hint does not show. | view |
| QA-EMB-22 | Hover an atom. | The pointing hand if it has a target. | hand |

### Typeahead: mention, page link, date, emoji

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-EMB-23 | Type `@` after a space. | The picker opens at the caret with the host's first results. | view |
| QA-EMB-24 | Type `@` in the middle of a word (an email address). | No picker. | view |
| QA-EMB-25 | Type `@an`. | The list narrows. A slow answer for `@a` that arrives late is dropped. | view |
| QA-EMB-26 | Down, Down, Enter. | The trigger and query are replaced by the atom and a space. One undo step. | view |
| QA-EMB-27 | Escape. | The picker closes; `@an` stays as text. | view |
| QA-EMB-28 | Backspace over the `@`. | The picker closes. | view |
| QA-EMB-29 | Null host: type `@`. | No picker, or an empty one that says nothing is available: to decide. Typing continues. | view |
| QA-EMB-30 | The host fails the search. | The picker shows no results. No panic. | view |
| QA-EMB-31 | Type `[[` and choose a page. | A page-link atom with the page's ID and title. | view |
| QA-EMB-32 | Command-click a page-link atom. | `Host::open_link` is called once with the link. The engine opens nothing itself. | view |
| QA-EMB-33 | Insert a date from the menu; change it with its picker. | The atom is replaced with the new date in one transaction. | view |
| QA-EMB-34 | Type `:smile` and Enter. | The emoji is inserted as text, not an atom. | view |
| QA-EMB-35 | Type `/`, `@`, `[[` in a code block. | No picker. | view |
| QA-EMB-36 | Compact preset: `@`. | Works (comments and composers need it). To confirm. | view |
| QA-EMB-37 | ReadOnly: nothing can be typed; click a mention. | Opens through `Host`. | view |

### Image, file, bookmark

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-EMB-38 | Insert an image block from the menu. | An empty state that asks for a file or an address. | view |
| QA-EMB-39 | Paste an image from the clipboard. | A block appears at once with a pending state; `Host::store_file` is called once; on success `src` is set. One undo step for both. | view |
| QA-EMB-40 | The host is told to fail. | The block shows the failure and a retry. The document holds no `src`. | view |
| QA-EMB-41 | Undo while the upload is pending. | The block is removed; the late result is dropped. | view |
| QA-EMB-42 | Drop three files from outside between two blocks. | A drop line shows; three blocks in order; images as image blocks, others as file blocks. | view |
| QA-EMB-43 | Drop a file with the null host. | Refused with no change, or a placeholder block: to decide. No panic. | view |
| QA-EMB-44 | Draw an image whose `src` the host cannot resolve. | A placeholder with the alt text. | view |
| QA-EMB-45 | Drag an image's corner. | Width follows as view state; one `SetProp` on release; stored as a fraction. | view |
| QA-EMB-46 | Type a caption under an image; bold a word. | The caption is the block's own text with marks. | view |
| QA-EMB-47 | Arrow down from the block above an image. | The image is selected as a block (or the caret enters the caption: to decide). | view |
| QA-EMB-48 | Backspace with the image selected. | Removed. | view |
| QA-EMB-49 | Press a file block. | `Host` is asked to open it. The engine reads no path. | view |
| QA-EMB-50 | Paste an address on an empty line. | To decide: a link, with an offer to turn it into a bookmark. | view |
| QA-EMB-51 | A bookmark with the null host. | The address shows as text in the block. | view |
| QA-EMB-52 | Markdown export of image, file, bookmark. | Image syntax; links; or the fenced fallback. Round-trips. | headless |
| QA-EMB-53 | HTML export of an image with a hostile `src` (`javascript:`). | The attribute is dropped or escaped. | headless |
| QA-EMB-54 | Copy an image block and paste it. | A new block with a fresh ID and the same reference. No second upload. | view |

### Equations

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-EMB-55 | Insert an equation block; type source. | The rendered form updates; the source is a prop or plain text (to decide). | view |
| QA-EMB-56 | Invalid source. | An error state in the block. The source is kept. | view |
| QA-EMB-57 | Insert an inline equation in a sentence. | One atom; the line height adjusts. | view |
| QA-EMB-58 | Markdown export. | `$...$` and `$$...$$`. Round-trips. | headless |

### Columns

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-EMB-59 | Insert two columns from the menu. | A columns block with two columns, each with an empty paragraph. | headless |
| QA-EMB-60 | Drag a block to the right edge of another. | A vertical line shows; dropping makes columns of the two. One undo step. | view |
| QA-EMB-61 | Delete everything in one of two columns. | Normalization unwraps: the remaining column's blocks take the place of the columns block. | headless |
| QA-EMB-62 | Drag from a paragraph above into a column. | The columns block is selected whole. | view |
| QA-EMB-63 | Select text inside one column and press Shift-Down past its end. | To decide: stays in the column, or selects the island. Never a text selection ending in the other column. | view |
| QA-EMB-64 | Tab on a block inside a column. | Indents under its sibling within the column. | headless |
| QA-EMB-65 | Drag a column border. | Ratios change; one transaction on release. | view |
| QA-EMB-66 | Put a columns block inside a column. | To decide: refused by the child policy. | headless |
| QA-EMB-67 | Markdown export. | Fenced fallback tagged with the type; round-trips. | headless |

### Hosted engines

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-EMB-68 | A view block with a factory registered. | One row hosts the element. Its height feeds the row index. | view |
| QA-EMB-69 | The same document with no factory. | A placeholder row with the type's name. The block is intact on save. | view |
| QA-EMB-70 | The hosted element sets a shared value. | One block transaction; undo reverts it; it syncs. | view |
| QA-EMB-71 | Click inside the element, type, press Escape. | Keys go to the element; Escape selects the block and returns keys to the editor. | view |
| QA-EMB-72 | The element changes height. | Rows below move; the first visible row stays put. | view |
| QA-EMB-73 | Scroll the embed out of view and back. | It is dropped and rebuilt from props; no state is lost that was in props. | view |
| QA-EMB-74 | `cargo xtask deps` and a search of this repository for the engines' names. | Nothing here depends on or names the grid, views or canvas engines. | headless |

## Edge cases

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-EMB-75 | 10,000 atoms in one block. | Within the marks limit or degraded. No panic. | headless |
| QA-EMB-76 | A block that is only an atom, as the last block. | Valid (it holds text). | headless |
| QA-EMB-77 | An image as the last block. | A paragraph follows it. | headless |
| QA-EMB-78 | A paste of 16 MiB plus one byte of files. | Refused per B19. | view |
| QA-EMB-79 | 500 image blocks; scroll fast. | Only visible images are asked of the host. 60 fps. | hand |
| QA-EMB-80 | An atom next to a family emoji; Backspace between them. | Each is removed whole. | headless |
| QA-EMB-81 | An image inside a collapsed toggle. | Not resolved until the toggle opens. | view |
| QA-EMB-82 | A mention whose ID the host no longer knows. | The label snapshot shows. | view |

## IME

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-EMB-83 | Compose Japanese right after an atom. | The composition does not swallow or move the atom. One undo step. | hand |
| QA-EMB-84 | Compose right before an atom. | Same. The UTF-16 range reported to the input method counts the atom as one unit. | hand |
| QA-EMB-85 | Type `@` then compose a Chinese name. | The picker filters by the composed text after commit; to decide whether it filters during composition. | hand |
| QA-EMB-86 | Compose Korean in an image's caption. | Works as in any text block. | hand |
| QA-EMB-87 | The candidate window next to an inline equation taller than the line. | Positioned at the caret, not over the equation. | hand |

## Collaboration conflicts

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-EMB-88 | A inserts a mention. B types right before it. Sync. | Both present; the atom is one run with its attributes. | headless |
| QA-EMB-89 | A deletes an atom. B bolds a range over it. Sync. | The atom is gone; no empty run. | headless |
| QA-EMB-90 | A and B change the same date atom. Sync. | One whole value wins on both; never a mix of attributes. | headless |
| QA-EMB-91 | A types at an atom's trailing edge. Sync to B. | The typed text does not take the atom's mark on either replica. | headless |
| QA-EMB-92 | A pastes an image (pending). B sees the block. | B shows a placeholder until `src` arrives. | view |
| QA-EMB-93 | A resizes an image, B sets its alt text. Sync. | Both props set. | headless |
| QA-EMB-94 | A empties a column. B types in it. Sync. | The column is not unwrapped if it has content after merge; both agree. | headless |
| QA-EMB-95 | A and B drag different blocks to the side of the same block. Sync. | One columns block or two: both agree and no block is lost. | headless |
| QA-EMB-96 | A's hosted view sets a prop while B sets another key. Sync. | Both keys set (last writer per key). | headless |
| QA-EMB-97 | A inserts an atom, B edits elsewhere, A undoes. | Only the atom is removed. | headless |

## Performance budgets

- An atom view is built once per block revision; typing elsewhere in the block rebuilds one leaf.
- Image decode and host lookups never run on the main thread; a row with a pending image has a fixed placeholder height so scroll does not jump.
- Mention search: the picker's first frame does not wait on the host.
- An embed's element is built only when its row is in view plus overscan (counter).
- Memory budget of 90 MB at 10,000 blocks excludes images, per B16.

## Automation

- Covered today: QA-EMB-01, 02 in part (`crates/editor-model/tests/model.rs`), 09 (`formats.rs` `unknown_blocks_and_atoms_survive_every_format`), 10 in part (`crates/editor-store/tests/store.rs`).
- To add headless now: 03 to 08, 13, 75, 76, 80, 88 to 91, 97.
- To add with the features: view tests in new `crates/editor-gpui/tests/atoms.rs`, `typeahead.rs`, `media.rs`, `columns.rs`, `embeds.rs` using the test host.
- By hand: 22, 79, 83 to 87.
