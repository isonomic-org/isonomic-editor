# References

Feature for feature, where the best editors keep the code. The tables are in `references/<area>.md`, one section per group of feature IDs, each row a project, a link to the exact source file, and what to take from it. This page is the index.

Links are to each project's default branch as of 2026-12-06, and every one was checked against that branch's file tree on that day. They are not pinned to a commit, so a file may move; the path says what to look for.

## Projects

| Project | Repository | Branch | Parts used |
|---|---|---|---|
| ProseMirror | [`ProseMirror/prosemirror-model`](https://github.com/ProseMirror/prosemirror-model) | master | and its sibling repositories for state, view, transform, commands, history, input rules, keymap, tables, Markdown, collab, drop cursor, gap cursor, lists, search, changeset |
| Lexical | [`facebook/lexical`](https://github.com/facebook/lexical) | main | core, rich text, selection, history, lists, tables, Markdown, clipboard, HTML, links, the replicated binding, and the playground's plugins |
| Slate | [`ianstormtaylor/slate`](https://github.com/ianstormtaylor/slate) | main | core, the view layers, history, and the examples under `site/examples` |
| Tiptap | [`ueberdosis/tiptap`](https://github.com/ueberdosis/tiptap) | main | core and the extensions |
| BlockNote | [`TypeCellOS/BlockNote`](https://github.com/TypeCellOS/BlockNote) | main | core: block model, clipboard, exporters, side menu, suggestion menu, tables, comments, the replicated extensions |
| Yjs | [`yjs/yjs`](https://github.com/yjs/yjs) | main | with `yjs/y-prosemirror` (master) and `yjs/y-protocols` (master) |
| Automerge | [`automerge/automerge`](https://github.com/automerge/automerge) | main | with `automerge/automerge-prosemirror` (main) |
| Loro | [`loro-dev/loro`](https://github.com/loro-dev/loro) | main | with `loro-dev/loro-prosemirror` (main) |
| Yrs | [`y-crdt/y-crdt`](https://github.com/y-crdt/y-crdt) | main | the Rust port, under `yrs/` |
| Zed and GPUI | [`zed-industries/zed`](https://github.com/zed-industries/zed) | main | the `editor`, `text`, `rope`, `sum_tree`, `multi_buffer`, `search`, `markdown` and `gpui` crates |
| Lapce and Floem | [`lapce/lapce`](https://github.com/lapce/lapce) | master | with `lapce/floem` (main), which holds the editor core and views |
| cosmic-text | [`pop-os/cosmic-text`](https://github.com/pop-os/cosmic-text) | main | shaping, layout, buffer, editor |

## By area

| Area | Feature IDs | Links | Projects cited |
|---|---|---|---|
| [Document model](references/document-model.md) | `MOD` | 44 | ProseMirror, Lexical, Slate, Tiptap, BlockNote, Yjs, Automerge, Loro, Yrs, Zed, Lapce, cosmic-text |
| [Store and transactions](references/store-and-transactions.md) | `STO` | 56 | ProseMirror, Lexical, Slate, BlockNote, Yjs, Automerge, Loro, Yrs, Zed |
| [Undo and redo](references/undo-redo.md) | `UND` | 31 | ProseMirror, Lexical, Slate, Tiptap, BlockNote, Yjs, Automerge, Loro, Yrs, Zed, Lapce, cosmic-text |
| [Collaboration and sync](references/collaboration.md) | `COL` | 60 | ProseMirror, Lexical, Slate, Tiptap, BlockNote, Yjs, Automerge, Loro, Yrs, Zed |
| [Limits, normalization and robustness](references/limits-and-robustness.md) | `LIM` | 44 | ProseMirror, Lexical, Slate, Tiptap, BlockNote, Yjs, Automerge, Loro, Yrs, Zed, Lapce, cosmic-text |
| [Text editing](references/text-editing.md) | `TXT` | 52 | ProseMirror, Lexical, Slate, Tiptap, BlockNote, Yjs, Automerge, Loro, Yrs, Zed, Lapce, cosmic-text |
| [Positions and selection](references/selection.md) | `SEL` | 61 | ProseMirror, Lexical, Slate, Tiptap, BlockNote, Yjs, Automerge, Loro, Yrs, Zed, Lapce, cosmic-text |
| [Keyboard and input rules](references/keyboard-and-input-rules.md) | `KEY` | 58 | ProseMirror, Lexical, Slate, Tiptap, BlockNote, Zed, Lapce, cosmic-text |
| [IME and text input](references/ime.md) | `IME` | 42 | ProseMirror, Lexical, Slate, Tiptap, Yjs, Loro, Yrs, Zed, Lapce, cosmic-text |
| [Pointer and drag and drop](references/pointer-and-drag.md) | `PTR` | 61 | ProseMirror, Lexical, Slate, Tiptap, BlockNote, Zed, Lapce, cosmic-text |
| [Accessibility and languages](references/accessibility-and-languages.md) | `A11` | 59 | ProseMirror, Lexical, Slate, Tiptap, BlockNote, Loro, Yrs, Zed, Lapce, cosmic-text |
| [Marks and links](references/marks-and-links.md) | `MRK` | 66 | ProseMirror, Lexical, Slate, Tiptap, BlockNote, Automerge, Loro, Yrs, Zed, Lapce, cosmic-text |
| [Standard blocks](references/blocks.md) | `BLK` | 73 | ProseMirror, Lexical, Slate, Tiptap, BlockNote, Loro, Yrs, Zed, Lapce, cosmic-text |
| [Lists](references/lists.md) | `LST` | 52 | ProseMirror, Lexical, Slate, Tiptap, BlockNote, Yjs, Loro, Zed |
| [Tables](references/tables.md) | `TBL` | 52 | ProseMirror, Lexical, Slate, Tiptap, BlockNote, Yjs, Automerge, Loro, Yrs, Zed |
| [Embeds and inline atoms](references/embeds-and-atoms.md) | `EMB` | 63 | ProseMirror, Lexical, Slate, Tiptap, BlockNote, Automerge, Loro, Yrs, Zed, Lapce |
| [Extension API, agents and document services](references/extensions-and-agents.md) | `EXT` | 92 | ProseMirror, Lexical, Slate, Tiptap, BlockNote, Yjs, Automerge, Loro, Yrs, Zed, Lapce |
| [Clipboard and paste](references/clipboard-and-paste.md) | `CLP` | 44 | ProseMirror, Lexical, Slate, Tiptap, BlockNote, Zed, Lapce |
| [Formats](references/formats.md) | `FMT` | 61 | ProseMirror, Lexical, Slate, Tiptap, BlockNote, Yjs, Automerge, Loro, Yrs, Zed |
| [Chrome and presets](references/chrome.md) | `CHR` | 60 | ProseMirror, Lexical, Slate, Tiptap, BlockNote, Zed, Lapce |
| [Find and replace](references/find-and-replace.md) | `FND` | 38 | ProseMirror, Lexical, Slate, Tiptap, BlockNote, Yjs, Automerge, Loro, Yrs, Zed, Lapce |
| [Rendering and performance](references/rendering-and-performance.md) | `RND` | 65 | ProseMirror, Lexical, Slate, Tiptap, BlockNote, Yjs, Loro, Zed, Lapce, cosmic-text |
| **All** | | **1234** | |

## What the references agree on

Read across the 22 files, the same lessons repeat. Each is argued in the strategy file of its area.

1. **A small closed set of operations and one way to apply them.** Every editor here has it. With block IDs as addresses we need no position mapping.
2. **Anything long-lived is an anchor, not an offset.** Selections, comments, remote carets, search matches kept across edits.
3. **Normalize after every change, deterministically, without deleting.** Editors that refuse invalid edits instead lose content after a merge.
4. **Bindings between an editor tree and a replicated tree are where the bugs are.** We own both sides in one store and have no binding.
5. **Undo under collaboration belongs to the replicated document,** scoped by origin, with selections saved as relative positions.
6. **Presence is beside the document,** ephemeral, with expiry; remote carets are decorations.
7. **Input methods need guards, not cleverness:** no input rules, typeahead or rewrites while text is being composed, and a real rectangle for the candidate window.
8. **Draw only what is in view, measure lazily, and anchor scroll to a row.** The GPU editors keep a balanced tree of row heights; the web editors that do not, stall on long documents.
9. **Menus, toolbars and pickers are one typeahead and one popover pattern each,** reused for slash commands, mentions and links.
10. **Clipboard carries several flavors:** a lossless private one, a structured public one, and plain text; paste goes through an allow-list.
