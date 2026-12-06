# References: Standard blocks

How the best editors build what [features/blocks.md](../features/blocks.md) lists. Links are to each project's default branch as of 2026-12-06.

## Block model, schema and IDs (BLK-01, BLK-37 to BLK-42)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/schema.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/schema.ts), [`src/content.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/content.ts) | Node types declare content expressions; a compiled matcher answers "may this child go here". |
| ProseMirror | [`src/node.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/node.ts) | Immutable nodes; `check` validates a whole tree against the schema. |
| Lexical | [`LexicalNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalNode.ts), [`LexicalElementNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/nodes/LexicalElementNode.ts) | Node classes with keys local to a session; why keys that are not persistent force a separate ID plugin. |
| Lexical | [`LexicalNormalization.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalNormalization.ts) | Normalization that runs inside the update, before listeners see the state. |
| Slate | [`normalize-node.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/core/normalize-node.ts) | Built-in constraints and the dirty-path loop that reaches a fixed point. |
| Slate | [`forced-layout.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/forced-layout.tsx) | A custom normalizer that forces the document's shape. |
| BlockNote | [`BlockContainer.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/pm-nodes/BlockContainer.ts), [`BlockGroup.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/pm-nodes/BlockGroup.ts) | Every block is a container with content and a group of children: nesting without list containers, as ours. |
| BlockNote | [`blocks/createSpec.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/schema/blocks/createSpec.ts), [`propTypes.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/schema/propTypes.ts), [`defaultProps.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/blocks/defaultProps.ts) | A block spec as type, typed props with defaults and content kind. |
| BlockNote | [`UniqueID.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/tiptap-extensions/UniqueID/UniqueID.ts) | IDs assigned in a transaction filter; the duplicate-ID problem after paste and split. |
| Tiptap | [`unique-id.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-unique-id/src/unique-id.ts), [`findDuplicates.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-unique-id/src/helpers/findDuplicates.ts) | Which side keeps the ID on a split, and collaboration guards. |
| BlockNote | [`SchemaMigration.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/yjs/extensions/schemaMigration/SchemaMigration.ts) | Migrating props inside a replicated document, and why it must not produce edits on every open. |
| Loro | [`tree_state.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/state/tree_state.rs), [`diff_calc/tree.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/diff_calc/tree.rs) | A movable tree with stable node IDs and cycle-safe concurrent moves. |
| Loro | [`fractional_index/src/lib.rs`](https://github.com/loro-dev/loro/blob/main/crates/fractional_index/src/lib.rs) | Sibling order by fractional index. |
| Yrs | [`types/xml.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/types/xml.rs) | A replicated element tree without a move operation, for contrast. |

## Paragraph, heading, quote, divider (BLK-02 to BLK-11)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/commands.ts`](https://github.com/ProseMirror/prosemirror-commands/blob/master/src/commands.ts) | `splitBlock` picks the type after a split from the schema; `liftEmptyBlock`; `setBlockType`. |
| ProseMirror | [`src/gapcursor.ts`](https://github.com/ProseMirror/prosemirror-gapcursor/blob/master/src/gapcursor.ts) | A caret position between blocks that hold no text. |
| Lexical | [`lexical-rich-text/src/index.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-rich-text/src/index.ts) | Heading and quote nodes; `insertNewAfter` decides what Enter makes. |
| Lexical | [`LexicalHorizontalRuleNode.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/LexicalHorizontalRuleNode.tsx) | A divider as a decorator node selected as a whole. |
| Tiptap | [`heading.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-heading/src/heading.ts), [`horizontal-rule.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-horizontal-rule/src/horizontal-rule.ts), [`handleBackspace.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-blockquote/src/handleBackspace.ts) | Level as an attribute; where the caret goes after a rule is inserted; Backspace at a quote's start. |
| Tiptap | [`trailing-node.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extensions/src/trailing-node/trailing-node.ts) | Keeping a text block at the document's end. |
| BlockNote | [`Heading/block.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/blocks/Heading/block.ts), [`Quote/block.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/blocks/Quote/block.ts), [`Divider/block.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/blocks/Divider/block.ts), [`TrailingNode.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/TrailingNode/TrailingNode.ts) | The standard set as specs; a toggleable heading as a prop. |
| BlockNote | [`NodeSelectionKeyboard.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/NodeSelectionKeyboard/NodeSelectionKeyboard.ts) | Keys while a block with no text is selected. |

## Code block (BLK-12 to BLK-18)

| Project | Source | What to take from it |
|---|---|---|
| Tiptap | [`code-block.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-code-block/src/code-block.ts) | Exit on a third Enter and on Down at the end; Tab handling; language from the fence. |
| Tiptap | [`lowlight-plugin.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-code-block-lowlight/src/lowlight-plugin.ts) | Coloring as decorations recomputed only for changed code blocks. |
| Lexical | [`CodeNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-code-core/src/CodeNode.ts), [`CodeIndentation.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-code-core/src/CodeIndentation.ts), [`CodeHighlighterPrism.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-code-prism/src/CodeHighlighterPrism.ts) | Tab and Shift-Tab over selected lines; tokens kept out of the saved form. |
| Lexical | [`CodeActionMenuPlugin`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/CodeActionMenuPlugin/index.tsx) | Hover actions: language and copy. |
| BlockNote | [`Code/block.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/blocks/Code/block.ts), [`CodeKeyboardShortcutsExtension.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/blocks/Code/helpers/extensions/CodeKeyboardShortcutsExtension.ts), [`SyntaxHighlighting.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/SyntaxHighlighting/SyntaxHighlighting.ts) | Language list as configuration; keys inside code. |
| Slate | [`code-highlighting.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/code-highlighting.tsx) | Coloring through decorations over one line per element. |
| Zed | [`syntax_map.rs`](https://github.com/zed-industries/zed/blob/main/crates/language/src/syntax_map.rs) | Incremental syntax trees with injected languages, edited in step with the text. |
| Lapce | [`syntax/highlight.rs`](https://github.com/lapce/lapce/blob/master/lapce-core/src/syntax/highlight.rs), [`syntax/edit.rs`](https://github.com/lapce/lapce/blob/master/lapce-core/src/syntax/edit.rs) | Highlight configuration per language and re-parse on an edit. |
| cosmic-text | [`edit/syntect.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/edit/syntect.rs) | A highlighting editor wrapper that caches parse state per line. |

## Callout, toggle, table of contents (BLK-19 to BLK-29)

| Project | Source | What to take from it |
|---|---|---|
| Tiptap | [`details.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-details/src/details.ts), [`isNodeVisible.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-details/src/helpers/isNodeVisible.ts), [`findClosestVisibleNode.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-details/src/helpers/findClosestVisibleNode.ts) | Open state persisted or not as an option; moving a selection out of hidden content. |
| Lexical | [`CollapsibleContainerNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/CollapsibleExtension/CollapsibleContainerNode.ts), [`CollapsibleUtils.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/CollapsibleExtension/CollapsibleUtils.ts) | Title and content as two child nodes; arrow keys at the edges. |
| BlockNote | [`ToggleListItem/block.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/blocks/ListItem/ToggleListItem/block.ts), [`createToggleFrame.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/blocks/ToggleWrapper/createToggleFrame.ts) | A toggle whose children are ordinary nested blocks; state kept in the view. |
| Zed | [`fold_map.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/display_map/fold_map.rs), [`crease_map.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/display_map/crease_map.rs) | Folds as a display layer over an unchanged buffer, with anchors that survive edits. |
| Tiptap | [`tableOfContents.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-table-of-contents/src/tableOfContents.ts), [`plugin.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-table-of-contents/src/plugin.ts) | Outline derived on change, with active and scrolled-past state. |
| Lexical | [`LexicalTableOfContentsPlugin.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/LexicalTableOfContentsPlugin.tsx) | Outline kept current from heading mutations only, not a full walk. |
| Zed | [`markdown.rs`](https://github.com/zed-industries/zed/blob/main/crates/markdown/src/markdown.rs) | Drawing headings, quotes, rules and code in a GPU element tree. |

## Convert, duplicate, move, placeholder, tunes (BLK-30 to BLK-36, BLK-43)

| Project | Source | What to take from it |
|---|---|---|
| Tiptap | [`setNode.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/commands/setNode.ts), [`toggleNode.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/commands/toggleNode.ts), [`clearNodes.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/commands/clearNodes.ts) | Changing type while keeping attributes the new type also has. |
| BlockNote | [`updateBlock.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/blockManipulation/commands/updateBlock/updateBlock.ts), [`moveBlocks.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/blockManipulation/commands/moveBlocks/moveBlocks.ts) | Converting between content kinds, and moving a multi-block selection up and down. |
| BlockNote | [`defaultBlockTypeItems.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/blocks/defaultBlockTypeItems.ts) | The turn-into list as data. |
| BlockNote | [`Placeholder.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/Placeholder/Placeholder.ts), [`PreviousBlockType.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/PreviousBlockType/PreviousBlockType.ts) | Placeholder per block type; animating a type change. |
| Tiptap | [`PlaceholderPlugin.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extensions/src/placeholder/plugins/PlaceholderPlugin.ts) | Placeholder as a decoration, never document content. |
| Slate | [`custom-placeholder.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/custom-placeholder.tsx) | A placeholder drawn by the host. |
| Tiptap | [`text-align.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-text-align/src/text-align.ts) | A cross-cutting attribute added to several node types at once: the shape of a tune. |
| BlockNote | [`TextAlignmentExtension.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/tiptap-extensions/TextAlignment/TextAlignmentExtension.ts) | Alignment and background as default props on every block. |
