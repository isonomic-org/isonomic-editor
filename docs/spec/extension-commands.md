# Extension API, part 3: commands

The design of an app's commands for milestone M4, with [part 1](extension.md) and [part 2](extension-host.md).

## B26. Commands

```rust
// editor-commands
pub trait BlockCommand: Send + Sync + 'static {
    fn name(&self) -> &str;                                   // "acme.poll.close"
    fn run(&self, cx: &mut CommandCx<'_>, args: &PropValue) -> Option<Edit>;
    fn is_enabled(&self, _cx: &CommandCx<'_>) -> bool { true }
}
```

- **Pure.** `CommandCx` gives the snapshot, the selection, the target block when the command was run from a block's menu or handle, the registry, and a source of new block IDs. The same inputs give the same `Edit`. A command reads nothing else and changes nothing: the editor applies what it returns.
- **Arguments** are one `PropValue`, plain data, so a command can be run from a menu row, a key, a handle or the app: `editor.run(Command::Custom { name, args }, cx)`. In the stable `Command` enum, which is `Eq`, they are held as `CommandArgs`: the value's canonical JSON text, compared as bytes; `CommandArgs::new(value)` and `CommandArgs::value()` convert. The trait is `BlockCommand`, so it does not clash with the root `Command` when an app imports both. `run` returns `false` when the editor is read-only, the name is not registered, the arguments are past the limits, the command's `is_enabled` says no, the command returns `None` or panics, or the edit is refused. An edit with no operation but a selection (a table's Tab to a cell that is there) moves the selection, changes nothing and makes no undo step; `run` returns `false` for it, since the document did not change.
- **Standard commands.** The standard set's commands (the table's, B39) are in every editor's `Commands`, beside the app's: a name is looked up among the app's, then the standard ones. Standard names have no dot and an app's must have one, so neither hides the other, and an app's command named as a standard one is refused.
- **`Edit`** is the stable way to write a transaction: a builder over the primitive operations (insert, remove and move a block, set its type, set or clear a property or tune, replace text, add or remove a mark) plus the selection to show afterwards. The model's `Op` and `Transaction` stay outside the stable surface.
- **Checks.** An `Edit` is applied whole or not at all, under every rule of the store: limits, checked writes (B23), positions on grapheme boundaries, IDs that exist. Normalization runs after it.
- **Undo.** One applied `Edit` is one undo step. `edit_grouped(key, ...)` is for a run of small edits (a slider being dragged, a field written through on each keystroke): consecutive edits by this actor with the same key on the same block, with no other local transaction between them, are one step (remote merges and settled edits do not break the group), as a run of typing is.
- **Settling.** `settle` applies an `Edit` that is no undo step of its own: the result of something the user did not do by hand, such as an upload that finished (B29). Undo neither stops at it nor takes it back alone; undoing the step that made the block removes the block with what was settled into it. It edits only its block and what is under it, and clears redo.
- **Built** with step 7: the trait, `CommandCx`, `Edit`, `Commands`, `Command::Custom`, `CommandArgs`, `BlockHandle::run`, `edit`, `edit_grouped` and `settle`; a handle's closures get a `CommandCx`.
- **Later.** Commands are named and take plain data so that the agent tools of M5 can list and run them; that is not part of M4.
