# Features: Embeds and inline atoms

Specification: B4 (inline atoms), B5 (atoms under a non-expanding mark), B6 (tier 2 and 3 blocks), B9 (islands, embeds as single rows), B10 (files and images through `Host`), B11 (pickers), B13 (`Host`), B18 (adapters). Strategy: [strategy/embeds-and-atoms.md](../strategy/embeds-and-atoms.md). Test plan: [qa/embeds-and-atoms.md](../qa/embeds-and-atoms.md). References: [references/embeds-and-atoms.md](../references/embeds-and-atoms.md).

| ID | Feature or interaction | Status | In our code |
|---|---|---|---|
| EMB-01 | Inline atom in the model: one placeholder character with a kind and attributes, one run per atom | done | `Atom`, `Run::atom` in `crates/editor-model/src/inline.rs`; `crates/editor-model/tests/model.rs` |
| EMB-02 | Atoms in the store: a placeholder under a non-expanding mark that carries the attributes | done | `atom_value` in `crates/editor-store/src/convert.rs` |
| EMB-03 | Atoms survive JSON, Markdown, HTML and plain text, known or not | done | Test `unknown_blocks_and_atoms_survive_every_format` in `crates/editor-blocks/tests/formats.rs` |
| EMB-04 | Atoms in Markdown and HTML export read as their label | done | `crates/editor-formats/src/markdown.rs` (the `label` attribute, else the kind); `html.rs` (`@kind`) |
| EMB-05 | An atom is drawn as an inline element | missing | `docs/FEATURES.md` 5: no atom is drawn; R3 is met, the view does not use it yet |
| EMB-06 | The caret steps over an atom as one character; Backspace removes it whole | partial | One placeholder character, so offsets step over it; not tested in the view since none is drawn |
| EMB-07 | Clicking an atom selects it or opens its target | missing | The seam reports the atom under a point (B9); no handler |
| EMB-08 | Mention: `@` opens a picker fed by `Host`, the choice inserts an atom | missing | `docs/FEATURES.md` 54, 89; needs `Host::search_mentions` |
| EMB-09 | Page link: `[[` opens a picker, the choice inserts an atom | missing | Needs typeahead triggers (B6) and `Host` |
| EMB-10 | Date atom with a picker | missing | M3 |
| EMB-11 | Inline equation atom | missing | M3; `docs/FEATURES.md` 53 |
| EMB-12 | Emoji from `:` typeahead (inserts text, not an atom) | missing | Typeahead triggers other than `/` are not built |
| EMB-13 | Typeahead triggers as an extension point (`/`, `@`, `[[`, `:`) | partial | `/` only: `menu_trigger`, `menu_query` in `crates/editor-commands/src/menu.rs` |
| EMB-14 | `Host` trait: resolve image, store file, open link, search mentions, embed | missing | `docs/FEATURES.md` 100; links open through the platform (`crates/editor-gpui/src/link.rs`) |
| EMB-15 | A host with no capabilities gives a working text editor with placeholders | missing | Follows `Host`; today no block needs it |
| EMB-16 | Image block: source reference, alt text, caption, width | missing | `docs/FEATURES.md` 51 |
| EMB-17 | Image resize by dragging a corner; alignment | missing | M3 |
| EMB-18 | Paste an image from the clipboard as an image block through `Host` | missing | `docs/FEATURES.md` 76 |
| EMB-19 | Files dropped from outside go to `Host` and become image or file blocks | missing | `docs/FEATURES.md` 71 |
| EMB-20 | Upload progress and failure shown in the block | missing | M3 |
| EMB-21 | File block: name, size, open through `Host` | missing | M3 |
| EMB-22 | Bookmark block: an address with title, description and image from `Host` | missing | M3 |
| EMB-23 | Pasting an address offers a bookmark or an embed | missing | M3 |
| EMB-24 | Equation block with a source editor and a rendered form | missing | `docs/FEATURES.md` 53 |
| EMB-25 | Columns: a layout island that lays out its own children | missing | `docs/FEATURES.md` 52; B9 |
| EMB-26 | Dragging a block to the side of another makes columns; resizing columns | missing | M3 |
| EMB-27 | A text selection never ends inside columns it did not start in | missing | `docs/FEATURES.md` 39 |
| EMB-28 | View block: embeds a view from the views engine through an adapter | missing | `docs/FEATURES.md` 56; the adapter lives outside this repository (rule 14); V1 is met there |
| EMB-29 | Grid block: embeds a grid over a host data source | missing | Same; adapter outside this repository |
| EMB-30 | Canvas block | missing | Same |
| EMB-31 | View-factory interface the adapters register with | missing | Specification B6; not defined in `crates/editor-gpui/src` |
| EMB-32 | An embed is one row hosting an element; it is selected, moved and deleted as a block | missing | B9; block selection and drag already work for any block (`crates/editor-gpui/src/drag.rs`) |
| EMB-33 | Blocks with no text are kept by every format, with a fenced fallback in Markdown | done | `crates/editor-formats/src/markdown.rs`; applies to any type with no Markdown form |
| EMB-34 | Images and files resolve only through `Host`; the engine fetches nothing | done | Headless crates touch no network or file (rule 3; `cargo xtask deps`); nothing in the view fetches |
| EMB-35 | Captions as rich text on image, file and embed blocks | missing | M3 |
| EMB-36 | Alt text and names for assistive technology | missing | B15, M6 |
