# Status

Newest first.

## 2026-12-09: extension API, step 10: the host, and links through it

- `editor_gpui::host` (re-exported as `isonomic_editor::host` behind `extend-preview`): the `Host` trait of B29 with every method defaulting to a denial (`open_link`, `open_file`, `open_mention` give `false`; `image` gives `ImageLoad::Denied`; `store` a ready `Err(HostError::Denied)`; `pick`, `preview_link`, `search_mentions` and `mention` nothing), `HostFuture`, `deny`, `none` and the data types (`Incoming` with `Source`, `Stored`, `Progress`, `Pick`, `LinkPreview`, `MentionHit`, `HostError`). Only `open_link` is called so far.
- A command-click on a link, and the new `EditorView::open_link`, follow a link to a block of this document in the editor as before. Any other link must be a web or mail address (`openable`, as before; a bare domain becomes `https://`). With no host it opens through the platform, exactly as before; with a host it goes to `Host::open_link` with the normalized address, and the platform opens nothing, also when the host declines. A link to a block that is not here goes to the host when its address passes the list.
- Every host call runs behind a catch of the unwind (`Hosted`); a panic counts as a denial and the editor goes on.
- `isonomic-editor`: `ExtensionsBuilder::host(host)`; the view keeps the host across `Editor::load` (`EditorView::set_host`, `host`).
- Not yet: host faults are not listed by `Editor::faults`; `store`, `pick`, `image` (step 11), mentions and link previews (step 12).
- Tests: `editor-gpui/tests/host.rs` (a fake host gets clicks and keeps the list of schemes, a declining and a panicking host, links to blocks, no host opens through the platform, a host with no methods denies everything), `isonomic-editor/tests/host.rs` (through `Extensions`, kept across a load; no host and a set without one open as before), and the doc example in `host`.

Earlier entries: [`status-2026-12-09-rc6.md`](status-2026-12-09-rc6.md), [`status-2026-12-09-rc5.md`](status-2026-12-09-rc5.md), [`status-2026-12-09-rc4.md`](status-2026-12-09-rc4.md), [`status-2026-12-09-rc3.md`](status-2026-12-09-rc3.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-04.md`](status-2026-12-04.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).
