# Features: Extension API, agents and document services

Specification: B6 (extension API), B11 (presets), B14 (agents), B20 (change feed, comments, synced blocks, outline), B5 (history, actors), B21 (M4, M5). Strategy: [strategy/extensions-and-agents.md](../strategy/extensions-and-agents.md). Test plan: [qa/extensions-and-agents.md](../qa/extensions-and-agents.md). References: [references/extensions-and-agents.md](../references/extensions-and-agents.md).

| ID | Feature or interaction | Status | In our code |
|---|---|---|---|
| EXT-01 | Block type registry: kind, content kind, child policy, prop schema | done | `Registry`, `BlockSchema` in `crates/editor-model/src/schema.rs`; `registry_of` in `crates/editor-blocks/src/lib.rs` |
| EXT-02 | `BlockSpec` with its insert-menu entries | partial | `BlockSpec` in `crates/editor-blocks/src/lib.rs` has `name`, `schema`, `menu`; the specification's `normalize`, `convert_from`, `to_markdown` are not on it |
| EXT-03 | A document may use a registry other than the standard one; chrome follows it | done | `block_menu_rows`, `turn_into_entries` take the document's registry; test `the_menu_offers_the_types_of_the_documents_own_registry` |
| EXT-04 | `BlockView` trait: a block draws itself and adds menu items | missing | Views are matched by kind inside `crates/editor-gpui/src/nodes.rs` and `rows.rs` |
| EXT-05 | Mark and inline atom as an extension point, with toolbar entry and key | missing | Marks are the closed `MarkKind` enum (`crates/editor-model/src/marks.rs`) |
| EXT-06 | Tune as an extension point, shown in the block menu | missing | Tunes are stored only (`docs/FEATURES.md` 9) |
| EXT-07 | Input rule as an extension point | partial | A fixed table, `RULES` in `crates/editor-commands/src/rules.rs`; each firing is its own undo step |
| EXT-08 | Typeahead trigger as an extension point | partial | `/` only (`crates/editor-commands/src/menu.rs`); entries come from the specs (`search_menu`) |
| EXT-09 | Commands, key bindings and paste handlers registered the same way | missing | Keys are bound in `crates/editor-gpui/src/actions.rs` |
| EXT-10 | Insert menu grouped and extensible | partial | `docs/FEATURES.md` 79: filtered, not grouped or extensible beyond a spec's entries |
| EXT-11 | Tier: built-in blocks in this repository | done | `standard()` and `tier_two()` in `crates/editor-blocks/src/lib.rs` |
| EXT-12 | Tier: first-party native blocks from an app crate, through the SDK's `editor` module | missing | M4; the SDK module is reserved and empty (specification B18) |
| EXT-13 | Tier: third-party blocks declared by a manifest (name, content, children, props, Markdown mapping) | missing | M4 |
| EXT-14 | A manifest block's view is a view from the views engine bound to the block's props | missing | M4; adapter outside this repository; V1 is met there |
| EXT-15 | Third-party code never runs natively | done | By construction today: no plugin loading exists; headless crates are checked by `cargo xtask deps` |
| EXT-16 | Unknown block types kept intact, so a document outlives a missing extension | done | Test `unknown_blocks_and_atoms_survive_every_format` |
| EXT-17 | Registries frozen and marked additive-only | missing | M4 exit criterion |
| EXT-18 | Presets: Document, Compact, ReadOnly | partial | `Preset`, `COMPACT_KINDS` in `crates/editor-gpui/src/preset.rs`; test `crates/editor-gpui/tests/presets.rs`; not checked on macOS; Compact does not grow with its text |
| EXT-19 | Presets as configuration a host composes (block set, chrome, submit policy) | missing | Three fixed presets; `SubmitPolicy` is the one separate setting |
| EXT-20 | Events to the host: edited, selection changed, submitted | done | `EditorEvent` in `crates/editor-gpui/src/state.rs` |
| EXT-21 | Change summary per transaction (blocks added, removed, moved, changed; text ranges) | done | `Changes` in `crates/editor-model/src/ops.rs`; `Store::apply` and `Store::import` return it |
| EXT-22 | Change feed: the summaries as a stream keyed by block ID for engine-side consumers | missing | M5; B20 |
| EXT-23 | Outline derived from headings | partial | `editor_commands::outline` walks the document; not fed by a change feed |
| EXT-24 | Agent tool `doc.read`: the document or a range as Markdown or JSON with block IDs | missing | M5; the formats exist (`crates/editor-formats`) |
| EXT-25 | Agent tool `doc.edit`: a transaction of typed operations addressed by block ID | missing | M5; `Op` and `Store::apply` are the base |
| EXT-26 | Agent tool `doc.stream`: an insertion anchor that takes text or blocks as they arrive | missing | M5; anchors exist (`Store::anchor`, `Store::resolve`) |
| EXT-27 | Agent edits carry an actor; attributed and undone separately | missing | `Intent::Agent` exists; actors beyond the local replica do not (`docs/FEATURES.md` 12, 14) |
| EXT-28 | Suggestion mode: agent edits as suggestion marks and pending blocks to accept or reject | missing | M5 |
| EXT-29 | Ghost text from an agent as a decoration | missing | B9 decorations; M5 |
| EXT-30 | Tool calls pass the identity library's check | missing | M5 |
| EXT-31 | Comments: threads beside the document, anchored to a range or block, shown as decorations | missing | M5; anchors exist in the store |
| EXT-32 | Synced block: its own replicated document referenced by ID | missing | M5 |
| EXT-33 | Version checkpoints, read-only checkout, diff between versions | missing | `docs/FEATURES.md` 17 |
| EXT-34 | History compaction at checkpoints | missing | `docs/FEATURES.md` 18 |
| EXT-35 | Presence: remote carets and selections as decorations from SDK events | missing | M5; waits on S1 |
| EXT-36 | The engine replica and the documents interface | missing | Waits on S1 (`docs/requests.md`) |
| EXT-37 | Importer for the reference product's block format | missing | M4 |
| EXT-38 | Authoring guide for block authors | missing | M4 |
