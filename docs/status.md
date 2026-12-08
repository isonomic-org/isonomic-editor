# Status

Newest first.

## 2026-12-08: block IDs and undo steps (BUG-03, BUG-04, BUG-05)

- A replica that opens its saved bytes, or imports bytes that hold its own earlier edits, no longer hands out the ID of a block it deleted: the ID source skips every ID the tree ever held, deleted blocks included.
- A transaction that writes nothing to the replicated document (a property set to the value it has) records no undo step and keeps the redo history, so undo stays in step with the edits. A refused transaction is rolled back only when it wrote something, so it no longer undoes part of the edit before it.
- The test for BUG-04 asked for the property to stay after one undo, which no fix that records no step can give; it now checks that each undo takes back one real step and none is left over. New tests: reusing a deleted ID through an import, and the redo history kept after a change that changes nothing (`tests/integration/`).
- `StoreError` moved to its own file in `editor-store`, to keep `store.rs` under the size limit.

## 2026-12-08: known issues of 1.0.0-rc.1 tracked as issues

- Each known issue of 1.0.0-rc.1 now has a public issue, and the known-issues table in `docs/integration.md` names it, so an app can follow a fix: #84 to #98, with #50 for remote edits past the text limit. The release is tagged `v1.0.0-rc.1` on its merge commit.
- `CHANGELOG.md` says the undo issue as `docs/integration.md` does: a transaction that changes nothing makes the next undo take back one step too many.

## 2026-12-08: an end-to-end UI suite

- New, behind `editor-gpui`'s `e2e` feature, so nothing the editor does changes: a scenario is a document, one editor or two replicas side by side, and the steps a person takes, each sent as a window event (keys through the bindings and the input handler, the pointer through hit testing, input-method marked text and commits through the view's input handler), with checks on the document, the selection, the chrome and the clipboard. `TestWindow` plays one headless with the real text system and saves screenshots where a renderer starts (`EDITOR_E2E_SHOTS`); `examples/e2e_window.rs` plays it in an ordinary window, a frame after every input, for watching or recording.
- 92 scenarios in `editor-gpui/src/e2e/catalogue/`, by the sections of `docs/FEATURES.md`: every built feature with something to do in the window is played, and the rest are listed with the reason; a test fails if a feature is neither. Two-editor scenarios type, split, compose, drag and undo on one replica while the other changes.
- `qa/e2e/run.sh` runs the suite on one machine (Linux, macOS, Windows under bash) into `runs/editor/<os>-<arch>/`: a status table, one log per step, the screenshots, and with `EDITOR_E2E_WINDOW=1` every scenario again in an ordinary window. `.github/workflows/editor-e2e.yml` runs it on the three systems by hand.
- Run on Linux aarch64: 89 scenarios pass headless (92 scenarios, three ignored); three show bugs, logged in `docs/qa/ui-bugs.md` and ignored by number (a remote insert before the caret, UI-01, and a composition during a remote change, UI-05, were fixed by `EditorState::merge`, which the suite's exchange now uses): a remote split before the caret sends the caret to the start of the block (UI-03), the format toolbar covers the search field (UI-02), and blocks pasted at the start of a block land after it (UI-04). Seven manual-judgment items are listed there too.

**Not run yet:** on macOS and on Windows. **Not covered:** a real input method and the platforms' own key events; the suite sends the events a platform would.

## 2026-12-08: release candidate 1.0.0-rc.1

- New `docs/integration.md`: how an app takes the editor in, from the dependency line to sync, commands, events and theming, with the limits in force (the defaults; this crate does not let an app change them yet) and the known issues of this release, each said in terms of what an app or a person sees. `CHANGELOG.md`, the README and the guide point to it.
- Checked for the release: `cargo test -p embed` builds the demo and drives it in a headless window; the demo binary also runs on Linux in a virtual display, where typing on the left shows on the right.
- Checked against the end-to-end scenarios of the bugs logged in `docs/qa/bugs.md` and `docs/qa/ui-bugs.md` (issues #95, #96, #97): through `Editor::apply_update`, a remote insert before the caret moves the caret on, and a composition while a remote edit arrives replaces only its marked text. A remote split before the caret still leaves the caret in the first half; the toolbar over the search field and blocks pasted at the start of a block landing after it are still open. These are listed as known issues.
- Versions were already 1.0.0-rc.1. The tag `v1.0.0-rc.1` goes on main once this is merged.

## 2026-12-08: one crate for apps to embed the editor, 1.0.0-rc.1

- `EditorState::merge` (and so `Editor::apply_update`) keeps a text selection on its text the same way: text another replica put in before the caret, or right at it, moves the caret on, so two people typing in one block keep their places. `Editor::run` now returns whether the command changed the document; `false` tells an app that an edit was refused (read-only, a range off the text, text over the limits) or had nothing to do. New tests: a merge that puts text before, at and after the caret, before a range and before a caret at the end (`editor-gpui/tests/apply.rs`); `run`'s result for applied, refused and no-op commands (`isonomic-editor/tests/api.rs`).
- `EditorState::apply` keeps a text selection on its text when the transaction names no selection: it anchors both ends before the change and resolves them after, moved back to a grapheme boundary if the new text joined the one before. Text put in right at an end goes before it. It is one undo step, refused in a read-only editor (no event then), and nothing when the store refuses the transaction. The crate uses it for the new `Command::ReplaceText`, which puts plain text into a range of a block; the demo's Tick line button uses that.
- `Editor::apply_update` and the guide now say that `Change::Merged` is sent also when the updates held nothing new. The demo's window size is named as the host's starting size, not a view size.
- New tests: `editor-gpui/tests/apply.rs` (read-only refusal, a refused transaction, one undo and redo step, the selection where the transaction says, a selection following text put in and taken out, a caret whose block goes, a caret after a joining mark, `merge` sending `Merged` and not `Edited`, a refused merge sending nothing, merging while read-only); `ReplaceText` in `isonomic-editor/tests/api.rs`; Tick line in `examples/embed/tests/demo.rs`.

- New crate `isonomic-editor`, the stable surface for apps. An `Editor` handle is made empty, from Markdown or from saved bytes, and gives the element to put in a window. It saves and loads bytes (`load` keeps the element and every subscription), exchanges a `Version` and updates with other replicas, sends `Change`s (`Edited`, `Merged`, `Loaded`, `Selection`, `Submitted`), runs `Command`s, reads and moves the selection, switches `Mode::Document` and `Mode::Compact` and read-only, and gives Markdown, plain text, HTML and canonical JSON. `theme` switches light and dark and edits the theme. Fallible calls return `isonomic_editor::Error`. The guide is `docs/api.md`; its examples are compiled as doctests.
- `examples/embed` (`cargo run -p embed`): two replicas of one document side by side, each forwarding its edits to the other, Save and Load through a file, a read-only switch and a light or dark switch. Its tests build the app and drive it in a headless window.
- In the view, `EditorState::merge` merges updates and sends the new `EditorEvent::Merged` in place of `Edited`, so a host forwarding edits does not echo merges back; `EditorState::store`, `can_redo` and `apply` are new.
- Every crate is at 1.0.0-rc.1; `CHANGELOG.md` is new. The layout table of the specification lists the new crate and the example.
- New tests: `isonomic-editor/tests/api.rs` (save and open, refused bytes, commands with undo, two replicas in step both ways with undo, updates in any order and twice, read-only that still merges, load keeping subscribers, a compact editor submitting, the theme hooks) and `examples/embed/tests/demo.rs`.

**Not built yet:** opening a long document in the background through the new crate (the view already can), the host interface, custom block types, presence. Run on Linux in a virtual display: typing on the left shows on the right, Save writes the file, and the light or dark switch redraws both. **Not checked:** on macOS.

## 2026-12-08: marked text

- Text an input method is still composing no longer fires input rules or opens the insert menu: typing `-` and composing a space leaves a paragraph until the space is committed, and only then becomes a list item. Unmarking keeps the marked text and counts it as typed.
- The marked text follows edits from another replica: text put in before it moves it along, and the next update and the commit replace only the marked text. When the marked text itself was changed elsewhere, or undo took it back, nothing is marked any more, so a commit replaces nothing else.
- Bold or another mark armed before a composition holds for every update and the commit; before, it was lost after the first update.
- New `editor-gpui/src/compose.rs` holds the marked text and the two ways text goes in (marked, or typed with its rules). The view specification (B10, IME) says all of this.
- New tests: `editor-gpui/tests/marked_text.rs` (marked text with a caret inside it, a range named by the platform, rules and the menu held back until the commit, unmarking, a keycap and a skin-tone emoji, Hangul with undo and redo after the commit, undo while composing, edits from another replica before and inside the marked text), and in `editor-gpui/tests/compose.rs` compositions that start or end inside a grapheme next to bold text and an atom, and armed bold.

## 2026-12-08: stress, integration and scale tests, and a defect log

- A new test crate, `editor-qa` (`tests/`), runs with `cargo test`. `tests/stress/` holds seeded property tests: random primitive operations on the model; random edit sequences with combining marks, joined emoji, flags, CJK, Hangul and right-to-left text, checked after every step (tree, inline runs, limits, normalization rules, and that normalization is a no-op); undo of every step and redo of every step; two and three replicas with random syncs and long partitions converging; saved bytes reopening to the same document; damaged snapshots, updates and version markers; content past each limit. `tests/scale/` checks 10,000-block documents and a 1 MiB block; it is slow in a debug build, so its tests are ignored and run alone with `cargo test -p editor-qa --test scale -- --ignored`, which passes. `tests/integration/` covers anchors across remote edits, history, IDs, paste, formats and concurrent repairs. `cargo run --release -p editor-qa --example scale -- 10000 50000 100000` times typing, Enter, paste, undo, redo, remote sync, convert and delete at scale.
- `docs/qa/bugs.md` lists 19 defects found (5 high, 6 medium, 8 low), each with a repro; the tests that show one are ignored under its ID and run with `cargo test -p editor-qa --test stress --test integration --no-fail-fast -- --ignored`, which fails until they are fixed. The worst: replace-all and bulk marks on one block take quadratic time (five times the matches in five times the text cost about 25 times as much); commands on a large block selection take quadratic time (select-all then Delete costs about 100 times as much at 100,000 blocks as at 10,000); a reopened replica hands out IDs of blocks it deleted; a transaction that changes nothing puts undo one step off; a refused transaction can take back part of the edit before it. No engine code changes here.

## 2026-12-08: a swapped store is drawn anew

- The store names its snapshot's generation (`Store::generation`): new for each store and after each full read, unique in the process. The view's kept rows and nodes hold only within one generation, so a store swapped in through `EditorState::store_mut` is drawn from scratch even when it has the same registry, the same block IDs and a higher revision; before, such a swap drew the old blocks' nodes. A change merged from another replica keeps the generation, so a remote keystroke still projects only its block. The specification's projection cache now says so.
- New tests: `editor-gpui/tests/projection_sync.rs` (a swap with the same registry and a higher revision; remote keystrokes with emoji and CJK text, then a local edit and its undo; blocks and a block selection dragged among their siblings, undone, and moved by another replica), and generation checks in `editor-store/tests/store.rs`.

## 2026-12-08: what ships in this change, narrowed

- Taken out again, so these behave as before: a range end inside a grapheme is accepted by text operations and `Store::anchor` as it was, and a selection end is not moved back to a grapheme boundary (issue #48 stays open); typed and composed text put the caret straight after themselves; input handling is as before; and a frame's projection is told apart only by the registry and the count of full reads, as before. Together the first three made a composition that joined the letter before it replace that letter, so they come out together.
- Replace-all no longer has a fallback that put a whole run of matches in as one change; it could only be reached with matches off grapheme boundaries, which are never kept.
- New tests: in `editor-store/tests/unrecorded.rs`, a change applied as no undo step after an undo clears the redo, and undo then still takes back the step before; in `editor-gpui/tests/compose.rs`, a composition that joins the letter before it keeps that letter and ends with the text it commits, even when that differs from what it first composed.

## 2026-12-08: replacements and typed text that join the text next to them

- Replace-all works when matches touch and a replacement joins the start of the next one into one grapheme (a combining mark, a joiner, a regional indicator). Matches that touch go in as one change only where they must; every other match is still its own change.
- Pasted text that joins with the text after it puts the caret past the joined grapheme, so Enter and further typing work there.
- Converting a block and input rules share one rule for the properties a type change keeps (`retype_props`): none of the old ones.
- The 4 December entries move to `status-2026-12-04.md`, as this file reached its size limit.
- New tests: `editor-blocks/tests/{replace_graphemes,joining}.rs` (matches that touch, combining marks, emoji, flags, CJK and Hangul, marks, a remote edit between matches, undo and redo), unit tests in `editor-commands/src/find.rs`, `editor-gpui/tests/compose.rs` (a composition next to bold text and after an atom, and Hangul on grapheme boundaries), and in `editor-blocks/tests/undo.rs` a repair after undo that keeps the redo, with redo, undo and redo again.

## 2026-12-07: undo keeps the document valid

- Undo and redo end with the normalization pass, as a transaction and an import do; the repairs are no undo step. Undoing a new document's first block leaves a block to type in, and an undo or redo after a merge no longer puts a block under a parent that refuses it; it is lifted out (issue #52). What a new, read or previewed document starts with is applied with `Store::apply_unrecorded`, so undo no longer empties it. Such a change stays out of the undo history wherever it comes: run after recorded steps, the next undo still takes back the user's last step.
- Fixed: after an import that needed no repair, the next local change was not its own undo step, and undo took back the step before it. The repair origin is now set only when a repair is committed.
- `editor_model::is_grapheme_boundary` is new.
- Replacing puts the caret past a grapheme the replacement joins with the text after it into (issue #54), and in a code block counts no atom placeholders, which plain text drops (issue #55). An input rule that turns a to-do into another list item clears its `checked` property in the same undo step (issue #44); like converting the block, it keeps none of the old block's properties, which the new kind would not read.
- New tests: `editor-blocks/tests/undo.rs`, `editor-store/tests/unrecorded.rs`, new cases in `editor-blocks/tests/{replace,editing}.rs`, `editor-gpui/tests/open.rs`, and in `editor-gpui/tests/projection.rs` blocks moved by dragging (in the seeded sequence and between parents). The specification (B5, B8, offsets) now says undo and redo normalize, and starting content is no undo step.

**Not fixed yet:** the other open defects in the store (#48, #50, #51), find (#53), inline text (#57) and the formats (#43, #45 to #47, #49, #59, #61, #63, #64, #67, #68, #70, #71). **Not built yet:** scrolling while a block drag is held. **Not checked:** on macOS.

## 2026-12-07: frames keep rows and block nodes

- A frame no longer lists every block from the document, nor builds again the node of each row it draws (`editor-gpui/src/projection.rs`). Each block's node is kept by its ID and revision, with its leaf key, its number in a run, its hint and the highlight colors; the rows in document order are reused while no change made here added, removed or moved a block, and after one are listed again reusing the rows under every block whose revision is unchanged. A change from outside the state, or a toggle collapsing or opening, lists the rows again; a full re-read of the store empties both. What is drawn does not change.
- Measured on the Linux machine at 10,000 blocks (`cargo run --release -p editor-gpui --example frames`): typing a character a frame went from 2.79 ms to 2.18 ms, and moving the caret down a row from 2.90 ms to 2.31 ms. The new `examples/projection.rs` counts the work per frame: typing projects about one node and lists no rows; Enter lists the rows once (0.7 ms at this size), again under only one parent.
- New tests: `editor-gpui/tests/projection.rs` (typing projects only the block typed in, and a frame with nothing changed projects nothing; a new block lists again only under its parent; 120 seeded edits, collapses, undos and changes from outside, after each of which the rows are the state's). The specification's projection cache said nodes were kept by width and font metrics as well; a node depends on neither, and the list keeps each row's height, so the specification is changed.

**Not built yet:** keeping the rows when a block is added or removed without listing them again; at 10,000 top-level blocks that listing is most of what Enter costs. **Not checked:** on macOS.

## 2026-12-06: tests for normalization

- New tests, no behavior or format changes, and no milestone changes state. `editor-commands/tests/normalize.rs` runs the pass on hand-built documents: an empty document, a valid one (no repairs and no ID taken), a document that ends without text, illegal children lifted in order with what they hold, a lift through several parents, unknown types, changes that name missing blocks, a document at its block limit, the deepest allowed block, and 200 seeded trees that must be valid after one pass and unchanged by a second.
- `editor-blocks/tests/normalization.rs` runs it through the store: an empty store, a valid transaction and a repeated import (no repairs), removing every block, converting a parent with undo, and two replicas that edit concurrently (a child added under a parent that stops taking children, both ending or emptying the document, a removed last block that the other side types in, a move into a removed parent, blocks moved into each other, an update from a replica that makes no repairs). Each pair must settle in a bounded number of exchanges on the same valid document.

**Known defect:** undo and redo do not run normalization, so undoing a new document's first block leaves it empty, and an undo or redo after a merge can put a block under a parent that refuses it (issue #52).

## 2026-12-06: wording in the documents

- The plan, the formats section and two status headings are reworded. No behavior or format changes, and no milestone changes state.

Earlier entries: [`status-2026-12-04.md`](status-2026-12-04.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).
