# Status

Newest first.

Earlier entries: [`status-2026-12-10-rc10.md`](status-2026-12-10-rc10.md), [`status-2026-12-10-rc9.md`](status-2026-12-10-rc9.md), [`status-2026-12-09-media.md`](status-2026-12-09-media.md), [`status-2026-12-09-tables.md`](status-2026-12-09-tables.md), [`status-2026-12-09-rc8.md`](status-2026-12-09-rc8.md), [`status-2026-12-09-rc7.md`](status-2026-12-09-rc7.md), [`status-2026-12-09-m4.md`](status-2026-12-09-m4.md), [`status-2026-12-09-rc6.md`](status-2026-12-09-rc6.md), [`status-2026-12-09-rc5.md`](status-2026-12-09-rc5.md), [`status-2026-12-09-rc4.md`](status-2026-12-09-rc4.md), [`status-2026-12-09-rc3.md`](status-2026-12-09-rc3.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-04.md`](status-2026-12-04.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).

## 2026-12-13: roles and announcements

- Each row tells assistive technology what it is, with its text as its name: heading with its level, list item with its place, to-do as a check box with its state, toggle open or shut, code, quote, callout, divider, table of contents, image, file and bookmark; an app's type is a group (`row_roles`). Tables keep their own roles.
- The insert menu and the block menu are menus of menu items. The selected item is marked selected and followed by assistive technology while the text keeps the keyboard; a checked row is a checked menu item.
- New: `EditorState::announcement` and `Announcement`. Moves by key, menu or drag, indent and outdent, conversions, duplicate and delete from the block menu, and the menus opening are said through a polite live region.
- Tests: `editor-gpui/tests/screen_reader.rs`, and unit tests in `row_roles` and `announce`. Not yet checked with a screen reader on macOS.
- B15 in `docs/spec/view.md` and `docs/FEATURES.md` row 101 say what is built.

## 2026-12-13: code colored by its language

- A code block's code is colored by the language it keeps. The `ui` crate turns on the component library's light highlighter (no syntax tree, pure Rust), which installs itself for every text view; every language in the list is one it knows. Test: `a_code_highlighter_is_installed` in `crates/editor-gpui/tests/code_language.rs` and `a_code_block_hands_on_its_language_and_plain_text_none` in `crates/editor-gpui/src/nodes.rs`.

## 2026-12-13: 1.0.0

- Version 1.0.0, the first stable release: 1.0.0-rc.10 with no change to the code. `CHANGELOG.md` has a 1.0.0 section; the 1.0.0-rc.9 section moved to `CHANGELOG-rc9.md`. `docs/api.md` and `docs/integration.md` name the new version and the `v1.0.0` tag.
- Nothing high is open (`docs/qa/bugs.md`, `docs/qa/ui-bugs.md`). BUG-20, an undo or redo that can fail to return after long seeded runs of table edits on two replicas, stays open as a known issue in `docs/integration.md`; its loop is in the replication library. BUG-12 and BUG-16 (low) stay open as before.
- The nightly end-to-end run on the 1.0.0-rc.10 commit passed on Linux and Windows, 120 scenarios headless on Windows and none failing. `docs/integration.md` now says so instead of saying the crate had not been checked on Windows. `.github/workflows/editor-e2e.yml` takes a `macos` input, off by default and never on the nightly run, to play the suite on macOS when started by hand; it has not been run there yet.
- `docs/PROGRESS.md`: the M4, M5 and M6 rows were listed twice since #261; the copies are one row each, with the newer counts.
- The status entries from 1.0.0-rc.9 to 1.0.0-rc.10 moved to `status-2026-12-10-rc10.md`.

## 2026-12-10: 1.0.0-rc.10

- Release candidate 1.0.0-rc.10: tables complete in the view (cell selection, copy and paste of cells, column widths and sideways scroll, grips, menus and drags, find and replace in cells, roles). `CHANGELOG.md` lists what changed, with a Breaking section; the 1.0.0-rc.8 section moved to `CHANGELOG-rc8.md`. `docs/api.md` and `docs/integration.md` name the new version and tag.
