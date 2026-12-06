# References: Chrome and presets

How the best editors build what [features/chrome.md](../features/chrome.md) lists. Links are to each project's default branch as of 2026-12-06.

## Insert menu and typeahead triggers (CHR-01 to CHR-10, CHR-35)

| Project | Source | What to take from it |
|---|---|---|
| Tiptap | [`packages/suggestion/src/suggestion.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/suggestion/src/suggestion.ts) | One trigger utility behind slash commands, mentions and emoji: a trigger character, a query range, callbacks for start, update, key and exit. The shape of our typeahead extension point |
| Tiptap | [`packages/suggestion/src/findSuggestionMatch.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/suggestion/src/findSuggestionMatch.ts) | When a trigger counts: allowed prefixes, spaces in queries, start of line only |
| Tiptap | [`packages/suggestion/src/plugin/state.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/suggestion/src/plugin/state.ts) | The menu's state machine kept apart from its view |
| Tiptap | [`packages/extension-mention/src/mention.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-mention/src/mention.ts) | A mention as an inline atom inserted by a trigger; Backspace turns it back into its query |
| Lexical | [`packages/lexical-react/src/LexicalTypeaheadMenuPlugin.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/LexicalTypeaheadMenuPlugin.tsx) | Generic typeahead: trigger matching, anchoring to the caret, option list with keys |
| Lexical | [`packages/lexical-playground/src/plugins/ComponentPickerPlugin/index.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/ComponentPickerPlugin/index.tsx) | A slash menu with keywords per option and options made from the query itself (a table of typed size) |
| Lexical | [`packages/lexical-playground/src/plugins/MentionsExtension/index.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/MentionsExtension/index.tsx) | Mentions with an asynchronous lookup and a cache |
| BlockNote | [`packages/core/src/extensions/SuggestionMenu/SuggestionMenu.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/SuggestionMenu/SuggestionMenu.ts) | Suggestion menus for any trigger character in a block editor; the query is shown as a decoration |
| BlockNote | [`packages/core/src/extensions/SuggestionMenu/getDefaultSlashMenuItems.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/SuggestionMenu/getDefaultSlashMenuItems.ts) | Items with group, aliases, subtext and a key hint; which items appear depends on the schema |
| BlockNote | [`packages/core/src/util/combineByGroup.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/util/combineByGroup.ts) | Merging item lists from several sources while keeping groups together (CHR-07, CHR-08) |
| BlockNote | [`packages/core/src/emoji-data/searchEmojis.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/emoji-data/searchEmojis.ts) | Emoji search behind the `:` trigger |
| Slate | [`site/examples/ts/mentions.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/mentions.tsx) | The smallest mention picker: detect the trigger before the caret, show a list at its rectangle |
| Zed | [`crates/editor/src/code_context_menus.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/code_context_menus.rs) | A filtered menu at the caret in our UI framework: fuzzy matching, selection kept across updates, scrolling the list to the selected row |
| Zed | [`crates/editor/src/completions.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/completions.rs) | Trigger characters, query ranges and re-filtering as typing goes on |
| Lapce | [`lapce-app/src/palette.rs`](https://github.com/lapce/lapce/blob/master/lapce-app/src/palette.rs) | A filtered command list with fuzzy scoring run off the UI thread |

## Block handle and block menu (CHR-11 to CHR-21)

| Project | Source | What to take from it |
|---|---|---|
| BlockNote | [`packages/core/src/extensions/SideMenu/SideMenu.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/SideMenu/SideMenu.ts) | The side menu: which block is hovered, when the menu freezes (while its menu is open) and when it hides (while typing) |
| BlockNote | [`packages/core/src/extensions/SideMenu/sideMenuHover.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/SideMenu/sideMenuHover.ts) | Finding the hovered block from the pointer, including the gutter left of the text |
| BlockNote | [`packages/core/src/extensions/SideMenu/dragging.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/SideMenu/dragging.ts) | Starting a drag from the handle with the block or the multi-block selection |
| BlockNote | [`packages/core/src/blocks/defaultBlockTypeItems.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/blocks/defaultBlockTypeItems.ts) | The turn-into list derived from the schema |
| Tiptap | [`packages/extension-drag-handle/src/drag-handle-plugin.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-drag-handle/src/drag-handle-plugin.ts) | A handle positioned beside the hovered node; locked while its menu is open; hidden on typing |
| Tiptap | [`packages/extension-drag-handle/src/helpers/findBestDragTarget.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-drag-handle/src/helpers/findBestDragTarget.ts) | Scoring which nested node the handle should act on |
| Lexical | [`packages/lexical-react/src/LexicalDraggableBlockPlugin.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/LexicalDraggableBlockPlugin.tsx) | Handle and target line as a plugin with host-supplied elements |
| Lexical | [`packages/lexical-playground/src/plugins/DraggableBlockPlugin/index.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/DraggableBlockPlugin/index.tsx) | The add button beside the handle (CHR-21) |
| Lexical | [`packages/lexical-react/src/LexicalNodeContextMenuPlugin.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/LexicalNodeContextMenuPlugin.tsx) | A context menu on a node with items that can be disabled or hidden by state |
| Zed | [`crates/editor/src/mouse_context_menu.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/mouse_context_menu.rs) | A context menu in our UI framework anchored to a position in the text so it moves on scroll, with focus returned to the editor on dismissal |

## Format toolbar, colors, link editing (CHR-22 to CHR-30)

| Project | Source | What to take from it |
|---|---|---|
| Tiptap | [`packages/extension-bubble-menu/src/bubble-menu-plugin.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-bubble-menu/src/bubble-menu-plugin.ts) | A floating menu over the selection: a `shouldShow` rule, a delay so it does not flicker during a drag, repositioning on scroll and resize |
| Tiptap | [`packages/extension-floating-menu/src/floating-menu-plugin.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-floating-menu/src/floating-menu-plugin.ts) | The menu shown on an empty line |
| Lexical | [`packages/lexical-playground/src/plugins/FloatingTextFormatToolbarPlugin/index.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/FloatingTextFormatToolbarPlugin/index.tsx) | Reading the selection's formats to show each button on or off; hidden while the pointer is down |
| Lexical | [`packages/lexical-playground/src/plugins/FloatingLinkEditorPlugin/index.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/FloatingLinkEditorPlugin/index.tsx) | A link popover with view and edit modes (CHR-30) |
| Lexical | [`packages/lexical-utils/src/positionNodeOnRange.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-utils/src/positionNodeOnRange.ts) | Placing floating elements from a range's rectangles |
| BlockNote | [`packages/core/src/extensions/FormattingToolbar/FormattingToolbar.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/FormattingToolbar/FormattingToolbar.ts) | When the toolbar shows: not for an empty selection, not in code, not while dragging |
| BlockNote | [`packages/core/src/extensions/LinkToolbar/LinkToolbar.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/LinkToolbar/LinkToolbar.ts) | The link toolbar on hover and on caret |
| BlockNote | [`packages/core/src/extensions/LinkToolbar/protocols.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/LinkToolbar/protocols.ts) | Allowed link protocols in one place |
| BlockNote | [`packages/core/src/editor/defaultColors.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/editor/defaultColors.ts) | Colors as names resolved by the theme, as ours are |
| BlockNote | [`packages/core/src/extensions-shared/UiElementPosition.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions-shared/UiElementPosition.ts) | One state type for every floating element: shown or not, and the rectangle it refers to. The headless half of chrome |
| Tiptap | [`packages/extension-link/src/helpers/clickHandler.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-link/src/helpers/clickHandler.ts) | When a click on a link opens it |
| Slate | [`site/examples/ts/hovering-toolbar.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/hovering-toolbar.tsx) | The whole pattern in one short file |
| Zed | [`crates/editor/src/hover_popover.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/hover_popover.rs) | Popovers in our UI framework: delay, staying open while the pointer is inside, dismissal on edit |
| Zed | [`crates/gpui/src/elements/anchored.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/elements/anchored.rs) | The element that keeps a popover inside the window and flips it to the other side (CHR-44) |
| Zed | [`crates/editor/src/hover_links.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/hover_links.rs) | Links that show as followable only while the modifier is held |

## Placeholders and block controls (CHR-31 to CHR-34)

| Project | Source | What to take from it |
|---|---|---|
| Tiptap | [`packages/extensions/src/placeholder/placeholder.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extensions/src/placeholder/placeholder.ts) | Placeholders as decorations, per node type, only on the node with the caret or on every empty node |
| BlockNote | [`packages/core/src/extensions/Placeholder/Placeholder.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/Placeholder/Placeholder.ts) | A placeholder per block type plus one for the empty document |
| Lexical | [`packages/lexical-text/src/canShowPlaceholder.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-text/src/canShowPlaceholder.ts) | The rule: never during composition |
| Lexical | [`packages/lexical-playground/src/plugins/CodeActionMenuPlugin/index.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/CodeActionMenuPlugin/index.tsx) | Controls that float on a code block: language name, copy |
| BlockNote | [`packages/core/src/blocks/Code/block.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/blocks/Code/block.ts) | A code block with a language select drawn inside the block |
| BlockNote | [`packages/core/src/extensions/TableHandles/TableHandles.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/TableHandles/TableHandles.ts) | Row and column handles: which cell is hovered, drag to reorder, the add buttons at the table's edges |
| Lexical | [`packages/lexical-playground/src/plugins/TableActionMenuPlugin/index.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/TableActionMenuPlugin/index.tsx) | The per-cell action menu |
| ProseMirror | [`src/columnresizing.ts`](https://github.com/ProseMirror/prosemirror-tables/blob/master/src/columnresizing.ts) | Column resize handles as decorations, with the width committed on release |

## Presets, submit policy, read-only (CHR-36 to CHR-41)

| Project | Source | What to take from it |
|---|---|---|
| Tiptap | [`packages/core/src/Editor.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/Editor.ts) | `editable` as editor state that every plugin can read; switching it without rebuilding the editor |
| Tiptap | [`packages/core/src/ExtensionManager.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/ExtensionManager.ts) | A preset is a list of extensions: the block set, keys and menus all follow from it |
| Lexical | [`packages/lexical-react/src/LexicalPlainTextPlugin.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/LexicalPlainTextPlugin.tsx) | A reduced editor made by registering less |
| Lexical | [`packages/lexical-react/src/useLexicalEditable.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/useLexicalEditable.ts) | Chrome subscribing to the editable flag |
| Lexical | [`packages/lexical-react/src/LexicalCharacterLimitPlugin.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/LexicalCharacterLimitPlugin.tsx) | A composer's character limit shown as a count with the overflow marked |
| BlockNote | [`packages/core/src/comments/CommentEditorSubmitExtension.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/comments/CommentEditorSubmitExtension.ts) | A comment composer where Enter submits; exactly our submit policy |
| Slate | [`site/examples/ts/read-only.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/read-only.tsx) | Read-only as a property of the view, not the document |
| Zed | [`crates/ui_input/src/input_field.rs`](https://github.com/zed-industries/zed/blob/main/crates/ui_input/src/input_field.rs) | A single-line field built on the full editor: the same engine in a compact mode |

## Focus, keys and accessibility of chrome (CHR-25, CHR-43, CHR-45)

| Project | Source | What to take from it |
|---|---|---|
| Lexical | [`packages/lexical-react/src/useLexicalRovingTabIndexRef.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/useLexicalRovingTabIndexRef.ts) | Roving focus in a toolbar: one tab stop, arrows move within. The pattern behind our Option-F10 mode |
| BlockNote | [`packages/core/src/extensions/LiveAnnouncer/LiveAnnouncer.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/LiveAnnouncer/LiveAnnouncer.ts) | Announcing actions taken from chrome |
| Zed | [`crates/gpui/src/key_dispatch.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/key_dispatch.rs) | Key contexts: how an open menu takes Enter and Escape before the editor does |
| Zed | [`crates/gpui/src/window/a11y.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/window/a11y.rs) | The UI framework's accessibility tree, where menu and toolbar roles go |
