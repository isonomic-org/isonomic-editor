# Strategy: Chrome and presets

## What it is

Everything drawn around the text that is not the document: the insert menu and other typeahead menus, the block handle and block menu, the format toolbar with its color row, the link bar, placeholders, per-block controls (a code block's language, table grips), pickers fed by the host, and the presets that decide which of these an editor shows.

## Where we stand

The insert menu, handle, block menu, toolbar, link bar and placeholders work in headless windows (CHR-01 to CHR-06, CHR-11 to CHR-16, CHR-22 to CHR-29, CHR-31). Most rows are partial only because nobody has used them by hand on macOS. Real gaps: grouping and extension of the insert menu (CHR-07 to CHR-10), tunes (CHR-17), pickers and grips (CHR-33 to CHR-35), Compact auto-grow (CHR-38), host-replaceable chrome (CHR-41), and a stated rule for several popovers at once (CHR-43, CHR-44).

## Design

1. **Chrome holds no document state.** Every control reads the snapshot and the selection and acts by building a transaction through a pure command, applied by `Store::apply`. The block menu's Delete is `delete` on the targets; the toolbar's Bold is `toggle_mark`. Nothing in chrome mutates a block. Reason: one model, one selection, one undo history (B2).
2. **Each piece has a headless half.** What a menu offers, what the query is, which row is selected, what choosing does: these live in `editor-commands` (`menu_trigger`, `menu_query`, `choose_menu_entry`) and in plain state on `EditorState`. The view only draws that state and reports geometry. The same state can be driven by tests and, later, by another view.
3. **One typeahead mechanism.** `/`, `@`, `[[` and `:` are the same machine with a different trigger, source and insert action (B6). A trigger declares: its character or string, where it may start (block start, after white space), the longest query, a source that returns entries for a query (synchronous for block types, a future from `Host` for mentions), and the transaction for a chosen entry. The insert menu becomes the first instance of it.
4. **Entries are data from registries.** Block types contribute an entry (title, aliases, group, icon token, key hint). Hosts may add entries. A preset filters them (`offered`). The block menu's turn-into list already comes from the document's registry; the insert menu follows.
5. **Asynchronous sources never block typing.** A `Host` lookup is started with the query, and its answer is dropped if the query has changed. The menu shows the last answer until the next arrives. Timers come from the framework's executor so tests stay hermetic.
6. **One popover at a time, with a fixed order.** At most one of: insert menu, block menu, link bar, language list, color row (as part of the toolbar), find bar. Opening one closes the others, except the find bar, which is a bar and stays. Escape closes the innermost first, then lifts the selection (the order in `docs/keys.md`). A remote change that removes the block or text a popover refers to closes it.
7. **Popovers are anchored to document positions, not pixels.** A popover stores the block and offset it belongs to and takes its rectangle from that frame's geometry. It moves with scrolling, closes when its anchor leaves the viewport, is kept inside the window, and flips above or below. Render computes the rectangle; paint only reads (B2 rule 6).
8. **Keys go to the open popover first.** An open menu owns Up, Down, Enter and Escape through its own key context; everything else falls through to the text so typing keeps filtering. The toolbar takes keys only when asked (Option-F10), since arrows must still move the selection.
9. **The toolbar shows state truthfully.** A mark button is on only when all of the selection has the mark; a swatch likewise. At a caret the buttons show the pending marks. It does not show while the pointer is still dragging a selection, in plain content, or in ReadOnly.
10. **Presets are data.** A preset is: the kinds offered, which chrome shows, the submit policy, whether edits are allowed, whether the editor grows with its text. `Document`, `Compact` and `ReadOnly` are three values of one struct, and a host can make its own. A preset is enforced at the transaction (`offers_tx`), not only by hiding buttons, so keys, paste and input rules cannot get around it.
11. **Read-only is a refusal at the store's door.** ReadOnly never builds a transaction. A preview is read-only under any preset.
12. **Tunes are menu rows declared by data.** A tune names its key, its value type and its choices. The block menu lists the tunes that apply to the block's type; choosing one is `set_tune` in one transaction. No tune draws its own popover.
13. **Tokens only.** Sizes, colors, radii and durations come from the component library's theme. Text colors are names in the document resolved by the theme. Every interactive element sets its cursor.
14. **Hosts can replace a piece.** Each piece is drawn by a function from its headless state to an element. A host may supply its own function, or none, per piece. The state and commands stay ours.

## What we take from the references

See [references/chrome.md](../references/chrome.md).

- A single suggestion utility behind every trigger is how the reference editors avoid four menus with four sets of bugs. Decision 3.
- Items carry group, aliases and a key hint, and the list is derived from the schema, so a custom block appears without touching the menu.
- The side handle freezes on its block while its menu is open and hides while typing. We should do both.
- Floating toolbars wait for the pointer to come up before showing, which removes flicker during a drag selection.
- One small state type (shown, reference rectangle) serves every floating element in one block editor. Our headless halves should share such a type.
- The UI framework's anchored element already keeps a popover in the window and flips it. Use it rather than our own clamping.
- A composer where Enter submits is an extension in one reference editor; ours is a preset field, which is simpler for hosts.

## Order of work

1. Use every piece by hand on macOS; close the partial rows (M2).
2. Popover rules: one at a time, anchor to positions, close on anchor loss, flip (M2).
3. Typeahead as one mechanism; the insert menu on it; groups, aliases, empty state (M2).
4. Tunes in the model's registry and the block menu (M2).
5. Compact grows with its text; presets as data (M2).
6. Callout icon picker; link hover preview; add button (M2 to M3).
7. `Host` pickers for mentions and page links; emoji (M3).
8. Table grips (M3).
9. Host-supplied chrome functions and the frozen registries (M4).
10. Roles and announcements for chrome (M6).

## Open questions

- Does the insert menu open in the middle of a word after `/`? Today no. Paths and fractions argue for no.
- Should Escape in the insert menu remove the typed query or keep it? Today it keeps it.
- Where does the toolbar go when the selection spans more than the viewport?
- Does Compact show the format toolbar? Today yes. Comment composers in the reference editors differ.
- Is Option-F10 the right key on Linux, where F10 often opens the window menu?
