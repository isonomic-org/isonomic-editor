# References: Find and replace

How the best editors build what [features/find-and-replace.md](../features/find-and-replace.md) lists. Links are to each project's default branch as of 2026-12-06.

## The query and the search itself (FND-03 to FND-07, FND-29 to FND-35)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/query.ts`](https://github.com/ProseMirror/prosemirror-search/blob/main/src/query.ts) | A query value: search string, replacement, case sensitivity, literal or regular expression, whole word, and a filter callback. `findNext` and `findPrev` over text blocks, and the expansion of `$1` in replacements. The cleanest headless model of a query |
| ProseMirror | [`src/search.ts`](https://github.com/ProseMirror/prosemirror-search/blob/main/src/search.ts) | The plugin: the query and an optional range held in state, match decorations, and commands for next, previous, replace next, replace current, replace all |
| ProseMirror | [`src/node.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/node.ts) | `textBetween` with a replacement character for leaf nodes: how inline atoms appear in searched text (FND-34) |
| Lexical | [`packages/lexical-text/src/findTextIntersectionFromCharacters.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-text/src/findTextIntersectionFromCharacters.ts) | Mapping an offset in the flattened text back to a node and offset, which a search over runs needs |
| Lexical | [`packages/lexical-text/src/rootTextContent.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-text/src/rootTextContent.ts) | The document's text as one string |
| Slate | [`site/examples/ts/search-highlighting.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/search-highlighting.tsx) | Search as a decoration function per text node; shows the trap of matches that cross leaf boundaries |
| Zed | [`crates/search/src/buffer_search.rs`](https://github.com/zed-industries/zed/blob/main/crates/search/src/buffer_search.rs) | The search bar in our UI framework: options for case, whole word and regular expressions; search in selection; query history; the count; next and previous with wrap; replace and replace all; searching on a background task with the latest query winning |
| Zed | [`crates/search/src/buffer_search/registrar.rs`](https://github.com/zed-industries/zed/blob/main/crates/search/src/buffer_search/registrar.rs) | Registering the search actions on any view that can be searched, so one bar serves several kinds of content |
| Zed | [`crates/editor/src/items.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/items.rs) | The editor's side of that contract: find matches for a query, activate one, replace, report the active index |
| Zed | [`crates/rope/src/rope.rs`](https://github.com/zed-industries/zed/blob/main/crates/rope/src/rope.rs) | Chunked text a search can stream over without copying the document |
| Lapce | [`lapce-app/src/find.rs`](https://github.com/lapce/lapce/blob/master/lapce-app/src/find.rs) | Find state: case modes (including "smart" matching), whole words, regular expressions, and matches kept as regions updated per edited range (FND-28) |
| Floem | [`editor-core/src/word.rs`](https://github.com/lapce/floem/blob/main/editor-core/src/word.rs) | Word boundary classes for whole-word matching (FND-30) |

## Showing matches (FND-11 to FND-14, FND-37, FND-39)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/decoration.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/decoration.ts) | Inline decorations in a set that is mapped through each change, so matches need not all be found again after an edit |
| Lexical | [`packages/lexical-utils/src/markSelection.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-utils/src/markSelection.ts) | Painting ranges as overlays without touching the document |
| Slate | [`packages/slate-react/src/hooks/use-decorations.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate-react/src/hooks/use-decorations.ts) | Decorations recomputed only for the nodes that render |
| Slate | [`site/examples/ts/decorations-async.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/decorations-async.tsx) | Decorations that arrive later than the text they refer to: the same problem as a search off the main thread |
| Zed | [`crates/editor/src/display_map/custom_highlights.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/display_map/custom_highlights.rs) | Background and text highlights as a layer over the buffer keyed by owner, held as anchors so they survive edits |
| Zed | [`crates/editor/src/element.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/element.rs) | Painting highlight ranges for the visible rows only, and match markers in the scrollbar (FND-37) |
| Zed | [`crates/editor/src/scroll/autoscroll.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/scroll/autoscroll.rs) | Scrolling to the active match: centered, or only as far as needed |
| Zed | [`crates/editor/src/fold.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/fold.rs) | Unfolding a folded range when a match inside it is activated, as we open a collapsed toggle (FND-14) |
| Tiptap | [`packages/extension-details/src/helpers/findClosestVisibleNode.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-details/src/helpers/findClosestVisibleNode.ts) | Handling a selection that lands in hidden details content |

## Replace (FND-17 to FND-25, FND-36)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/search.ts`](https://github.com/ProseMirror/prosemirror-search/blob/main/src/search.ts) | Replace all builds one transaction and walks matches from the end to the start so earlier positions stay valid |
| ProseMirror | [`src/query.ts`](https://github.com/ProseMirror/prosemirror-search/blob/main/src/query.ts) | `getReplacements`: the replacement keeps marks and unreplaced content around captured groups |
| ProseMirror | [`src/map.ts`](https://github.com/ProseMirror/prosemirror-transform/blob/master/src/map.ts) | Position mapping, which lets a list of matches be carried through a batch of replacements |
| Slate | [`packages/slate/src/editor/range-ref.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/editor/range-ref.ts) | Range references that follow edits: one per match makes replace all safe in any order |
| Zed | [`crates/editor/src/items.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/items.rs) | Replace one and replace all as single transactions, with the regular expression's groups expanded |
| Zed | [`crates/multi_buffer/src/transaction.rs`](https://github.com/zed-industries/zed/blob/main/crates/multi_buffer/src/transaction.rs) | Grouping many edits as one undo step |
| Zed | [`crates/text/src/anchor.rs`](https://github.com/zed-industries/zed/blob/main/crates/text/src/anchor.rs) | Anchors: matches stored as anchor ranges stay right under local and remote edits |

## Search under collaboration (FND-15)

| Project | Source | What to take from it |
|---|---|---|
| Yjs | [`src/utils/RelativePosition.js`](https://github.com/yjs/yjs/blob/main/src/utils/RelativePosition.js) | Positions that survive concurrent edits; a match held this way never points at the wrong text |
| Yrs | [`yrs/src/sticky_index.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/sticky_index.rs) | The same in Rust, with a side (before or after) per end |
| Loro | [`crates/loro-internal/src/cursor.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/cursor.rs) | Stable cursors in the replication library our store uses; what `Store::anchor` wraps |
| BlockNote | [`packages/core/src/api/positionMapping.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/positionMapping.ts) | Tracking a position across transactions, local and remote, behind one call |
| Automerge | [`rust/automerge/src/cursor.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/cursor.rs) | Cursors addressed by operation ID |

## The bar: keys, focus, options (FND-01, FND-02, FND-16, FND-38)

| Project | Source | What to take from it |
|---|---|---|
| Zed | [`crates/search/src/buffer_search.rs`](https://github.com/zed-industries/zed/blob/main/crates/search/src/buffer_search.rs) | Seeding the query from the selection, focus moving between the query and replacement fields, dismissal returning focus to the editor, options shown as toggles with keys |
| Zed | [`crates/ui_input/src/input_field.rs`](https://github.com/zed-industries/zed/blob/main/crates/ui_input/src/input_field.rs) | The single-line field used for such bars |
| Zed | [`crates/gpui/src/keymap/context.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/keymap/context.rs) | Key contexts, so Enter means "next match" in the bar and "split block" in the text |
| Lapce | [`lapce-app/src/text_input.rs`](https://github.com/lapce/lapce/blob/master/lapce-app/src/text_input.rs) | A text input for a find bar in another Rust toolkit |
| Floem | [`src/views/text_input.rs`](https://github.com/lapce/floem/blob/main/src/views/text_input.rs) | The toolkit's own input view |
