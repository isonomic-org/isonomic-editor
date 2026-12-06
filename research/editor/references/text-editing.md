# References: Text editing

How the best editors build what [features/text-editing.md](../features/text-editing.md) lists. Links are to each project's default branch as of 2026-12-06.

## Inserting text and typing over a selection (TXT-01 to TXT-04)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/input.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/input.ts) | Text input is turned into one replace step with the stored marks; the default text handler is small because everything else is a transform. |
| ProseMirror | [`src/replace.ts`](https://github.com/ProseMirror/prosemirror-transform/blob/master/src/replace.ts) | The general "replace a range with a slice" fitting algorithm that typing over a cross-block selection reduces to. |
| ProseMirror | [`src/transaction.ts`](https://github.com/ProseMirror/prosemirror-state/blob/master/src/transaction.ts) | A transaction carries steps, the selection after, stored marks and metadata; one object describes the whole edit. |
| Lexical | [`src/LexicalSelection.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalSelection.ts) | A range selection owns insert text, insert nodes and remove text; the cross-node cases are handled in one place. |
| Lexical | [`src/LexicalEvents.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalEvents.ts) | Maps `beforeinput` input types to commands, so every kind of typing has one entry point. |
| Slate | [`editor/insert-text.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/editor/insert-text.ts) | Insert text deletes an expanded selection first, then inserts with the pending marks. |
| Slate | [`transforms-text/delete-text.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/transforms-text/delete-text.ts) | Deleting a range across blocks: remove whole nodes between, trim the two ends, merge them. |
| Zed | [`src/editor.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/editor.rs) | Typed input is one buffer edit per selection inside a transaction, with grouping left to the buffer's history. |
| Zed | [`src/text.rs`](https://github.com/zed-industries/zed/blob/main/crates/text/src/text.rs) | The buffer's edit and transaction grouping (edits close together in time form one undo step). |
| cosmic-text | [`src/edit/editor.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/edit/editor.rs) | A small editor over shaped lines: insert, delete a selection, and a change record that can be undone. |
| Floem | [`editor-core/src/editor.rs`](https://github.com/lapce/floem/blob/main/editor-core/src/editor.rs) | Editing commands as functions over a buffer and cursor that return deltas. |

## Deleting by character, word and line (TXT-05 to TXT-09)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/commands.ts`](https://github.com/ProseMirror/prosemirror-commands/blob/master/src/commands.ts) | Backspace and Delete are chains of small commands (delete selection, join backward, select node backward) tried in order. |
| Lexical | [`src/LexicalSelection.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalSelection.ts) | Delete character, word and line extend the selection by that unit and then remove it; one removal path for all three. |
| Lexical | [`src/index.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-rich-text/src/index.ts) | Registers the delete commands for rich text and what they do at a block edge. |
| Slate | [`editor/delete-backward.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/editor/delete-backward.ts) | Backward delete by unit: character, word, line, block. |
| Slate | [`utils/string.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/utils/string.ts) | Grapheme and word distance with emoji sequences, regional indicators and combining marks handled by hand. |
| Slate | [`editor/positions.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/editor/positions.ts) | Stepping positions by unit across node edges, the base of every motion and delete. |
| Tiptap | [`commands/deleteSelection.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/commands/deleteSelection.ts) | The thin command wrapper style over the underlying library's command. |
| Zed | [`src/movement.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/movement.rs) | Word boundaries, line starts and ends over the display map; delete commands select with a motion and then delete. |
| Floem | [`editor-core/src/word.rs`](https://github.com/lapce/floem/blob/main/editor-core/src/word.rs) | A word cursor with explicit character classes for word motion and deletion. |
| cosmic-text | [`src/edit/editor.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/edit/editor.rs) | Backspace and Delete on cluster boundaries from shaping, not from code points. |

## Splitting, joining and leaving containers (TXT-10 to TXT-19, TXT-23)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/commands.ts`](https://github.com/ProseMirror/prosemirror-commands/blob/master/src/commands.ts) | Split block, lift empty block, create paragraph near, newline in code, exit code and join backward: each a pure function of state. |
| ProseMirror | [`src/structure.ts`](https://github.com/ProseMirror/prosemirror-transform/blob/master/src/structure.ts) | Split, join and lift as transforms with checks (can split, can join) that commands ask first. |
| ProseMirror | [`src/schema-list.ts`](https://github.com/ProseMirror/prosemirror-schema-list/blob/master/src/schema-list.ts) | Splitting a list item, lifting an empty one out, sinking one under its sibling. |
| Lexical | [`nodes/LexicalElementNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/nodes/LexicalElementNode.ts) | Each element decides what a new paragraph after it is and whether it collapses at its start. |
| Lexical | [`src/LexicalSelection.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalSelection.ts) | Insert paragraph and insert line break as selection methods. |
| Slate | [`editor/insert-break.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/editor/insert-break.ts) | Enter is a split of the nodes at the selection. |
| Slate | [`editor/insert-soft-break.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/editor/insert-soft-break.ts) | A separate, overridable soft break. |
| Slate | [`transforms-node/split-nodes.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/transforms-node/split-nodes.ts) | The split transform with its edge cases (void nodes, always splitting at an edge or not). |
| Slate | [`transforms-node/merge-nodes.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/transforms-node/merge-nodes.ts) | Join, including removing an empty previous node instead of merging into it. |
| Tiptap | [`commands/splitBlock.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/commands/splitBlock.ts) | Split that keeps marks and chooses the type of the new block. |
| Tiptap | [`commands/liftEmptyBlock.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/commands/liftEmptyBlock.ts) | Leaving a container from an empty block. |
| Tiptap | [`src/hard-break.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-hard-break/src/hard-break.ts) | A hard break node bound to Shift-Enter that keeps marks. |
| Tiptap | [`src/handleBackspace.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-blockquote/src/handleBackspace.ts) | Backspace at the start of a quote unwraps it. |
| BlockNote | [`splitBlock/splitBlock.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/blockManipulation/commands/splitBlock/splitBlock.ts) | Splitting a block that has an ID, props and children: which half keeps the ID and which props carry over. |
| BlockNote | [`mergeBlocks/mergeBlocks.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/blockManipulation/commands/mergeBlocks/mergeBlocks.ts) | Joining two blocks with children: where the children of the removed block go. |
| BlockNote | [`KeyboardShortcuts/KeyboardShortcutsExtension.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/tiptap-extensions/KeyboardShortcuts/KeyboardShortcutsExtension.ts) | The full Enter, Backspace and Delete decision chains of a block editor, in priority order. |

## Converting and indenting (TXT-20 to TXT-22)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/commands.ts`](https://github.com/ProseMirror/prosemirror-commands/blob/master/src/commands.ts) | Set block type over every text block in the selection. |
| Tiptap | [`commands/setNode.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/commands/setNode.ts) | Convert with a fallback that clears incompatible content first. |
| BlockNote | [`updateBlock/updateBlock.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/blockManipulation/commands/updateBlock/updateBlock.ts) | Changing a block's type while keeping its ID, with content converted or dropped by content kind. |
| BlockNote | [`nestBlock/nestBlock.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/blockManipulation/commands/nestBlock/nestBlock.ts) | Indent and outdent as nest and unnest of blocks. |
| Lexical | [`src/LexicalTabIndentationPlugin.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/LexicalTabIndentationPlugin.tsx) | Tab indents a block unless the selection is where a tab character belongs; a size limit on indentation. |
| Tiptap | [`commands/newlineInCode.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/commands/newlineInCode.ts) | Code blocks get their own newline and exit commands. |
| Zed | [`src/editor.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/editor.rs) | Tab in code: indent the selection, or insert to the next tab stop at a caret. |

## Typography and automatic links (TXT-26, TXT-27)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/rules.ts`](https://github.com/ProseMirror/prosemirror-inputrules/blob/master/src/rules.ts) | Smart quotes, dashes and ellipsis as input rules. |
| Tiptap | [`src/typography.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-typography/src/typography.ts) | A fuller typography rule set, each rule switchable. |
| Tiptap | [`helpers/autolink.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-link/src/helpers/autolink.ts) | Link detection after a word is finished, run on the changed ranges only. |
| Lexical | [`src/LexicalAutoLinkExtension.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-link/src/LexicalAutoLinkExtension.ts) | Automatic links kept as a separate node type so they can be undone and unlinked alone. |

## Collaboration under text edits

| Project | Source | What to take from it |
|---|---|---|
| Loro | [`richtext/richtext_state.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/container/richtext/richtext_state.rs) | Rich text state: text and style anchors in one sequence, with index conversion between bytes, Unicode and UTF-16. |
| Yrs | [`types/text.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/types/text.rs) | Text insert and remove with formatting attributes and index encodings chosen per document. |
| Yjs | [`src/sync-plugin.js`](https://github.com/yjs/y-prosemirror/blob/master/src/sync-plugin.js) | Binding a structured editor to replicated types: a split is new structure, not text copied across, which is why concurrent splits can duplicate. |
| Automerge | [`src/pmToAm.ts`](https://github.com/automerge/automerge-prosemirror/blob/main/src/pmToAm.ts) | Splits as a block marker inserted in one text sequence, so a concurrent split and typing merge without loss. |
