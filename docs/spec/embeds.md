# Isonomic Editor: Embeds, templates and buttons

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

**Drawing one.** The app registers an `EmbedView` for each engine (`ExtensionsBuilder::embed(engine, title, view)`). An engine's name is given once, and one that is not a name is refused when the set is built. The view returns an element for the row and, when it wants the keyboard, a focus handle inside it. It gets the embed, whether the block is selected, whether the editor is read-only, the theme, state of its own for the block, and a handle. Where the block sets a height the row is that many lines tall and cuts what is over; otherwise it is as tall as the view. The guard of B27 holds by engine, under the name `embed/` and the engine: one that panics or is too slow falls back to the card while the others are still drawn.

**The keyboard.** A press in an embed selects its block and gives the view the keyboard, and so does Enter while the block is selected alone. While the keyboard is inside, the editor's keys do not act: every key goes to the view, and one it does not take changes nothing in the document. So Backspace in a grid never deletes its block, and Undo there is the engine's own or none. Escape, when the view does not take it, gives the keyboard back to the editor with the block selected.

**What stands for it.** The view keeps `title` and `fallback` true through `EmbedHandle::describe`. It is no undo step, is cut to the limits, writes nothing when nothing changed, and nothing in a read-only editor.

**The card.** An embed no view draws (another app opened the document, the engine is suspended or its view failed) is a card: the title or the engine's name, up to 8 lines of the fallback, and with a host an Open control, `Host::open_embed`. Enter on it does the same.

**Choosing.** With a host, the insert menu has a row for each engine under Embeds. It inserts an embed with no reference and asks `Host::pick_embed`. The answer is settled into the block (B25) if it still has no reference: undo takes the whole insert at once. The block keeps its own engine whatever the answer names. When the person chooses nothing the block stays, drawn as a card with a control to choose; deleting it or closing the document drops the question.

## B51. Templates

A template is a fragment the app keeps: canonical JSON of some blocks with what is nested in them, as `Editor::fragment` writes it. The editor stores none.

**Putting one in.** `Command::InsertFragment` (`insert_template`) puts copies of the blocks in at the selection as one undo step: in place of an empty paragraph, otherwise after the block or the last selected one. A template of one paragraph goes in as a block too, unlike a paste. Every copy has a fresh ID and what must not exist twice is cleared by its type (B25), so a template can be put in any number of times. A link from one of its blocks to another points at the copy, with no address before it; other links are kept. A fragment that does not read, or would take the document past a limit, is refused whole. A compact editor holds it to the types it offers.

**In the menu.** Each time the insert menu opens it asks `Host::templates` once and lists the answer, at most 200, under Templates after the block types. What is typed is found in the titles by the editor, so the host is not asked at each key. A menu whose types no longer match stays, unseen, until the answer is there; Enter is the text's meanwhile. Choosing a template takes the typed text away, asks `Host::template` for the bytes and puts them in where the menu was, as an undo step of its own. Where the caret has moved to another block by then, it stays there. Nothing is put in when the block is gone.

## B52. Buttons

A `button` block does something when it is pressed. It has no text and no children. The document keeps what it says and the name of what it does, never code:

| Property | Type | Limit | Says |
|---|---|---|---|
| `label` | text | 512 bytes | what the button says |
| `action` | text | 64 bytes; one segment or an app's name (B23) | what it does |
| `args` | any | those of a command (B27) when it is pressed | what the action is given |

**A press** is a click, or Enter or Space while the block is selected alone. It leaves the selection and the keyboard where they were. The action is the first of these that knows the name:

1. `insert_template`, the editor's own: `args` is a template's ID, and its blocks go in below the button (B51).
2. A registered command (B26), run with `args` and the block as its target, one undo step.
3. `Host::action(name, args, block)`, which denies by default.

In a read-only editor only the third runs, so a form or a dashboard still works for readers. A name nobody knows does nothing. A command or host that panics makes no edit (B27).

**The arguments are not trusted.** They come from the document, which anyone who can edit it may have written, and a person who presses a button sees only its label. A command or host checks them as any input, and asks before it does something that cannot be undone.

**Making one.** `Command::InsertButton` puts one in where an embed would go. An app that lets people make them calls `ExtensionsBuilder::buttons`: with a host, the insert menu then has a Button row that makes an empty button and asks `Host::pick_button` for its label and action, settled into the block. A press on a button with no action asks again.

**Formats.** Canonical JSON and lossless Markdown keep every property. Readable Markdown, HTML and plain text write the label alone.
