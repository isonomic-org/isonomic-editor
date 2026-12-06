# References: Clipboard and paste

How the best editors build what [features/clipboard-and-paste.md](../features/clipboard-and-paste.md) lists. Links are to each project's default branch as of 2026-12-06.

## Copy and cut: what goes on the clipboard (CLP-01 to CLP-07, CLP-25)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/clipboard.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/clipboard.ts) | Serializes the selected slice to HTML and plain text, and records how open the slice is at each end in an attribute on the first element, so a paste in the same editor rebuilds the exact slice. Our typed payload plays that role |
| ProseMirror | [`src/input.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/input.ts) | The copy, cut and paste event handlers: cut is copy plus delete in one transaction; the fallback path when the event carries no clipboard data |
| Lexical | [`packages/lexical-clipboard/src/clipboard.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-clipboard/src/clipboard.ts) | Writes three flavors at once: its own JSON, HTML and plain text. Paste prefers the JSON flavor, then HTML, then text. The same order as ours |
| Slate | [`packages/slate-dom/src/plugin/with-dom.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate-dom/src/plugin/with-dom.ts) | Encodes the fragment and hides it in an HTML attribute beside the visible HTML, since browsers allow no custom flavor everywhere. Shows the cost of having no custom flavor, which is our case until R5 |
| Slate | [`packages/slate/src/core/get-fragment.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/core/get-fragment.ts) | How the copied fragment is cut from the selection |
| BlockNote | [`packages/core/src/api/clipboard/toClipboard/copyExtension.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/clipboard/toClipboard/copyExtension.ts) | A block editor's copy: an internal HTML flavor that keeps block structure, an external HTML flavor cleaned for other apps, and Markdown as the plain text. Also how a selection inside a table copies |
| BlockNote | [`packages/core/src/api/exporters/html/externalHTMLExporter.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/exporters/html/externalHTMLExporter.ts) | The clean HTML written for other apps: flat block structure turned back into nested lists |
| Tiptap | [`packages/core/src/extensions/clipboardTextSerializer.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/extensions/clipboardTextSerializer.ts) | Lets each node say how it reads as plain text on copy |
| Zed | [`crates/editor/src/clipboard.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/clipboard.rs) | Copy and cut in the same UI framework we use: text plus metadata attached to the clipboard entry (which selections were whole lines), read back on paste. The metadata slot is the one our payload rides in |
| Zed | [`crates/gpui/src/platform.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/platform.rs) | The clipboard item type: entries of text with metadata, images and paths. Shows there is no HTML flavor, which is request R5 |
| Lapce / Floem | [`examples/widget-gallery/src/clipboard.rs`](https://github.com/lapce/floem/blob/main/examples/widget-gallery/src/clipboard.rs) | The smallest clipboard use in another Rust toolkit: text only |

## Paste: reading, fitting and inserting (CLP-08 to CLP-15, CLP-21, CLP-22)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/clipboard.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/clipboard.ts) | `parseFromClipboard`: read HTML or text, restore the slice's open ends, and close or normalize it so it fits the context it lands in |
| ProseMirror | [`src/replace.ts`](https://github.com/ProseMirror/prosemirror-transform/blob/master/src/replace.ts) | The fitting algorithm: places an open slice into a gap, joining the first and last pasted blocks with the text on each side. This is CLP-21, the piece we lack |
| ProseMirror | [`src/replace.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/replace.ts) | The slice type itself, with open depth at both ends |
| Lexical | [`packages/lexical-clipboard/src/clipboard.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-clipboard/src/clipboard.ts) | Inserting pasted nodes at a range selection, and the separate plain text path that splits on new lines and tabs |
| Lexical | [`packages/lexical-clipboard/src/ClipboardImportExtension.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-clipboard/src/ClipboardImportExtension.ts) | Paste importers registered as an extension point |
| Slate | [`packages/slate/src/transforms-text/insert-fragment.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/transforms-text/insert-fragment.ts) | Insert a fragment at a point: which leading and trailing blocks merge into the surrounding text and which stay whole |
| Tiptap | [`packages/core/src/PasteRule.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/PasteRule.ts) | Paste rules: patterns run over pasted text (a web address becomes a link) as a named extension point, separate from input rules |
| Tiptap | [`packages/core/src/extensions/paste.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/extensions/paste.ts) | A paste event hook for hosts |
| BlockNote | [`packages/core/src/api/clipboard/fromClipboard/pasteExtension.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/clipboard/fromClipboard/pasteExtension.ts) | The order of flavors a block editor tries, and pasting into a code block as plain text |
| BlockNote | [`packages/core/src/api/clipboard/fromClipboard/acceptedMIMETypes.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/clipboard/fromClipboard/acceptedMIMETypes.ts) | The list of flavors accepted, in order |
| BlockNote | [`packages/core/src/api/parsers/markdown/detectMarkdown.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/parsers/markdown/detectMarkdown.ts) | Deciding whether pasted plain text is Markdown before parsing it as such. We parse always; this is the alternative |
| BlockNote | [`packages/core/src/editor/transformPasted.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/editor/transformPasted.ts) | Reshaping pasted content into legal block structure before insertion, the counterpart of our `restrict_fragment` and normalization |
| BlockNote | [`packages/core/src/api/clipboard/fromClipboard/handleVSCodePaste.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/clipboard/fromClipboard/handleVSCodePaste.ts) | A paste from a code editor becomes a code block with its language |
| Zed | [`crates/editor/src/clipboard.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/clipboard.rs) | Paste with metadata in our framework, as one transaction; the fallback when the metadata does not match the text |

## Links, HTML from other apps (CLP-23 to CLP-26)

| Project | Source | What to take from it |
|---|---|---|
| Tiptap | [`packages/extension-link/src/helpers/pasteHandler.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-link/src/helpers/pasteHandler.ts) | A pasted web address over a selection links the selection instead of replacing it (CLP-23) |
| Tiptap | [`packages/extension-link/src/helpers/autolink.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-link/src/helpers/autolink.ts) | Turning a typed or pasted address into a link, with the allowed schemes checked (CLP-24) |
| BlockNote | [`packages/core/src/extensions/tiptap-extensions/Link/helpers/pasteHandler.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/tiptap-extensions/Link/helpers/pasteHandler.ts) | The same in a block editor |
| ProseMirror | [`src/from_dom.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/from_dom.ts) | The HTML reader: parse rules per node and mark, white space handling, unknown elements unwrapped rather than dropped. The model for our allow-list reader |
| Lexical | [`packages/lexical-html/src/import/coreImportRules.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-html/src/import/coreImportRules.ts) | Import rules as data, one per element |
| Lexical | [`packages/lexical-list/src/WordListImportExtension.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-list/src/WordListImportExtension.ts) | Lists pasted from a word processor arrive as styled paragraphs; this rebuilds them |
| BlockNote | [`packages/core/src/api/clipboard/fromClipboard/normalizeOfficeHTML.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/clipboard/fromClipboard/normalizeOfficeHTML.ts) | Cleaning office suite HTML before it is parsed |
| BlockNote | [`packages/core/src/api/clipboard/fromClipboard/normalizeSpreadsheetHTML.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/clipboard/fromClipboard/normalizeSpreadsheetHTML.ts) | Cleaning spreadsheet HTML so cells become a table |
| BlockNote | [`packages/core/src/api/parsers/html/util/nestedLists.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/parsers/html/util/nestedLists.ts) | Turning nested list markup into a tree of blocks with children, which is our model too |
| Slate | [`site/examples/ts/paste-html.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/paste-html.tsx) | A compact allow-list HTML reader: a table from tag to block or mark, everything else read for its text |

## Images, files, tables (CLP-27 to CLP-29)

| Project | Source | What to take from it |
|---|---|---|
| Tiptap | [`packages/extension-file-handler/src/FileHandlePlugin.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-file-handler/src/FileHandlePlugin.ts) | Pasted and dropped files handed to host callbacks with the position, never stored by the editor. The shape of our `Host::store_file` |
| BlockNote | [`packages/core/src/api/clipboard/fromClipboard/handleFileInsertion.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/clipboard/fromClipboard/handleFileInsertion.ts) | Insert a placeholder block at once, upload through the host, then fill the block's props when the upload ends |
| BlockNote | [`packages/core/src/api/clipboard/fromClipboard/fileDropExtension.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/clipboard/fromClipboard/fileDropExtension.ts) | Files dropped from outside take the same path as pasted ones |
| Lexical | [`packages/lexical-playground/src/plugins/DragDropPasteExtension/index.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/DragDropPasteExtension/index.ts) | Pasted and dropped image files filtered by type and inserted as image nodes |
| ProseMirror | [`src/copypaste.ts`](https://github.com/ProseMirror/prosemirror-tables/blob/master/src/copypaste.ts) | Copying a cell range as a small table and pasting one into a cell range: clipping, growing the table, repeating the pasted cells to fill the target |
| Lexical | [`packages/lexical-table/src/LexicalTableSelectionHelpers.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-table/src/LexicalTableSelectionHelpers.ts) | Copy and paste with a table cell selection |

## Fresh identifiers on paste (CLP-08)

| Project | Source | What to take from it |
|---|---|---|
| Tiptap | [`packages/extension-unique-id/src/unique-id.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-unique-id/src/unique-id.ts) | Block identifiers repaired after the fact: a pass after each transaction finds duplicates made by paste and gives new ones. We give fresh IDs at insertion, so no repair pass is needed |
| Tiptap | [`packages/extension-unique-id/src/helpers/findDuplicates.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-unique-id/src/helpers/findDuplicates.ts) | The duplicate scan itself |
| BlockNote | [`packages/core/src/extensions/tiptap-extensions/UniqueID/UniqueID.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/tiptap-extensions/UniqueID/UniqueID.ts) | The same approach in a block editor, including the collaboration case where two peers must not both repair |
