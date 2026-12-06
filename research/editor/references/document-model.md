# References: Document model

How the best editors build what [features/document-model.md](../features/document-model.md) lists. Links are to each project's default branch as of 2026-12-06.

## Tree, node types and schema (MOD-01, MOD-05 to MOD-07, MOD-26)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/node.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/node.ts), [`src/fragment.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/fragment.ts) | Persistent, immutable nodes; an edit shares every untouched subtree. The model for our snapshots. |
| ProseMirror | [`src/schema.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/schema.ts), [`src/content.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/content.ts) | Content expressions compiled to an automaton. Far more general than our three child policies; shows what we give up and why fixed policies merge more simply. |
| Lexical | [`LexicalNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalNode.ts), [`LexicalElementNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/nodes/LexicalElementNode.ts) | Nodes addressed by key in a flat map, linked by parent and sibling keys. Close to our ID-keyed node table. |
| Slate | [`interfaces/node.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/interfaces/node.ts), [`interfaces/element.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/interfaces/element.ts) | Schema-less JSON tree addressed by path. Shows the cost of paths as addresses: every position must be transformed by every operation. |
| BlockNote | [`pm-nodes/BlockContainer.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/pm-nodes/BlockContainer.ts), [`pm-nodes/BlockGroup.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/pm-nodes/BlockGroup.ts) | A block editor laid over a general tree: every block is a container holding content and a group of children. The same shape as ours, bought with two wrapper nodes per block. |
| BlockNote | [`schema/blocks/createSpec.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/schema/blocks/createSpec.ts), [`schema/propTypes.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/schema/propTypes.ts) | Block specs with typed, defaulted props. The closest public design to our `BlockSchema`. |
| Loro | [`container/tree/tree_op.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/container/tree/tree_op.rs), [`state/tree_state.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/state/tree_state.rs) | A replicated movable tree: create, move and delete with cycle-safe concurrent moves. What our block tree is stored in. |
| Loro | [`fractional_index/src/lib.rs`](https://github.com/loro-dev/loro/blob/main/crates/fractional_index/src/lib.rs) | Sibling order by fractional index, with jitter against equal keys from concurrent inserts. |

## Stable IDs (MOD-02 to MOD-04)

| Project | Source | What to take from it |
|---|---|---|
| Tiptap | [`unique-id.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-unique-id/src/unique-id.ts), [`helpers/findDuplicates.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-unique-id/src/helpers/findDuplicates.ts) | IDs added after the fact, as an attribute repaired by a plugin: split and paste create duplicates that must be found and renamed. The argument for IDs issued by the model, as ours are. |
| BlockNote | [`UniqueID.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/tiptap-extensions/UniqueID/UniqueID.ts) | The same repair in a block editor, including what collaboration needs (no repair on a remote change). |
| Lexical | [`LexicalUtils.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalUtils.ts) | Node keys are per-session counters, not persistent. Shows why keys alone cannot be links to blocks. |
| Yjs | [`utils/ID.js`](https://github.com/yjs/yjs/blob/main/src/utils/ID.js) | An ID is (client, clock): the same replica-and-counter layout as `SeqIds`. |
| Yrs | [`yrs/src/block.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/block.rs) | The Rust form of the same ID, and how blocks of consecutive IDs are stored as one run. |

## Inline text, marks runs and atoms (MOD-08 to MOD-11)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/mark.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/mark.ts) | Mark sets kept sorted and deduplicated, with exclusion. The invariants ours keep per run. |
| Lexical | [`LexicalTextNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/nodes/LexicalTextNode.ts), [`LexicalNormalization.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalNormalization.ts) | Text nodes with a format bitfield; adjacent equal nodes are merged by a normalization pass. Our "no equal neighbors" rule. |
| Slate | [`interfaces/text.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/interfaces/text.ts) | Leaves as text plus free-form properties, and how decorations split leaves at render only. |
| Loro | [`container/richtext/richtext_state.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/container/richtext/richtext_state.rs), [`container/richtext/style_range_map.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/container/richtext/style_range_map.rs) | Rich text as a sequence with style anchors, indexed in several units (bytes, Unicode, UTF-16). The source of our UTF-8 offsets. |
| Automerge | [`marks.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/marks.rs), [`iter/spans.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/iter/spans.rs) | Marks as begin and end operations with an expand policy; spans read back as runs. |
| Zed | [`rope/src/rope.rs`](https://github.com/zed-industries/zed/blob/main/crates/rope/src/rope.rs), [`rope/src/chunk.rs`](https://github.com/zed-industries/zed/blob/main/crates/rope/src/chunk.rs) | A rope of chunks summarized in bytes, UTF-16 units and points at once, so unit conversion is O(log n). The answer if a 1 MiB block ever needs it. |
| cosmic-text | [`src/buffer_line.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/buffer_line.rs), [`src/attrs.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/attrs.rs) | A line of text with a list of attribute spans, the layout-side twin of text plus runs. |

## Props, tunes and migration (MOD-12 to MOD-16)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/attr_step.ts`](https://github.com/ProseMirror/prosemirror-transform/blob/master/src/attr_step.ts) | One step that sets one attribute: the grain at which concurrent prop edits should merge. |
| Lexical | [`LexicalNodeState.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalNodeState.ts) | Typed per-node state with parse functions and defaults, kept when unknown. Close to tunes. |
| BlockNote | [`schemaMigration/SchemaMigration.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/yjs/extensions/schemaMigration/SchemaMigration.ts), [`migrationRules/moveColorAttributes.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/yjs/extensions/schemaMigration/migrationRules/moveColorAttributes.ts) | A migration that runs on a replicated document and so writes edits. The hazard our "migrate on read, never write back" rule avoids. |
| Loro | [`state/map_state.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/state/map_state.rs) | Last-writer-wins map entries: how props and tunes under prefixed keys merge. |

## Snapshots and revisions (MOD-17 to MOD-22)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/state.ts`](https://github.com/ProseMirror/prosemirror-state/blob/master/src/state.ts) | State as an immutable value replaced by each transaction. |
| Lexical | [`LexicalEditorState.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalEditorState.ts), [`LexicalUpdates.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalUpdates.ts) | A frozen state per update with dirty-node tracking, which is what our per-block revisions give the view. |
| Zed | [`sum_tree/src/sum_tree.rs`](https://github.com/zed-industries/zed/blob/main/crates/sum_tree/src/sum_tree.rs), [`text/src/text.rs`](https://github.com/zed-industries/zed/blob/main/crates/text/src/text.rs) | Copy-on-write B-trees behind cheap buffer snapshots handed to background threads. The model for sharing pieces between snapshots. |
| Lapce | [`editor-core/src/buffer/mod.rs`](https://github.com/lapce/floem/blob/main/editor-core/src/buffer/mod.rs) | A rope buffer with a revision counter that views compare to skip work. |
