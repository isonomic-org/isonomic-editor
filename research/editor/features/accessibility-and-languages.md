# Features: Accessibility and languages

Specification: B15 (accessibility and languages), B9 (requests R2, R4, R6; decorations), B21 (M1 roles and focus order, M6 exit criteria). Strategy: [strategy/accessibility-and-languages.md](../strategy/accessibility-and-languages.md). Test plan: [qa/accessibility-and-languages.md](../qa/accessibility-and-languages.md). References: [references/accessibility-and-languages.md](../references/accessibility-and-languages.md).

docs/FEATURES.md counts accessibility and bidirectional text inside feature 101, missing. The rows below split it. No file under `crates/editor-gpui/src` sets a role or a name today.

| ID | Feature or interaction | Status | In our code |
|---|---|---|---|
| A11-01 | The editor as a whole is an element with a role (a multi-line text area or a document) and a name from the host | missing | Nothing sets one; B15 says roles start at M1 |
| A11-02 | Each row is an element with a role and a name: heading with its level, list item with its position, code, quote | missing | `crates/editor-gpui/src/rows.rs` builds rows with no role |
| A11-03 | A to-do row exposes its checked state | missing | The box is a control (`motion.rs`, `checkbox_at`) with no state exposed |
| A11-04 | A toggle exposes expanded or collapsed | missing | `crates/editor-gpui/src/toggle.rs` |
| A11-05 | List items expose their position in the set and their nesting level, though the model has no list container | missing | Numbering is computed at render (`rows.rs`), so the numbers exist; they are not exposed |
| A11-06 | Controls in the chrome have roles and names (handle, menu rows, toolbar buttons, swatches, search fields) | partial | They are the component library's buttons, inputs and menus, which carry what that library gives them; no name is set by us and none has been checked with a screen reader |
| A11-07 | Block moves and conversions are announced | missing | B15 |
| A11-08 | Search results are announced ("3 of 12") | missing | The bar shows the count as text (`crates/editor-gpui/src/find.rs`); nothing announces it |
| A11-09 | Every editing feature can be used from the keyboard alone | partial | Text, marks, links, find, block moves, conversions, block selection: yes (`docs/keys.md`). Not reachable: opening the block menu, a to-do's box, a code block's language list, the table of contents entries, dragging |
| A11-10 | The format toolbar from the keys | partial | Option-F10, Left, Right, Enter, Escape (`crates/editor-gpui/src/keys.rs`); test `crates/editor-gpui/tests/keyboard.rs`; not yet checked on macOS |
| A11-11 | The block menu from the keys once open | partial | Up, Down, Enter (`move_or_step_menu`); it can only be opened by a press on the handle |
| A11-12 | The row or button the keys are on is visibly marked | partial | `toolbar_focus` and the block menu's marked row; not yet checked on macOS |
| A11-13 | A defined focus order: editor, search bar fields and buttons, link bar; focus returns to the text with the selection kept | partial | Key contexts in `crates/editor-gpui/src/actions.rs`; `EditorView::focus_replacement`; Escape returns focus; Tab order through the bar's buttons is untested |
| A11-14 | The focused leaf's text, selection and caret are exposed to assistive technology | missing | Waits on R6 |
| A11-15 | A screen reader reads typed characters, deleted characters and the line moved to | missing | Follows A11-14 |
| A11-16 | Right-to-left and mixed-direction text is laid out correctly | partial | Laid out by the component library's text system (B15); not verified with Arabic or Hebrew |
| A11-17 | Visual caret movement in bidirectional text | missing | Waits on R4; Left and Right are logical (`move_horizontally`) |
| A11-18 | A block's base direction follows its text, and list markers, indentation and the handle mirror | missing | Rows are laid out left to right |
| A11-19 | Grapheme clusters are never split by the caret, selection, deletion or search | done | `prev_grapheme`, `next_grapheme` in `editor-model`; tests `crates/editor-model/tests/model.rs`, `finding_text_ignores_case_and_respects_graphemes` |
| A11-20 | Scripts without spaces (Chinese, Japanese, Thai): word motion, double click and wrapping | partial | `prev_word`, `next_word` use the Unicode segmentation crate; wrapping is the component library's; not verified |
| A11-21 | Complex scripts and font fallback (Arabic joining, Indic conjuncts, emoji) | partial | The component library's text system; not verified in the editor |
| A11-22 | Spell-check as a decoration source supplied by the host | missing | R2 (underline styles) is met; no decoration source interface exists |
| A11-23 | Case-insensitive search that respects Unicode case rules | done | `editor_commands::find_text`; test in `crates/editor-blocks/tests/editing.rs` |
| A11-24 | Reduced motion: the caret does not blink and nothing animates when the system asks | missing | `crates/editor-gpui/src/blink.rs` always blinks |
| A11-25 | Colors, sizes and durations come from theme tokens only | done | Rule 12; text colors and highlights are names drawn in the theme's colors (`crates/editor-gpui/src/colors.rs`) |
| A11-26 | Contrast of text, selection, highlight, placeholder and focus marks meets a stated ratio in light and dark | missing | No ratio is stated or measured |
| A11-27 | Text scales with the system or app font size | partial | Sizes are in rems through the component library's tokens; not verified at large sizes |
| A11-28 | The chrome's strings can be translated | missing | English strings are constants (`PLACEHOLDER` and `hint_for` in `crates/editor-gpui/src/nodes.rs`, button names in `find.rs`) |
| A11-29 | A language can be set for the document or a block (for spell-check, hyphenation, speech) | missing | Not in the specification |
| A11-30 | A screen-reader pass on macOS | missing | M6 exit criterion |
