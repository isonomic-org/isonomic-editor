# References: Accessibility and languages

How the best editors build what [features/accessibility-and-languages.md](../features/accessibility-and-languages.md) lists. Links are to each project's default branch as of 2026-12-06.

## Roles, names and state (A11-01 to A11-06)

| Project | Source | What to take from it |
|---|---|---|
| Zed | [`window/a11y.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/window/a11y.rs) | The UI framework's accessibility tree built per window from elements during a frame. This is the layer our rows must feed. |
| Zed | [`src/_accessibility.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/_accessibility.rs) | The framework's own notes on its accessibility model: roles, labels, actions, focus. |
| Zed | [`examples/a11y.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/examples/a11y.rs) | A small example that gives elements roles and names; the pattern to copy for a row. |
| Zed | [`elements/div.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/elements/div.rs) | Where an element declares its role, label and state alongside its handlers. |
| Lexical | [`src/LexicalContentEditable.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/LexicalContentEditable.tsx) | The attributes a web editor root exposes: a text box role, multi-line, a label, described-by, read-only and disabled states. |
| Slate | [`components/editable.tsx`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate-react/src/components/editable.tsx) | The same on another editor, plus what is hidden from assistive technology (zero-width fillers, placeholders). |
| ProseMirror | [`src/index.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/index.ts) | Attributes on the editable root supplied by the host through props. |
| BlockNote | [`ListAccessibility/ListAccessibility.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/ListAccessibility/ListAccessibility.ts) | Giving flat list-item blocks the list semantics a screen reader expects (position in set, level), which is our case exactly: nesting is children, not list containers. |
| Tiptap | [`task-item/task-item.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-list/src/task-item/task-item.ts) | A to-do as a real checkbox with a label, so its checked state is announced. |
| Tiptap | [`src/details.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-details/src/details.ts) | A collapsible block exposing expanded and collapsed state. |
| Tiptap | [`extensions/tabindex.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/extensions/tabindex.ts) | Making the editor reachable in the focus order. |

## Announcements (A11-07, A11-08)

| Project | Source | What to take from it |
|---|---|---|
| BlockNote | [`LiveAnnouncer/LiveAnnouncer.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/LiveAnnouncer/LiveAnnouncer.ts) | A live announcer the editor's commands call with a message (block moved, type changed). |
| Lexical | [`src/useLexicalAriaLiveRegion.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/useLexicalAriaLiveRegion.ts) | A live region owned by the editor for its announcements. |
| Lexical | [`src/HeadingAnnounceExtension.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-rich-text/src/HeadingAnnounceExtension.ts) | Announcing a heading's level when the caret enters or a block becomes a heading. |
| Lexical | [`src/AutoLinkAnnounceExtension.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-link/src/AutoLinkAnnounceExtension.ts) | Announcing that typed text became a link. |
| BlockNote | [`i18n/dictionary.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/i18n/dictionary.ts) | Every string of the chrome, announcements included, in one dictionary. |

## Keyboard-only use and focus (A11-09 to A11-13)

| Project | Source | What to take from it |
|---|---|---|
| Lexical | [`src/useLexicalRovingTabIndexRef.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/useLexicalRovingTabIndexRef.ts) | A roving tab stop for toolbars: one stop in the focus order, arrows inside. |
| Lexical | [`src/useLexicalFocusTrapRef.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/useLexicalFocusTrapRef.ts) | Trapping focus inside a popover until it closes. |
| Lexical | [`src/useLexicalFocusManagerRef.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/useLexicalFocusManagerRef.ts) | Returning focus to the editor, with the selection kept, when a popover closes. |
| Lexical | [`src/LexicalTabIndentationPlugin.tsx`](https://github.com/facebook/lexical/blob/main/packages/lexical-react/src/LexicalTabIndentationPlugin.tsx) | The Tab conflict: indentation versus leaving the editor, and how one editor resolves it. |
| BlockNote | [`NodeSelectionKeyboard/NodeSelectionKeyboard.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/NodeSelectionKeyboard/NodeSelectionKeyboard.ts) | Keys that act on a selected block with no text, so such blocks are reachable without a pointer. |
| BlockNote | [`FormattingToolbar/FormattingToolbar.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/extensions/FormattingToolbar/FormattingToolbar.ts) | When the toolbar shows and how it yields to the keyboard. |
| Tiptap | [`extensions/focusEvents.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/extensions/focusEvents.ts) | Focus and blur as editor events. |
| Tiptap | [`commands/focus.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/commands/focus.ts) | Focus as a command with a position (start, end, all). |
| ProseMirror | [`src/gapcursor.ts`](https://github.com/ProseMirror/prosemirror-gapcursor/blob/master/src/gapcursor.ts) | Reaching places between blocks that have no text position from the keyboard. |
| Zed | [`src/key_dispatch.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/key_dispatch.rs) | Focus and key dispatch in the UI framework: the focused element's context decides what a key does. |
| Zed | [`src/actions.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/actions.rs) | Every pointer feature also exists as a named action a key can be bound to. |

## The focused text for screen readers (A11-14, A11-15)

| Project | Source | What to take from it |
|---|---|---|
| Zed | [`window/a11y.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/window/a11y.rs) | What the framework can expose today for a text element; the place a host-owned leaf's text, selection and caret (our request R6) would be added. |
| Zed | [`src/window.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui_macos/src/window.rs) | The macOS window and view layer, where the platform's accessibility and text input protocols are implemented. |
| Zed | [`src/input.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/input.rs) | The text input contract already exposes text for a range, the selection and bounds for a range; a screen reader needs the same three things. |
| ProseMirror | [`src/selection.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/selection.ts) | Web editors get this free by keeping the platform selection in step with their own; this file is the cost of that. |
| Lexical | [`src/selectionAlwaysOnDisplay.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-utils/src/selectionAlwaysOnDisplay.ts) | Keeping a visible selection when focus moves to the chrome. |

## Bidirectional text and scripts (A11-16 to A11-21)

| Project | Source | What to take from it |
|---|---|---|
| cosmic-text | [`src/bidi_para.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/bidi_para.rs) | Splitting text into paragraphs and resolving embedding levels. |
| cosmic-text | [`src/shape.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/shape.rs) | Shaping runs per script and direction, reordering visual runs on a line, font fallback per cluster. |
| cosmic-text | [`src/layout.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/layout.rs) | Glyphs carry their level, so a caret can be drawn on the correct side. |
| cosmic-text | [`src/buffer.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/buffer.rs) | Visual left and right cursor motion across direction boundaries, with affinity. |
| cosmic-text | [`fallback/mod.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/font/fallback/mod.rs) | Font fallback by script and locale. |
| Zed | [`text_system/line_layout.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/text_system/line_layout.rs) | The framework's line layout: runs, glyph positions, index for x and x for index. |
| Zed | [`text_system/font_fallbacks.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/text_system/font_fallbacks.rs) | Font fallback lists. |
| Zed | [`text_system/line_wrapper.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/text_system/line_wrapper.rs) | Wrapping boundaries, including text with no spaces. |
| Lexical | [`nodes/LexicalElementNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/nodes/LexicalElementNode.ts) | A direction per block, detected from its text and stored on the element. |
| Lexical | [`src/LexicalReconciler.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalReconciler.ts) | Applying the detected direction when a block is drawn. |
| Tiptap | [`extensions/textDirection.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/extensions/textDirection.ts) | Direction as an editor option and per-node attribute. |
| Slate | [`components/editable.tsx`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate-react/src/components/editable.tsx) | Left and Right swapped in right-to-left blocks so the keys stay visual. |
| Slate | [`utils/string.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate/src/utils/string.ts) | Character distance that knows right-to-left text, emoji sequences and combining marks. |
| Floem | [`editor-core/src/word.rs`](https://github.com/lapce/floem/blob/main/editor-core/src/word.rs) | Word boundary classes, for comparison in scripts without spaces. |
| Loro | [`richtext/richtext_state.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/container/richtext/richtext_state.rs) | Index conversion between bytes, Unicode scalars and UTF-16 inside the replicated text, so cluster-safe offsets stay cheap. |
| Yrs | [`types/text.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/types/text.rs) | The offset kind (bytes or UTF-16) is a per-document choice, a warning about mixing units between peers. |

## Spell-check and decorations (A11-22)

| Project | Source | What to take from it |
|---|---|---|
| ProseMirror | [`src/decoration.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/decoration.ts) | Inline decorations over ranges that never enter the document: the mechanism for spelling underlines. |
| Slate | [`hooks/use-decorations.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate-react/src/hooks/use-decorations.ts) | Decorations computed per node by a host function. |
| Slate | [`ts/decorations-async.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/decorations-async.tsx) | Decorations that arrive asynchronously from a checker, the shape a host-supplied spell-check takes. |
| Tiptap | [`plugin/InvisibleCharactersPlugin.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/extension-invisible-characters/src/plugin/InvisibleCharactersPlugin.ts) | Recomputing decorations only for changed ranges. |
| Zed | [`display_map/custom_highlights.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/display_map/custom_highlights.rs) | Highlight ranges layered over text in a native editor. |
| Zed | [`src/diagnostics.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/diagnostics.rs) | Underlines from an external source with a popover on hover. |

## Motion, contrast and strings (A11-23 to A11-28)

| Project | Source | What to take from it |
|---|---|---|
| Zed | [`src/blink_manager.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/blink_manager.rs) | Caret blink that can be turned off by a setting. |
| Zed | [`src/cursor_animation.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/cursor_animation.rs) | Caret animation behind a setting, for reduced motion. |
| Zed | [`src/editor_settings.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/editor_settings.rs) | The settings a native editor offers for these. |
| BlockNote | [`src/locales.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/locales.ts) | Locales shipped with the editor. |
| BlockNote | [`editor/defaultColors.ts`](https://github.com/TypeCellOS/BlockNote/blob/main/packages/core/src/editor/defaultColors.ts) | Named colors with text and background values per theme. |
