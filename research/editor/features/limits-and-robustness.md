# Features: Limits, normalization and robustness

Specification: B2 (rules 1, 14), B8 (normalization), B17 (testing), B19 (limits). Strategy: [strategy/limits-and-robustness.md](../strategy/limits-and-robustness.md). Test plan: [qa/limits-and-robustness.md](../qa/limits-and-robustness.md). References: [references/limits-and-robustness.md](../references/limits-and-robustness.md).

| ID | Feature or interaction | Status | In our code |
|---|---|---|---|
| LIM-01 | No panic on any input: every fallible call returns an error value | partial | `ModelError`, `StoreError`, `FormatError`; `unsafe` is forbidden and `todo!` and `dbg!` denied in the workspace lints. Held by tests, not yet by fuzz targets |
| LIM-02 | Limit: 50,000 blocks per document | done | `Limits::blocks` in `crates/editor-model/src/limits.rs`, checked in `Document::apply`; tests `limits_refuse_instead_of_panicking`, `limits_degrade_on_load` |
| LIM-03 | Limit: nesting depth 32, checked on insert and on move (with the moved subtree's height) | done | `Limits::depth`, `crates/editor-model/src/doc.rs` |
| LIM-04 | Limit: 1 MiB of text per block | done | `Limits::text_bytes` |
| LIM-05 | Limit: 10,000 marks per block | done | `Limits::runs` (counted as runs) |
| LIM-06 | Limit: props per block | partial | `Limits::props` is 256 entries; the specification says 64 KiB. One of them should change |
| LIM-07 | Limit: 16 MiB per paste or import | done | `Limits::paste_bytes`, checked in `crates/editor-formats/src/json.rs` and `crates/editor-gpui/src/clipboard.rs` |
| LIM-08 | Limit: table size 10,000 rows, 200 columns | missing | M3, with the table |
| LIM-09 | Limit: a third-party view's nodes, depth and render time | missing | M4; the views engine's own limits |
| LIM-10 | Normalization work per transaction is bounded | partial | At most four passes (`NORMALIZE_PASSES`), and only blocks the change touched are checked; no "the rest at idle" |
| LIM-11 | Limits enforced on load | done | `Store::open`, `Store::import`; a document over the block limit loads its first blocks |
| LIM-12 | Limits enforced on paste | done | Size checked before parsing; each block then goes through `Document::apply` |
| LIM-13 | Limits enforced on import of JSON, Markdown and plain text | partial | Block, depth, text and run limits hold for all three through `Document::apply`. Only `from_json` checks the input size itself; the Markdown and plain text readers rely on their caller (`EditorState::paste`) |
| LIM-14 | Limits enforced on remote update | partial | The snapshot is read under the limits; no test sends an oversized update, and the replicated document then holds more than the snapshot shows |
| LIM-15 | Exceeding a limit degrades (truncate, placeholder or refuse) and says so | partial | Truncates or refuses; nothing tells the person that content was left out |
| LIM-16 | Normalization: a document has at least one block | done | `crates/editor-commands/src/normalize.rs` |
| LIM-17 | Normalization: the last block is a text block | done | `normalize.rs` appends a paragraph |
| LIM-18 | Normalization: child policies hold; an illegal child is lifted out, never deleted | done | `normalize.rs` (`misplaced`, `Builder::move_after`) |
| LIM-19 | Normalization: inline invariants hold | done | By construction in `InlineText`; the store adopts what the replicated text holds |
| LIM-20 | Normalization: unknown block types are left untouched | done | `Registry::allows_child` treats unknown as allowed; `normalize.rs` |
| LIM-21 | Normalization: a table's cell keys for deleted rows or columns are ignored, not removed | missing | M3 |
| LIM-22 | Normalization is deterministic and a no-op on a valid document | done | Pure function of (document, changes); `convergence.rs` asserts a settled state |
| LIM-23 | Normalization is idempotent, as a property test | missing | B17 asks for it; today implied by the convergence run only |
| LIM-24 | Links open only for allow-listed schemes | done | `crates/editor-gpui/src/link.rs` (web and mail addresses) |
| LIM-25 | Images and files resolve only through `Host` | missing | `Host` is not defined; nothing is fetched today |
| LIM-26 | Invalid positions and selections return an error value | done | `editor_commands::valid`; commands return `None` |
| LIM-27 | Property test: any transaction then undo restores the document | missing | B17; single cases exist in `editing.rs` |
| LIM-28 | Property test: random command sequences never panic or break invariants | partial | The convergence run does this for a subset of commands with 12 seeds |
| LIM-29 | Fuzz targets for every parser and for `import` | missing | B17, M6 |
| LIM-30 | Hermetic tests: no network, no real timers, fixed seeds | done | Rule 10; the convergence run uses a seeded generator |
| LIM-31 | Malformed stored bytes return an error | done | `Store::open` on `b"not a document"` in `limits_degrade_on_load` |
| LIM-32 | Golden round trips over the corpus | done | `crates/editor-blocks/tests/corpus.rs` |
| LIM-33 | Every file under 20 KB; headless crates on an allow-list | done | `cargo xtask sizes`, `cargo xtask deps` |
