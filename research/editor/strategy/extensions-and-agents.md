# Strategy: Extension API, agents and document services

## What it is

How others add to the editor (five extension points, three tiers of author), how a host configures it (presets), how agents edit documents (three tools, suggestion mode), and the services built on the transaction stream (change feed, outline, comments, synced blocks, versions). Features: [features/extensions-and-agents.md](../features/extensions-and-agents.md).

## Where we stand

A block registry, specs with menu entries, a per-document registry, change summaries, anchors and three fixed presets exist (EXT-01 to EXT-03, EXT-18, EXT-20, EXT-21). Marks, input rules, typeahead and keys are closed tables (EXT-05, EXT-07 to EXT-09). Nothing of M4 or M5 is built.

## Design

1. **Five registries, built once, immutable while a document is open.** Block types, marks and inline atoms, tunes, input rules, typeahead triggers. Commands, key bindings, insert-menu items and paste handlers hang off the same registration. Reason: a registry that cannot change under an open document makes normalization and formats deterministic (rule 8).
2. **Registration is data first.** A block type is name, content kind, child policy, prop schema, Markdown mapping, menu entries. Native code is optional and only adds what data cannot express: `normalize`, `convert_from`, a custom Markdown writer, a `BlockView`. Reason: the third-party tier is the data subset, with no second API.
3. **Headless and view halves are separate traits in separate crates.** `BlockSpec` in the headless crates, `BlockView` in the view crate (rule 3). An agent or a server links only the first.
4. **Marks become open by key.** `MarkKind` stays an enum for the built-in marks; an extension mark is a key with a value type, an expand rule and an exclusion set, stored like color is today. Unknown mark keys are kept, as unknown blocks are.
5. **Three tiers, one rule: third-party code never runs natively.** Built-in and first-party are Rust compiled into the window. Third-party is a manifest plus a view from the views engine bound to the block's props. Props are the view's shared state, so a view action is a block transaction with undo and sync.
6. **The adapter to the views engine lives outside this repository** (rule 14). The editor exposes a view-factory interface; the window registers the adapter. The manifest parser is headless and lives here.
7. **Manifests are validated on load and bounded.** Name must be namespaced (`vendor.name`), prop schema within the 64 KiB props limit, no shadowing of a built-in type. A bad manifest is refused; documents that use its type show the unknown-type placeholder.
8. **Extension normalization is bounded and must be a no-op on its own output.** The engine runs an extension's `normalize` at most once per touched block per transaction, checks idempotence in debug builds, and disables an extension that fails the check. Reason: two peers must never fight (B8).
9. **Presets become configuration.** A preset is a value: allowed block kinds, chrome switches (handle, block menu, toolbar, insert menu), submit policy, auto-grow, editable. `Document`, `Compact` and `ReadOnly` are three constants of that type. A host composes its own. Paste is held to the allowed kinds, as decided for Compact.
10. **The change feed is the change summary, published.** Every transaction and import already yields `Changes`. The feed is a bounded channel of (version, origin, actor, changes) for engine-side consumers: outline, index, backlinks, word count. A consumer that falls behind gets a "resync from snapshot" signal instead of unbounded memory. No consumer re-reads the document on an edit.
11. **Agents use the headless crates through three tools.** `doc.read` returns Markdown or JSON with block IDs and a version. `doc.edit` takes typed operations addressed by block ID and the version they were written against; it is applied as one transaction, and refused with a reason if a target block is gone. `doc.stream` opens an anchor and appends; each chunk is a transaction joined into one undo step for the stream.
12. **Each agent session is an actor.** Its transactions carry the actor, so they are attributed, and undo is per actor: the user's undo never reverts the agent's work and the other way round (B5). The agent edits the engine replica; the window sees its edits as remote changes through the one code path.
13. **Suggestion mode is marks and pending blocks.** Inserted text carries an insertion mark, deleted text stays under a deletion mark, new blocks carry a pending tune. Accept removes the marks (and the deleted text); reject does the opposite. Both are ordinary transactions by the user.
14. **Comments live beside the document.** A thread holds anchors; the editor shows a decoration and a margin marker. Resolving a thread never edits the text (B20). Threads have their own store interface so permissions can differ from the document's.
15. **A synced block is a reference to another replicated document.** The page holds a block with the document's ID; the view opens a nested store for it. One document per page keeps undo and moves simple (B5).
16. **Versions.** A checkpoint is a named version vector written through the documents interface. Checkout is a read-only snapshot at that version in a ReadOnly preset. Diff is computed between two snapshots as a change summary. Compaction trims only when every known replica is past the cut.
17. **Everything checks identity.** Tool calls pass the identity library's check function; a first-party block gets a least-privilege token; the host denies by default.

## What we take from the references

See [references/extensions-and-agents.md](../references/extensions-and-agents.md).

- One extension object that bundles schema, commands, keys and rules is what authors want; a tiny, stable core contract is what lasts. We keep five data registries and let a spec bundle entries into them.
- Override-style plugins cannot be listed, ordered or sandboxed. We do not allow wrapping engine functions.
- Sandboxed extensions behind a manifest and a narrow API are the norm in the Rust GPU editors.
- Agent tools addressed by block ID with validation and rebase against a newer state are already practice in the block editor that ships them.
- Streaming into a document at an anchor, as one undo group, while the user types elsewhere, is proven in the GPU code editor.
- Threads behind a store interface, apart from the document, with their own authorization.
- Fork, checkout by version and shallow snapshots exist in the replication library; versions need no machinery of our own.

## Order of work

1. Preset as a configuration value; the three constants (M2 to M4).
2. `BlockSpec` gains `normalize`, `convert_from`, `to_markdown`; `BlockView` trait and registry in the view (M4).
3. Input rules, typeahead triggers and keys as registries (M2 for typeahead, M4 for the freeze).
4. Open mark keys and tunes (M4).
5. Manifest parser, validation, view-factory interface (M4).
6. Fill the SDK's `editor` module; authoring guide; importer (M4).
7. Actors on transactions and per-actor undo (M5).
8. Change feed; outline from the feed (M5).
9. `doc.read`, `doc.edit`, `doc.stream`; suggestion mode (M5).
10. Comments, synced blocks, presence, versions (M5, after S1).

## Open questions

- May a first-party block register a mark, or only blocks and atoms?
- How is an extension's schema version negotiated between replicas that have different versions installed?
- Does `doc.edit` against an old version rebase automatically or fail and ask the agent to re-read?
- Where do comment threads live before S1: a second replicated document, or blobs?
- The licence under which the manifest and document format specifications are published (B18).
