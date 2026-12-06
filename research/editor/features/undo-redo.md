# Features: Undo and redo

Specification: B5 (undo), B10 (one step per composition, drag, paste). Strategy: [strategy/undo-redo.md](../strategy/undo-redo.md). Test plan: [qa/undo-redo.md](../qa/undo-redo.md). References: [references/undo-redo.md](../references/undo-redo.md).

| ID | Feature or interaction | Status | In our code |
|---|---|---|---|
| UND-01 | Undo the last local step | done | `Store::undo` in `crates/editor-store/src/store.rs`; Command-Z (`Undo` in `crates/editor-gpui/src/actions.rs`) |
| UND-02 | Redo the last undone step | done | `Store::redo`; Shift-Command-Z |
| UND-03 | A new edit after an undo clears redo | done | `Store::apply` clears `undone` |
| UND-04 | Undo restores the selection from before the step; redo the one after | done | `Step { before, after }`, `Undone::selection` |
| UND-05 | A typing run is one step | done | `Store::apply` joins `Intent::Typing` to a typing step; test `typing_coalesces_into_one_undo_step` |
| UND-06 | A typing run breaks when the caret moved in between | done | `Store::apply` compares the selection before with the last step's after |
| UND-07 | A typing run breaks after a pause | missing | No timer; tests are hermetic, so a pause would come from an injected clock |
| UND-08 | A typing run breaks at a word or a block boundary | missing | To decide; today a run ends only when the caret moves or the intent changes |
| UND-09 | Each delete is its own step | partial | `Intent::Delete` steps are not joined; a held Backspace is one step per character |
| UND-10 | One composition is one step | partial | `Store::join_next`; test `a_joined_change_shares_the_last_undo_step` in `crates/editor-blocks/tests/editing.rs`. Not verified on macOS with real input methods |
| UND-11 | One paste, one drag, one replace-all, one duplicate are one step each | done | One transaction each (`insert_fragment`, `move_blocks`, `replace_matches`, `duplicate_blocks`) |
| UND-12 | Each input rule firing is its own step, so undo gives back the typed characters | done | `Intent::InputRule`; `crates/editor-commands/src/rules.rs` |
| UND-13 | Repairs ride in the step that caused them | done | The normalize pass runs inside `Store::apply` |
| UND-14 | Undo is local: other replicas' edits stay | done | Test `undo_is_local_only` in `crates/editor-store/tests/store.rs` |
| UND-15 | Repairs after an import are not undoable | done | `SYSTEM_ORIGIN` is excluded from the undo manager |
| UND-16 | Undo of a step whose text a remote edit changed | partial | The replication library inverts against current state; covered only by the convergence run, with no targeted test |
| UND-17 | Undo reports what changed, as any transaction does | done | `Undone::changes` |
| UND-18 | Undo refreshes only the blocks it changed | done | `Store::observe`; test `text_changes_from_outside_refresh_only_their_blocks` |
| UND-19 | `can_undo` and `can_redo` for menus and buttons | done | `Store::can_undo`, `Store::can_redo` |
| UND-20 | Undo opens a collapsed toggle that hides the restored selection | partial | View rule in B9; tested in headless windows, not by hand |
| UND-21 | ReadOnly refuses undo and redo | partial | `crates/editor-gpui/src/preset.rs`; test `crates/editor-gpui/tests/presets.rs`. Not checked on macOS |
| UND-22 | A bound on undo history | done | `MAX_UNDO_COMMITS` (100,000) |
| UND-23 | Undo history across a reload | missing | Steps live in memory only |
| UND-24 | Per-actor undo (the user's steps apart from an agent's) | missing | Needs actors (M5) |
| UND-25 | Collapsing a toggle, scrolling and selecting are not undo steps | done | View state only; no transaction is made |
| UND-26 | Platform redo key (Control-Y) | missing | Only Shift with the undo key is bound |
