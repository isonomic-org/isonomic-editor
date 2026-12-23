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

**In the view.** A synced block is drawn in a frame in its row, by an editor view of its own over its shared document. However many blocks of a page show one shared document, there is one state and one store for it, so they change in the same frame. Selection, menus and the caret are drawn only in the one that has the keyboard.

- **Opening.** The host is asked for the document (`Host::shared_open`) once, when a block with it is first drawn. It answers with the saved bytes and a replica number for this editor; no bytes is a new document. Until it is open the row shows the copy the page keeps, under a line that says it is loading, or that it could not be opened, with a control to ask again. With no host only the copy shows.
- **One place for the caret.** The keyboard is in the page or in one shared document. While it is in one, the page has that synced block selected (`EditorState::inside_synced`), and keys, menus and typed text are the shared document's.
- **Crossing.** Left, Right, Up and Down go into a synced block from the text beside it and out again at its edges; in text read right to left, Left is the way on; Up and Down keep the place across the line. A press inside puts the caret there. Enter goes into a selected one.
- **Selecting it whole.** Extending a selection past the edge by key, dragging text out by the top or the bottom, or Escape with nothing left to lift inside selects the synced block in the page. A press on its frame does too. A selection of the page's text that runs across it takes it whole.
- **Undo.** The undo and redo keys go through the page and its open shared documents in one order, from either, and take the caret to where the step was.
- **Kind of editor.** Shared documents follow the page's preset and are read-only when it is. Search looks in the document that has the caret.
- **Events.** An edit of a shared document is `EditorEvent::SharedEdited` with its ID, and `Change::SharedEdited` for the app; it is no edit of the page.

A shared document's rows are all laid out while its block is in view, as a compact editor's are.

**Making one.** With a host that keeps shared documents (`Host::keeps_shared`), a block's menu has "Turn into synced block", and `Command::TurnIntoSynced` does it for the selected blocks. The host is asked for an ID and a replica number (`Host::shared_create`); the blocks then move into a new document of that ID, one undo step in the page, and the app is told to save it by `SharedEdited`. An ID that is open already is refused. A synced block's menu has "Copy synced block", which puts it on the clipboard as any copy does, and "Unsync". `Command::InsertSynced` places one by ID and `Command::Unsync` takes one apart. Unsync uses the shared document as it is now, or the kept copy when it is not open; with neither it does nothing.

**The app's side.** The app keeps each shared document as it keeps a page: `Editor::shared_save` gives its bytes after a `SharedEdited`, and `shared_version`, `shared_updates_since` and `shared_apply_update` carry its edits between replicas, by ID. Updates merged in this way send no change. `Editor::shared_documents` lists the open ones. Who may open one is the app's to decide, in `shared_open`.

**The kept copy.** It is written when a block is made or placed, and again by `Editor::refresh_fallbacks`, which an app calls before it saves a page: a settled edit, with no undo step, of the blocks whose copy is out of date. Copying gives the copy as it would be now. `Editor::plain_text`, `html` and `readable_markdown` write the shared document as it is where it is open.

**Commands from the app.** With the caret in a synced block, a `Command` on the selection is its shared document's; one that names a block is the page's. `Undo` and `Redo` take the next step of the one order, wherever it is.
