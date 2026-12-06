# Strategy: Undo and redo

## What it is

One undo history per document view, kept by the store. Undo reverts this replica's own steps and leaves everyone else's edits in place. A step is what a person thinks of as one act: a typing run, one composition, one paste, one drag, one command.

## Where we stand

Undo, redo, selection restore, typing runs, single-step commands and local-only undo are done (UND-01 to UND-06, UND-11 to UND-15, UND-17 to UND-19). Missing: a pause or word boundary that breaks a typing run, joined deletes, history across reload, per-actor undo and the second redo key (UND-07 to UND-09, UND-23, UND-24, UND-26). See [features/undo-redo.md](../features/undo-redo.md).

## Design

1. **The store owns the steps; the replication library owns the inversion.** Each transaction is one commit. A `Step` counts how many commits it spans and holds the selection before and after. Undo pops a step and asks the library to undo that many commits. We never compute an inverse ourselves, so undo under remote edits is the library's tested path, not ours.
2. **Grouping is by intent, decided in one place.** `Store::apply` joins a transaction to the last step only when both are typing and the selection before this transaction is the selection the last step left. A click, an arrow key or any other command therefore ends a run with no extra bookkeeping in the view.
3. **Explicit joins for acts that span transactions.** `Store::join_next` makes the next transaction part of the last step whatever its intent. An input method replacing its marked text uses it, so one composition is one step by construction. The request applies to one call only, so a forgotten reset cannot glue unrelated edits.
4. **The library's own merge interval is off.** It is set to zero. Wall-clock grouping inside the library would make tests depend on real time and would group by time alone, across a caret move.
5. **A pause should end a typing run, through an injected clock.** The view passes "a pause happened" as a boundary (a call that closes the last step), driven by the same test-controllable timer as the caret blink. The store stays free of clocks. Proposed pause: the reference editors use 300 to 500 ms; we take 500 ms as a token, to settle by hand.
6. **Deletes join like typing.** A held Backspace is one act. Join consecutive `Intent::Delete` steps in the same direction when the selection chains, and break on a direction change or when a delete crosses a block boundary (a join of blocks stays its own step so it can be undone alone).
7. **An input rule is its own step.** Typing `# ` makes a heading in a separate step, so one undo gives back the literal `# ` and a second removes the typing.
8. **Repairs belong to their cause.** Normalization after a local transaction is in the same commit group and is undone with it. Normalization after an import is committed under a `sys:` origin the undo manager excludes, because it repairs someone else's edit.
9. **Selection restore uses stored selections today and anchors later.** `before` and `after` are plain selections. A remote edit between the step and its undo can shift them. Holding them as anchors (two per step) fixes that; the cost is two cursors per step, bounded by the step limit.
10. **Undo is a change like any other.** It returns the same `Changes`, so the view re-projects only what changed, opens any collapsed toggle that hides the restored selection, and scrolls it into view.
11. **Redo is cleared by any new local edit, not by remote ones.** A remote edit arriving between an undo and a redo must not take the redo away.
12. **Per-actor undo scopes by actor.** When agents write as their own actors, the user's undo skips the agent's commits and the agent's edits are undone from their own entry (a "revert the assistant's change" action), using the origin scoping the library already has.
13. **History does not survive a reload at first.** Persisting steps means persisting which commits form a step and the selections around it. It is worth doing only with the documents interface, where the engine replica can hold it per device.

## What we take from the references

Sources are in [references/undo-redo.md](../references/undo-redo.md).

- A written table of merge rules by change class (insert after the caret, delete backward, delete forward, composing, other). We adopt the classes and add "selection chains" as the test.
- A time gap as one of the boundaries, never the only one.
- A caller-visible way to force a join and to force a boundary. We have the join; the boundary is to add.
- Selections saved on push and restored on pop as relative positions, from the bindings to replicated documents.
- Never run a local history and the replicated one at once. We have only the latter.
- Undo as an operation in the replicated buffer, as the reference code editor does, is what the library gives us; it is also why redo after a remote edit is well defined.

## Order of work

1. `Store::close_step` (force a boundary) and the pause rule from the view (M1 close-out).
2. Join consecutive deletes (M1 close-out).
3. Bind the second redo key off macOS (M1 close-out).
4. Targeted tests for undo under a concurrent remote edit of the same text, block and mark (M2).
5. Selections in steps held as anchors (M2).
6. Per-actor undo with named actors (M5).
7. History across reload, with S1 (M5 or later).

## Open questions

- Does undo of a block move, after a remote replica deleted the block's old parent, put the block at the root or leave it? The library decides; we need to state and test what it does.
- Should replace-all over 10,000 matches count as one commit or be chunked for the wire, while staying one step?
- Is 100,000 commits the right bound, or should it be by bytes of history?
