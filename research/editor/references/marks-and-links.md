# References: Marks and links

How the best editors build what [features/marks-and-links.md](../features/marks-and-links.md) lists. Links are to each project's default branch as of 2026-12-06.

## Mark model and toggling (MRK-01 to MRK-08, MRK-35)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/mark.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/mark.ts) | A mark is a value with a type and attributes; sets of marks are kept sorted so two equal sets compare equal. |
| ProseMirror | [`src/schema.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/schema.ts) | Each mark type declares `inclusive` and `excludes` in the schema, not in commands. |
| ProseMirror | [`src/commands.ts`](https://github.com/ProseMirror/prosemirror-commands/blob/master/src/commands.ts) | `toggleMark`: remove only when the whole range has the mark; skip nodes that do not allow it. |
| ProseMirror | [`src/mark.ts`](https://github.com/ProseMirror/prosemirror-transform/blob/master/src/mark.ts), [`src/mark_step.ts`](https://github.com/ProseMirror/prosemirror-transform/blob/master/src/mark_step.ts) | Adding and removing a mark over a range as invertible steps. |
| Lexical | [`LexicalTextNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/nodes/LexicalTextNode.ts) | Formats as a bit field on a text node; neighbors with equal format merge in normalization. |
| Lexical | [`range-selection.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-selection/src/range-selection.ts) | Patching style over a selection that spans nodes. |
| Slate | [`add-mark.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/editor/add-mark.ts), [`remove-mark.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/editor/remove-mark.ts) | Marks as properties of text leaves; a collapsed selection stores them on the editor instead. |
| Slate | [`richtext.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/richtext.tsx) | The smallest complete toggle and active-state example. |
| Tiptap | [`toggleMark.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/commands/toggleMark.ts), [`Mark.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/Mark.ts) | A mark extension bundles schema, commands, keys and rules in one unit. |
| BlockNote | [`StyleManager.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/editor/managers/StyleManager.ts), [`styles/createSpec.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/schema/styles/createSpec.ts) | Styles as a typed map (boolean or string valued), the shape our `Marks` has. |
| Loro | [`richtext.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/container/richtext.rs), [`style_range_map.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/container/richtext/style_range_map.rs) | Marks as style anchors in the replicated text; how overlapping styles of one key resolve. |
| Yrs | [`types/text.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/types/text.rs) | Formatting attributes as markers inside the sequence, and the delta form they read back as. |
| Automerge | [`marks.rs`](https://github.com/automerge/automerge/blob/main/rust/automerge/src/marks.rs) | Marks with an expand policy fixed when the mark is made. |
| cosmic-text | [`attrs.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/attrs.rs) | Attribute spans over a line as a range list, for the layout side. |
| Floem | [`rich_text.rs`](https://github.com/lapce/floem/blob/main/src/views/rich_text.rs), [`attrs.rs`](https://github.com/lapce/floem/blob/main/renderer/src/text/attrs.rs) | A rich text view fed by attribute spans. |
| Zed | [`text.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/elements/text.rs) | Styled and interactive text elements built from highlight ranges. |

## Edges, pending marks and exclusion (MRK-09 to MRK-12)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/transaction.ts`](https://github.com/ProseMirror/prosemirror-state/blob/master/src/transaction.ts), [`src/state.ts`](https://github.com/ProseMirror/prosemirror-state/blob/master/src/state.ts) | Stored marks live on the state, are set by a transaction and cleared by any other change. |
| ProseMirror | [`src/resolvedpos.ts`](https://github.com/ProseMirror/prosemirror-model/blob/master/src/resolvedpos.ts) | The marks at a position take the node before, minus non-inclusive marks that end there. |
| Slate | [`marks.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/editor/marks.ts) | Which marks apply at a caret, including at the edge of a block. |
| Lexical | [`LexicalSelection.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalSelection.ts) | The selection carries its own format for the next insertion. |
| Loro | [`config.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/container/richtext/config.rs) | Expand behavior (before, after, both, none) configured per style key for the whole document. |
| Tiptap | [`code.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-code/src/code.ts) | Inline code excludes every other mark and is not inclusive. |

## Links (MRK-13 to MRK-21)

| Project | Source | What to take from it |
|---|---|---|
| Tiptap | [`link.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-link/src/link.ts) | Protocol allow-list, validation hook, non-inclusive edges. |
| Tiptap | [`autolink.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-link/src/helpers/autolink.ts), [`pasteHandler.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-link/src/helpers/pasteHandler.ts), [`clickHandler.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-link/src/helpers/clickHandler.ts) | Autolink after a word boundary, paste of an address over a selection, click handling. |
| Tiptap | [`unlinkTrailingWhitespace.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-link/src/helpers/unlinkTrailingWhitespace.ts) | Keeps trailing space out of a link. |
| Lexical | [`LexicalLinkNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-link/src/LexicalLinkNode.ts), [`LexicalAutoLinkExtension.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-link/src/LexicalAutoLinkExtension.ts), [`ClickableLinkExtension.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-link/src/ClickableLinkExtension.ts) | Link as an inline element, autolink matchers, modifier-click to open. |
| Lexical | [`FloatingLinkEditorPlugin`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/FloatingLinkEditorPlugin/index.tsx) | The link editor popover: view, edit, remove, Escape. |
| Slate | [`inlines.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/inlines.tsx) | Links as inline elements and the caret problems at their edges. |
| BlockNote | [`LinkToolbar.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/LinkToolbar/LinkToolbar.ts), [`protocols.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/LinkToolbar/protocols.ts) | Hover toolbar on a link and its scheme list. |
| BlockNote | [`linkDetector.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/tiptap-extensions/Link/helpers/linkDetector.ts) | Address detection without a general URL library. |
| Zed | [`hover_links.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/hover_links.rs) | Modifier-hover underline and modifier-click navigation in a GPU editor. |

## Colors and highlight (MRK-22 to MRK-27)

| Project | Source | What to take from it |
|---|---|---|
| Tiptap | [`highlight.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-highlight/src/highlight.ts) | One highlight mark with an optional color, and its `==` rule. |
| Tiptap | [`color.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-text-style/src/color/color.ts), [`background-color.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-text-style/src/background-color/background-color.ts) | Color as an attribute of a shared text-style mark. |
| BlockNote | [`TextColorExtension.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/tiptap-extensions/TextColor/TextColorExtension.ts), [`BackgroundColorExtension.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/tiptap-extensions/BackgroundColor/BackgroundColorExtension.ts), [`defaultColors.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/editor/defaultColors.ts) | Colors as names resolved by the theme, as ours are. |
| Zed | [`custom_highlights.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/display_map/custom_highlights.rs) | Background and text highlights as a display layer over the buffer. |

## Toolbar and typed marks (MRK-28 to MRK-31)

| Project | Source | What to take from it |
|---|---|---|
| Tiptap | [`bubble-menu-plugin.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-bubble-menu/src/bubble-menu-plugin.ts) | When a floating toolbar shows, and how it follows the selection. |
| Lexical | [`FloatingTextFormatToolbarPlugin`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/FloatingTextFormatToolbarPlugin/index.tsx) | Active states read from the selection on every update. |
| Slate | [`hovering-toolbar.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/hovering-toolbar.tsx) | Minimal floating toolbar. |
| BlockNote | [`FormattingToolbar.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/FormattingToolbar/FormattingToolbar.ts) | Toolbar state kept apart from its drawing. |
| Tiptap | [`markInputRule.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/inputRules/markInputRule.ts), [`unsetAllMarks.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/commands/unsetAllMarks.ts) | Inline Markdown typed into marks; clear formatting. |
| Lexical | [`MarkdownShortcuts.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-markdown/src/MarkdownShortcuts.ts) | Text-format transformers that fire on the closing delimiter. |

## Comment and suggestion marks, collaboration (MRK-37 to MRK-40)

| Project | Source | What to take from it |
|---|---|---|
| Lexical | [`MarkNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-mark/src/MarkNode.ts), [`CommentPlugin`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/CommentPlugin/index.tsx) | A mark that carries thread IDs; overlapping threads. |
| BlockNote | [`comments/mark.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/comments/mark.ts), [`suggestionMarks.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/pm-nodes/suggestionMarks.ts) | Comment and insertion, deletion and modification marks. |
| ProseMirror | [`src/changeset.ts`](https://github.com/ProseMirror/prosemirror-changeset/blob/master/src/changeset.ts) | Tracking inserted and deleted ranges for a suggestion view. |
| ProseMirror | [`src/decoration.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/decoration.ts) | Decorations that never enter the document, mapped through changes. |
| Loro | [`undo/text_styles.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/undo/text_styles.rs) | Undo of style changes without touching others' edits. |
| Loro binding | [`text-style.ts`](https://github.com/loro-dev/loro-prosemirror/blob/main/src/text-style.ts) | Registering each mark's expand rule with the replicated text. |
| Automerge binding | [`schema.ts`](https://github.com/automerge/automerge-prosemirror/blob/main/src/schema.ts) | Mapping editor marks to replicated marks and back. |
