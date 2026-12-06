# References: Embeds and inline atoms

How the best editors build what [features/embeds-and-atoms.md](../features/embeds-and-atoms.md) lists. Links are to each project's default branch as of 2026-12-06.

## Inline atoms (EMB-01 to EMB-07)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/schema.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/schema.ts) | `atom` and `inline` on a node spec: a leaf that counts as one position and is selected whole. |
| ProseMirror | [`src/viewdesc.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/viewdesc.ts) | Node views: who owns the drawing of a node, and how the caret is kept out of it. |
| Lexical | [`LexicalDecoratorNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/nodes/LexicalDecoratorNode.ts) | A decorator node hands drawing to the framework; inline or block is a method on the node. |
| Slate | [`editable-voids.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/editable-voids.tsx), [`inlines.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/inlines.tsx) | Void elements, and the caret positions needed on both sides of an inline void. |
| BlockNote | [`inlineContent/createSpec.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/schema/inlineContent/createSpec.ts) | Custom inline content declared as a type with props and "styled" or "none" content. |
| BlockNote | [`InlineContentBoundaryEdit.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/InlineContentBoundaryEdit/InlineContentBoundaryEdit.ts) | Editing at the boundary of inline content. |
| Yrs | [`types/text.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/types/text.rs) | Embeds inside replicated text as single-length items with a value. |
| Automerge | [`iter/spans.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/iter/spans.rs) | Objects placed in a text sequence, read back as spans between runs of text. |
| Loro | [`richtext_state.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/container/richtext/richtext_state.rs) | Text with style anchors: why an atom there is a character under a mark, which is our store design. |
| Zed | [`inlay_map.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/display_map/inlay_map.rs) | Inline elements that are not buffer text, as a display layer with its own coordinates. |

## Mentions, page links, dates, emoji and typeahead (EMB-08 to EMB-13)

| Project | Source | What to take from it |
|---|---|---|
| Tiptap | [`suggestion.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/suggestion/src/suggestion.ts), [`findSuggestionMatch.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/suggestion/src/findSuggestionMatch.ts) | One typeahead engine for every trigger: match rules (start of word, allowed prefixes, spaces in the query), and a lifecycle of start, update, key, exit. |
| Tiptap | [`mention.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-mention/src/mention.ts) | A mention as an inline atom with an ID and a label; Backspace turning it back into the trigger text. |
| Tiptap | [`emoji.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-emoji/src/emoji.ts) | `:` typeahead and shortcode input rules. |
| Lexical | [`LexicalTypeaheadMenuPlugin.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/LexicalTypeaheadMenuPlugin.tsx) | The trigger match function and menu anchoring at the caret. |
| Lexical | [`MentionsExtension`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/MentionsExtension/index.tsx), [`MentionNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/nodes/MentionNode.ts) | An async lookup with a cache, and a mention as a text entity. |
| Lexical | [`DateTimeNode.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/nodes/DateTimeNode/DateTimeNode.tsx) | A date as an inline decorator with a picker. |
| Slate | [`mentions.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/mentions.tsx) | The smallest working mention picker. |
| BlockNote | [`SuggestionMenu.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/SuggestionMenu/SuggestionMenu.ts) | One menu extension for any trigger character, with the query kept as a decoration, not as document text. |
| Zed | [`mention_set.rs`](https://github.com/zed-industries/zed/blob/main/crates/agent_ui/src/mention_set.rs), [`completions.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/completions.rs) | Mentions in a GPU editor: a completion menu at the caret and a folded range drawn as a chip. |

## Images, files and the host (EMB-14 to EMB-23, EMB-34, EMB-35)

| Project | Source | What to take from it |
|---|---|---|
| BlockNote | [`Image/block.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/blocks/Image/block.ts), [`File/block.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/blocks/File/block.ts) | File-like blocks sharing props: URL, name, caption, preview width. |
| BlockNote | [`FilePanel.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/FilePanel/FilePanel.ts), [`createAddFileButton.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/blocks/File/helpers/render/createAddFileButton.ts) | The empty state: a block that asks for a file, and the panel that takes an upload or an address. |
| BlockNote | [`handleFileInsertion.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/clipboard/fromClipboard/handleFileInsertion.ts), [`fileDropExtension.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/clipboard/fromClipboard/fileDropExtension.ts) | Paste and drop of files: insert a placeholder block first, upload through a host callback, then set the URL. |
| BlockNote | [`createResizableFileBlockWrapper.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/blocks/File/helpers/render/createResizableFileBlockWrapper.ts) | Resize handles; width as view state during the drag. |
| Tiptap | [`image.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-image/src/image.ts), [`FileHandlePlugin.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-file-handler/src/FileHandlePlugin.ts) | Image attributes; a file handler that only reports files and positions to the host. |
| Lexical | [`ImageNode.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/nodes/ImageNode.tsx), [`ImagesExtension`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/ImagesExtension/index.tsx) | An image with a caption that is a nested editor; drag to move. |
| Lexical | [`DragDropPasteExtension`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/DragDropPasteExtension/index.ts), [`LexicalNestedComposer.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/LexicalNestedComposer.tsx) | Dropped files by type; nested editors and what they cost. |
| Lexical | [`LexicalAutoEmbedPlugin.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/LexicalAutoEmbedPlugin.tsx), [`AutoEmbedPlugin`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/AutoEmbedPlugin/index.tsx) | A pasted address offers an embed, with a menu to keep it as a link. |
| Tiptap | [`youtube.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-youtube/src/youtube.ts) | An embed block whose address is validated against a pattern. |
| Slate | [`images.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/images.tsx), [`embeds.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/embeds.tsx) | Void blocks for images and embeds; insert on paste and drop. |
| Zed | [`img.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/elements/img.rs) | Image elements with async loading and a fallback in the UI framework. |
| Floem | [`dropped_file.rs`](https://github.com/lapce/floem/blob/main/src/event/dropped_file.rs) | Dropped-file events in a Rust UI toolkit. |

## Equations (EMB-11, EMB-24)

| Project | Source | What to take from it |
|---|---|---|
| Tiptap | [`InlineMath.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-mathematics/src/extensions/InlineMath.ts), [`BlockMath.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-mathematics/src/extensions/BlockMath.ts) | Source kept as an attribute; `$...$` and `$$...$$` rules. |
| Lexical | [`EquationNode.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/nodes/EquationNode.tsx), [`EquationsExtension`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/EquationsExtension/index.tsx) | One node for inline and block; click to edit the source in place. |
| BlockNote | [`SourceBlockWithPreview.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/SourceBlockWithPreview/SourceBlockWithPreview.ts), [`SourceInlineContentWithPreview.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/SourceInlineContentWithPreview/SourceInlineContentWithPreview.ts) | A general "source with preview" pattern for blocks and inline content. |

## Columns and embedded engines (EMB-25 to EMB-32)

| Project | Source | What to take from it |
|---|---|---|
| BlockNote | [`Columns/index.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/xl-multi-column/src/blocks/Columns/index.ts), [`ColumnResizeExtension.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/xl-multi-column/src/extensions/ColumnResize/ColumnResizeExtension.ts) | A column list holding columns holding blocks; widths as ratios; resize. |
| BlockNote | [`multiColumnDropCursor.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/xl-multi-column/src/extensions/DropCursor/multiColumnDropCursor.ts), [`fixLayoutBlock.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/blockManipulation/layoutBlocks/fixLayoutBlock.ts) | Dropping at a block's side makes columns; removing a column list left with one column. |
| Lexical | [`LayoutContainerNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/nodes/LayoutContainerNode.ts), [`LayoutExtension.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/LayoutExtension/LayoutExtension.tsx) | Layout as a container with a template, and the selection rules at its edges. |
| Lexical | [`LexicalDecoratorBlockNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/LexicalDecoratorBlockNode.ts), [`LexicalBlockWithAlignableContents.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/LexicalBlockWithAlignableContents.tsx) | A block that hosts a foreign component: selection halo, Backspace, alignment. |
| Lexical | [`PollNode.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/nodes/PollNode.tsx) | An interactive block whose state is node data, the shape of a props-only third-party block. |
| Lexical | [`CollabDecoratorNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-yjs/src/CollabDecoratorNode.ts) | Syncing a decorator's data as a replicated map. |
| Tiptap | [`NodeView.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/NodeView.ts) | The node-view contract: stop events, ignore mutations, selected state. |
| Zed | [`block_map.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/display_map/block_map.rs) | Custom blocks that host arbitrary elements between lines of a virtualized GPU editor, with heights fed back into layout. |
| Zed | [`list.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/elements/list.rs) | The variable-height list an embed row sits in. |
| Yrs | [`types/weak.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/types/weak.rs) | Weak links to other parts of a replicated document, for references to content kept elsewhere. |
