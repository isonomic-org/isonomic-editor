# Strategy: Embeds and inline atoms

## What it is

Everything in a document that is not plain rich text: inline atoms (mention, date, page link, inline equation), media blocks (image, file, bookmark, equation), the columns layout, and blocks that host another engine (view, grid, canvas). All of them reach the outside world only through `Host`. Features: [features/embeds-and-atoms.md](../features/embeds-and-atoms.md).

## Where we stand

Atoms exist in the model, the store and every format (EMB-01 to EMB-04) and are not drawn or inserted (EMB-05 to EMB-12). `Host` is not defined (EMB-14). No media block, columns or embed is built (EMB-16 to EMB-32). R3 (a constructor for a custom inline node) and V1 (a host slot in the views engine) are met by their owners.

## Design

1. **An atom is one placeholder character with a kind and attributes.** It is one run, one grapheme, one caret stop. In the store it is that character under a non-expanding mark carrying the attributes. Reason: every text operation (offsets, selection, find, split, join, sync) already works on characters; nothing needs a second inline tree.
2. **Atom attributes are small and identify, not embed.** A mention holds an ID and a label snapshot; a page link holds a page ID and a title snapshot; a date holds an ISO date; an inline equation holds its source. The label lets formats and a host with no capabilities show something. Attributes count against the 64 KiB props limit per block.
3. **Atoms are immutable in place.** Changing one is removing the mark and adding it with new attributes over the same character, in one transaction. Reason: last writer wins on the whole atom; no partial merges of attributes.
4. **Drawing an atom is the view's job through a registry of atom views.** The view builds the component library's custom inline node for a known kind; an unknown kind draws its label as a chip. The seam reports the atom under a point, which feeds click and hover.
5. **Typeahead is one engine with many triggers.** A trigger declares its characters (`/`, `@`, `[[`, `:`), where it may start, and a source of entries. The query is the text between the trigger and the caret, read from the document as `menu_query` does today. Choosing replaces trigger and query in one transaction. Escape keeps what was typed. The source for `@` and `[[` is `Host`, asynchronous, and results that arrive for an old query are dropped.
6. **`Host` is defined in `editor-gpui`, object-safe, and every method has a deny default.** Resolve image, store file, open link, search mentions, embed. The engine never opens a URL, reads a path or fetches (B13). A null host shows placeholders: a grey box with the alt text for an image, the name for a file, the address for a bookmark.
7. **Media blocks are props-only blocks with content kind none.** Image: `src` (an opaque reference the host understands), `alt`, `width`, `align`. File: `ref`, `name`, `size`. Bookmark: `url`, and `title`, `description`, `image` filled by the host. A caption, where wanted, is the block's own inline content, so it is edited like any text and no nested editor is needed.
8. **Incoming files become blocks at once, then fill in.** Paste or drop inserts a block with a pending reference and calls `Host::store_file`. When the future resolves, a second transaction sets `src`. Failure sets an error state shown in the block with a retry. Both transactions are one undo step (joined). The pending reference is local view state keyed by block ID; other replicas see a placeholder until `src` arrives.
9. **Resize is view state during the drag, one `SetProp` on release.** Width is stored as a fraction of the text column, so it survives different window sizes.
10. **Columns are an island with a fixed child set.** A columns block accepts only column blocks; a column accepts any block. Widths are ratios on each column. Normalization: a columns block with one column is unwrapped (children lifted); with none it is removed. This is the one place normalization removes a block, and only when it is empty.
11. **An embed is a row that hosts an element from a factory.** The editor exposes a view-factory interface keyed by block type. The adapters for views, grid and canvas are registered where both engines are linked (rule 14); this repository never names them. The factory gets the block's props, a way to submit prop changes as transactions, and read-only host data.
12. **Focus and selection around hosted elements.** An embed is selected as a block from outside. A press inside gives it focus; Escape returns focus to the editor with the block selected. The editor's keys do not run while the element has focus.
13. **A text selection never ends inside an island** it did not start in (B7). Crossing one selects it whole.
14. **Formats.** Media blocks have Markdown forms where one exists (image, link for file and bookmark, `$$` for equations); the rest use the fenced fallback. HTML export writes the reference as given and never inlines data.

## What we take from the references

See [references/embeds-and-atoms.md](../references/embeds-and-atoms.md).

- One typeahead engine serves every trigger; the editors that built a slash menu first and mentions second ended with two.
- Insert the placeholder block first and upload after; never block the caret on an upload.
- Captions as nested editors cost a second selection, a second undo history and sync trouble. Our caption is the block's own text.
- Inline voids need a caret stop on each side; the single placeholder character gives that for free.
- Custom blocks hosting elements in a virtualized GPU list must report height back to the list; our row index already measures rows.
- A columns block left with one column is unwrapped by a fix-up rule in the editor that has columns.
- A file handler should only report files and positions; storing is the host's.

## Order of work

1. Draw atoms through the registry; click and Backspace behavior; tests in the view (M3).
2. Typeahead engine generalized from the insert menu (M2, it is in M2's scope).
3. `Host` trait with deny defaults and a null host (M3).
4. Mention, page link, date atoms with pickers (M3).
5. Image and file blocks, paste and drop through `Host`, resize (M3).
6. Bookmark and equation blocks, inline equation (M3).
7. Columns island with drag to the side (M3).
8. View-factory interface; adapters registered outside (M3 for view and grid blocks, canvas later).
9. Alt text and roles (M6).

## Open questions

- Is a mention's label refreshed from the host on load, or only its snapshot shown?
- Should deleting the character before an atom turn the atom back into its trigger text?
- Who renders equations: the component library or the host?
- Does a caption count toward find and replace? Proposed: yes, it is block text.
- Maximum columns in a columns block, and whether columns may nest.
