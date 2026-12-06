# Test plan: Extension API, agents and document services

Features: [features/extensions-and-agents.md](../features/extensions-and-agents.md). Strategy: [strategy/extensions-and-agents.md](../strategy/extensions-and-agents.md).

The registry, presets, events and change summaries are built today. The rest (M4, M5) is planned against the specification and the strategy.

## Scope

Registries and specs; native and manifest blocks; presets; host events; change summaries and the change feed; the outline; agent tools, actors and suggestion mode; comments; synced blocks; versions.

## Setup

- Fixtures: `corpus/tour.json`; a registry with one extra native block (`acme.note`: rich text, any children, a `tone` prop); the specification's `acme.poll` manifest; bad manifests (see cases).
- A test agent: a script of tool calls with a fixed seed. No network, no real timers.
- Replicas: a window replica and an engine replica in one process, exchanging bytes through a queue the test controls.
- Presets: Document, Compact, ReadOnly, and a custom preset once presets are values.
- Platforms: Intel Mac and Apple Silicon by hand; Linux on both backends for `view` cases.

## Cases

### Registries and native blocks

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-EXT-01 | Build a registry from the standard specs plus `acme.note`. | `is_known` is true; content and child policy as declared; the default prop is read. | headless |
| QA-EXT-02 | Open a document with that registry. Open the block menu's Turn into. | `acme.note` is offered with the standard text types. | view |
| QA-EXT-03 | Type `/note`. | The spec's menu entry shows and inserts the block. | view |
| QA-EXT-04 | Open the same document with the standard registry only. | The block is kept intact, drawn as unknown, and saved byte-equal. | headless |
| QA-EXT-05 | Register two specs with the same name. | Refused with an error value. No panic. | headless |
| QA-EXT-06 | Register a spec while a document is open. | Not possible by construction (the registry is immutable); to confirm. | headless |
| QA-EXT-07 | A spec whose `normalize` is not idempotent (it appends a child each time). | Detected in a debug build; the extension is disabled; the document is valid. | headless |
| QA-EXT-08 | A spec's `convert_from` for a paragraph. | Turn into uses it; ID, text and children are kept. | headless |
| QA-EXT-09 | A spec's `to_markdown`. | Export uses it; import of the result gives the same block or the fenced fallback. | headless |
| QA-EXT-10 | A `BlockView` that adds two menu items. | They show in the block menu after the standard rows and run. | view |
| QA-EXT-11 | An input rule registered by an extension (`!! ` to `acme.note`). | It fires at the start of a paragraph as its own undo step, and not in Compact unless the kind is allowed. | headless |
| QA-EXT-12 | Two input rules with the same prefix. | To decide: refused at registration, or first registered wins. | headless |
| QA-EXT-13 | A typeahead trigger `#` registered by an extension. | Opens its menu; `/` still works. | view |
| QA-EXT-14 | A key binding registered by an extension that collides with a built-in. | To decide: refused, or the built-in wins. Reported to the host. | view |
| QA-EXT-15 | A mark registered by key with expand off. | Toggles, round-trips JSON, does not extend at its trailing edge. A build without it keeps the key. | headless |
| QA-EXT-16 | A tune registered for text blocks. | Shows in the block menu for text blocks only; stored per key. | view |
| QA-EXT-17 | `cargo xtask deps`. | Headless crates name no UI framework; only `editor-store` names the replication library. | headless |

### Manifest blocks

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-EXT-18 | Load the `acme.poll` manifest. | A block type with content none, children none, three props with defaults. | headless |
| QA-EXT-19 | Insert the block; export to Markdown. | A fenced block tagged `acme.poll` with its props; round-trips. | headless |
| QA-EXT-20 | The view sets `closed` to true. | One block transaction, with undo and sync. | view |
| QA-EXT-21 | The view tries to set a prop the manifest does not declare. | Refused (`set_prop` rule). | headless |
| QA-EXT-22 | The view tries to set `options` to 100,000 entries. | Refused or truncated at 64 KiB of props. | headless |
| QA-EXT-23 | Manifest with a name that is not namespaced, or that names a built-in type. | Refused. | headless |
| QA-EXT-24 | Manifest with an unknown prop type, a default of the wrong type, invalid JSON, or 1 MiB of text. | Refused with an error value. No panic. | headless |
| QA-EXT-25 | Manifest declaring `content: inline`. | To decide: accepted now that the views engine has a host slot, or refused as props-only. | headless |
| QA-EXT-26 | The view asks the host for anything other than read-only context. | Denied. | view |
| QA-EXT-27 | Open the document where the manifest is not installed. | Unknown-type placeholder; props intact on save. | view |
| QA-EXT-28 | Search this repository for a dependency on the views engine. | None; the adapter is registered from outside. | headless |

### Presets and events

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-EXT-29 | `set_preset(Compact)`. | Insert menu, turn-into keys and input rules offer `COMPACT_KINDS` only; no handle or block menu; Enter submits. | view |
| QA-EXT-30 | Compact: Enter; Shift-Enter; Enter with the insert menu open. | `Submitted` is sent and nothing changes; the block splits; the menu takes Enter. | view |
| QA-EXT-31 | Compact: paste a heading, a divider and a table of contents with a child. | The heading becomes a paragraph; the divider is left out; the child takes the place of the table of contents. | view |
| QA-EXT-32 | `set_preset(ReadOnly)`; try every editing key, undo, redo, paste, drag, tick. | Nothing changes. No handle, menus, toolbar or language list. Selection and copy work. | view |
| QA-EXT-33 | A preview under each preset. | Read-only under all three. | view |
| QA-EXT-34 | Switch Document to Compact with a heading already in the document. | The heading stays (presets limit what is offered, not what exists). To confirm. | view |
| QA-EXT-35 | A custom preset: Document's blocks, no toolbar, Enter submits (when presets are values). | Exactly those switches apply. | view |
| QA-EXT-36 | Compact grows with its text (when built). | Height follows content up to a maximum, then scrolls. | hand |
| QA-EXT-37 | Type one character; move the caret; press Enter in Compact. | `Edited`, `SelectionChanged`, `Submitted`, once each, in order. | view |
| QA-EXT-38 | Apply a remote update. | `Edited` is sent once. | view |

### Change summary, feed and outline

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-EXT-39 | Apply a transaction that inserts, moves, removes and edits text. | One `Changes` naming each block once in the right set. | headless |
| QA-EXT-40 | A transaction that fails half way. | Nothing changes; no summary. | headless |
| QA-EXT-41 | Import a remote update. | The same kind of summary as a local edit. | headless |
| QA-EXT-42 | Subscribe a feed consumer; apply 1,000 transactions. | 1,000 entries in order with version, origin and actor. | headless |
| QA-EXT-43 | A consumer that does not read; apply past the channel's bound. | It gets a resync signal. Memory is bounded. The editor is not slowed. | headless |
| QA-EXT-44 | Outline from the feed after editing a paragraph. | The outline is not rebuilt (counter). | headless |
| QA-EXT-45 | Edit a heading's text; change its level; delete it; move it. | The outline entry updates, re-levels, goes, moves. | headless |
| QA-EXT-46 | Outline of `corpus/tour.json`. | Headings and toggle headings in document order with levels. | headless |

### Agents

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-EXT-47 | `doc.read` whole document as Markdown; as JSON. | Block IDs are present in both; a version is returned. | headless |
| QA-EXT-48 | `doc.read` a range of three blocks. | Only those, with their nesting. | headless |
| QA-EXT-49 | `doc.edit`: insert after a block, replace text, set a prop, move, delete. | One transaction; one change summary; actor is the agent. | headless |
| QA-EXT-50 | `doc.edit` naming a block that does not exist. | Refused whole with a reason. Nothing changes. | headless |
| QA-EXT-51 | `doc.edit` with a text range off a grapheme boundary or past the end. | Refused with a reason. | headless |
| QA-EXT-52 | `doc.edit` inserting a block type the registry does not know. | To decide: refused, or kept as unknown. | headless |
| QA-EXT-53 | `doc.edit` that would pass a limit (depth 33, 1 MiB of text). | Refused or degraded per B19. No panic. | headless |
| QA-EXT-54 | `doc.stream`: open an anchor after a block; append 200 chunks. | Text grows at the anchor. One undo step for the agent's actor. | headless |
| QA-EXT-55 | The user types above the anchor during the stream. | The stream continues at the right place. | headless |
| QA-EXT-56 | The user deletes the block that holds the anchor. | The stream ends with an error value. | headless |
| QA-EXT-57 | The user presses undo during the stream. | Only the user's last step is undone. | headless |
| QA-EXT-58 | Undo as the agent's actor. | The agent's edit is reverted; the user's edits stay. | headless |
| QA-EXT-59 | A tool call without a valid identity check. | Refused before the store is touched. | headless |
| QA-EXT-60 | Agent edits arrive in the window. | Drawn through the remote-change path; the user's selection is kept by anchors. | view |
| QA-EXT-61 | Ghost text shown at the caret, then Tab or Escape. | Tab inserts it as one transaction; Escape drops it. It never entered the document before that. | view |

### Suggestion mode

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-EXT-62 | The agent replaces a sentence in suggestion mode. | Old text under a deletion mark, new text under an insertion mark. | headless |
| QA-EXT-63 | Accept. | The old text is removed; marks are gone. One undo step by the user. | headless |
| QA-EXT-64 | Reject. | The new text is removed; the old text is plain again. | headless |
| QA-EXT-65 | The agent adds a block. | It is pending; accept keeps it, reject removes it. | headless |
| QA-EXT-66 | The user types inside suggested text. | To decide: the text joins the suggestion or splits it. | view |
| QA-EXT-67 | Export to Markdown with open suggestions. | To decide: the accepted view, the original view, or both marked. | headless |
| QA-EXT-68 | Accept all in a document with 500 suggestions. | One transaction. | headless |

### Comments, synced blocks, versions

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-EXT-69 | Add a thread on a range. | The document bytes do not change. A decoration and a margin marker show. | view |
| QA-EXT-70 | Edit text before and inside the range. | The decoration follows through anchors. | view |
| QA-EXT-71 | Delete all the text of the range. | The thread is kept and shown as detached (to decide how). | view |
| QA-EXT-72 | Resolve and delete a thread. | The text is unchanged; no undo step in the document. | view |
| QA-EXT-73 | A thread on a block; move the block. | The marker moves with it. | view |
| QA-EXT-74 | Insert a synced block that references document D. | The page holds one reference block with D's ID. | headless |
| QA-EXT-75 | Edit inside the synced block in page 1. | Page 2, which references D, shows the edit. Page 1's own bytes do not change. | view |
| QA-EXT-76 | Undo in page 1 after editing D. | To decide: D's history or the page's. One document per history. | view |
| QA-EXT-77 | A synced block whose document cannot be opened. | A placeholder. The reference is kept. | view |
| QA-EXT-78 | A synced block that references its own page. | Refused or shown as a placeholder. No endless nesting. | view |
| QA-EXT-79 | Write a checkpoint; edit; check out the checkpoint. | A read-only view of the earlier content. The live document is untouched. | headless |
| QA-EXT-80 | Diff two versions. | A change summary: blocks added, removed, moved, changed; text ranges. | headless |
| QA-EXT-81 | Compact history when one known replica is behind the cut. | Refused. | headless |
| QA-EXT-82 | Compact when all are past it; then import an update older than the cut. | The import is refused with an error value. No panic. | headless |

## Edge cases

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-EXT-83 | A registry with 1,000 block types. | The insert menu filters within a frame. | view |
| QA-EXT-84 | A manifest block in every one of 10,000 rows. | Only visible rows build views (counter). | view |
| QA-EXT-85 | An agent `doc.edit` of 16 MiB plus one byte. | Refused per the paste and import limit. | headless |
| QA-EXT-86 | An agent streams into a collapsed toggle. | The toggle stays collapsed (no selection moved there); the text is there when opened. | view |
| QA-EXT-87 | An agent edits a ReadOnly window's document on the engine replica. | The window shows the edit: ReadOnly limits the person, not remote changes. | view |
| QA-EXT-88 | `doc.read` of an empty document. | One empty paragraph with its ID. | headless |

## IME

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-EXT-89 | Compose Japanese while an agent streams into another block. | The composition is not interrupted; the candidate window follows the row as it moves. | hand |
| QA-EXT-90 | Compose while an agent edits the same block before the caret. | The composition stays on its text; offsets reported to the input method are right. | hand |
| QA-EXT-91 | Compose in a Compact composer and press Enter. | Enter commits the composition and does not submit. A second Enter submits. | hand |
| QA-EXT-92 | Compose inside suggested text, then accept. | The composed text is kept. | hand |

## Collaboration conflicts

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-EXT-93 | Two windows and one agent edit one document at random for 1,000 steps. | All replicas converge. This is the M5 exit criterion. | headless |
| QA-EXT-94 | The agent replaces a paragraph's text while the user types in it. | Both edits are present, in the same order on all replicas. | headless |
| QA-EXT-95 | The agent's `doc.edit` was written against version V; the user deleted a target block after V. | The call is refused with a reason (or rebased: to decide). | headless |
| QA-EXT-96 | Replica A has an extension, B does not. A inserts its block; B edits around it. Sync. | B keeps the block intact; A still sees it. | headless |
| QA-EXT-97 | A and B run different versions of an extension's `normalize`. | To decide. Proposed: the older replica does not normalize that type. | headless |
| QA-EXT-98 | A accepts a suggestion while B rejects it. Sync. | One outcome on both. Record which. | headless |
| QA-EXT-99 | A resolves a thread while B replies to it. | Threads merge by their own store's rule; the document is untouched. | headless |
| QA-EXT-100 | A edits a synced block's document from page 1, B from page 2. | D converges; both pages show it. | headless |

## Performance budgets

- A remote update of 100 operations from an agent applies under 4 ms (B16).
- Streaming at 50 chunks a second keeps keystroke to frame under 8 ms p95 for a person typing elsewhere; one leaf re-projected per chunk (counter).
- The change feed adds no full reads of the document (`Store::full_reads` stays flat).
- Loading 100 manifests does not delay the first frame; validation is off the main thread.
- A background snapshot for a checkpoint of 10,000 blocks stays under 150 ms and never on the main thread.

## Automation

- Covered today: QA-EXT-01 in part and 46 (`crates/editor-blocks/tests/tier_two.rs`), 02 (`block_menu.rs`), 04 (`formats.rs`), 29 to 33 (`presets.rs`, `submit.rs`, `preview.rs`), 39 to 41 in part (`crates/editor-store/tests/store.rs`).
- To add now: 03, 05, 34, 37, 38, 40.
- To add with M4: 06 to 28 in new `crates/editor-blocks/tests/extensions.rs` and `manifest.rs`.
- To add with M5: 42 to 82 and 93 to 100 in new `agents.rs`, `feed.rs`, `suggestions.rs`, `versions.rs`; 93 extends `convergence.rs`.
- By hand: 36, 89 to 92.
