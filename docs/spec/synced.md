# Synced blocks

Part of the [specification](../spec.md).

## B53. Synced blocks

A synced block shows a shared document: the same content in every place it is put. Editing it in one place edits it everywhere.

**The block.** A page holds a `synced` block with two properties: `shared`, the app's ID for the shared document (1 to 256 bytes), and `fallback`, the start of its content as canonical JSON (at most 64 KiB, whole top-level blocks only). It has no text and no stored children. The content is a replicated document of its own, in a `Store` of its own, with the usual limits counted for it alone.

**No nesting.** A shared document holds no synced block. `blocks_to_share` refuses blocks that are or hold one, and one that gets into a shared document some other way is left out when its content is copied into a page or written in a readable form.

**Commands.** Each is one undo step in the page.

| Command | What it does |
|---|---|
| `blocks_to_share`, `turn_into_synced` | The first gives the selected blocks, with what is nested in them, as the content of a new shared document; the second puts one synced block in their place |
| `insert_synced` | Places a shared document again, by the same ID |
| `unsync` | Puts copies of the content, with fresh IDs, in place of the block; other places keep the shared document |

Undoing `turn_into_synced` brings the page's own blocks back. The shared document stays with the app, which may drop it once no page refers to it. Copying a synced block copies its ID, so the copy shows the same document.

**Undo.** Each store keeps its own undo steps. Stores that join one `JointHistory` number their steps from one count: `JointHistory::next_undo` and `next_redo` name the store to undo or redo in, so the order is the order things were done in. Typing goes on with the step before it only while that step is the latest in every store. A change in one store ends redo in all of them.

**Written forms.** Canonical JSON and lossless Markdown keep the block itself. Readable Markdown, HTML and plain text write the blocks it shows, from the kept copy; `expand_synced` puts live content in first, for a caller that has it loaded. A synced block with neither writes nothing.
