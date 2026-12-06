# References: IME and text input

How the best editors build what [features/ime.md](../features/ime.md) lists. Links are to each project's default branch as of 2026-12-06.

## The platform text input contract (IME-01, IME-02, IME-08 to IME-10, IME-12, IME-13)

| Project | Source | What to take from it |
|---|---|---|
| Zed | [`src/input.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/input.rs) | The input handler trait an element implements: text for a range, selected range, marked range, unmark, replace, replace and mark, bounds for a range, character index for a point. All ranges are UTF-16. This is the contract our view implements. |
| Zed | [`src/platform.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/platform.rs) | The platform-side input handler type that wraps an element's handler for the duration of a frame. |
| Zed | [`examples/input.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui/examples/input.rs) | A complete small text field over this contract: marked range, UTF-16 conversion, bounds for the candidate window. The shortest correct example to compare against. |
| Zed | [`src/window.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui_macos/src/window.rs) | The macOS text input client: how the system's calls (insert text, set marked text, first rect for a range, attributed substring) reach the handler, and how key events are offered to the input method first. |
| Zed | [`src/events.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui_macos/src/events.rs) | Key event translation on macOS, including the character a key produced with and without the input method. |
| Zed | [`x11/xim_handler.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui_linux/src/linux/x11/xim_handler.rs) | The X11 input method callbacks: preedit start, draw, done, commit. |
| Zed | [`wayland/client.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui_linux/src/linux/wayland/client.rs) | Wayland text input: preedit and commit events and reporting the cursor rectangle. |
| Zed | [`src/events.rs`](https://github.com/zed-industries/zed/blob/main/crates/gpui_windows/src/events.rs) | Windows composition messages: start, composition string, result string, candidate position. |
| Zed | [`src/offset_utf16.rs`](https://github.com/zed-industries/zed/blob/main/crates/rope/src/offset_utf16.rs) | A typed UTF-16 offset so the two units cannot be mixed. |
| Zed | [`src/point_utf16.rs`](https://github.com/zed-industries/zed/blob/main/crates/rope/src/point_utf16.rs) | The same for row and column. |
| Floem | [`src/window/handle.rs`](https://github.com/lapce/floem/blob/main/src/window/handle.rs) | Window event handling of a Rust UI library, including input method events and where the cursor area is set. |
| Floem | [`src/views/text_input.rs`](https://github.com/lapce/floem/blob/main/src/views/text_input.rs) | A text input that handles preedit text and reports its caret position for the candidate window. |
| Lapce | [`editor/view.rs`](https://github.com/lapce/lapce/blob/master/lapce-app/src/editor/view.rs) | Drawing preedit text in a code editor view and positioning the input method. |

## Composition in an editor (IME-03 to IME-07, IME-11, IME-14, IME-15)

| Project | Source | What to take from it |
|---|---|---|
| Zed | [`src/input.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/input.rs) | The editor's implementation of the input handler: marked ranges kept as highlighted anchor ranges, one per selection, replaced on each update, cleared on unmark. |
| Zed | [`src/inline_input.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/inline_input.rs) | Text input state kept apart from the main editing code. |
| Zed | [`src/element.rs`](https://github.com/zed-industries/zed/blob/main/crates/editor/src/element.rs) | Painting: marked text gets its own highlight style; the input handler is registered during paint with the editor's bounds. |
| ProseMirror | [`src/input.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/input.ts) | Composition start, update and end handlers: mark the view as composing, flush pending changes first, time out stuck compositions, and special cases per browser. |
| ProseMirror | [`src/domchange.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/domchange.ts) | Reading what the platform changed during composition and turning it into one transaction. |
| ProseMirror | [`src/domobserver.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/domobserver.ts) | Watching for changes the platform makes directly, the only reliable signal during composition on the web. |
| ProseMirror | [`src/viewdesc.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/viewdesc.ts) | Protecting the node that holds the composition from being redrawn, so the input method keeps its state. |
| Lexical | [`src/LexicalEvents.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalEvents.ts) | Composition start and end, the composition key (which text node is composing), and the deferral of commands until composition ends. |
| Lexical | [`src/LexicalMutations.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/LexicalMutations.ts) | Reconciling direct platform changes back into the model during composition. |
| Lexical | [`nodes/LexicalTextNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical/src/nodes/LexicalTextNode.ts) | A text node knows whether it is composing; some transforms skip it. |
| Slate | [`components/editable.tsx`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate-react/src/components/editable.tsx) | Composition handlers with per-browser branches and the flag that suppresses normal input handling while composing. |
| Slate | [`android-input-manager/android-input-manager.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate-react/src/hooks/android-input-manager/android-input-manager.ts) | A whole input manager for one platform where composition is the normal way to type: pending diffs, flush timing, selection restore. |
| Slate | [`hooks/use-composing.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate-react/src/hooks/use-composing.ts) | Exposing "is composing" to other parts of the editor. |
| Slate | [`restore-dom/restore-dom-manager.ts`](https://github.com/ianstormtaylor/slate/blob/main/packages/slate-react/src/components/restore-dom/restore-dom-manager.ts) | Undoing direct platform changes so the editor's own rendering stays the source of truth. |
| Tiptap | [`src/InputRule.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/core/src/InputRule.ts) | Input rules that run again at composition end, and the guard against firing while composing. |
| Tiptap | [`src/suggestion.ts`](https://github.com/ueberdosis/tiptap/blob/main/packages/suggestion/src/suggestion.ts) | A typeahead that tracks composition so a trigger typed through an input method still opens the menu after commit. |
| cosmic-text | [`src/edit/editor.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/edit/editor.rs) | An editor over shaped text where preedit must be drawn by the caller; shows what a text layer does not give. |
| cosmic-text | [`src/cursor.rs`](https://github.com/pop-os/cosmic-text/blob/main/src/cursor.rs) | Cursor and affinity types used when placing preedit at a wrap. |

## Collaboration during composition (IME-17)

| Project | Source | What to take from it |
|---|---|---|
| Yjs | [`src/sync-plugin.js`](https://github.com/yjs/y-prosemirror/blob/master/src/sync-plugin.js) | Applying remote changes while the local view is composing: the binding must not rewrite the composing node. |
| Lexical | [`src/SyncEditorStates.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-yjs/src/SyncEditorStates.ts) | Skipping or deferring the sync of a text node that is composing. |
| Lexical | [`src/CollabTextNode.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-yjs/src/CollabTextNode.ts) | Diffing local text against the replicated text with the caret as a hint, so composition updates become small edits. |
| Lexical | [`src/simpleDiffWithCursor.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-yjs/src/simpleDiffWithCursor.ts) | The diff itself. |
| Zed | [`src/anchor.rs`](https://github.com/zed-industries/zed/blob/main/crates/text/src/anchor.rs) | Marked ranges as anchors survive remote edits before them. |
| Loro | [`src/cursor.rs`](https://github.com/loro-dev/loro/blob/main/crates/loro-internal/src/cursor.rs) | Stable cursors to hold a marked range's two ends. |
| Yrs | [`yrs/src/sticky_index.rs`](https://github.com/y-crdt/y-crdt/blob/main/yrs/src/sticky_index.rs) | The same in the other Rust replication library. |

## Dictation, voice control and other text services (IME-20 to IME-22)

| Project | Source | What to take from it |
|---|---|---|
| Lexical | [`src/index.ts`](https://github.com/facebook/lexical/blob/main/packages/lexical-dragon/src/index.ts) | Support for a voice control product that replaces ranges it names itself, not the selection: the editor must accept "replace this range with that text" from outside. |
| ProseMirror | [`src/input.ts`](https://github.com/ProseMirror/prosemirror-view/blob/master/src/input.ts) | `beforeinput` handling for replacements made by platform services (autocorrect, spell-check choices). |
| Slate | [`ts/android-tests.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/android-tests.tsx) | A page of manual test cases for mobile input, a model for our manual script. |
| Slate | [`ts/input-events.tsx`](https://github.com/ianstormtaylor/slate/blob/main/site/examples/ts/input-events.tsx) | A page that logs every input event, useful as a comparison tool while testing. |
