# Status

Newest first.

## 2026-12-09: selection-wide marks and tunes skip a block from a newer version

- `editor_commands::set_tune` and the mark commands (`toggle_mark`, `toggle_highlight`, `set_link`, `set_color`, and `selection_has` and `selection_value`, which the toolbar reads) leave a block from a newer version out and change the rest of the selection, instead of making a transaction that `Store::apply` refuses whole. `Document::is_newer` (new, in `editor-model`) tells such a block; the check in `Document::apply` uses it. `docs/spec/extension-host.md` (B28) says so.
- Tests: `editor-blocks/tests/migration.rs`: `ReplaceText`, `AddMark` and `RemoveMark` on a newer block are refused; a mark, color, highlight or tune over it and a paragraph changes only the paragraph.

Earlier entries: [`status-2026-12-09-rc6.md`](status-2026-12-09-rc6.md), [`status-2026-12-09-rc5.md`](status-2026-12-09-rc5.md), [`status-2026-12-09-rc4.md`](status-2026-12-09-rc4.md), [`status-2026-12-09-rc3.md`](status-2026-12-09-rc3.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-04.md`](status-2026-12-04.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).
