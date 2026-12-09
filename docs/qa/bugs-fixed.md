

### BUG-19: Every recorded change sums the whole undo history (issue #135)

- **Crate and place:** `editor-store`, `crates/editor-store/src/store.rs` (the step trimming in `apply_recorded`).
- **Repro:** read the code: `total` sums every step's commits on each recorded change, and trimming removes from the front of a `Vec`.
- **Expected:** constant work per change.
- **Actual:** linear in the history (up to 100,000 commits).
- **Suggested fix:** keep a running total and a `VecDeque`.
- **Fixed:** the store keeps the count of commits in its undo steps as steps are recorded, joined, undone, redone and trimmed, and holds the steps in a `VecDeque`, so recording a change takes the same work whatever the history holds. The history is trimmed as before: the oldest steps go once it holds more commits than the replication library keeps. Tests: unit tests in `editor-store/src/store/tests.rs` (trimming with a small maximum, with undo, redo and joined steps; the count always equals the sum).
