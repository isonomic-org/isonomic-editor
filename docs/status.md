# Status

Newest first.

Earlier entries: [`status-2026-12-10-rc10.md`](status-2026-12-10-rc10.md), [`status-2026-12-10-rc9.md`](status-2026-12-10-rc9.md), [`status-2026-12-09-media.md`](status-2026-12-09-media.md), [`status-2026-12-09-tables.md`](status-2026-12-09-tables.md), [`status-2026-12-09-rc8.md`](status-2026-12-09-rc8.md), [`status-2026-12-09-rc7.md`](status-2026-12-09-rc7.md), [`status-2026-12-09-m4.md`](status-2026-12-09-m4.md), [`status-2026-12-09-rc6.md`](status-2026-12-09-rc6.md), [`status-2026-12-09-rc5.md`](status-2026-12-09-rc5.md), [`status-2026-12-09-rc4.md`](status-2026-12-09-rc4.md), [`status-2026-12-09-rc3.md`](status-2026-12-09-rc3.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-04.md`](status-2026-12-04.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).

## 2026-12-13: collapsed toggles kept by the app

- An app can keep which toggles a user collapsed: `Editor::collapsed_toggles` lists them, `Change::Folded` says they changed (by a click, a key, the selection opening one, or an edit turning one into another kind), and `Editor::set_collapsed_toggles` puts them back after opening. Folding stays out of the document. `docs/api.md` has an example.
- Tests: `crates/isonomic-editor/src/folds_tests.rs`, `crates/editor-gpui/tests/tier_two.rs`.
## 2026-12-13: end-to-end runner on macOS

- `qa/e2e/run.sh` stopped after the suite on macOS: its older shell calls an empty array unbound, and no logged UI bug is open, so the bug table was empty. The script now writes an empty table there.

## 2026-12-13: insert menu groups

- The insert menu shows its rows under group headers: Basic blocks, Advanced blocks and Media for the standard blocks, an app's own groups (`MenuEntry::group`), and Other for an app row that names none. A query keeps rows together under their headers, the groups in the order of their best row; Up and Down step over the headers. `InsertMenu::groups` names the headers shown.
- Manifests: a menu row may give `group`, at API level 3 (`API_LEVEL` is now 3). A manifest below level 3 that gives it is refused.
- Tests: `crates/editor-blocks/tests/menu_groups.rs`, `crates/editor-gpui/tests/insert_menu_groups.rs`, manifest fixtures `good-menu-group` and `bad-group-level`.

## 2026-12-13: Equations

- A standard `equation` type: its text is the TeX source, kept as plain text, edited as code, with the result drawn under it set as Unicode text (`editor_formats::typeset_tex`: Greek letters, operators, relations, arrows, superscripts and subscripts, fractions, roots, `\mathbb`, upright function names; what it does not know it keeps as written; any input gives text). Two dollar signs at the start of a paragraph make one, and the insert menu has it.
- Inline equations: an atom (`editor_model::equation_atom`, `equation_of`) holding its source, drawn set as text. `editor_commands::inline_equation` turns the selected text into one, or puts an empty one at the caret; `set_equation` changes or removes one; `toggle_inline_equation`, on Command-Shift-E, does the first, or puts an equation beside the caret back into its source, selected, to edit and turn back. One undo step each.
- Markdown writes a block as a fence in the language `math` and an inline equation as a code span between dollar signs (`` $`x^2`$ ``), and reads both back; a code block in the language `math` goes into a tagged fence so it stays code, and a dollar sign at either end of written text is escaped. HTML writes `\[…\]` and `\(…\)` for a page's own maths script; plain text the source.
- Tests: `crates/editor-blocks/tests/equations.rs`, `crates/editor-gpui/tests/equations.rs`, and the typesetter's own in `crates/editor-formats/src/tex.rs`. The result is set as text on one line, not laid out as two-dimensional maths.

## 2026-12-13: code colored by its language

- A code block's code is colored by the language it keeps. The `ui` crate turns on the component library's light highlighter (no syntax tree, pure Rust), which installs itself for every text view; every language in the list is one it knows. Test: `a_code_highlighter_is_installed` in `crates/editor-gpui/tests/code_language.rs` and `a_code_block_hands_on_its_language_and_plain_text_none` in `crates/editor-gpui/src/nodes.rs`.

## 2026-12-13: component library at its current address

- `crates/ui` names the component library by its current address, `https://github.com/isonomic-org/isonomic-ui-kit`, at the same commit as before (`ef4cf32`). `docs/integration.md` gives the patch stanza for the new address and says to patch the former one too where an app still names it.
## 2026-12-13: callout icons and children

- Pressing a callout's icon opens a list of sixteen icons (`CALLOUT_ICONS`); choosing one is one undo step, and Escape or a second press closes the list. A read-only editor shows the icon with nothing to press. `EditorState::icon_picker`, `toggle_icon_picker`, `set_callout_icon`; `EditorView::icon_button_bounds`, `icon_choice_bounds`.
- A callout's children are drawn inside its background: each row inside one is filled from the callout's left edge, and the callout's own corners at the bottom are square while it has children. The drawing moved from `contents.rs` to `callout.rs`.
- Tests: `crates/editor-gpui/tests/callout.rs`.
## 2026-12-13: page-link picker

- `[[` opens the page-link picker: the mention menu held to pages, asking the host for kind `page` only and offering no dates. `]]` at the end of the query is not part of it. A choice is a page mention, as one undo step. `editor_commands::page_link_trigger`, `page_link_query`, `insert_page_link`, `PAGE_LINK_TRIGGER`; `MentionMenu::is_page_links`.
- Tests: `crates/editor-gpui/tests/page_link_picker.rs`, `crates/editor-blocks/tests/page_links.rs` (the commands, and the `@` trigger they share their reading with).

## 2026-12-13: 1.0.0

- Version 1.0.0, the first stable release: 1.0.0-rc.10 with no change to the code. `CHANGELOG.md` has a 1.0.0 section; the 1.0.0-rc.9 section moved to `CHANGELOG-rc9.md`. `docs/api.md` and `docs/integration.md` name the new version and the `v1.0.0` tag.
- Nothing high is open (`docs/qa/bugs.md`, `docs/qa/ui-bugs.md`). BUG-20, an undo or redo that can fail to return after long seeded runs of table edits on two replicas, stays open as a known issue in `docs/integration.md`; its loop is in the replication library. BUG-12 and BUG-16 (low) stay open as before.
- The nightly end-to-end run on the 1.0.0-rc.10 commit passed on Linux and Windows, 120 scenarios headless on Windows and none failing. `docs/integration.md` now says so instead of saying the crate had not been checked on Windows. `.github/workflows/editor-e2e.yml` takes a `macos` input, off by default and never on the nightly run, to play the suite on macOS when started by hand; it has not been run there yet.
- `docs/PROGRESS.md`: the M4, M5 and M6 rows were listed twice since #261; the copies are one row each, with the newer counts.
- The status entries from 1.0.0-rc.9 to 1.0.0-rc.10 moved to `status-2026-12-10-rc10.md`.

## 2026-12-10: 1.0.0-rc.10

- Release candidate 1.0.0-rc.10: tables complete in the view (cell selection, copy and paste of cells, column widths and sideways scroll, grips, menus and drags, find and replace in cells, roles). `CHANGELOG.md` lists what changed, with a Breaking section; the 1.0.0-rc.8 section moved to `CHANGELOG-rc8.md`. `docs/api.md` and `docs/integration.md` name the new version and tag.
