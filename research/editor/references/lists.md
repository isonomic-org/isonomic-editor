# References: Lists

How the best editors build what [features/lists.md](../features/lists.md) lists. Links are to each project's default branch as of 2026-12-06.

## List model (LST-01 to LST-06, LST-27)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/schema-list.ts`](https://github.com/ProseMirror/prosemirror-schema-list/blob/master/src/schema-list.ts) | The classic model: a list node wrapping item nodes. Shows the cost of wrappers: split, lift and sink each need special commands. |
| Lexical | [`LexicalListNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-list/src/LexicalListNode.ts), [`LexicalListItemNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-list/src/LexicalListItemNode.ts) | List and item nodes; `start` on the list; an item's value recomputed from siblings. |
| BlockNote | [`BulletListItem/block.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/blocks/ListItem/BulletListItem/block.ts), [`NumberedListItem/block.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/blocks/ListItem/NumberedListItem/block.ts), [`CheckListItem/block.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/blocks/ListItem/CheckListItem/block.ts) | Items as blocks with no container: our model. |
| BlockNote | [`IndexingPlugin.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/blocks/ListItem/NumberedListItem/IndexingPlugin.ts) | Numbers computed from neighbors as decorations, with a `start` prop on the first item of a run. |
| Tiptap | [`ordered-list.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-list/src/ordered-list/ordered-list.ts), [`bullet-list.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-list/src/bullet-list/bullet-list.ts), [`list-item.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-list/src/item/list-item.ts) | `start` and list type as attributes; joining adjacent lists. |
| Tiptap | [`roman.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-list/src/ordered-list/roman.ts) | Number styles other than decimal. |
| Slate | [`check-lists.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/check-lists.tsx) | A flat check-list element with a checkbox drawn outside the editable text. |
| Loro | [`tree_state.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/state/tree_state.rs), [`handler/tree.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/handler/tree.rs) | Nesting as a movable tree: indent and outdent are moves that keep the node's ID. |

## To-do interaction (LST-07 to LST-09)

| Project | Source | What to take from it |
|---|---|---|
| Lexical | [`checkList.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-list/src/checkList.ts), [`LexicalCheckListPlugin.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/LexicalCheckListPlugin.tsx) | Click hit-testing on the marker area; Space toggles when the item is focused; arrow keys between items. |
| Tiptap | [`task-item.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-list/src/task-item/task-item.ts), [`task-list.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-list/src/task-list/task-list.ts) | A key to toggle; a read-only editor that may still allow ticking through a callback. |
| BlockNote | [`ListAccessibility.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/ListAccessibility/ListAccessibility.ts) | Roles and positions for list items when the tree is flat. |

## Enter, Backspace, Tab (LST-13 to LST-26)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/schema-list.ts`](https://github.com/ProseMirror/prosemirror-schema-list/blob/master/src/schema-list.ts) | `splitListItem`, `liftListItem`, `sinkListItem`: the reference behavior for Enter, Shift-Tab and Tab. On lift, following siblings become children. |
| ProseMirror | [`src/commands.ts`](https://github.com/ProseMirror/prosemirror-commands/blob/master/src/commands.ts) | `liftEmptyBlock` and `joinBackward`, chained for Enter and Backspace. |
| Tiptap | [`splitListItem.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/commands/splitListItem.ts), [`sinkListItem.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/commands/sinkListItem.ts), [`liftListItem.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/commands/liftListItem.ts), [`toggleList.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/commands/toggleList.ts) | Attributes carried to the new item on split (and which are reset, such as checked). |
| Tiptap | [`handleBackspace.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-list/src/keymap/listHelpers/handleBackspace.ts), [`handleDelete.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-list/src/keymap/listHelpers/handleDelete.ts), [`handleTab.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-list/src/keymap/listHelpers/handleTab.ts) | The many edge cases of Backspace and Delete between items of different depth. |
| Tiptap | [`hoistBranchingNestedList.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-list/src/helpers/hoistBranchingNestedList.ts) | What happens to a deleted item's nested list. |
| Lexical | [`formatList.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-list/src/formatList.ts) | Indent and outdent with wrapper lists, and merging of sibling lists after each. |
| Lexical | [`LexicalTabIndentationPlugin.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/LexicalTabIndentationPlugin.tsx) | Tab as indent with a maximum depth, and when Tab should instead insert a tab or leave the editor. |
| BlockNote | [`nestBlock.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/blockManipulation/commands/nestBlock/nestBlock.ts) | Nest and unnest for any block, not only list items. |
| BlockNote | [`splitBlock.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/blockManipulation/commands/splitBlock/splitBlock.ts), [`mergeBlocks.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/blockManipulation/commands/mergeBlocks/mergeBlocks.ts) | Which props a split keeps; merging a block into the one before it with its children. |
| BlockNote | [`KeyboardShortcutsExtension.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/tiptap-extensions/KeyboardShortcuts/KeyboardShortcutsExtension.ts) | The whole Enter, Backspace, Delete and Tab chain for a flat block tree in one file. |
| Slate | [`lift-nodes.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/transforms-node/lift-nodes.ts), [`wrap-nodes.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/transforms-node/wrap-nodes.ts) | Lift splits the parent when the node is in the middle. |

## Input rules, paste and formats (LST-10 to LST-12, LST-29 to LST-31)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/rulebuilders.ts`](https://github.com/ProseMirror/prosemirror-inputrules/blob/master/src/rulebuilders.ts) | `wrappingInputRule` with a regular expression, so `7. ` sets the start. |
| Tiptap | [`wrappingInputRule.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/inputRules/wrappingInputRule.ts) | Joining the new list with the one before when a rule fires. |
| Lexical | [`MarkdownTransformers.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-markdown/src/MarkdownTransformers.ts) | List transformers for import, export and typing in one table. |
| Slate | [`markdown-shortcuts.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/markdown-shortcuts.tsx) | Prefix rules and Backspace undoing them. |
| BlockNote | [`nestedLists.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/parsers/html/util/nestedLists.ts) | Turning nested HTML lists into flat nested blocks on paste. |
| Lexical | [`WordListImportExtension.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-list/src/WordListImportExtension.ts) | Lists pasted from a word processor, which arrive as styled paragraphs. |
| ProseMirror | [`src/to_markdown.ts`](https://github.com/ProseMirror/prosemirror-markdown/blob/master/src/to_markdown.ts), [`src/from_markdown.ts`](https://github.com/ProseMirror/prosemirror-markdown/blob/master/src/from_markdown.ts) | Tight and loose lists; numbering on export. |
| Zed | [`parser.rs`](https://github.com/zed-industries/zed/blob/main/crates/markdown/src/parser.rs), [`markdown.rs`](https://github.com/zed-industries/zed/blob/main/crates/markdown/src/markdown.rs) | Parsing and drawing nested lists and task items in a GPU element tree. |

## Collaboration (LST-35)

| Project | Source | What to take from it |
|---|---|---|
| Loro | [`diff_calc/tree.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/diff_calc/tree.rs), [`undo/tree_revive.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/undo/tree_revive.rs) | Concurrent moves without cycles; undo of a delete reviving a subtree. |
| Loro | [`movable_list_state.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/state/movable_list_state.rs) | A list whose elements move without being deleted and re-inserted. |
| Yjs binding | [`sync-plugin.js`](https://github.com/yjs/y-prosemirror/blob/master/src/sync-plugin.js) | Without a move operation, an indent is a delete and an insert, and concurrent edits to the moved item are lost. The case to avoid. |
| BlockNote | [`persistentBlockGroups.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/y/extensions/persistentBlockGroups.ts) | Keeping child groups alive so concurrent nesting merges. |
