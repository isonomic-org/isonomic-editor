# Status

Newest first.

## 2026-12-09: a turn into with properties that do not fit changes nothing

- `editor_commands::convert_block` gives `None` when the properties it is given do not fit what the target type declares (a value out of a rule's range, or of another type); no block of the selection changes, also those of the target's type already. Pinned by a test; `docs/spec/extension.md` (B24, Turn into) now says so, which it did not before; the code was not changed.
- Test: `editor-blocks/tests/registry.rs` (`a_turn_into_whose_properties_do_not_fit_the_target_changes_nothing`).

Earlier entries: [`status-2026-12-09-rc6.md`](status-2026-12-09-rc6.md), [`status-2026-12-09-rc5.md`](status-2026-12-09-rc5.md), [`status-2026-12-09-rc4.md`](status-2026-12-09-rc4.md), [`status-2026-12-09-rc3.md`](status-2026-12-09-rc3.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-04.md`](status-2026-12-04.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).
