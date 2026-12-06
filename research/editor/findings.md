# Findings: where code, specification and feature list disagree

Found while writing this sweep. Nothing here was changed: each is a decision for the owner, or a task. The area file that covers each is linked.

## Specification and code disagree

| # | Finding | Where | Area |
|---|---|---|---|
| 1 | The specification limits props to 64 KiB per block (B19). The code limits them to 256 entries (`Limits::props`). | `crates/editor-model/src/limits.rs` | [limits](features/limits-and-robustness.md) LIM-06 |
| 2 | The specification describes a projection cache keyed by (block revision, width, font metrics) in the present tense (B9), and a counter test of one leaf re-projected per keystroke (B16). The view keeps no such cache and counts only leaves drawn. | `crates/editor-gpui` | [rendering](features/rendering-and-performance.md) RND-14, RND-15 |
| 3 | The specification names `cargo xtask report`, `screenshots` and `pins` (B16, B17, B18). `xtask` has `deps` and `sizes` only; timings come from the `frames` and `bench` examples. | `xtask/src/main.rs` | [rendering](features/rendering-and-performance.md) |
| 4 | Selection ends are to be held as anchors (B7). The store has anchors; the view keeps its selection and the composing range as plain positions between transactions. | `crates/editor-gpui/src/state.rs` | [selection](features/selection.md), [collaboration](features/collaboration.md) COL-15 |
| 5 | Roles and focus order are to start at M1 (B15). No element in the view sets a role or a name. | `crates/editor-gpui/src` | [accessibility](features/accessibility-and-languages.md) |
| 6 | The change summary is to carry the text ranges changed (B5). `Changes` names blocks only. | `crates/editor-model/src/ops.rs` | [store](features/store-and-transactions.md) STO-06 |
| 7 | Property tests and fuzz targets are named in B17. There are none; one seeded two-peer convergence run stands in for them. The corpus is one document. | `crates/editor-blocks/tests` | [limits](features/limits-and-robustness.md) LIM-23, LIM-27 to LIM-29 |
| 8 | Two view constants are raw pixels (`CARET_WIDTH`, `OVERDRAW`), against the tokens-only rule. | `crates/editor-gpui/src` | [rendering](features/rendering-and-performance.md) |
| 9 | Each mark is to declare which marks it excludes (B4). Marks have an expand rule and no exclusion. | `crates/editor-model/src/marks.rs` | [marks](features/marks-and-links.md) |
| 10 | `BlockSpec` in the specification has `normalize`, `convert_from` and `to_markdown` (B6). The trait has `name`, `schema` and `menu`. | `crates/editor-blocks/src/lib.rs` | [extensions](features/extensions-and-agents.md) |

## The feature list says more than the code does

| # | Finding | `docs/FEATURES.md` row | Area |
|---|---|---|---|
| 11 | Input method composition is "built". Three gaps are not named: input rules run on text still being composed (`EditorState::insert_text` calls `input_rule` with no composing guard); marked text is not drawn as marked; `bounds_for_range` gives a one-pixel box at the range's start, so the candidate window cannot follow the range. | 67 | [ime](features/ime.md) |
| 12 | Limits on import are "done". Only `from_json` checks the input size itself; the Markdown and plain text readers rely on their caller. | 99 | [limits](features/limits-and-robustness.md) LIM-13 |
| 13 | Paste is "done". Several blocks pasted in the middle of a block go after it without splitting it, and several lines pasted into a code block become blocks after it, not lines in it. | 34 | [clipboard](features/clipboard-and-paste.md) CLP-21 |
| 14 | Keyboard motion is "done". Command-Left and Command-Right, Page Up and Page Down, the macOS Control text keys and the second redo key are not bound. | 64 | [keyboard](features/keyboard-and-input-rules.md) |
| 15 | Golden files are "done" over a corpus of one document that has no callout, toggle or table of contents. | 96 | [formats](features/formats.md) |
| 16 | Moving blocks up and down is "done", and `docs/keys.md` says the selected blocks move. `move_up` and `move_down` move only the first block of the selection. | 27 | [blocks](features/blocks.md) |
| 17 | Table rows 20 and 38 say missing. `RowId`, `ColumnId` and `Selection::Cells` exist in the model, unused; the sweep counts them as partial. | 20, 38 | [tables](features/tables.md) |

## Behavior nobody has decided

| # | Finding | Area |
|---|---|---|
| 18 | A split moves the tail text into a new block, and a join copies the second block's text into the first. A collaborator typing in the tail, or in the second block, at the same moment has their text left behind or lost. | [collaboration](strategy/collaboration.md), open questions |
| 19 | A remote update that takes a document over a limit: the snapshot shows less than the replicated document holds. No test covers it, and nothing states that local repairs must not delete the excess for other replicas. | [limits](strategy/limits-and-robustness.md), decision 5 |
| 20 | Exceeding a limit truncates or refuses silently. Nothing tells the person that content was left out, and a truncated document can be saved over the original. | [limits](features/limits-and-robustness.md) LIM-15 |
| 21 | A held Backspace is one undo step per character; a typing run never breaks on a pause or a word. | [undo](features/undo-redo.md) UND-07 to UND-09 |
| 22 | Shift-Enter always splits the block; there is no soft line break in rich text, and the specification does not mention one. | [text editing](features/text-editing.md) |
| 23 | Tab indents everywhere, including inside a code block. | [keyboard](features/keyboard-and-input-rules.md) |
| 24 | The block menu, a to-do's box, the code language list and table of contents entries cannot be reached from the keyboard. Chrome strings are English constants. | [accessibility](features/accessibility-and-languages.md) |
| 25 | A backtick inside inline code is written to Markdown as a different character, which is lossy. A JSON block with no `id` or `type` fails the whole read instead of degrading. | [formats](features/formats.md) |
| 26 | In a code block Enter always adds a line and Tab indents the block, so the keyboard cannot leave a code block except by the arrows. | [blocks](features/blocks.md) |
| 27 | Outdent moves an item after its parent and leaves the siblings that followed it behind, where the reference editors carry them along as its children. | [lists](features/lists.md) |
