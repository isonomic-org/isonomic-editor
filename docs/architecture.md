# Isonomic Editor: architecture review and optimization plan

Reviewed 5 December 2026 at `73fd0e3` (main after pull request 39): the model, the store, the commands, the formats and the view, against `CLAUDE.md`, `docs/spec.md` and `docs/status.md`. No engine code changed.

Claims are of three kinds. **Measured** is a number from a scratch program (release build, a 16-core Linux machine, 10,000 one-line paragraphs unless said; not in the repository). **Read** is established from the cited lines and not run. **Expected** is argued from the code and reproduced by no test yet; each wants a failing test before a fix.

## 1. Current architecture

| Layer | What it is today | Key places |
|---|---|---|
| `editor-model` | An immutable snapshot `Document`: a root list and 1,024 shared hash shards of nodes, each an `Arc<Block>` with a parent and a revision. Nine primitive `Op`s, checked then applied. Text is a `String` plus runs. | `doc.rs:23`, `doc.rs:278`, `ops.rs:17`, `inline.rs:34` |
| `editor-store` | One replicated document: a movable tree with one map and one text object per block. `Store::apply` runs each op on the snapshot, then on the replica, normalizes, commits once and records an undo step. Undo, redo and import change the replica first, then bring the snapshot up to date. | `store.rs:227`, `store.rs:367`, `store.rs:454`, `write.rs:91`, `read.rs:87` |
| `editor-commands` | Pure functions from (snapshot, selection) to a `Transaction`. Multi-op commands apply each op to a scratch copy through a `Builder`. Normalization lifts misplaced children and keeps a last text block. | `build.rs:14`, `text.rs:21`, `structure.rs:81`, `normalize.rs:21` |
| `editor-formats` | Canonical JSON, Markdown out and in, HTML out, plain text; synchronous over a snapshot. | `json.rs:183`, `markdown_in.rs:190` |
| `editor-blocks` | The standard schemas, menu entries, the normalizer, the cross-crate tests. | `lib.rs:25`, `tests/` |
| `editor-gpui` | `EditorState` (store, raw selection, menus, find, preset, collapsed toggles, drag) and `EditorView` (toolkit list state, last frame's geometry). A handler runs a command; `run` applies it and notifies; `render` flattens the document, tells the list what changed and builds a node per visible row. | `state.rs:39`, `state.rs:218`, `view.rs:236`, `rows.rs:115`, `nodes.rs:81` |

**What holds up well.** Crate boundaries match the rules, and `cargo xtask deps` enforces the headless allow-list. The model applies check-then-mutate, so a refused op changes nothing. Snapshots are cheap: a keystroke costs 0.025 ms through command and store at 10,000 blocks and 0.25 ms inside a 500 KB code block (measured). Text-only changes from undo or a remote peer refresh only their blocks, and a test pins that (`store.rs:468`, `tests/store.rs:240`). Offsets convert to other units only in the store and in `units.rs`. Opening saved bytes reads off the drawing thread (`open.rs:40`).

**Measured, for the sections below.**

| Operation | Time |
|---|---|
| Local Enter, command plus `Store::apply` | 0.13 ms |
| Import one remote Enter | 69 ms (one whole-document read) |
| Undo that Enter; redo it | 53 ms; 73 ms |
| Import a remote text-only update (200 keystrokes in one block) | 1.5 ms; 12 ms at 50,000 blocks |
| `delete_selection` on a selection of every block, command alone | 2,124 ms |
| Undo of that delete | 384 ms |
| `selection_ranges` for a text selection over every block | 27 ms |
| `Document::flat` | 0.3 ms warm |
| `Document::insert_ops` | 33 ms |
| Replace all, 10,000 matches: build; apply | 37 ms; 208 ms |
| Paste 5,000 blocks at the top: build; apply | 30 ms; 165 ms |
| Build by one transaction: 10,000 blocks; 50,000 blocks | 287 ms; 2,121 ms |

## 2. Problems and risks

Severity is for the product at M5 scale (10,000 blocks, more than one replica).

### Store and model

**S1. A structural change from undo, redo or import re-reads the whole document. High, measured.** When the replica reports any tree change, `observe` falls back to `rebuild` (`store.rs:462`), which materializes every block and diffs every block against the old snapshot (`read.rs:87`, `read.rs:161`). A remote Enter costs 69 ms and undoing one 53 ms, against 0.13 ms locally, on the calling thread. B16 budgets 4 ms for a remote update of 100 operations; that holds only for text-only updates.

**S2. The snapshot and the replica can disagree on child indices. High, expected.** `materialize` skips a node that is malformed, duplicated or over a limit, with its subtree (`read.rs:123` to `read.rs:141`); the nodes stay in the replicated tree. Later inserts and moves pass the snapshot's index straight to the tree (`write.rs:100`, `write.rs:121`), so they land at a different place among the replica's children than the snapshot shows. The snapshot is not re-read, so the difference shows only after the next full read or reload. It needs a skip that is not last in document order (text, runs, props, depth, a malformed or duplicate node); the block-count limit skips trailing nodes, where indices still agree. Skipped content is hidden, not shown as a placeholder (B19 allows either).

**S3. Limits differ by path. High, read.** A full read refuses a block over the text, run or property limits. The incremental path uses `Document::refresh`, which checks none (`doc.rs:386`), so the same remote update can leave two snapshots depending on whether the tree also changed. Also: `Store::open` takes no limits and uses the defaults (`store.rs:191`); the property limit counts 256 entries where B19 says 64 KiB (`limits.rs:22`); a property value's size and nesting are unbounded, and its conversion recurses (`convert.rs:29`); `import` has no size cap.

**S4. Sibling lookup is linear, so whole-document selections are quadratic. High, measured.** `index_in_parent` scans the parent's children (`doc.rs:161`); `path`, `next_in_order` and `insert_ops` call it per block. `targets` sorts by `path` and tests every pair for ancestry (`build.rs:121` to `build.rs:123`): deleting a block selection of 10,000 blocks takes 2.1 s in the command alone. `selection_ranges` walks `next_in_order`: 27 ms across the document, and the view calls it on every render (V1). `insert_ops` is the Markdown-open path (`state.rs:85`).

**S5. The change summary is too thin and costs quadratic time to build. Medium, read.** `Changes` holds four ID lists and no text ranges, which B5 and the change feed (B20) need. `record` de-duplicates by linear search (`ops.rs:147`), consistent with 50,000 blocks building 7.4 times slower than 10,000. A local removal lists the subtree's root; a rebuild lists every removed block (`read.rs:177`). The view throws the summary away (`state.rs:220`).

**S6. Split and join move text by deleting and re-inserting it. Medium for M5, read.** Enter deletes the tail and inserts a new block carrying it (`structure.rs:122` to `structure.rs:130`); join does the reverse. The moved characters are new to the replica, so a concurrent remote edit inside the tail does not follow it, and any anchor there (comment, remote caret) collapses to the split point. It follows from one text object per block and needs a decision, not a patch.

**S7. Normalization after import is an edit made by every receiver. Medium, expected.** Each peer commits its own repairs (`store.rs:334`), and a missing last text block is repaired with a fresh ID per peer (`normalize.rs:46`), so concurrent repairs can leave duplicates. The convergence test needs four extra rounds to settle (`convergence.rs:114`). Undo and redo run no normalization (`store.rs:288`); B8 names transactions and imports only, so the spec should say which is meant. `import` also sets the system origin before it knows a repair will commit (`store.rs:334`); whether that leaks onto the user's next commit wants a test. The fuzzing is two peers, twelve seeds, in-order exchange; B17 asks for three peers and random order.

**S8. A failed transaction is rolled back through the undo history. Medium, read.** On error the store commits, undoes and re-reads everything (`store.rs:239`). The refused edit and its reversal stay in the history and go to other replicas. `dirty` is set before the replica is written (`store.rs:400`), so if the first write fails having written nothing, the undo would take back the user's previous step while `steps` still lists it (expected; it depends on the replication library).

**S9. Bulk edits do each op three times. Low to medium, measured.** An op runs on the Builder's scratch copy, on the snapshot and on the replica; an insertion of text then reads the block's whole text back twice (`write.rs:52`, `store.rs:414`). Unnoticeable while typing; it is the 165 to 208 ms in paste and replace all.

**S10. Smaller.** `apply` sums every undo step on every call (`store.rs:272`). A transaction carries an intent but no actor or origin, and the spec's `store.transact` does not exist (B5). `block_mut` uses `expect` in a crate that promises no panic (`doc.rs:506`); it is guarded today.

### View

**V1. Every render walks the whole document. High, read and measured.** `render` calls `visible_order`, which is `doc.flat()` plus a filter (`view.rs:243`, `toggle.rs:104`), then compares the whole order with the last one (`view.rs:167`). Renders come from each caret blink (`blink.rs:56`) and from drags, not only edits. Selection decorations are built for the whole selection, not the rows in view (`view.rs:184`): while all text is selected that is 27 ms a render, blink ticks included, over the 8 ms budget. A numbered row scans its siblings (`rows.rs:95`), and a visible table of contents rebuilds the outline each render (`contents.rs:52`).

**V2. There is no projection cache. High, read.** B9 says a block's node is cached by revision, width and font metrics and a keystroke rebuilds one leaf. `node_for` runs for every visible row on every render, and again for the row before it for spacing (`rows.rs:127` to `rows.rs:133`), cloning the text each time (`nodes.rs:90`). `Document::rev` is used only by a test. Of B16's three counters only leaves drawn exists (`view.rs:117`); nothing asserts one leaf per keystroke.

**V3. Positions are raw offsets, and a remote change reaches the view untested. High for M5, read.** Selection, the composition range and find matches are block and byte offsets. `Store::anchor` and `resolve` exist and the view never calls them. A host can import through `store_mut` and then `refresh` (`state.rs:128`), which drops the `Changes` and only checks that the raw offsets still fit; no test imports. When the selection's block is gone, `settle` puts the caret in the first text block and the view scrolls there (`state.rs:176`). B7 says selection ends are anchors.

**V4. Find is whole-document, repeated, and on the drawing thread. Medium, read.** Each character in the bar and each edit while it is open re-searches every block (`find.rs:77`, `find.rs:162`, `state.rs:190`); choosing the current match is matches times blocks (`find.rs:81` to `find.rs:88`). B20 already names moving it off the thread.

**V5. Saving and Markdown import run on the caller's thread. Medium, read.** `save` exports synchronously (`open.rs:27`); `from_markdown` parses and applies on the thread that draws (`state.rs:80`), the 0.77 s recorded in `docs/PROGRESS.md`; copy and paste serialize in the handler. Rule B2.16 forbids the first two.

**V6. Render and prepaint change state. Medium, read.** `render` begins with `drag_past_edge`, which moves the selection and scrolls (`view.rs:237`); prepaint resets estimates and scrolls the list, then asks for another frame (`surface.rs:162` to `surface.rs:189`). Rule B2.6 says paint only reads.

**V7. One entity holds the document session and all chrome. Medium, read.** `EditorState` carries store and selection beside menus, find, preset, collapsed toggles and drag, across sixteen files; swapping a preview for the loaded document carries the selection only (`open.rs:88`). Block drawing is a match on kind in three places (`rows.rs:170`, `nodes.rs:110`, `nodes.rs:23`). There is no `BlockView`, `Host`, decoration source or accessibility role, and `BlockSpec` lacks B6's `normalize`, `convert_from` and `to_markdown` (`editor-blocks/src/lib.rs:25`). `view.rs` is 18.2 KB against the 20 KB limit.

**V8. Smaller.** Leaf keys are never released (`rows.rs:33`). Sizes are literals in `view.rs:31`, `surface.rs:25`, `rows.rs:29`, `drag.rs:28` and elsewhere, against rule 12.

### Specification and code disagree

Each row is a pull request that fixes one side and says which.

| Spec | Code | Suggested side |
|---|---|---|
| B5 `store.transact(origin, ...)`, actor and origin recorded | `Store::apply(tx, before)`, intent only | Spec for the name; code gains actor and origin (M5) |
| B5 change summary has text ranges | Block ID lists | Code (S5) |
| B7 selection ends are anchors | Raw positions | Code (V3) |
| B8 normalization after every transaction and import | Not after undo or redo, which B8 does not name | Spec says which; then code (S7) |
| B9 projection cache; B16 three counters | No cache; one counter | Code (V2) |
| B19 props 64 KiB; work bounded, rest at idle | 256 entries; four passes then stop | Code for bytes; spec for the passes |
| B2.16 open, save, search off the main thread | Save, Markdown import and find on it | Code (V4, V5) |
| B2.3 headless crates build for WebAssembly | No such build in CI | Code (a CI job) |
| B3 and B18 `xtask` has pins, screenshots, report; a playground crate | `deps` and `sizes`; examples | Spec, until each is built |
| B17 undo property test, three-peer fuzz, fuzz targets | Two-peer convergence only | Code (S7) |

## 3. Optimizations, ranked

Impact: what it buys against the budgets and M5. Effort: S is a day or two, M about a week, L more.

| # | Change | Fixes | Impact | Effort |
|---|---|---|---|---|
| O1 | Apply tree changes to the snapshot incrementally: patch only the nodes the replica's event names as created, moved or deleted; keep `rebuild` as the counted fallback. | S1 | High: 50 to 70 ms should fall under 1 ms | M |
| O2 | A document-order index on the snapshot, built lazily per structural revision and kept across text-only edits, behind `index_in_parent`, `path` and order comparison; `targets` tests ancestry against a set. | S4, parts of V1 and V4 | High: 2.1 s should become milliseconds | S to M |
| O3 | Projection cache keyed by block revision, width and font metrics, with the row's flow kind cached for its successor; add the counters "blocks projected" and "rows measured" and a one-leaf-per-keystroke test. | V2 | High | M |
| O4 | The view keeps the visible order and an ID-to-row map across frames, updates them from `Changes`, and stops re-rendering the editor for a caret blink. Decorations, numbering and the outline are computed for rows in view or cached by revision. | V1 | High | M |
| O5 | Address writes to the replica by neighbouring node, not by snapshot index; show a skipped node as a placeholder block instead of hiding it. | S2 | High (correctness) | M |
| O6 | One limits gate for every path: `refresh` checks what `apply` checks, `open` takes limits, props are limited by bytes and nesting depth, `import` has a size cap. | S3 | High (rule 9) | S |
| O7 | Hold the selection, the composition range and find matches as anchors; add `EditorState::import`; on a lost block go to the nearest surviving one. | V3 | High for M5 | M to L |
| O8 | `Changes` built on sets, with text ranges and one meaning of "removed"; the view and find consume it. | S5, feeds O4 and O9 | Medium | S to M |
| O9 | Find over a snapshot in the background, re-searching only changed blocks; current match from the order index. | V4 | Medium | M |
| O10 | Background save and Markdown import; a size threshold for clipboard work. | V5 | Medium | S |
| O11 | Normalization: run after undo and redo; make the last-text-block rule not create a block per peer (a view affordance, or a deterministic de-duplication rule); three-peer, random-order fuzzing. | S7 | Medium | M |
| O12 | Roll back a failed transaction without leaving history: check the whole transaction on the scratch snapshot first, and write the replica only when it passes. | S8, part of S9 | Medium | M |
| O13 | A bulk path in the store: skip the read-back for ops whose result is known, and batch inserts. | S9 | Medium for paste, import and replace all | M |
| O14 | Split `EditorState` into a document session and a view session; a block-view registry in place of the three matches. | V7 | Medium (enables M3 and M4) | L |
| O15 | Move `drag_past_edge` and the scroll correction out of render and prepaint. | V6 | Low to medium | S to M |
| O16 | Decide how split and join treat concurrent edits and anchors in moved text, and test the decision. | S6 | Medium for M5 | S to decide, L if text must move |
| O17 | Tokens for the literal sizes; release leaf keys; running undo count. | V8, S10 | Low | S |

## 4. Phased plan

Each item is one issue and one pull request, with its test.

**Phase 0: make the problems visible (a week).**
1. `cargo xtask report`: the table in section 1 as a headless benchmark, written to `docs/status.md`.
2. Counter test: `full_reads` stays flat across a remote Enter, an undone Enter and an undone paste. Fails today; O1 turns it green.
3. Failing tests for the expected claims: S2 (a node skipped for its text size, an insert after it, a reload), S3 (one oversized remote text, both paths), S7 (duplicate last blocks under three peers), S8 (first write refused; the origin after an import with no repair).
4. View counters "blocks projected" and "rows measured", with a test that one keystroke projects one block. Fails today.
5. A CI job that builds the headless crates for WebAssembly.

**Phase 1: correctness of the store (two weeks).**
6. O6, limits on every path.
7. O5, neighbour-addressed writes and placeholder blocks.
8. O12, check before write; no history left by a refused transaction.
9. O11 part one: normalize after undo and redo; three-peer, random-order fuzzing.
10. Fix the specification rows marked "Spec" in section 2.

**Phase 2: remove whole-document work (three weeks).**
11. O2, the order index, and `targets` on a set.
12. O8, `Changes` with sets and text ranges.
13. O1, incremental tree changes.
14. O4 part one: the view's order and row map updated from `Changes`; the blink repaints the caret only.
15. O3, the projection cache.
16. O4 part two: decorations, numbering and outline for rows in view.

**Phase 3: off the drawing thread (a week).**
17. O10, background save and Markdown import.
18. O9, background and incremental find.
19. O15, no state change in render or prepaint.

**Phase 4: ready for more than one replica (M5; three to four weeks).**
20. O7 part one: selection and composition as anchors, `EditorState::import`, nearest-block fallback, a view test that imports a remote update.
21. O7 part two: find matches and decorations as anchors.
22. O16, the decision on split and join, written into B5, with convergence tests that state the intended outcome.
23. O11 part two: the last-text-block rule without per-peer blocks.
24. Actor and origin on transactions (B5), which the SDK's documents interface will need.

**Phase 5: structure for M3 and M4 (ongoing).**
25. O14 part one: document session and view session.
26. O14 part two: block-view registry; `BlockSpec` grows towards B6.
27. O13, the bulk path, measured against paste, import and replace all.
28. O17, tidying.

**Order.** Phase 0 comes first because half the high items are expected, not reproduced. Items 11 and 12 unblock 13 to 16 and 18. Item 20 needs 12. Nothing here changes a shared contract; item 24 touches what the documents interface request will carry and should be agreed there first.

## 5. Not covered

- The view was not run or profiled: its findings are from reading, and no frame time was measured. The menus, toolbar, code, color, link and action files were read in part.
- The numbers are from one Linux machine, not the Intel test Mac the budgets are written for.
- Why a text-only import grows with document size (1.5 ms to 12 ms) was not established.
- The Markdown reader's worst case on adversarial input was not tested; fuzz targets (B17) would answer it.
- The replication library's own behaviour was not reviewed; S6, S7 and S8 rest partly on it.
