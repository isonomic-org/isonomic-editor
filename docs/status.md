# Status

Newest first.

## 2026-12-09: the block menu scrolls to the row the keys move to

- Up and Down in the block menu scroll the moved-to row into view when the menu is held shorter than its rows (`EditorView` keeps the menu's scroll; it starts at the top each time the menu opens). The space above the first row and below the last is a row of its own rather than padding, so a row scrolled to an edge is not drawn under it. `block_menu_bounds` stays where the menu is, however far it has scrolled.
- The tune a key moved to (an alignment or a background) is ringed in the ring color; what the block has now is ringed in the muted color, so the two no longer look the same.
- Test: `editor-gpui/tests/block_menu.rs` (`keys_scroll_the_moved_to_row_into_view`). Closes #197.

Earlier entries: [`status-2026-12-09-rc6.md`](status-2026-12-09-rc6.md), [`status-2026-12-09-rc5.md`](status-2026-12-09-rc5.md), [`status-2026-12-09-rc4.md`](status-2026-12-09-rc4.md), [`status-2026-12-09-rc3.md`](status-2026-12-09-rc3.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-04.md`](status-2026-12-04.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).
