# Isonomic Editor: Host, agents, testing and integration

## B12. Formats

In [formats.md](formats.md).

## B13. Host

The trait below is the outline; the design to build from is B29 in [the extension API, part 2](extension-host.md), which holds where the two differ.

```rust
pub trait Host {
    fn resolve_image(&self, src: &ImageRef) -> ImageLoad;
    fn store_file(&self, file: IncomingFile) -> BoxFuture<'static, Result<FileRef>>;
    fn open_link(&self, link: &Link);
    fn search_mentions(&self, query: &str, kind: MentionKind) -> BoxFuture<'static, Vec<MentionHit>>;
    fn embed(&self, kind: &str, block: BlockId) -> Option<EmbedHandle>;
}
```

The editor never opens a URL, reads a path or fetches anything itself. A host with no capabilities gives a fully working text editor that shows placeholders.

## B14. Agents

The headless crates are the agent's editor. `editor-service` answers three tools, for agents and for programs in other languages:

- `doc.read`: the document, a range or one block with what is in it, a page at a time: each block with its ID, depth and parent, as Markdown or as JSON. A page holds at most 1,000 blocks and 256 KiB; a block larger than that by itself comes with the start of its text only (a table with that of its cells), marked `cut`.
- `doc.edit`: up to 1,000 typed operations addressed by block ID (insert Markdown or a block, replace text, set props, set type, move, delete), as one transaction: all of them or none. An operation whose result the normalizer would move or that would drop text is refused, as a column outside a column list or a type that does not take the block's children. Text is named by what it says, which must be there once, or by a range of UTF-8 bytes. A table goes in as Markdown and comes out whole; its cells have no operations here yet.
- `doc.stream`: open a stream in a new block or at the end of a block's text, append text as tokens arrive while the user keeps editing elsewhere, and close it. It appends text, not blocks; blocks go in with `doc.edit`.

`editor_service::serve(session, request)` answers one call on an `AgentSession`; `serve_json` takes the tool's name and its arguments as JSON text, and `TOOLS` has each tool's JSON Schema. The response holds the answer, or a refusal with a code and what was wrong, and the update to send to the other replicas. A refused call changes nothing. The crate carries no bytes and checks no permission: its host sends the updates, merges those of others into the session (a `SyncSession` does both, B45), and sets the normalizer.

Agent edits carry the agent's actor identity, so they are attributed and undone separately. An agent's session is its own replica (`editor_store::AgentSession`, started from the person's store with a replica number of its own): its edits are attributed to that replica (`Store::author_at`, `Store::text_authors`, `Store::block_author`), the person's undo passes over them as over any other replica's, and the session's undo takes back only its own. Its typed tools (insert a block, replace text, remove a block, set a type, apply a transaction) are one transaction each with the `Agent` intent. A stream (`begin_stream`, `stream`, `end_stream`) writes its pieces one after another from an anchor that follows other replicas' edits, and is one undo step however many pieces arrive; any other edit of the session ends it. **Suggestion mode** records edits, an agent's or a person's, as suggestions the user accepts or rejects one at a time (`editor_store::Suggestions`). A suggestion is kept beside the document as a replicated record of its own, like the comments, and the document does not change until it is accepted; its edits are placed by anchors and block IDs, so it applies where its text is when accepted, as one undo step, and marks itself accepted. It may replace text and insert, remove and retype blocks; suggested text is plain. One that can no longer be applied (its text is gone) stays pending and is refused. Rejecting it changes nothing in the document. Every tool call passes the identity library's check function like any other tool.

## B17. Testing

- **Property tests.** Any transaction followed by undo restores the document. Normalization is idempotent. Random command sequences never panic and never break invariants.
- **Convergence fuzzing.** Two and three peers apply random operations, exchange updates in random order, and end identical after normalization.
- **Golden round-trips** for JSON, Markdown and HTML over `corpus/`.
- **Fixture replay** for the Markdown reader and writer, paste, input rules and HTML export: small input files with expected outputs under `corpus/fixtures/<area>/`, one test per area. `UPDATE_GOLDEN=1` writes the expected outputs anew; every changed output is read and either intended or fixed. A case that shows an open defect is listed in the folder's `known.txt` with its issue and keeps the correct output, written by hand; it fails once it starts to match. The format is in `corpus/fixtures/README.md`.
- **Headless view tests** for selection, IME and keyboard using the UI framework's test context.
- **Screenshots** of the corpus, light and dark, via `cargo xtask screenshots`. Every shipped screenshot is looked at.
- **Fuzz targets** for every parser and for `import`: loading saved bytes, updates from another replica, the Markdown, HTML and JSON readers, the importer and paste. Each is a function in `tests/support/fuzz.rs`; every test pass runs it on its seeds, on the inputs saved under `fuzz/regressions/<target>/` and on seeded mutations, and `fuzz/` runs the same functions coverage-guided (`fuzz/README.md`).

## B18. Integration

**Dependency directions.** The engines never depend on one another.

| Crate | Depends on |
|---|---|
| Isonomic UI | the framework |
| Isonomic Views, Isonomic Editor, Isonomic Grid | Isonomic UI only |
| Adapters (views-backed blocks, the grid block, the view block, an editor component for views) | the engines they join |
| The window and first-party apps | everything above, through the SDK app crate |

- **Isonomic UI.** Reached only through `ui`. Requests R1 to R6 go to `isonomic-ui/docs/requests.md`. Reused as is: inputs, popovers, menus, the code highlighter, the scrollbar. Not reused: the virtual list (B9).
- **Pin parity.** This repository's Isonomic UI pin must equal the SDK's. `cargo xtask pins` compares them and CI fails on a difference, so the window never links two copies.
- **SDK.** The SDK app crate already reserves an empty `editor` module behind its `editor` feature; M4 fills it. Two requests: S1, a documents interface (B5); and a decision on where the adapters live. The SDK and the engines are all GPL-3.0-or-later since 28 Nov 2026, so the licence no longer decides this. The recommendation is still to keep adapters in the window repository, or in a GPL crate of their own, and leave the SDK's own code free of engine dependencies beyond the feature-gated re-export. Both are shared-contract changes and take the `needs-master` label.
- **Isonomic Views.** A view block embeds a view. Request V1: a host slot component, so a view can contain content the host draws (B6). Later, an editor component gives artifacts rich text.
- **Isonomic Grid.** A grid block embeds a grid over a data source the host supplies. The editor's own table block stays a simple table; it does not use the grid.
- **Engine.** Documents are stored by the Capsule (B5).
- **Formats as interface.** Since 28 Nov 2026 every open-source Isonomic repository is GPL-3.0-or-later, interface layers included. The canonical document format and the block manifest are interfaces others should be able to implement. Open question for the owner: the licence their specifications are published under, beside the views document format.

## B19. Limits

Documents can come from other people. Each limit is enforced on load, paste, import and remote update, as below. Exceeding one degrades and never panics.

- **Blocks and depth.** On load and remote update, a block past either is left out of the document, with what is under it. It stays in the replica, and comes in as soon as an edit, here or on another replica, makes room for it: the document is always what a fresh load of the same bytes gives. A paste that would nest blocks past the depth limit puts them at the deepest level allowed instead, after the blocks already pasted at that level, so nothing pasted is dropped; a paste that would pass the block limit is refused whole.
- **What one block holds** (text, marks, properties). These bind edits made on this replica: an edit, a paste or an import that would leave a block past one and larger than it was is refused, except that Markdown and plain-text import cut a block's text to the text limit, on a grapheme boundary, and keep the block. A block that another replica or loaded bytes took past one is held exactly as the replica holds it, so that offsets mean the same in both, and is flagged; it can be changed in place, cut down or removed, not grown. The view may draw less of it than it holds.
- **Nesting of values.** A property, tune or atom attribute value nests at most 64 levels: a list or map counts one level more than its deepest item, any other value none. An edit that would hold a deeper value is refused, unchanged. On load, remote update, import and paste (canonical JSON, and blocks carried in Markdown), only the value nested too deep is left out (the property, the tune, or the one attribute of an atom); the block, its text, its atoms and its other values are kept, and the block is flagged by `Document::over_limit` (`value nesting`). A replica keeps such a value as it arrived and it comes in as soon as another replica brings it within the limit, so the document is always what a fresh load of the same bytes gives. The bytes such a value holds still count toward the ceiling below, measured as the replica holds them, to 256 levels deep. The canonical JSON reader makes room for every document the model holds under limits of at most 128 block levels and 128 levels of values, so what the writer writes always reads back under the same limits. A value from the replicated form is read at most 256 levels deep, with null in place of what lies past that, so a value nested any deeper is read in bounded time and stack and is left out like any value past the limit; a store holds the nesting limit to at most 255 levels, so this is so under any limits.
- **Ceiling on what one block holds.** On load and remote update, a block past four times any content limit, or whose properties and tunes hold more bytes than that much text, is left out of the document, with what is under it, as for blocks and depth. It stays in the replica and comes back once another replica cuts it down. The document never holds a block truncated, so no offset differs from the replica's.
- **Paste or import size.** Larger input is refused whole.

| Limit | Default |
|---|---|
| Blocks per document | 50,000 (a cold open measured 463 ms at this size; documents this large should be split into pages) |
| Nesting depth | 32 |
| Text per block | 1 MiB |
| Props per block | 256 properties, and as many tunes; together they hold no more bytes than a block's text may (1 MiB) |
| Marks per block | 10,000 |
| Nesting of a property, tune or atom attribute value | 64 levels |
| Ceiling on what a block from elsewhere holds | Four times each of the three limits above; its properties and tunes together hold no more bytes than its text may (4 MiB) |
| Table size | 10,000 rows, 200 columns; cells as in B35 |
| Third-party view per block | The views engine's own limits on nodes, depth and render time |
| Paste or import size | 16 MiB |
| Normalization work per transaction | Bounded; the rest runs at idle |

Links open only for allow-listed schemes. Images and files resolve only through `Host`.

## B20. Change feed, comments, synced blocks

- **Change feed.** Every transaction's change summary is also a stream, keyed by block ID, for engine-side consumers: the full-text index, embeddings for semantic search, backlinks, the outline, word count. No consumer re-reads the whole document on an edit. Text changed inside a table's cells is listed apart, per cell (`Changes::cells`, B34), and a consumer that indexes text reads both. The store publishes it through `Store::subscribe(capacity)`: each `Feed` is a queue of `ChangeEvent`s in commit order, numbered, each with its origin (a local intent, an unrecorded change, undo, redo or remote) and the replicas whose edits it holds. A change that changes nothing is not published. A feed that falls more than its capacity behind is cleared and given one `Resync` item, after which its consumer reads the snapshot again; dropping a feed unsubscribes it. Reading table cells held back on open (B36) is not a change and is not published.
- **Comments.** Threads are stored beside the document, not in it. A thread holds anchors to a range or a block; the editor shows it as a decoration and a margin marker. Resolving or deleting a thread never edits the text. `editor_store::Comments` holds a document's threads as a replicated record of their own, synced with `version`, `export_since` and `import` like the document: a thread is started on a range (two anchors) or a whole block with its first message, answered, resolved, reopened and deleted, and `threads(store)` gives each where its text is now (a range whose text is gone has no place until it comes back). Thread IDs are the replica and a count, never reused. A message holds at most 16 KiB of text, an author name 256 bytes, and a thread 1,000 messages.
- **Synced blocks.** A synced block's content is its own replicated document; a page holds a reference block with its ID. Editing in one place edits all. Permissions follow the referenced document.
- **Find and replace** runs over the snapshot, shows hits as decorations, and replaces in one transaction (`editor_commands::replace_matches`). It keeps each block's matches with the block's revision, so after an edit, an undo or an import it searches again only the blocks that changed (`EditorState::found`, `Find::blocks_searched`). In a document of 2,000 blocks or more a new query searches the 256 blocks from the selection's on at once and the rest on a background task over the snapshot; the count says it is still searching until the answer comes, a newer query or closing the bar drops an older answer, and blocks edited meanwhile are searched again when it arrives. While table rows are still being read, find searches on the drawing thread and reads the rows it steps over, as before (B36). Replace all searches the whole document when it is pressed.
- **Outline.** Derived from heading blocks through the change feed; it feeds the table-of-contents block and a sidebar the host may show.
