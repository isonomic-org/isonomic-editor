# Isonomic Editor: Embeds

## B50. Embeds

An embed shows something another engine holds (a grid, a view, a board) inside a document. The editor names no engine and depends on none: it has one standard block type, `embed`, and the app that links both engines gives the view that draws it.

**What the document keeps.** An `embed` block has no text and no children. Its properties:

| Property | Type | Limit | Says |
|---|---|---|---|
| `engine` | text | 64 bytes; one segment or an app's name (B23) | which engine draws it, as `grid` |
| `reference` | text | 2 KiB | the app's own ID for what is shown; only the app reads it |
| `title` | text | 512 bytes | what it is called |
| `fallback` | text | 16 KiB | plain text that stands for it where it is not drawn |
| `height` | whole number | 0 to 200 | its height in rows of text; 0 is as tall as its view |

What is embedded is saved by reference: its data lives with its engine and is never in the document. A value that does not fit reads as empty (B23), so a damaged block is still a block.

**Making one.** `insert_embed` puts a block in at the selection as one undo step: in place of an empty paragraph, otherwise after the block or the last selected block. An engine name that does not fit or a reference past its limit is refused; a title or fallback past its limit is cut.

**Copies.** A duplicate or a pasted copy keeps the reference, so both show the same thing.

**Formats.** Canonical JSON and lossless Markdown (a tagged fence) keep every property. Readable Markdown, HTML and plain text write the title and then the fallback, or the engine's name when both are empty. They never write the reference, which means nothing outside the app and may be private to it.
