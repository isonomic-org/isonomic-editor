# Isonomic Editor: Formats, host, agents, testing and integration

## B12. Formats

- **Canonical JSON** (`isonomic.doc/1`): a tree of `{id, type, props, tunes, content, children}` with inline content as text plus mark ranges. Versioned, deterministic, diff-friendly. This is the clean structured output, with formatting as data. The reader takes the nesting the writer produces for the depth limit it is given, two levels per block level up to 128 block levels, plus 128 levels inside a block; deeper input is refused before it is parsed.
- **Replicated snapshot**: the store's binary export, lossless with history.
- **Markdown**: import and export with a defined mapping; blocks with no Markdown form export as fenced blocks tagged with their type so they round-trip. Bold, italic, strikethrough and underline delimiters are never written next to whitespace on their inner side: whitespace at either end of such a stretch is written outside the delimiters and reads back without the mark; a link opened with such a mark gives up the whitespace too.
- **Markdown mapping.** The cases in `corpus/fixtures/markdown-in` and `corpus/fixtures/markdown-out` are the mapping, case by case; those listed in a folder's `known.txt` are open defects, not the mapping. A link address is written as it is, or in angle brackets with `<`, `>`, `\` and `` ` `` escaped when it holds whitespace, a parenthesis, an angle bracket, a backslash or a backtick; the reader takes both forms, treats a backslash before ASCII punctuation as an escape and decodes nothing else. A code span is written between a run of backticks longer than any in its text, with a space inside each end when the text starts or ends with a backtick or starts and ends with a space; the reader ends a span at the next run of as many backticks, takes such padding off, and keeps a run with no partner as text. Code spans bind before marks: a delimiter of bold, italic, strikethrough, underline or highlight inside a code span is code, never closes the mark around it, and does not count when a run of three asterisks closes bold and italic together. An underscore after a letter or digit does not open italic or bold and one before a letter or digit does not close it; a run of three or more asterisks closes the marks still open inside first. The writer writes italic that touches bold with `_`, or that bold with `__`, only where no letter or digit stands outside the pair, and otherwise with asterisks. A line break inside a paragraph is written as a backslash at the end of the line; the reader takes that or two spaces at the end of a line as a line break, and any other line end as a space. Colors have no Markdown form of their own: a highlight in the default color is `==text==`, a highlight with another color is `<mark data-color="NAME">text</mark>`, and a text color is `<span data-color="NAME">text</span>`. The reader takes these tags back only exactly as written, with a name of 1 to 32 lowercase ASCII letters, digits and `-`; anything else is text. A closing tag inside a code span or escaped does not close, and a tag ends at the first closing tag of its kind: the same tag nested in itself, which the writer never writes, reads its outer rest as text. Other renderers show the tags' text or drop them. Losses that are intended:
  - A color whose name is not such a name is dropped (a highlight is then written in the default color).
  - Tunes, such as a block's background and alignment, have no Markdown or HTML form and are dropped there; canonical JSON keeps them.
  - An inline atom is written as `@` and its `label`, or `@` and its kind when it has no label, and reads back as that text.
  - A heading level is read and written clamped to 1–3; a missing level is 1.
  - Whitespace and line breaks at the start or end of a paragraph are dropped.
  - A line break inside code text reads back without the code mark.
  - An empty paragraph, or one with only spaces and tabs, is written as a line `&nbsp;`, and that line on its own reads as an empty paragraph. A paragraph line with that text is written as `\&nbsp;`. The empty paragraph a document ends with after a block with no text, or as its only block, is not written; reading puts it back.
  - Spaces and tabs at the start of a line are indent; before a list marker a tab counts to the next multiple of four columns, so items indented with tabs nest as items indented with spaces do. A line that starts with any other space, such as a non-breaking one, is a paragraph line whatever follows, and the space is part of its text. Only a run of `#` followed by a space or by nothing is a heading; any other line that starts with `#` is a paragraph line and continues the paragraph above it.
  - A list item nested past the depth limit is read at the deepest level allowed, after the items already at that level, as a nested paste puts blocks (B19).
  - A fenced block, code or tagged, and a pipe table indented past an open list item are read as its last child, at most as deep as the depth limit allows. A paragraph or quote ends the open items, so such a block written under an item after a paragraph or quote child of that item reads back at the top level.
  - A pipe table reads back with new row and column IDs and with `header_row` and `header_column` unset; a table set to their defaults (`true`, `false`) is written as a pipe table, so those settings read back unset, which means the same. Pipe tables are read only when the registry has a table type.
  - A line right after a list item or a quote line that has no marker of its own starts a new paragraph; it does not continue the item or the quote.
- **HTML**: export for publishing and clipboard; import through the allow-list. A line break in block text is written as `<br>`, except in code blocks, whose `<pre>` keeps newlines. Links are written only for the schemes `https`, `http` and `mailto`, matched in any case; any other link is written as its text.
  - Import (`from_html`, `from_html_with_limits`) reads only what the model has: paragraphs, headings (`h4` to `h6` as level 3), bulleted and numbered lists and to-dos (an item with a checkbox), quotes, code blocks (with a `language-` or `lang-` class as their language), dividers, tables, the marks bold, italic, underline, strike, code and highlight, links of the schemes above, and dates (`<time datetime>`). Every attribute is ignored except a link's `href`, the `font-weight`, `font-style` and `text-decoration` styles that set or clear a mark, a code block's class, a checkbox's `checked`, a date's `datetime`, a cell's alignment and a column's width as the export writes it. `script`, `style`, `iframe`, `object`, `embed`, `template`, `noscript`, `textarea`, `title`, `head`, `svg`, `math`, `select` and `button` are left out with all they hold; comments and declarations are left out; any other element is left out with its text kept. An image is left out (its file is never fetched). A link of another scheme is kept as its text.
  - Whitespace is collapsed as a browser shows it, except in a code block; `<br>` is a line break, and one at the end of a block is dropped. Paragraphs in a quote are lines of the quote's text. The first text of a list item or quote is its own, and blocks after it go under it, at most as deep as the depth limit allows; deeper ones go in at the deepest level allowed.
  - A table becomes a table block, its header row and column from `th` cells; blocks inside a cell are words of its text, and a table inside a cell is read as its text. A table past a table limit, or read where the registry has no table type, becomes a paragraph per row with its cells between tabs. Text outside any cell, such as a caption, goes after the table.
  - Controls other than tab and line feed and the atom placeholder are removed; an entity that names no character reads as U+FFFD. Reading is deterministic and takes time about linear in the input; input longer than the paste limit is refused, text past the text limit is cut and named, and blocks past the block limit are left out.
- **Importers**: other apps' exports come in through `editor_formats::import` (and `Editor::import` in the editor crate), as canonical JSON, Markdown, HTML or plain text, chosen by the file name (`Format::from_name`) or the content (`Format::sniff`). Every path is held to the caller's limits: input past the paste limit is refused, text past the text limit is cut and the block named, blocks past the block or depth limit are placed as each reader places them. What the editor does not have is never lost silently; the result lists it (`Unknown`: what, how many times, and whether it was kept):
  - HTML: an element the allow-list does not know keeps its text and is listed by name; scripts, styles and the like, images, and links of other schemes (whose text is kept) are listed.
  - Markdown: front matter, a block of `---` lines at the very start, is kept as a code block with the language `yaml`; lines of HTML, images, wiki links (`[[...]]`) and footnotes (`[^...]`) are kept as text and listed.
  - Canonical JSON: a block of a type the registry does not know is kept as an unknown block (rule 6 of the extension API) and listed as `type <name>`.
  - `Editor::import` gives every block a fresh ID, also those read from canonical JSON, and makes no undo step.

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

The headless crates are the agent's editor. Tools exposed through the harness at M5:

- `doc.read`: the document or a range as Markdown or JSON, with block IDs.
- `doc.edit`: a transaction of typed operations addressed by block ID (insert after, replace text, set props, move, delete).
- `doc.stream`: open an insertion anchor and append text or blocks as tokens arrive, while the user keeps editing elsewhere.

Agent edits carry the agent's actor identity, so they are attributed and undone separately. An agent's session is its own replica (`editor_store::AgentSession`, started from the person's store with a replica number of its own): its edits are attributed to that replica (`Store::author_at`, `Store::text_authors`, `Store::block_author`), the person's undo passes over them as over any other replica's, and the session's undo takes back only its own. Its typed tools (insert a block, replace text, remove a block, set a type, apply a transaction) are one transaction each with the `Agent` intent. A stream (`begin_stream`, `stream`, `end_stream`) writes its pieces one after another from an anchor that follows other replicas' edits, and is one undo step however many pieces arrive; any other edit of the session ends it. **Suggestion mode** records an agent's edits as suggestion marks and pending blocks the user accepts or rejects. Every tool call passes the identity library's check function like any other tool.

## B17. Testing

- **Property tests.** Any transaction followed by undo restores the document. Normalization is idempotent. Random command sequences never panic and never break invariants.
- **Convergence fuzzing.** Two and three peers apply random operations, exchange updates in random order, and end identical after normalization.
- **Golden round-trips** for JSON, Markdown and HTML over `corpus/`.
- **Fixture replay** for the Markdown reader and writer, paste, input rules and HTML export: small input files with expected outputs under `corpus/fixtures/<area>/`, one test per area. `UPDATE_GOLDEN=1` writes the expected outputs anew; every changed output is read and either intended or fixed. A case that shows an open defect is listed in the folder's `known.txt` with its issue and keeps the correct output, written by hand; it fails once it starts to match. The format is in `corpus/fixtures/README.md`.
- **Headless view tests** for selection, IME and keyboard using the UI framework's test context.
- **Screenshots** of the corpus, light and dark, via `cargo xtask screenshots`. Every shipped screenshot is looked at.
- **Fuzz targets** for every parser and for `import`.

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
- **Find and replace** runs over the snapshot, shows hits as decorations, and replaces in one transaction (`editor_commands::replace_matches`). It runs on the main thread today; moving the search off it, for documents where it shows in the frame time, is still to do.
- **Outline.** Derived from heading blocks through the change feed; it feeds the table-of-contents block and a sidebar the host may show.
