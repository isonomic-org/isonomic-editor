# References: Formats

How the best editors build what [features/formats.md](../features/formats.md) lists. Links are to each project's default branch as of 2026-12-06.

## A structured document format (FMT-01 to FMT-08, FMT-27)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/node.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/node.ts) | `toJSON` and `fromJSON` on nodes: the document's JSON is defined by the model, checked against the schema on the way in |
| ProseMirror | [`src/schema.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/schema.ts) | Attributes with defaults and validation; a document that does not fit the schema is an error, not a crash |
| ProseMirror | [`src/content.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/content.ts) | Content expressions compiled to an automaton: the formal version of our child policies |
| Lexical | [`packages/lexical/src/LexicalEditorState.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalEditorState.ts) | The serialized editor state: every node writes `type` and `version` |
| Lexical | [`packages/lexical/src/LexicalSerializedExport.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalSerializedExport.ts) | Export of a node tree to its serialized form |
| Lexical | [`packages/lexical/src/LexicalNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalNode.ts) | `exportJSON` and `importJSON` per node class, the hook where a per-type version lives. Compare FMT-27 |
| Slate | [`packages/slate/src/interfaces/node.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/interfaces/node.ts) | The document is plain JSON with no wrapper at all: simplest to store, nothing to version. Shows what we gain by tagging the format |
| BlockNote | [`packages/core/src/schema/blocks/types.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/schema/blocks/types.ts) | A block JSON of `id`, `type`, `props`, `content`, `children`: the closest shape to ours in the JavaScript editors |
| BlockNote | [`packages/core/src/api/nodeConversions/nodeToBlock.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/nodeConversions/nodeToBlock.ts) | Converting the engine's tree to that block JSON |
| BlockNote | [`packages/core/src/api/nodeConversions/blockToNode.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/nodeConversions/blockToNode.ts) | And back, filling prop defaults |
| BlockNote | [`packages/core/src/yjs/extensions/schemaMigration/SchemaMigration.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/yjs/extensions/schemaMigration/SchemaMigration.ts) | Migrating stored props when a schema changes, under collaboration. It writes the migration back, which is the thing B4 forbids; read it for the hazards |
| BlockNote | [`packages/core/src/yjs/extensions/schemaMigration/migrationRules/moveColorAttributes.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/yjs/extensions/schemaMigration/migrationRules/moveColorAttributes.ts) | One real migration rule |

## Replicated snapshots and updates (FMT-09, FMT-10, FMT-31, FMT-32)

| Project | Source | What to take from it |
|---|---|---|
| Loro | [`crates/loro-internal/src/encoding.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/encoding.rs) | The export modes of the library our store uses: snapshot, updates since a version, shallow snapshot |
| Loro | [`crates/loro-internal/src/encoding/fast_snapshot.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/encoding/fast_snapshot.rs) | The snapshot layout that makes a cold open fast: state and history stored apart |
| Loro | [`crates/loro-internal/src/encoding/shallow_snapshot.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/encoding/shallow_snapshot.rs) | A snapshot with history trimmed at a version, which is our compaction (FMT-32) |
| Loro | [`crates/loro-internal/src/encoding/json_schema.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/encoding/json_schema.rs) | A readable JSON form of the update log, useful for debugging and for golden files of history |
| Loro | [`crates/loro-internal/src/oplog/change_store/block_encode.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/oplog/change_store/block_encode.rs) | How changes are stored in blocks so that history loads lazily |
| Yrs | [`yrs/src/update.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/update.rs) | Updates as mergeable values: decode, merge, diff against a state vector |
| Yrs | [`yrs/src/state_vector.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/state_vector.rs) | The version a peer sends to ask for what it lacks |
| Yrs | [`yrs/src/updates/encoder.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/updates/encoder.rs) | Two wire encodings behind one trait |
| Yjs | [`src/utils/encoding.js`](https://github.com/yjs/yjs/blob/main/src/utils/encoding.js) | The original update encoding and its application to a document |
| Yjs | [`src/utils/updates.js`](https://github.com/yjs/yjs/blob/main/src/utils/updates.js) | Merging and diffing updates without loading a document, which is what a relay or store wants |
| Yjs | [`src/utils/Snapshot.js`](https://github.com/yjs/yjs/blob/main/src/utils/Snapshot.js) | Snapshots as a state vector and a delete set, for showing an old version |
| Automerge | [`rust/automerge/src/sync.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/sync.rs) | A sync protocol that carries its own state per peer |
| Automerge | [`rust/automerge/src/change.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/change.rs) | Changes as hashed, self-checking chunks |

## Markdown (FMT-11 to FMT-20)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/to_markdown.ts`](https://github.com/ProseMirror/prosemirror-markdown/blob/master/src/to_markdown.ts) | The serializer: per-node writers, mark open and close ordering across runs, escaping at line starts, tight and loose lists |
| ProseMirror | [`src/from_markdown.ts`](https://github.com/ProseMirror/prosemirror-markdown/blob/master/src/from_markdown.ts) | The parser driven by a token table, so the mapping is data |
| ProseMirror | [`src/schema.ts`](https://github.com/ProseMirror/prosemirror-markdown/blob/master/src/schema.ts) | A schema that holds exactly what Markdown can say |
| Lexical | [`packages/lexical-markdown/src/MarkdownTransformers.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-markdown/src/MarkdownTransformers.ts) | One transformer per construct serving import, export and typed shortcuts at once: one table, three uses |
| Lexical | [`packages/lexical-markdown/src/MarkdownExport.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-markdown/src/MarkdownExport.ts) | Export with care for marks that open and close at white space |
| Lexical | [`packages/lexical-markdown/src/MarkdownImport.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-markdown/src/MarkdownImport.ts) | Line-based import |
| Tiptap | [`packages/markdown/src/MarkdownManager.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/markdown/src/MarkdownManager.ts) | Each extension contributes its own Markdown reader and writer |
| Tiptap | [`packages/markdown/src/utils/expelMarkWhitespace.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/markdown/src/utils/expelMarkWhitespace.ts) | Moving leading and trailing spaces outside mark delimiters so `** bold**` never appears: a known round-trip trap |
| Tiptap | [`packages/extension-table/src/table/utilities/markdown.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-table/src/table/utilities/markdown.ts) | Tables to and from pipe tables |
| BlockNote | [`packages/core/src/api/exporters/markdown/markdownExporter.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/exporters/markdown/markdownExporter.ts) | Markdown by way of HTML: simple, and lossy for blocks with no Markdown form. Our tagged fence is the alternative |
| BlockNote | [`packages/core/src/api/parsers/markdown/parseMarkdown.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/parsers/markdown/parseMarkdown.ts) | Markdown in, by way of HTML |
| Slate | [`site/examples/ts/markdown-sync.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/markdown-sync.tsx) | A document kept in step with its Markdown text |
| Zed | [`crates/markdown/src/parser.rs`](https://github.com/zed-industries/zed/blob/main/crates/markdown/src/parser.rs) | Markdown parsed in Rust into events with byte ranges, for a GPU renderer |
| Zed | [`crates/markdown/src/markdown.rs`](https://github.com/zed-industries/zed/blob/main/crates/markdown/src/markdown.rs) | Rendering that parse, with selection over rendered Markdown |

## HTML out and in (FMT-21, FMT-22)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/to_dom.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/to_dom.ts) | Serializer from per-node output specs; marks opened and closed with the least churn |
| ProseMirror | [`src/from_dom.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/from_dom.ts) | Parser from rules with priorities; content that does not fit is moved to where it does. The reference for an allow-list reader |
| Lexical | [`packages/lexical-html/src/index.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-html/src/index.ts) | Generate HTML from a selection or the whole state, and nodes from a DOM |
| Lexical | [`packages/lexical-html/src/import/compileImportRules.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-html/src/import/compileImportRules.ts) | Import rules compiled once into a matcher |
| Lexical | [`packages/lexical-html/src/import/inlineStylesFromStyleSheets.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-html/src/import/inlineStylesFromStyleSheets.ts) | Some apps put formatting in a style sheet, not on the elements; this folds it back in before rules run |
| Tiptap | [`packages/html/src/generateHTML.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/html/src/generateHTML.ts) | HTML from document JSON with no editor instance: headless export |
| Tiptap | [`packages/html/src/generateJSON.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/html/src/generateJSON.ts) | And JSON from HTML |
| Tiptap | [`packages/static-renderer/src/json/renderer.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/static-renderer/src/json/renderer.ts) | One walker over the JSON with pluggable outputs (HTML string, Markdown, components) |
| BlockNote | [`packages/core/src/api/exporters/html/util/serializeBlocksExternalHTML.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/exporters/html/util/serializeBlocksExternalHTML.ts) | Flat list-item blocks grouped back into `ul` and `ol` on export, the same job `to_html` does |
| BlockNote | [`packages/core/src/api/parsers/html/parseHTML.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/parsers/html/parseHTML.ts) | HTML to blocks |
| BlockNote | [`packages/core/src/api/parsers/html/util/normalizeWhitespace.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/parsers/html/util/normalizeWhitespace.ts) | White space rules applied before parsing |
| Zed | [`crates/markdown/src/html/html_parser.rs`](https://github.com/zed-industries/zed/blob/main/crates/markdown/src/html/html_parser.rs) | A small HTML subset parser in Rust for content inside Markdown: a bounded reader of the kind ours should be |

## Other exporters and importers (FMT-23, FMT-24, FMT-30)

| Project | Source | What to take from it |
|---|---|---|
| BlockNote | [`packages/core/src/exporter/Exporter.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/exporter/Exporter.ts) | A generic exporter: a mapping from each block, inline content and style to an output type. The frame for exporters hosts write |
| BlockNote | [`packages/core/src/exporter/mapping.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/exporter/mapping.ts) | The mapping type; a missing entry is a compile error |
| ProseMirror | [`src/node.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/node.ts) | `textBetween` with block separators and leaf text: plain text export as a model function |
| Automerge binding | [`src/amToPm.ts`](https://github.com/automerge/automerge-prosemirror/blob/main/src/amToPm.ts) | Reading one document model out of another through a schema mapping: the shape of an importer |
| Automerge binding | [`src/pmToAm.ts`](https://github.com/automerge/automerge-prosemirror/blob/main/src/pmToAm.ts) | And the reverse |
| Loro binding | [`src/lib.ts`](https://github.com/loro-dev/loro-prosemirror/blob/main/src/lib.ts) | Mapping an editor tree onto replicated containers and back, with the replication library we use |

## Testing formats (FMT-26, FMT-28, FMT-29)

| Project | Source | What to take from it |
|---|---|---|
| Zed | [`crates/sum_tree/src/property_test.rs`](https://github.com/zed-industries/zed/blob/main/crates/sum_tree/src/property_test.rs) | Property tests in Rust on a core data structure |
| Zed | [`crates/editor/src/editor_tests/property_test.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/editor_tests/property_test.rs) | Property tests driving an editor with random actions |
| Loro | [`crates/delta/fuzz/src/lib.rs`](https://github.com/loro-dev/loro/blob/main/crates/delta/fuzz/src/lib.rs) | A fuzz harness for a delta type, in the library we depend on |
| Yrs | [`tests-wasm/editing-traces.tests.js`](https://github.com/y-crdt/y-crdt/blob/main/tests-wasm/editing-traces.tests.js) | Replaying recorded editing traces as fixtures: real documents as a corpus |
