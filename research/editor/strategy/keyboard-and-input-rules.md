# Strategy: Keyboard and input rules

## What it is

Which key does what, on which platform; how keys are bound and dispatched; text typed at a position that turns into structure (input rules); characters that open a filtered menu at the caret (typeahead triggers); and the submit policy for compact editors. Features: [features/keyboard-and-input-rules.md](../features/keyboard-and-input-rules.md). The table people read is `docs/keys.md`.

## Where we stand

The core map is in and tested: motion, selection, deletion, marks, clipboard, undo, find, block moves and conversions (KEY-01 to KEY-07, KEY-11, KEY-13 to KEY-17, KEY-19 to KEY-23), the twelve input rules (KEY-28 to KEY-30) and the `/` menu (KEY-36). Keys added on 4 December wait for a check by hand (KEY-12, KEY-24 to KEY-26, KEY-34, KEY-38, KEY-39). Missing: macOS line keys with Command and the platform text-control keys (KEY-08, KEY-10), paging (KEY-09), Control-Y (KEY-18), host bindings (KEY-27), undoing a rule with Backspace (KEY-31), other start numbers (KEY-32), inline mark rules (KEY-33), registered rules (KEY-35) and the other triggers (KEY-37).

## Design

1. **Keys become named actions; actions call commands.** A binding names an action in the editor's key context; the action's handler asks a pure command for a transaction and applies it. Reason: rule 5; tests press keys or call the action, and a host can rebind without touching behaviour.
2. **One table, two macros for platform differences.** `secondary!` is Command on macOS and Control elsewhere; `by_word!` is Option on macOS and Control elsewhere. Anything else that differs is a named constant pair (`DOCUMENT_EDGES`, `LINE_DELETES`). Reason: the differences are few and must be visible in one place; `docs/keys.md` is written from the same table.
3. **Follow the component library's inputs for motion and deletion.** Where its text inputs bind a key (Command-Left, Control-A, Control-E, paging), the editor binds the same key to the same meaning. Reason: B10; a person must not learn two sets inside one app. KEY-08 to KEY-10 are a diff against that library's map, not a design of our own.
4. **Motion is split by who knows the answer.** Character and word motion are answered by the model (grapheme and word edges in `editor-model`). Line motion, Home, End, paging are answered by leaf geometry in the view. Document edges are answered by the tree. Reason: headless crates cannot know where a line wraps (rule 3), and geometry must not redefine what a word is.
5. **Up and Down keep a horizontal aim.** The aim is set by the last horizontal motion or click and kept across vertical steps, blocks and hidden rows. Reason: the caret must come back to its column after passing a short line.
6. **Key contexts isolate the chrome.** The link bar and the search bar have their own contexts; an open insert menu or block menu takes Up, Down, Enter and Escape before the text does. Escape runs a fixed ladder: close what is open, cancel a drag, else lift to a block selection. Reason: one key, one predictable order.
7. **Input rules are data: a typed prefix, a target type, an optional prop.** A rule fires only at a caret, only when the text before the caret in the block is exactly the prefix, and only in a paragraph (or between list types). The prefix is removed and the block converted in one transaction with `Intent::InputRule`. Reason: B6; a rule that fires in the middle of text or in a heading surprises people, and one transaction makes one undo step.
8. **Undo is the way back from a rule, and Backspace should be too.** Undo restores the typed characters today. KEY-31 adds: the view remembers the last rule firing until the next transaction, and Backspace at that caret reverts it instead of unwrapping. Reason: it is the habit the reference editors teach.
9. **Rules never fire during composition.** The rule check runs after committed text only. Reason: a Japanese sentence that starts with a full-width `#` or a dead-key state must not convert the block under the input method.
10. **Rules and the insert menu are filtered by the preset.** Compact offers `COMPACT_KINDS`; ReadOnly offers none. The filter is a predicate passed in, not a second rule table. Reason: one source of truth for what a preset can make (paste uses the same predicate).
11. **Inline mark rules run on the closing delimiter.** `**bold**` converts when the second `**` is typed, by removing both delimiters and adding the mark in one transaction; code spans win over other delimiters inside them. Planned with the Markdown reader's own delimiter rules so typing and import agree. Reason: a single mapping serves import, export and typing.
12. **Typeahead is one mechanism with a trigger table.** `menu_trigger` finds the trigger before the caret (at a block's start or after a space), `menu_query` returns what was typed since, and choosing returns a transaction. `/` is the first row; `@`, `[[` and `:` are rows whose items come from `Host` and whose choice inserts an inline atom. The menu is view state; nothing enters the document until a choice. Reason: B6 names typeahead as one extension point.
13. **Submit is a policy on the view, not a different key map.** `SubmitPolicy::Submit` makes plain Enter emit `EditorEvent::Submitted` and change nothing; Shift-Enter splits; an open menu still takes Enter. Reason: a composer and a document share every other key.
14. **The registries open at M4.** Actions, bindings, rules and triggers register through the five extension points; built-ins register the same way. Until then the tables are constants. Reason: B21; freezing an interface before the standard set is complete would freeze the wrong one.

## What we take from the references

See [references/keyboard-and-input-rules.md](../references/keyboard-and-input-rules.md).

- A key map as data with a platform-neutral modifier name is common to all the structured editors. We have the same through two macros.
- Commands chained per key, first that applies wins, is how the references make Enter and Backspace extensible. Our chain is fixed today (design point 6 for Escape, branches inside commands for Enter); it becomes a registered chain at M4.
- The references that share one transformer between Markdown import, export and typed shortcuts have fewer disagreements between the three. We adopt that for inline rules.
- Undoing an input rule with Backspace is implemented in the references by remembering the last firing. We take the same shape, held in the view.
- The native editor's context predicates and dispatch tree are what the UI framework already gives us; we add no dispatch of our own.
- Rules that also run on composition end are a source of defects in the references. We run rules on committed text only, including the text a composition commits.

## Order of work

1. M1: diff our map against the component library's input map; bind KEY-08, KEY-09, KEY-10, KEY-18.
2. M2: check by hand on the Intel Mac every row of `docs/keys.md`; mark the partial rows done.
3. M2: KEY-31, Backspace undoes the last rule.
4. M2: KEY-33, inline mark rules, with the Markdown reader.
5. M3: KEY-37, triggers for mentions, page links and emoji, with `Host` and inline atoms; KEY-32 with a `start` prop if numbered lists get one.
6. M4: KEY-27 and KEY-35, registration.

## Open questions

- Does `1. ` generalize to any number, and does the number typed become a `start` prop? Numbering is computed at render today.
- Should three backticks wait for Enter (so a language can be typed after them) instead of firing at once?
- On Linux and Windows, Control-Shift-Backspace deletes to the line start. Is that the binding people expect, or should it follow the component library's choice?
- Should Escape in Compact lift to a block selection at all, given Compact has no block chrome?
- Should Tab in a table cell (M3) take precedence over indent, and how does a person indent a table?
