# References: Extension API, agents and document services

How the best editors build what [features/extensions-and-agents.md](../features/extensions-and-agents.md) lists. Links are to each project's default branch as of 2026-12-06.

## Extension points and registries (EXT-01 to EXT-11, EXT-17)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/plugin.ts`](https://github.com/ProseMirror/prosemirror-state/blob/master/src/plugin.ts) | A plugin is state, props and a view hook. Small and long stable: the bar for "additive-only". |
| ProseMirror | [`src/schema.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/schema.ts) | The schema is built once from specs and is immutable afterwards. |
| ProseMirror | [`src/inputrules.ts`](https://github.com/ProseMirror/prosemirror-inputrules/blob/master/src/inputrules.ts), [`src/keymap.ts`](https://github.com/ProseMirror/prosemirror-keymap/blob/master/src/keymap.ts) | Input rules and keymaps as plain data handed to one plugin each; undo of an input rule. |
| Tiptap | [`Extension.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/Extension.ts), [`Node.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/Node.ts), [`Mark.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/Mark.ts) | One extension object carries schema, commands, keys, input rules, paste rules and options. Three kinds: extension, node, mark. |
| Tiptap | [`ExtensionManager.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/ExtensionManager.ts), [`resolveExtensions.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/helpers/resolveExtensions.ts) | Resolving, ordering by priority and detecting duplicates when extensions are combined. |
| Tiptap | [`InputRule.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/InputRule.ts), [`PasteRule.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/PasteRule.ts), [`CommandManager.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/CommandManager.ts) | Rules and commands as registries with a chainable call surface. |
| Lexical | [`defineExtension.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/extension-core/defineExtension.ts), [`types.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/extension-core/types.ts) | Extensions with declared dependencies and mergeable config. |
| Lexical | [`LexicalCommands.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalCommands.ts), [`LexicalEditor.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalEditor.ts) | Commands as typed values dispatched through listeners with priorities; node transforms registered per node type. |
| Slate | [`create-editor.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/create-editor.ts), [`interfaces/editor.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/interfaces/editor.ts) | Plugins that wrap editor methods: flexible, but nothing lists what is installed. The case against override-style extension. |
| BlockNote | [`BlockNoteSchema.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/blocks/BlockNoteSchema.ts), [`blocks/createSpec.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/schema/blocks/createSpec.ts) | Three registries (blocks, inline content, styles) that a host extends to make a custom schema. |
| BlockNote | [`BlockNoteExtension.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/editor/BlockNoteExtension.ts), [`ExtensionManager/extensions.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/editor/managers/ExtensionManager/extensions.ts) | Editor extensions with their own store, and the default set as a list a host can filter. |
| BlockNote | [`getDefaultSlashMenuItems.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/SuggestionMenu/getDefaultSlashMenuItems.ts) | Insert-menu items as data with group, aliases and key hint, filtered by the schema in use. |
| Zed | [`action.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/action.rs), [`keymap/context.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/keymap/context.rs), [`actions.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/actions.rs) | Actions as named types and key contexts as predicates: how a GPU editor lets others bind keys without touching its code. |

## Third-party code and manifests (EXT-12 to EXT-16)

| Project | Source | What to take from it |
|---|---|---|
| Zed | [`extension_manifest.rs`](https://github.com/zed-industries/zed/blob/main/crates/extension/src/extension_manifest.rs), [`extension_api.rs`](https://github.com/zed-industries/zed/blob/main/crates/extension_api/src/extension_api.rs) | A manifest that declares what an extension provides, and the API sandboxed code is compiled against. |
| Lapce | [`plugin/wasi.rs`](https://github.com/lapce/lapce/blob/master/lapce-proxy/src/plugin/wasi.rs), [`plugin/psp.rs`](https://github.com/lapce/lapce/blob/master/lapce-proxy/src/plugin/psp.rs) | Plugins in a sandbox behind a protocol, out of the UI process. |
| Lexical | [`PollNode.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/nodes/PollNode.tsx) | A block whose whole state is serializable data: the shape a manifest block has. |
| Lexical | [`LexicalNodeState.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalNodeState.ts) | Typed, defaulted state attached to nodes by extensions without subclassing. |
| BlockNote | [`propTypes.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/schema/propTypes.ts) | Prop schemas as data: type, default, allowed values. |
| Loro | [`unknown_state.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/state/unknown_state.rs) | Keeping containers of a type this build does not know, so newer data survives older code. |

## Presets and host events (EXT-18 to EXT-20)

| Project | Source | What to take from it |
|---|---|---|
| Tiptap | [`Editor.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/Editor.ts) | An editor is configured by its list of extensions; `editable` and events are options. |
| Lexical | [`lexical-plain-text/src/index.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-plain-text/src/index.ts), [`lexical-rich-text/src/index.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-rich-text/src/index.ts) | Two presets as two registration functions over one core. |
| BlockNote | [`CommentEditorSubmitExtension.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/comments/CommentEditorSubmitExtension.ts) | A compact editor for comments where Enter submits. |
| Slate | [`read-only.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/read-only.tsx) | Read-only as a prop of the view, not of the document. |
| Zed | [`input_field.rs`](https://github.com/zed-industries/zed/blob/main/crates/ui_input/src/input_field.rs) | A single-line preset of a full editor used as an input. |

## Change feed and outline (EXT-21 to EXT-23)

| Project | Source | What to take from it |
|---|---|---|
| BlockNote | [`getBlocksChangedByTransaction.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/api/getBlocksChangedByTransaction.ts), [`BlockChange.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/BlockChange/BlockChange.ts) | Block-level change lists (insert, delete, update, move) derived from a transaction. |
| Lexical | [`LexicalUpdateTags.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalUpdateTags.ts) | Tags on updates (history, collaboration, paste) that listeners filter on: origins. |
| Loro | [`event.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/event.rs), [`subscription.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/subscription.rs) | Diff events per container with an origin and local or remote flag. |
| Yrs | [`observer.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/observer.rs) | Observers on shared types and on the document's update stream. |
| Automerge | [`patch_log.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/patches/patch_log.rs) | A patch log that records changes for consumers to drain later. |
| Zed | [`subscription.rs`](https://github.com/zed-industries/zed/blob/main/crates/text/src/subscription.rs), [`patch.rs`](https://github.com/zed-industries/zed/blob/main/crates/text/src/patch.rs) | Edit subscriptions that hand consumers composed patches since they last looked. |
| Zed | [`outline.rs`](https://github.com/zed-industries/zed/blob/main/crates/outline/src/outline.rs), [`outline_panel.rs`](https://github.com/zed-industries/zed/blob/main/crates/outline_panel/src/outline_panel.rs) | An outline picker and a sidebar kept current from buffer changes. |
| Tiptap | [`tableOfContents.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-table-of-contents/src/tableOfContents.ts) | An outline exposed to the host through a callback. |

## Agents, streaming and suggestions (EXT-24 to EXT-30)

| Project | Source | What to take from it |
|---|---|---|
| BlockNote | [`createAddBlocksTool.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/xl-ai/src/api/formats/base-tools/createAddBlocksTool.ts), [`createUpdateBlockTool.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/xl-ai/src/api/formats/base-tools/createUpdateBlockTool.ts), [`delete.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/xl-ai/src/api/formats/base-tools/delete.ts) | Three tools addressed by block ID: add beside a reference block, update, delete, each validated first. |
| BlockNote | [`DocumentStateBuilder.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/xl-ai/src/api/formats/DocumentStateBuilder.ts), [`rebaseTool.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/xl-ai/src/api/formats/html-blocks/tools/rebaseTool.ts) | What the model is shown (blocks with IDs, the selection), and rebasing tool calls made against an older state. |
| BlockNote | [`AIExtension.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/xl-ai/src/AIExtension.ts), [`Suggestions.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/y/extensions/Suggestions.ts), [`ForkYDoc.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/y/extensions/ForkYDoc.ts) | Agent edits shown as suggestions to accept or reject; working on a fork of the replicated document. |
| Zed | [`buffer_codegen.rs`](https://github.com/zed-industries/zed/blob/main/crates/agent_ui/src/buffer_codegen.rs), [`streaming_diff.rs`](https://github.com/zed-industries/zed/blob/main/crates/streaming_diff/src/streaming_diff.rs) | Streaming generated text into a buffer at anchors while the user keeps editing; one undo group for the stream. |
| Zed | [`action_log.rs`](https://github.com/zed-industries/zed/blob/main/crates/action_log/src/action_log.rs), [`edit_file_tool.rs`](https://github.com/zed-industries/zed/blob/main/crates/agent/src/tools/edit_file_tool.rs) | Tracking which edits an agent made so they can be reviewed, kept or rejected. |
| Zed | [`edit_prediction.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/edit_prediction.rs) | Ghost text as a display-only layer accepted with a key. |
| ProseMirror | [`src/changeset.ts`](https://github.com/ProseMirror/prosemirror-changeset/blob/master/src/changeset.ts), [`src/simplify.ts`](https://github.com/ProseMirror/prosemirror-changeset/blob/master/src/simplify.ts) | Inserted and deleted spans with authorship data, simplified to word boundaries for display. |
| Yjs binding | [`suggestion-caret.js`](https://github.com/yjs/y-prosemirror/blob/master/src/suggestion-caret.js), [`rendered-attributions.js`](https://github.com/yjs/y-prosemirror/blob/master/src/transformers/rendered-attributions.js) | Suggestions and attribution drawn from the replicated history. |
| Loro | [`undo/ownership.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/undo/ownership.rs), [`undo.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/undo.rs) | Undo scoped to who made the change: the base for per-actor undo. |
| Yjs | [`UndoManager.js`](https://github.com/yjs/yjs/blob/main/src/utils/UndoManager.js) | Tracked origins: an undo manager that follows only some transaction origins. |

## Comments, synced blocks, versions, presence (EXT-31 to EXT-36)

| Project | Source | What to take from it |
|---|---|---|
| BlockNote | [`ThreadStore.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/comments/threadstore/ThreadStore.ts), [`YjsThreadStore.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/y/comments/YjsThreadStore.ts), [`comments/extension.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/comments/extension.ts) | Threads behind a store interface with its own authorization, apart from the document. |
| Lexical | [`commenting/index.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/commenting/index.ts) | A comment store synced as its own replicated array. |
| Yrs | [`sticky_index.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/sticky_index.rs), [`types/weak.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/types/weak.rs) | Positions that survive edits, and links to ranges kept elsewhere. |
| Loro | [`cursor.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/cursor.rs) | Stable cursors for anchors. |
| Loro | [`fork.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/fork.rs), [`shallow_snapshot.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/encoding/shallow_snapshot.rs), [`version/frontiers.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/version/frontiers.rs) | Fork at a version, checkout by frontiers, and trimmed-history snapshots for compaction. |
| Yjs | [`Snapshot.js`](https://github.com/yjs/yjs/blob/main/src/utils/Snapshot.js) | Snapshots as state vector plus delete set, and reading a document at a snapshot. |
| BlockNote | [`Versioning.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/Versioning/Versioning.ts), [`DiffVersioningExtension.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/y/extensions/DiffVersioningExtension.ts), [`snapshotPreview.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/y/extensions/snapshotPreview.ts) | A version list, read-only preview and a diff view in a block editor. |
| Automerge | [`change_graph.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/change_graph.rs), [`cursor.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/cursor.rs) | History as a graph of changes addressed by heads; cursors. |
| Yjs | [`awareness.js`](https://github.com/yjs/y-protocols/blob/master/src/awareness.js) | Presence as ephemeral state outside the document. |
| Yjs binding | [`cursor-plugin.js`](https://github.com/yjs/y-prosemirror/blob/master/src/cursor-plugin.js) | Remote carets as decorations from relative positions. |
| Zed | [`channel_buffer.rs`](https://github.com/zed-industries/zed/blob/main/crates/channel/src/channel_buffer.rs), [`buffers.rs`](https://github.com/zed-industries/zed/blob/main/crates/collab/src/db/queries/buffers.rs) | A shared buffer with a server-side record of operations and snapshots: the engine-replica role. |
