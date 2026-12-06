# Features: Lists

Specification: B4 (children, numbering at render), B6 (tier 1 blocks), B8 (indent, outdent, leaving containers), B10 (input rules, pointer). Strategy: [strategy/lists.md](../strategy/lists.md). Test plan: [qa/lists.md](../qa/lists.md). References: [references/lists.md](../references/lists.md).

| ID | Feature or interaction | Status | In our code |
|---|---|---|---|
| LST-01 | Bulleted item: a block with rich text and any children; no list container | done | `kinds::BULLETED` in `crates/editor-blocks/src/lib.rs` |
| LST-02 | Numbered item, numbered at render by its place in a run of numbered siblings | done | `Rows::number` in `crates/editor-gpui/src/rows.rs`; `crates/editor-gpui/src/nodes.rs` |
| LST-03 | A run of numbers restarts after a sibling of another type, and under each parent | done | `Rows::number` counts back over numbered siblings only |
| LST-04 | A numbered run that starts at a chosen value | missing | No `start` prop; Markdown import of `5.` starts at 1 |
| LST-05 | Number styles by depth (1, a, i) and bullet styles by depth | missing | One style at every depth |
| LST-06 | To-do item with a `checked` prop | done | `kinds::TODO`; `PropDef::new("checked", ..)` |
| LST-07 | Click a to-do's checkbox to tick or untick it | done | `checkbox_at` in `crates/editor-gpui/src/motion.rs`; `editor_commands::toggle_todo` |
| LST-08 | Tick a to-do from the keyboard | missing | No key bound to `toggle_todo` (`crates/editor-gpui/src/actions.rs`) |
| LST-09 | A ticked to-do drawn struck or muted | partial | The box shows its state; styling of the text not checked by hand |
| LST-10 | Input rules: `- ` and `* ` bulleted, `1. ` numbered, `[] ` and `[ ] ` to-do, `[x] ` ticked | done | `RULES` in `crates/editor-commands/src/rules.rs` |
| LST-11 | An input rule typed in a list item turns it into another kind of list item | done | `input_rule`, the `relist` branch |
| LST-12 | A numbered rule for any number (`7. `) that sets the start | missing | Only `1. ` is a rule |
| LST-13 | Enter at the end of an item makes the next item of the same kind | done | `split_block`, `continues` in `crates/editor-commands/src/structure.rs` |
| LST-14 | Enter after a ticked to-do makes an unticked one | partial | `BlockDraft::new(new, kind)` takes default props; no test names it |
| LST-15 | Enter in the middle of an item splits it; text after the caret goes to the new item | done | `split_block` |
| LST-16 | Enter in an item that has children puts the new item first among the children | done | `split_block`, the `has_children` branch |
| LST-17 | Enter in an empty nested item lifts it one level | done | `split_block` then `lift`; test `a_document_can_be_written_with_the_keyboard_alone` |
| LST-18 | Enter in an empty top-level item turns it into a paragraph | done | `to_paragraph` |
| LST-19 | Backspace at the start of an item turns it into a paragraph, then lifts, then joins | done | `join_backward`; test `backspace_at_the_start_unwraps_before_it_joins` |
| LST-20 | Tab indents: the item becomes the last child of the sibling before it | done | `indent` in `structure.rs`; key `Indent` |
| LST-21 | Tab on a first sibling, or under a parent that refuses the child, does nothing | done | `indent` skips it; test `structure_commands_respect_the_schema` |
| LST-22 | Shift-Tab outdents: the item moves out to follow its parent | done | `outdent`, `lift` |
| LST-23 | On outdent, the siblings that followed the item become its children | missing | `lift` moves the one block; later siblings stay under the old parent |
| LST-24 | Tab and Shift-Tab over a multi-block selection | done | `indent` and `outdent` run over `targets` |
| LST-25 | An item's children move with it (move up or down, drag, indent) | done | `Op::MoveBlock` moves the subtree; `crates/editor-blocks/tests/drop.rs` |
| LST-26 | Nesting limited to depth 32 | done | `Limits::depth`; `crates/editor-model/src/limits.rs` |
| LST-27 | Mixed kinds as siblings and as children (a to-do under a bullet) | done | Child policy `Any` |
| LST-28 | Turn into between list kinds and from or to other types, Command-Option-4, 5, 6 | done | `convert_block`; `TurnIntoTodo`, `TurnIntoBulleted`, `TurnIntoNumbered` |
| LST-29 | Markdown in and out: nested lists by indentation, `- [ ]` and `- [x]` | done | `crates/editor-formats/src/markdown.rs`, `markdown_in.rs`; test `markdown_round_trips` |
| LST-30 | Pasting a Markdown list at a caret inside a list item | partial | `insert_fragment` in `crates/editor-commands/src/paste.rs`; where nested items land is not pinned by a test |
| LST-31 | HTML export as nested `ul`, `ol` and checkbox items | partial | `crates/editor-formats/src/html.rs`; export only |
| LST-32 | Placeholder: an empty item with the caret says "List" or "To-do" | done | `hint_for` in `crates/editor-gpui/src/nodes.rs` |
| LST-33 | Guide lines for nesting depth | missing | Indentation only |
| LST-34 | Row role and name for assistive technology: list item with its position, to-do with its state | missing | B15; no roles set in `crates/editor-gpui/src` |
| LST-35 | Concurrent indent, move and tick from two replicas converge | done | `crates/editor-blocks/tests/convergence.rs` moves and sets props at random |
| LST-36 | Sort or clear ticked to-dos | missing | Not in the specification |
