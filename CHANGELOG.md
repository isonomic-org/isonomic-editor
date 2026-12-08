# Changelog

Newest first. Versions follow semantic versioning from 1.0.0; the stable surface is what the `isonomic-editor` crate names (see `docs/api.md`).

## 1.0.0-rc.1, 2026-12-08

First release candidate of the embedding surface.

### Added

- `isonomic-editor`, one crate for apps to embed the editor. An `Editor` handle is made empty, from Markdown or from saved bytes, and gives its element to put in a window. It saves and loads bytes; exchanges a `Version` and updates with other replicas (`version`, `updates_since`, `apply_update`); sends `Change`s to subscribers (`Edited`, `Merged`, `Loaded`, `Selection`, `Submitted`); runs `Command`s (text, newline, deletion, indentation, marks, to-dos, undo, redo, select all); reads and moves the selection; switches between `Mode::Document` and `Mode::Compact` and in and out of read-only; and gives the document as Markdown, plain text, HTML or canonical JSON. `theme` switches light and dark and edits the theme the editor draws with. Every fallible call returns `isonomic_editor::Error`.
- `docs/api.md`, the guide to embedding, whose examples are compiled as tests.
- `examples/embed`, a small app over the new crate: two replicas of one document side by side that follow each other's edits, Save and Load through a file, a read-only switch and a light or dark switch. `cargo run -p embed`.
- `EditorState::merge`, which merges another replica's updates and sends the new `EditorEvent::Merged` in place of `Edited`; `EditorState::store`, `can_redo` and `apply`.

### Fixed

- A local edit made right after merging updates that needed no repair could not be undone: the repair origin stayed set and went to that edit, which undo skips.

### Changed

- Every crate in the workspace is at version 1.0.0-rc.1.
