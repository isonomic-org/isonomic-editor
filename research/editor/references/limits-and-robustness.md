# References: Limits, normalization and robustness

How the best editors build what [features/limits-and-robustness.md](../features/limits-and-robustness.md) lists. Links are to each project's default branch as of 2026-12-06.

## Normalization (LIM-10, LIM-16 to LIM-23)

| Project | Source | What to take from it |
|---|---|---|
| Slate | [`core/normalize-node.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/core/normalize-node.ts), [`editor/normalize.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/editor/normalize.ts) | The built-in constraints (merge equal neighbors, no empty text beside inlines, at least one child) and the loop over dirty paths with an iteration cap. |
| Slate | [`core/should-normalize.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/core/should-normalize.ts), [`core/update-dirty-paths.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/core/update-dirty-paths.ts) | Checking only what an operation dirtied, as our normalizer checks only touched blocks. |
| Slate | [`site/examples/ts/forced-layout.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/forced-layout.tsx) | A document-level rule (a title first, then a paragraph) written as a normalizer. |
| Lexical | [`LexicalNormalization.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalNormalization.ts), [`LexicalUpdates.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalUpdates.ts) | Text-node merging, and node transforms run until nothing is dirty, with a guard against endless loops. |
| ProseMirror | [`src/content.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/content.ts), [`src/replace.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/replace.ts) | The other school: an edit that would break the schema is impossible or is fitted first, so no repair pass exists. Works with one writer; does not survive a merge. |
| ProseMirror | [`src/fixtables.ts`](https://github.com/ProseMirror/prosemirror-tables/blob/master/src/fixtables.ts) | A repair pass for tables after any transaction: missing cells added, overlaps removed. The table rules we avoid by keying cells. |
| Tiptap | [`trailing-node/trailing-node.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extensions/src/trailing-node/trailing-node.ts) | "The last block is a text block" as an appended transaction. |
| BlockNote | [`extensions/TrailingNode/TrailingNode.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/TrailingNode/TrailingNode.ts), [`yjs/extensions/FixUpSchema.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/yjs/extensions/FixUpSchema.ts) | The same rule in a block editor, and a repair that must not fight with a collaborator's. |
| BlockNote | [`schema/blocks/validateChildren.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/schema/blocks/validateChildren.ts) | Checking which children a block type accepts. |
| y-prosemirror | [`src/sync-plugin.js`](https://github.com/yjs/y-prosemirror/blob/master/src/sync-plugin.js) | What happens when a merged document does not fit the schema: content is dropped. The outcome our "lift, never delete" rule is written against. |

## Limits (LIM-02 to LIM-15)

| Project | Source | What to take from it |
|---|---|---|
| Lexical | [`LexicalCharacterLimitPlugin.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/LexicalCharacterLimitPlugin.tsx) | A length limit that marks overflow instead of refusing input, and counts in UTF-8 or UTF-16. |
| Tiptap | [`character-count/character-count.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extensions/src/character-count/character-count.ts) | A hard limit enforced by filtering transactions, with a trim on paste. |
| Slate | [`site/examples/ts/huge-document.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/huge-document.tsx) | A stress document as a standing example, with chunked rendering. |
| Zed | [`rope/src/rope.rs`](https://github.com/zed-industries/zed/blob/main/crates/rope/src/rope.rs), [`editor/src/display_map/wrap_map.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/display_map/wrap_map.rs) | Handling very long lines and very large buffers by design rather than by limit; shows where a limit is the cheaper answer for a block editor. |
| cosmic-text | [`src/buffer.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/buffer.rs), [`src/shape_run_cache.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/shape_run_cache.rs) | Shaping and layout only for lines in view, with caches trimmed by age: degrading cost, not content. |
| Loro | [`loro-internal/src/configure.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/configure.rs) | The replication library's own settings (change merge interval, record timestamps) that bound history growth. |
| Automerge | [`error.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/error.rs) | Every load and apply failure as a typed error, none as a panic. |

## Hostile input: links, HTML, files (LIM-24, LIM-25)

| Project | Source | What to take from it |
|---|---|---|
| Tiptap | [`extension-link/src/link.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-link/src/link.ts), [`helpers/clickHandler.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-link/src/helpers/clickHandler.ts) | An allow-list of protocols checked both when a link is set and when it is opened. |
| BlockNote | [`LinkToolbar/protocols.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/LinkToolbar/protocols.ts) | The list itself, as data. |
| Lexical | [`lexical-playground/src/utils/url.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/utils/url.ts), [`LexicalLinkNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-link/src/LexicalLinkNode.ts) | URL sanitizing before a link node is made. |
| ProseMirror | [`src/from_dom.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/from_dom.ts), [`src/clipboard.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/clipboard.ts) | Pasted HTML is parsed through the schema's rules only, so unknown elements and attributes fall away: an allow-list by construction. |
| BlockNote | [`fromClipboard/acceptedMIMETypes.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/clipboard/fromClipboard/acceptedMIMETypes.ts), [`fromClipboard/handleFileInsertion.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/clipboard/fromClipboard/handleFileInsertion.ts) | Files reach the document only through an upload function the host supplies. Our `Host` rule. |

## Property tests and fuzzing (LIM-01, LIM-23, LIM-27 to LIM-31)

| Project | Source | What to take from it |
|---|---|---|
| Loro | [`fuzz_targets/all.rs`](https://github.com/loro-dev/loro/blob/main/crates/fuzz/fuzz/fuzz_targets/all.rs), [`fuzz_targets/gc_fuzz.rs`](https://github.com/loro-dev/loro/blob/main/crates/fuzz/fuzz/fuzz_targets/gc_fuzz.rs) | Fuzz targets that drive several replicas with random actions and syncs and assert equal state. The model for our convergence fuzz, one layer up. |
| Loro | [`examples/fuzz/fuzz_targets/json.rs`](https://github.com/loro-dev/loro/blob/main/crates/examples/fuzz/fuzz_targets/json.rs) | Fuzzing an import path with arbitrary bytes. |
| Automerge | [`fuzz/fuzz_targets/load.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/fuzz/fuzz_targets/load.rs) | A loader fuzz target, with past crashing inputs kept in the repository as regression fixtures. |
| Zed | [`editor_tests/property_test.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/editor_tests/property_test.rs), [`sum_tree/src/property_test.rs`](https://github.com/zed-industries/zed/blob/main/crates/sum_tree/src/property_test.rs) | Property tests of an editor and of its core tree against a simple reference model. |
| Zed | [`text/src/network.rs`](https://github.com/zed-industries/zed/blob/main/crates/text/src/network.rs) | Randomized delivery between replicas under a seed. |
| Zed | [`gpui/src/app/test_context.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/app/test_context.rs), [`gpui/src/platform/test/dispatcher.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/platform/test/dispatcher.rs) | A test platform with a deterministic executor and a fake clock: hermetic view tests, seeds that replay. |
| Yrs | [`yrs/src/test_utils.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/test_utils.rs) | A connector that shuffles updates between test replicas and a fuzz runner over action lists. |
| Lapce | [`editor-core/src/buffer/test.rs`](https://github.com/lapce/floem/blob/main/editor-core/src/buffer/test.rs) | Buffer edit tests kept beside the buffer. |
