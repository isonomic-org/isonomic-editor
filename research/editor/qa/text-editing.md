# Test plan: Text editing

## Scope

Typing, deleting, splitting, joining, leaving containers, converting and indenting: features TXT-01 to TXT-28 in [features/text-editing.md](../features/text-editing.md). Design: [strategy/text-editing.md](../strategy/text-editing.md). Marks, paste, undo internals and IME have their own plans; here they appear only where an edit touches them.

## Setup

- Fixtures: `corpus/tour.md` (every tier 1 block), and small documents written inline as Markdown in each test, as `crates/editor-blocks/tests/common/mod.rs` does.
- Presets: Document unless a case says Compact or ReadOnly.
- Platforms for `hand` cases: Intel Mac, Apple Silicon Mac, Linux on both backends (default and `fast`).
- Levels: `headless` runs in `editor-blocks` tests against a `Session`; `view` runs in `editor-gpui` headless windows; `hand` is run on the test machines and recorded in `docs/status.md`.
- Every case ends with two checks that are not repeated below: the document passes `assert_valid`, and one undo restores the document and selection from before the step.

## Cases

### Typing

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-TXT-01 | Caret in an empty paragraph. Type `hello`. | Text is `hello`, caret at 5. One undo step. | headless |
| QA-TXT-02 | Caret in the middle of bold text. Type `x`. | `x` is bold. | headless |
| QA-TXT-03 | Caret at the trailing edge of bold. Type `x`. | `x` is bold (bold expands). | headless |
| QA-TXT-04 | Caret at the trailing edge of a link, then of inline code. Type `x`. | `x` has neither (they do not expand). | headless |
| QA-TXT-05 | Select `ell` in `hello`. Type `a`. | `hao`, caret at 2. One step. | headless |
| QA-TXT-06 | Select from the middle of block 1 to the middle of block 3. Type `x`. | One block: head of 1, `x`, tail of 3. Block 1 keeps its ID; 2 and 3 are gone; children of 2 and 3 are lifted, not deleted. | headless |
| QA-TXT-07 | Select blocks (block selection) and type `x`. | To decide: today `insert_text` on a block selection returns `None`; the specification is silent. | headless |
| QA-TXT-08 | Type 20 characters, move the caret with an arrow, type 5 more. Undo once. | Only the last 5 go. Undo again: the 20 go. | headless |
| QA-TXT-09 | Type in a code block. | Plain text, no marks even with a pending mark. | headless |
| QA-TXT-10 | Type with the keyboard in a window: `Hello`, Enter, `World`. | Two paragraphs drawn; caret after `World`. | view |

### Deleting

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-TXT-11 | `abc`, caret at 3. Backspace. | `ab`, caret at 2. | headless |
| QA-TXT-12 | `abc`, caret at 0. Delete. | `bc`, caret at 0. | headless |
| QA-TXT-13 | `one two three`, caret at end. Word-Backspace. | `one two `. Again: `one `. | headless |
| QA-TXT-14 | `one two three`, caret at 0. Word-Delete. | ` two three`. | headless |
| QA-TXT-15 | `one, two`, caret after the comma. Word-Backspace. | Removes `one,` or `,` as `prev_word` defines; assert the model's rule and that two presses never cross into the block before. | headless |
| QA-TXT-16 | A paragraph wrapped over three lines, caret mid second line. Delete to line start. | Only the text from the second line's start to the caret goes. | view |
| QA-TXT-17 | Same, delete to line end. | Only the text to the second line's end goes. | view |
| QA-TXT-18 | Caret at a line's start. Delete to line start. | Acts as Backspace (docs/keys.md). | view |
| QA-TXT-19 | A selection, then delete to line end. | The selection is removed as it is. | view |
| QA-TXT-20 | Select across three blocks. Backspace. | As QA-TXT-06 without the `x`. | headless |
| QA-TXT-21 | Block selection of two blocks. Backspace. | Both removed with their children. Caret at the end of the block before; if none, at the start of the block after; if the document is now empty, normalization leaves one empty paragraph. | headless |
| QA-TXT-22 | Select all (three presses) and Backspace. | One empty paragraph remains, with a new ID. | headless |

### Enter

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-TXT-23 | Paragraph `hello world`, caret at 5. Enter. | Block A `hello` keeps its ID. New block B ` world`. Caret at B, 0. | headless |
| QA-TXT-24 | Same with ` world` bold. | B's text is bold; marks travel with the tail. | headless |
| QA-TXT-25 | Caret at 0 of `hello`. Enter. | An empty paragraph above; `hello` keeps its ID; caret stays at `hello`, 0. | headless |
| QA-TXT-26 | Caret at the end of a heading. Enter. | New empty paragraph after; heading unchanged. | headless |
| QA-TXT-27 | Caret mid bulleted item. Enter. | Two bulleted items. | headless |
| QA-TXT-28 | Caret mid ticked to-do. Enter. | Second to-do is unticked. Assert against `split_block`; if the tail inherits `checked`, file it. | headless |
| QA-TXT-29 | Caret at the end of a numbered item that has children. Enter. | The new item is the first child, when the child policy allows; else the next sibling. | headless |
| QA-TXT-30 | Empty bulleted item nested two deep. Enter three times. | Lifts one level, lifts again, becomes a paragraph. Three undo steps. | headless |
| QA-TXT-31 | Empty heading at top level. Enter. | Becomes a paragraph, same ID. | headless |
| QA-TXT-32 | Empty paragraph at top level. Enter. | A new empty paragraph after. | headless |
| QA-TXT-33 | Empty paragraph nested under a list item. Enter. | Lifts one level. | headless |
| QA-TXT-34 | Code block, caret mid text. Enter. | A newline in the same block; caret after it; joins the typing step. | headless |
| QA-TXT-35 | Selection across two blocks. Enter. | The selection is deleted first, then the split happens at its start. One step. | headless |
| QA-TXT-36 | Quote with text, caret mid. Enter. | Head stays a quote; tail is a paragraph. | headless |
| QA-TXT-37 | Shift-Enter in Document. | Splits today (TXT-19 missing). When soft break lands: one block, a newline at the caret. | view |

### Backspace and Delete at block edges

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-TXT-38 | After QA-TXT-23, Backspace. | One block `hello world` with A's ID; caret at 5. | headless |
| QA-TXT-39 | Heading with text, caret at 0. Backspace. | Becomes a paragraph (unwrap). Backspace again: joins the block above. | headless |
| QA-TXT-40 | Nested bulleted item with text, caret at 0. Backspace. | Unwraps first; assert the exact order (paragraph in place, then lift, then join) against `join_backward`. | headless |
| QA-TXT-41 | Paragraph after a paragraph that has children, caret at 0. Backspace. | Joins into the last block in document order before it (the deepest last child), not the parent. | headless |
| QA-TXT-42 | Paragraph with children, caret at 0. Backspace. | Text joins the block before; the children are kept, lifted where the joined block was or adopted by the survivor, as the child policy allows. | headless |
| QA-TXT-43 | Caret at the end of block 1. Delete. | Block 2's text joins block 1; block 1 keeps its type and ID. | headless |
| QA-TXT-44 | Paragraph after a divider, caret at 0. Backspace. | To decide between removing the divider and selecting it; assert what `join_backward` does today and write it into the specification. | headless |
| QA-TXT-45 | Caret at the end of the block before a divider. Delete. | Mirror of QA-TXT-44. | headless |
| QA-TXT-46 | First block of the document, caret at 0, a paragraph. Backspace. | `None`; nothing changes; no undo step. | headless |
| QA-TXT-47 | Last block, caret at end. Delete. | `None`. | headless |
| QA-TXT-48 | Join two blocks whose marks meet (bold end, bold start). | One bold run; no equal adjacent runs (inline invariant). | headless |
| QA-TXT-49 | Paragraph joins into a code block. | Text arrives plain; marks are dropped. | headless |

### Converting and indenting

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-TXT-50 | Paragraph with marks to heading 2 and back. | Same ID, text, marks and children throughout. | headless |
| QA-TXT-51 | Rich text block to code. | Text kept, marks dropped; back to paragraph stays plain. | headless |
| QA-TXT-52 | Convert three selected blocks at once. | All three change in one step. | headless |
| QA-TXT-53 | Convert to the type it already is. | `None`. | headless |
| QA-TXT-54 | Tab on the second of two sibling list items. | It becomes the last child of the first. Shift-Tab restores. | headless |
| QA-TXT-55 | Tab on a first child or first block. | `None`. | headless |
| QA-TXT-56 | Tab where the sibling's child policy refuses the type. | `None`. | headless |
| QA-TXT-57 | Tab at depth 32. | `None`; depth limit holds. | headless |
| QA-TXT-58 | Tab in a code block. | Indents the block today (TXT-22 missing). When built: inserts a tab at the caret. | view |

## Edge cases

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-TXT-60 | Backspace after a family emoji (one cluster, 18 bytes or more). | The whole cluster goes in one press. | headless |
| QA-TXT-61 | Backspace after a flag; after `e` with two combining accents. | One cluster each. | headless |
| QA-TXT-62 | Delete before a skin-tone emoji. | Base and modifier go together. | headless |
| QA-TXT-63 | Word-Backspace over Thai or Japanese text with no spaces. | Removes a segment as `prev_word` defines; never splits a cluster. | headless |
| QA-TXT-64 | Insert text containing `\r\n` through `insert_text`. | To decide: normalize to `\n` in code, to a split or a space in rich text. Never a lone `\r` in the model. | headless |
| QA-TXT-65 | Insert text with a NUL, a zero-width joiner alone, a right-to-left override. | Stored as given or filtered by a stated rule; no panic; drawn without breaking geometry (`any_document_takes_every_key_and_click`). | view |
| QA-TXT-66 | Type into a block at 1 MiB. | Nothing is inserted; `apply` returns an error value or a clamped edit; no panic. | headless |
| QA-TXT-67 | Enter 50,001 times from one block. | Stops at the block limit with an error value; document valid. | headless |
| QA-TXT-68 | Enter inside a block of an unknown type. | `None` or a paragraph after; the unknown block is untouched. | headless |
| QA-TXT-69 | Backspace at the start of the block after a collapsed toggle. | The join target is the last visible row or the selection opens the toggle (B9: anything that puts the selection inside a collapsed toggle opens it). | view |
| QA-TXT-70 | Every key in the editing table of docs/keys.md under ReadOnly. | No transaction; document bytes unchanged. | view |
| QA-TXT-71 | Enter in Compact with `SubmitPolicy::Submit`. | `EditorEvent::Submitted`, no change. Shift-Enter splits. | view |
| QA-TXT-72 | A command given a selection whose block was deleted. | `None`; no panic. | headless |
| QA-TXT-73 | A command given an offset inside a cluster or past the end. | `None`. | headless |
| QA-TXT-74 | Split a block whose text is one 1 MiB run at its middle. | Two blocks; time within the keystroke budget counters. | headless |

## IME

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-TXT-80 | Japanese: compose over a selection across two blocks. | The selection is deleted first; composition runs in the surviving block. One undo step for delete plus composition, or two; to decide and assert. | hand |
| QA-TXT-81 | Press Enter to commit a composition. | Commits only; the block is not split. | hand |
| QA-TXT-82 | Backspace during composition. | Edits the marked text only; never joins blocks. | hand |
| QA-TXT-83 | Dead key then a letter at a block's start. | One character; no input rule fires on the intermediate state. | hand |

Full composition cases: [qa/ime.md](ime.md).

## Collaboration conflicts

Two replicas A and B start equal, edit offline, then exchange updates in both orders. Three-replica runs add C. Each case asserts both replicas end byte-equal and valid.

| ID | Concurrent edits | Expected merged result | Level |
|---|---|---|---|
| QA-TXT-90 | A types at offset 3; B types at offset 3 of the same block. | Both insertions present, in the same order on both sides; neither interleaved character by character. | headless |
| QA-TXT-91 | A types in a block; B deletes the block. | The block is gone on both. A's undo does not bring B's delete back. | headless |
| QA-TXT-92 | A splits a block at 5; B types at offset 8 (in what becomes the tail). | B's text is not lost. Assert where it lands (the head, since the tail was removed and re-created) and write the result into the specification. | headless |
| QA-TXT-93 | A and B split the same block at the same offset. | Two tail blocks with the same text, different IDs. Accepted today; see the open question in the strategy. | headless |
| QA-TXT-94 | A joins block 2 into block 1; B types in block 2. | B's text is lost with block 2 or kept; assert, and prefer kept. If lost, file against the join design. | headless |
| QA-TXT-95 | A converts a block to a heading; B converts it to a quote. | One kind wins on both (last writer wins on the kind). Text unchanged. | headless |
| QA-TXT-96 | A indents a block under X; B deletes X. | The block is not lost: normalization lifts it. | headless |
| QA-TXT-97 | A deletes everything; B types. | At least one block, a text block last, on both sides. | headless |
| QA-TXT-98 | A types 100 characters as one step; B's edits arrive in the middle; A undoes. | Only A's 100 go. | headless |
| QA-TXT-99 | Three replicas, random typing, splits and joins, random delivery order (fixed seed). | All converge; `assert_valid` holds. | headless |

## Performance budgets

- Keystroke to frame at 5,000 blocks: p95 under 8 ms (B16). In CI, the counter test: one typed character re-projects exactly one leaf and builds no scratch document (`insert_text` hot path).
- A split or join re-projects at most the two blocks involved plus their ancestors' revisions.
- Deleting a selection across 1,000 blocks: one transaction, one change summary; rows measured stay within the visible range plus overscan.
- Timings are recorded by hand on the Intel Mac and written in `docs/status.md`; CI asserts counters only.

## Automation

- Covered today: QA-TXT-01, 05, 06, 20 to 23, 38, 39, 50, 54 to 56 by `crates/editor-blocks/tests/editing.rs`; QA-TXT-08 by `crates/editor-store/tests/store.rs`; QA-TXT-10 by `crates/editor-gpui/tests/view.rs`; QA-TXT-16 to 19 by `tests/lines.rs`; QA-TXT-60, 61 in part by `crates/editor-model/tests/model.rs`; QA-TXT-65 by `tests/pointer.rs`; QA-TXT-70, 71 by `tests/presets.rs` and `tests/submit.rs`; QA-TXT-90, 99 by `tests/convergence.rs` (two peers).
- To add: a table-driven `editing_edges.rs` for QA-TXT-25 to 36 and 40 to 49; `limits.rs` for 66, 67, 74; three-peer convergence and the named conflicts 91 to 98; a property test that any command followed by undo restores the document (B17).
