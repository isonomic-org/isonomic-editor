# References: Keyboard and input rules

How the best editors build what [features/keyboard-and-input-rules.md](../features/keyboard-and-input-rules.md) lists. Links are to each project's default branch as of 2026-12-06.

## Key maps and dispatch (KEY-01, KEY-27, KEY-40)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/keymap.ts`](https://github.com/ProseMirror/prosemirror-keymap/blob/master/src/keymap.ts) | A key map is a plain object from a normalized key name to a command; `Mod-` means Command on macOS and Control elsewhere. |
| ProseMirror | [`src/commands.ts`](https://github.com/ProseMirror/prosemirror-commands/blob/master/src/commands.ts) | The base key map and its macOS additions, with commands chained so the first that applies wins. |
| ProseMirror | [`src/capturekeys.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/capturekeys.ts) | The few keys the view must handle itself because the platform gets them wrong around non-text content. |
| Lexical | [`src/LexicalKeyboardShortcuts.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalKeyboardShortcuts.ts) | Shortcut predicates in one file. |
| Lexical | [`src/LexicalCommands.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalCommands.ts) | Every key becomes a named command; handlers register with a priority and may stop the chain. |
| Lexical | [`src/LexicalEvents.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalEvents.ts) | Key down mapped to commands, with composition and platform quirks kept in one place. |
| Slate | [`utils/hotkeys.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate-dom/src/utils/hotkeys.ts) | Hotkey tables split into generic, macOS and Windows sets. |
| Slate | [`components/editable.tsx`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate-react/src/components/editable.tsx) | The full key-down handler of a web editor, including the fallbacks where the platform's own behaviour is kept. |
| Tiptap | [`extensions/keymap.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/extensions/keymap.ts) | The default key map as an extension others can override by priority. |
| Tiptap | [`commands/keyboardShortcut.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/commands/keyboardShortcut.ts) | Firing a shortcut by name, which is how tests press keys. |
| BlockNote | [`KeyboardShortcuts/KeyboardShortcutsExtension.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/tiptap-extensions/KeyboardShortcuts/KeyboardShortcutsExtension.ts) | A block editor's Enter, Backspace, Delete and Tab chains. |
| BlockNote | [`blocks/keyboard.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/schema/blocks/keyboard.ts) | Per-block-type keyboard behaviour declared with the block. |
| Zed | [`src/keymap.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/keymap.rs) | Bindings matched against a stack of contexts, with multi-key sequences and precedence by depth and order. |
| Zed | [`keymap/context.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/keymap/context.rs) | The context predicate language (`Editor && mode == full`). |
| Zed | [`src/key_dispatch.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/key_dispatch.rs) | The dispatch tree built during a frame: which focused element's actions a key reaches. |
| Zed | [`platform/keystroke.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/platform/keystroke.rs) | Parsing and printing keystrokes, and the key character an input method produced. |
| Zed | [`src/actions.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/actions.rs) | The editor's action list; every motion has a move and a select form. |
| Lapce | [`lapce-app/src/keypress.rs`](https://github.com/lapce/lapce/blob/master/lapce-app/src/keypress.rs) | Key press handling with pending multi-key sequences. |
| Lapce | [`keypress/condition.rs`](https://github.com/lapce/lapce/blob/master/lapce-app/src/keypress/condition.rs) | Conditions under which a binding applies. |
| Floem | [`keypress/mod.rs`](https://github.com/lapce/floem/blob/main/src/views/editor/keypress/mod.rs) | A default key handler for an embedded editor view. |

## Motion (KEY-02 to KEY-10)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/capturekeys.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/capturekeys.ts) | Arrow keys at the edge of a text block: when the view takes over to cross into the next block. |
| ProseMirror | [`src/domcoords.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/domcoords.ts) | "Is the caret at the edge of its text block in this direction", answered from layout. |
| Lexical | [`src/LexicalSelection.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalSelection.ts) | Move by character and word through the platform's selection modify call, then read the result back. |
| Slate | [`editor/positions.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/editor/positions.ts) | Positions by unit (character, word, line, block), the base for before and after. |
| Slate | [`utils/string.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/utils/string.ts) | Word and character distances with Unicode cases by hand. |
| Zed | [`src/movement.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/movement.rs) | Left, right, up, down with a goal column; word starts and ends; line starts with soft-wrap awareness. |
| Zed | [`scroll/actions.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/scroll/actions.rs) | Page and half-page motion tied to the visible line count. |
| Floem | [`editor-core/src/movement.rs`](https://github.com/lapce/floem/blob/main/editor-core/src/movement.rs) | The list of movements an editor core offers. |
| Floem | [`editor/movement.rs`](https://github.com/lapce/floem/blob/main/src/views/editor/movement.rs) | Applying those movements over visual lines. |
| cosmic-text | [`src/edit/mod.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/edit/mod.rs) | Motions and actions as an enum over a shaped buffer; up and down keep a horizontal position. |
| cosmic-text | [`src/buffer.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/buffer.rs) | Cursor motion over layout lines, including visual left and right in bidirectional text. |

## Input rules (KEY-28 to KEY-35)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/inputrules.ts`](https://github.com/ProseMirror/prosemirror-inputrules/blob/master/src/inputrules.ts) | A rule is a pattern ending at the caret and a handler; the plugin remembers the last firing so Backspace can undo it. |
| ProseMirror | [`src/rulebuilders.ts`](https://github.com/ProseMirror/prosemirror-inputrules/blob/master/src/rulebuilders.ts) | Builders for wrapping rules and text block type rules. |
| ProseMirror | [`src/rules.ts`](https://github.com/ProseMirror/prosemirror-inputrules/blob/master/src/rules.ts) | Typography rules. |
| Lexical | [`src/MarkdownShortcuts.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-markdown/src/MarkdownShortcuts.ts) | Shortcuts run on text changes at the caret: element, text format and text match kinds. |
| Lexical | [`src/MarkdownTransformers.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-markdown/src/MarkdownTransformers.ts) | One transformer serves import, export and the typed shortcut, so the three never disagree. |
| Slate | [`ts/markdown-shortcuts.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/markdown-shortcuts.tsx) | The smallest working version: check the text before the caret on space. |
| Tiptap | [`src/InputRule.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/InputRule.ts) | Rules that also run on composition end and on pasted text. |
| Tiptap | [`inputRules/textblockTypeInputRule.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/inputRules/textblockTypeInputRule.ts) | Paragraph to another block type. |
| Tiptap | [`inputRules/wrappingInputRule.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/inputRules/wrappingInputRule.ts) | Wrapping rules with a join predicate for adjacent lists. |
| Tiptap | [`inputRules/markInputRule.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/inputRules/markInputRule.ts) | Inline mark rules (`**x**`). |
| Tiptap | [`commands/undoInputRule.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/commands/undoInputRule.ts) | Undoing the last rule as a command bound to Backspace. |
| BlockNote | [`editor/inputRules.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/editor/inputRules.ts) | Input rules that turn the current block into another type while keeping its ID. |

## Typeahead triggers (KEY-36, KEY-37)

| Project | Source | What to take from it |
|---|---|---|
| Lexical | [`src/LexicalTypeaheadMenuPlugin.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/LexicalTypeaheadMenuPlugin.tsx) | A trigger function, a query, a menu anchored at the trigger, keyboard steps and selection. |
| Lexical | [`ComponentPickerPlugin/index.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/ComponentPickerPlugin/index.tsx) | The slash menu built on it. |
| Lexical | [`MentionsExtension/index.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-playground/src/plugins/MentionsExtension/index.tsx) | Mentions with an async lookup. |
| Tiptap | [`src/suggestion.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/suggestion/src/suggestion.ts) | One suggestion utility for every trigger character, with allowed prefixes and async items. |
| Tiptap | [`src/findSuggestionMatch.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/suggestion/src/findSuggestionMatch.ts) | Finding the trigger and query before the caret, including spaces in queries. |
| Tiptap | [`src/mention.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-mention/src/mention.ts) | Mention as an inline node fed by the suggestion utility. |
| BlockNote | [`SuggestionMenu/SuggestionMenu.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/SuggestionMenu/SuggestionMenu.ts) | A suggestion menu keyed by trigger character, drawn as a decoration while open. |
| BlockNote | [`SuggestionMenu/getDefaultSlashMenuItems.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/SuggestionMenu/getDefaultSlashMenuItems.ts) | Default slash items derived from the schema's block types. |
| Slate | [`ts/mentions.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/mentions.tsx) | A minimal mention picker over the word before the caret. |
| Zed | [`src/completions.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/completions.rs) | Completion menus in a native editor: trigger, filter, fuzzy match and confirm. |
| Zed | [`src/code_context_menus.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/code_context_menus.rs) | The menu itself: selection, scrolling, rendering. |

## Submit policy and read-only (KEY-38, KEY-39)

| Project | Source | What to take from it |
|---|---|---|
| BlockNote | [`comments/CommentEditorSubmitExtension.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/comments/CommentEditorSubmitExtension.ts) | A comment composer where Enter submits and a modified Enter breaks the line. |
| Tiptap | [`extensions/editable.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/extensions/editable.ts) | Read-only as one switch the view consults. |
| Lexical | [`src/useLexicalEditable.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/useLexicalEditable.ts) | Subscribing chrome to the editable state. |
| Zed | [`src/input_field.rs`](https://github.com/zed-industries/zed/blob/main/crates/ui_input/src/input_field.rs) | A single-line field built on the editor, for how a small preset differs from the full one. |
