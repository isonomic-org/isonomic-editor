# Isonomic Editor: Extension API, part 1: block types, views, formats and commands

This part and [part 2](extension-host.md) are the design of milestone M4: how an app adds its own blocks and handles images, files, mentions and links. They fill in B6 and B13; where the sketches there differ, these parts hold. Nothing here is built yet; B31 is the order to build it in.

**The shape in one paragraph.** An app describes each of its block types twice: a headless *spec* (name, content, children, properties, versions, formats: data and pure functions) and a *view* (how it is drawn). It puts specs, views, commands and a host into one `Extensions` value, built and checked once, and hands it to every editor through `Options`. The document never depends on app code being present: a block of a type nobody registered is kept whole and shown as an unknown block.

## B23. Block types and registration

**Names.** A segment is `[a-z][a-z0-9_]*`, at most 32 bytes. An app's type name is two to four segments joined by `.`, at most 64 bytes: `acme.poll`. The first segment is the namespace. Names without a dot belong to the standard set and cannot be registered by an app; the namespace `isonomic` is kept for blocks that join Isonomic's own engines. Tunes, commands and mention kinds are named by the same rule. A document may hold a type with any name; one that breaks the rule is simply never registered.

**What an app declares** (`editor-model`; today's `BlockSchema` plus `tunes`, `enter` and `PropDef::rule`):

```rust
pub struct BlockSchema {
    pub kind: BlockKind,
    pub content: ContentKind,   // Inline | Plain | None
    pub children: ChildPolicy,  // None | Any | Only(kinds)
    pub props: Vec<PropDef>,    // at most 64
    pub tunes: TunePolicy,      // All | None | Only(names)
    pub enter: Enter,           // SameKind | Paragraph | LineBreak
    pub version: u32,           // starts at 1 (B28)
}
pub struct PropDef { pub name: String, pub ty: PropType, pub default: PropValue, pub rule: Option<PropRule> }
pub enum PropRule {
    Range { min: f64, max: f64 },          // Int, Float
    MaxBytes(usize),                       // Text
    OneOf(Vec<String>),                    // Text
    Items { ty: PropType, max: usize },    // List
}
```

A property name is one segment. Keys that start with `$` are the editor's (`$version`, B28). A value *fits* its definition when it has the declared type and passes the rule.

**The spec** (`editor-blocks`; today's trait has `name`, `schema` and `menu`, the rest is added with defaults):

```rust
pub trait BlockSpec: Send + Sync + 'static {
    fn schema(&self) -> BlockSchema;
    fn menu(&self) -> Vec<MenuEntry> { Vec::new() }              // insert menu rows
    fn rules(&self) -> Vec<InputRule> { Vec::new() }             // typed prefixes
    fn migrate(&self, from: u32, props: Props) -> Props { props } // B28
    fn duplicate(&self, _props: &mut Props) {}                    // B25
    fn convert_from(&self, _other: &Block) -> Option<Props> { None }
    fn forms(&self) -> Option<&dyn Forms> { None }                // B25
}
```

`name` is gone; a spec's name is `schema().kind`. Every function is pure: no clock, no randomness, no access to anything but its arguments. `MenuEntry` keeps its fields (title, keywords, type, properties) as owned strings, so a spec read from data can fill them, and gains an optional group and icon name.

**Reading is total; writing is checked.**

- *Reading.* `BlockRef::prop(name)` gives the stored value when it fits, otherwise the default, after migration (B28). It cannot fail. `BlockRef::stored()` gives the properties exactly as the document holds them.
- *Writing.* `Store::apply` refuses, whole and unchanged, a local transaction that sets a declared property of a registered type to a value that does not fit. A key the schema does not declare is not checked: it is kept, synced and written out as it is, so a later version's properties survive an earlier app.
- *From elsewhere.* Loaded bytes, remote updates, imports and pastes are never refused for a value that does not fit. The value is kept as stored and reads as the default. Only the limits of B19 and B27 leave anything out.

**Tunes.** A tune is `TuneDef { name, ty, default, rule, title, choices }`: a setting any block may carry. A type takes all tunes, none, or a named set. The block menu shows a registered tune as a switch (`Bool`) or a list of `choices`; setting it is one `SetTune` transaction. The editor draws the standard tunes. An app's tune is data with a menu row: only the app's own views draw it, and standard blocks ignore it.

**Registration** happens once, before any document is opened:

```rust
let extensions = Extensions::new()
    .block_with_view(PollSpec, PollView) // a spec with its view; .block(spec) without one
    .tune(status_tune())
    .command(ClosePoll)                 // B26
    .key("cmd-shift-p", "acme.poll.close", Scope::Kind("acme.poll"))
    .host(AppHost::new())               // B29
    .build()?;                          // Result<Extensions, ExtendError>
let editor = Editor::open(&bytes, Options::new(replica).extensions(extensions.clone()), cx)?;
```

`build` checks everything and names the first fault: a name that breaks the rule or is reserved, a name registered twice, a default that does not fit its own definition, a version of 0, a menu entry or input rule for another type, an input rule whose prefix and a standard rule's or another rule's start one another, a key that typing may reach (no Control, platform key or Function; or Alt without the platform key or Function), a count over a limit of B27. A built `Extensions` is immutable and cheap to clone; many editors share one. It is not `Send`, because views and the host are not; the headless half, `editor_blocks::Specs`, is. An editor's set never changes while it lives; `Editor::load` keeps it. The registry a store is made with is the standard set plus the app's specs.

**A type nobody registered** (the app is older, the plugin is gone, the document came from another app):

- It is kept whole: ID, type name, properties, tunes, text with its marks and atoms, children. Normalization leaves it untouched, and it takes any child.
- It is drawn as the *unknown block*: one row that names the type, in muted text, with the first line of its text when it has any. Its children are drawn under it as usual and stay editable.
- It behaves as a block without text: the caret steps over it, a click selects it as a block, a text selection that crosses it takes it whole. It can be moved, dragged, copied, duplicated and deleted. It cannot be typed into, converted, or matched by find and replace, because the editor does not know what its text means.
- It round-trips: saved bytes and updates carry it untouched; canonical JSON writes it as stored; Markdown writes it as a tagged fence; a paste keeps it.
- Registering the type later (a newer app opens the same bytes) brings it back with nothing lost.

Built with step 3 of B31 (`docs/FEATURES.md`, row 6). Before it, an unknown type was drawn as editable text, as version 1.0 still draws it.

**Not in 1.x.** App-defined marks and inline atoms other than mention kinds; app-defined typeahead characters; a rule for which parents a type may sit under; blocks that lay out their own children (islands); app tunes that change how standard blocks are drawn.

## B24. Block views

```rust
// editor-gpui, re-exported as isonomic_editor::extend
pub trait BlockView: 'static {
    fn render(&self, block: &BlockCx<'_>, window: &mut Window, cx: &mut App) -> AnyElement;
    fn menu(&self, _block: &BlockCx<'_>) -> Vec<MenuItem> { Vec::new() }
    fn frame(&self, _block: &BlockCx<'_>) -> Frame { Frame::None }
    fn hint(&self, _block: &BlockCx<'_>) -> Option<SharedString> { None }
    fn label(&self, _block: &BlockCx<'_>) -> Option<SharedString> { None }
    fn activate(&self, _block: &BlockCx<'_>, _window: &mut Window, _cx: &mut App) -> bool { false }
}
```

**What a view gets.** `BlockCx` is read-only and lives for the call:

| Call | Gives |
|---|---|
| `id()`, `block()`, `prop(name)` | The block of this frame's snapshot; `prop` reads as in B23 |
| `document()` | The snapshot, to read children and neighbours |
| `selection()` | `None`, `Text(range)` inside this block's text, or `Block` when it is selected whole |
| `is_focused()` | The editor has the keyboard and the selection touches this block |
| `is_read_only()`, `mode()` | Whether edits are refused; the preset |
| `theme()` | The component library's theme: the tokens to draw with |
| `depth()`, `width()` | Nesting level; the width the row has after indent and handle |
| `text()` | The element for the block's own text (below). `None` for a type without text |
| `state::<T>()` | The view's own state for this block, made on first use |
| `handle()` | A `BlockHandle`, to edit from event handlers |
| `host()` | The editor's host (B29) |

**What it returns.** Any element of the UI framework. It is laid out in the row's width at any height and clipped to the row; the row index measures it like any row. `render` is called for rows in view, each frame; it must be cheap (B27). A view does not keep the snapshot, does not call the `Editor` from inside a hook, and draws with tokens only.

**How a view edits.** Never by mutation: it has no access to the store. Event handlers clone a `BlockHandle` (the block's ID and a weak reference to the editor) and call it later:

```rust
let handle = block.handle();
button("Close").on_click(move |_, _, cx| {
    handle.edit(cx, |doc, id| Some(Edit::new().set_prop(id, "closed", true)));
})
```

`edit` runs the closure on the snapshot of that moment and applies the returned `Edit` through `Store::apply` as one transaction and one undo step. It returns `false` and changes nothing when the block is gone, the editor is read-only, the closure returns `None`, or the store refuses the edit. `BlockHandle` also has `set_prop`, `run(command, args)` (B26), `edit_grouped` and `settle` (B26), `select` (selects the block) and `focus_editor`.

**State that is not the document** (an open popover, a field being typed, a hover) is the view's own, under `state::<T>()`. It is never saved, synced or undone, and is dropped when the block leaves the document. Anything a reload must keep belongs in properties.

**Editing inside a custom block** follows the content kind.

- *Inline or Plain: the editor owns the text.* The view places `block.text()` once, anywhere in what it returns, as a callout places its text beside its icon. Caret, selection, input methods, marks, the format toolbar, undo, paste, find and remote carets work as in a standard block, with no code in the view. `Plain` takes no marks and pastes as written. A view that does not place the text gets it appended under what it returned, so text is never unreachable. A block has one text; a type that needs several uses child blocks (`ChildPolicy::Only`) or properties.
- *None: opaque.* The block is one unit to the editor: the caret steps over it and a click on its row selects it. Inside, the app's own elements take the keyboard (the component library's inputs). While focus is inside, editor keys do not apply, except Escape, which gives the keyboard back to the editor with the block selected. Enter on a selected opaque block calls `activate`, which moves focus inside and returns `true`. Changes reach the document through the handle: commit a field when it is left or confirmed, or on every change with `edit_grouped`.

**Children.** Children are ordinary rows under the block, indented. `frame` returns the decoration that joins across the block and its descendants' rows: `Frame::None`, `Bar` or `Fill`, each with a theme color name.

**Enter and Backspace** are the standard commands, steered by the schema's `enter`: `SameKind` splits into a block of the same type with default properties, `Paragraph` continues with a paragraph, `LineBreak` puts a line break in the text (as code does). An empty custom text block leaves its container, then becomes a paragraph, like any other (B8).

**Chrome.**

| Where | What the app adds | How |
|---|---|---|
| Insert menu, `/` | Rows for its types, searched and ranked with the standard ones | `BlockSpec::menu`. A row inserts its type with the row's properties. Not offered in a compact editor |
| Typed prefix | A prefix that turns a paragraph into its type | `BlockSpec::rules`: `InputRule { prefix, props }`; its own undo step |
| Block menu | Rows between the turn-into rows and the standard ones | `BlockView::menu`: `MenuItem { title, command, args, enabled, checked }`. A row runs a registered command with the block as its target |
| Turn into | Its text types, in both directions | Offered when the type has text and the block being turned has text. Text and children carry over; properties are the target's `convert_from`, or its defaults |
| Keys | A key for a command, in the whole editor or in blocks of one type | `Extensions::key`. A standard binding cannot be taken over: the editor's own bindings are dispatched first, and a key one of them takes never reaches the app |
| Empty block | Placeholder text while the caret is in it | `BlockView::hint` |
| Assistive technology | The row's name | `BlockView::label`; by default the type's first menu title |

A read-only editor shows custom blocks, calls no `activate`, shows no menu rows and refuses every edit of a handle.

Built with step 5 of B31 for types without text: `render`; `BlockCx` without `text`, `width` and `host`; `BlockHandle` with `set_prop`, `clear_prop` (a property cleared reads as its default), `select` and `focus_editor`; `state::<T>(cx)`, which takes the app context to make the state. A view is given with `ExtensionsBuilder::block_with_view(spec, view)`, since `block(spec)` keeps adding a type without one. The other hooks, `edit` and the text slot come with steps 6 and 7. Step 6 adds the text slot: `BlockCx::text`, given once; text a view does not place is drawn under what it returns, and a press inside the row of a type with text places the caret rather than selecting the block. `BlockSelection::Text(range)` when the whole selection is in the block's text. `hint` and `frame` (`Frame::Bar` or `Fill` with one of the block menu's background color names; other names draw nothing) are called behind the same guard. A view of a type with text that panics, or whose type is suspended, leaves the block drawn as its text alone, still edited like any text, rather than as an unknown block. `BlockSchema::enter` (`Enter::SameKind`, `Paragraph`, `LineBreak`) defaults to a line break for plain text, the same type for the standard list items and a paragraph for any other; a type with plain text always takes a line break.

## B25. Formats and paste

**No format needs app code.** Canonical JSON, saved bytes, updates and the clipboard's typed payload never call a hook, so a server, an agent or an older app round-trips every custom block.

- **Canonical JSON.** A custom block is `{id, type, props, tunes, content, children}` like any block. Properties are written as stored: not migrated, not defaulted, not checked, `$version` included. The reader holds them to the limits and nothing else.
- **Markdown, by default.** The tagged fence that exists today: `` ```isonomic:acme.poll `` holding the block's canonical JSON, children included. Lossless; reads back with its ID where that ID is free.
- **Markdown, readable.** `to_markdown` gains a mode: `Lossless` (the default; what a saved file and `Editor::markdown` give) and `Readable`, which writes a block through its type's `Forms::markdown` when it has one. Readable output is for people and for other apps; it is not read back as the block. The plain text a copy puts on the clipboard is readable; the typed payload beside it stays lossless.
- **HTML.** By default `<div data-block-type="acme.poll">` around the block's text, children after it. `Forms::html` may give its own markup; it goes through the same allow-list as HTML import before it is written (no script, no event attributes, links of the allowed schemes only), so an app cannot make the export unsafe.
- **Plain text.** The block's text, or `Forms::plain`.

```rust
// editor-formats
pub trait Forms: Send + Sync {
    fn markdown(&self, _block: BlockRef<'_>) -> Option<String> { None }
    fn html(&self, _block: BlockRef<'_>) -> Option<String> { None }
    fn plain(&self, _block: BlockRef<'_>) -> Option<String> { None }
}
```

A form's output is one block's worth: the writer indents it to the block's depth and ends it with a blank line, and the block's children are written after it by the editor. Output over the text limit is dropped and the default form is written. App-provided *readers* (Markdown or HTML back into a custom block) are not in 1.x.

**Paste and duplicate.**

- The typed payload carries custom blocks whole. A pasted block gets a new ID, as any pasted block does.
- A pasted block whose type is not registered here goes in as an unknown block.
- `BlockSpec::duplicate` is called on the properties of each pasted or duplicated block of its type, to clear what must not exist twice (a vote count, an external ID). It is pure.
- Limits apply as to any paste (B19). Child policies are held by normalization: a child a custom block does not take is lifted out, not deleted.
- Text pasted into a custom text block goes in as text; into `Plain`, as written.
- A compact editor's paste holds to its own types (B11): a custom block with text becomes a paragraph, one without is left out.
- Pasted or dropped images and files go to the host (B29).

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
- **Arguments** are one `PropValue`, plain data, so a command can be run from a menu row, a key, a handle or the app: `editor.run(Command::Custom { name, args }, cx)`. In the stable `Command` enum, which is `Eq`, they are held as `CommandArgs`: the value's canonical JSON text, compared as bytes; `CommandArgs::new(value)` and `CommandArgs::value()` convert. The trait is `BlockCommand`, so it does not clash with the root `Command` when an app imports both. `run` returns `false` when the editor is read-only, the name is not registered, the arguments are past the limits, the command's `is_enabled` says no, the command returns `None` or panics, or the edit is refused.
- **`Edit`** is the stable way to write a transaction: a builder over the primitive operations (insert, remove and move a block, set its type, set or clear a property or tune, replace text, add or remove a mark) plus the selection to show afterwards. The model's `Op` and `Transaction` stay outside the stable surface.
- **Checks.** An `Edit` is applied whole or not at all, under every rule of the store: limits, checked writes (B23), positions on grapheme boundaries, IDs that exist. Normalization runs after it.
- **Undo.** One applied `Edit` is one undo step. `edit_grouped(key, ...)` is for a run of small edits (a slider being dragged, a field written through on each keystroke): consecutive edits by this actor with the same key on the same block, with no other local transaction between them, are one step (remote merges and settled edits do not break the group), as a run of typing is.
- **Settling.** `settle` applies an `Edit` that is no undo step of its own: the result of something the user did not do by hand, such as an upload that finished (B29). Undo neither stops at it nor takes it back alone; undoing the step that made the block removes the block with what was settled into it. It edits only its block and what is under it, and, like any change, clears redo.
- **Built** with step 7: the trait, `CommandCx`, `Edit`, `Commands`, `Command::Custom`, `CommandArgs`, `BlockHandle::run`, `edit`, `edit_grouped` and `settle`; a handle's closures get a `CommandCx`.
- **Later.** Commands are named and take plain data so that the agent tools of M5 can list and run them; that is not part of M4.
