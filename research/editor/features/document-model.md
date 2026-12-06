# Features: Document model

Specification: B4, B6 (schemas), B8 (invariants). Strategy: [strategy/document-model.md](../strategy/document-model.md). Test plan: [qa/document-model.md](../qa/document-model.md). References: [references/document-model.md](../references/document-model.md).

| ID | Feature or interaction | Status | In our code |
|---|---|---|---|
| MOD-01 | A document is a tree of blocks under a root, children ordered | done | `crates/editor-model/src/doc.rs` (`Document`); test `tree_operations_and_order` in `crates/editor-model/tests/model.rs` |
| MOD-02 | 128-bit block IDs, stable, never reused | done | `crates/editor-model/src/ids.rs` (`BlockId`, `SeqIds`: replica in the high half, a counter in the low half) |
| MOD-03 | IDs seen on load or import are never issued again | done | `SeqIds::observe` |
| MOD-04 | IDs as 32 hex digits in every text format | done | `BlockId` `Display` and `FromStr` |
| MOD-05 | Content kinds: rich text, plain text, none | done | `crates/editor-model/src/block.rs` (`Content`), `schema.rs` (`ContentKind`); test `content_follows_the_block_type` |
| MOD-06 | Child policy per type: none, any, a fixed set | done | `schema.rs` (`ChildPolicy`, `Registry::allows_child`) |
| MOD-07 | Nesting is children only, no list containers | done | `doc.rs`; lists are blocks whose children are blocks |
| MOD-08 | Inline text: flat UTF-8 plus mark runs | done | `crates/editor-model/src/inline.rs` (`InlineText`) |
| MOD-09 | Inline invariants: no empty run, no equal neighbors, runs cover the text | done | `InlineText::from_runs`; test `inline_runs_stay_normalized` |
| MOD-10 | Inline atoms: one placeholder character with attributes, one run each | partial | `inline.rs` (`Atom`, `ATOM_CHAR`); test `atoms_are_one_run_each`. In the model and every format; none is drawn or inserted from the view |
| MOD-11 | Grapheme and word boundaries over the text | done | `inline.rs`; test `boundaries_respect_graphemes_and_words` |
| MOD-12 | Typed props with a schema and defaults | done | `schema.rs` (`PropDef`, `PropType`, `Registry::default_prop`), `value.rs` |
| MOD-13 | Prop migration by schema version, on read, never written back | missing | Needs the version a block's props were written at, which the model, the store and the JSON do not keep |
| MOD-14 | Tunes on every block | partial | Stored and serialized (`block.rs`); no tune is defined or shown |
| MOD-15 | Unknown block types kept intact | done | `Registry::is_known`; normalization leaves them alone. Drawn as text, not yet as a placeholder block |
| MOD-16 | Unknown props and tunes kept intact | done | Kept as given through JSON and the store (`crates/editor-store/src/convert.rs`) |
| MOD-17 | Immutable snapshots, cheap to clone | done | `doc.rs` (the node table is split into shared pieces); test `snapshots_are_isolated_and_revisions_follow_the_path` |
| MOD-18 | A revision per block, bumped on the path to the root only | done | `Document::rev`, `Document::revision` |
| MOD-19 | Document order: path, next and previous block, subtree, flat list | done | `Document::path`, `next_in_order`, `prev_in_order`, `subtree`, `flat` |
| MOD-20 | The whole set of primitive operations (insert, remove, move block; set kind, prop, tune; replace text; add and remove mark) | done | `crates/editor-model/src/ops.rs` (`Op`) |
| MOD-21 | A failed operation leaves the document unchanged and returns an error value | done | `Document::apply`, `crates/editor-model/src/error.rs` |
| MOD-22 | A document rebuilt from its own insert operations is equal | done | `Document::insert_ops`; test `insert_ops_rebuild_the_document` |
| MOD-23 | Positions as (block, byte offset, affinity) | done | `crates/editor-model/src/position.rs` |
| MOD-24 | Row and column IDs for tables | partial | `RowId`, `ColumnId` exist in `ids.rs`; no table model uses them (M3) |
| MOD-25 | Table model: ordered rows and columns, cells keyed by both | missing | M3 |
| MOD-26 | Block type registry a host can extend | partial | `Registry::register` works; the frozen extension registries are M4 |
| MOD-27 | Headless crates build for WebAssembly | partial | No UI, file, network or process access (`cargo xtask deps`); a WebAssembly build is not run in CI |
