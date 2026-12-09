# Adding block types

How an app adds its own blocks to the editor: what it declares, how a block is drawn and edited, the commands, keys and input rules around it, and the faults the editor guards against. The calls are in the `isonomic_editor::extend` and `isonomic_editor::host` modules, part of the stable surface: from 1.0 they only grow. Every code block here is compiled as a test (`cargo test -p isonomic-editor --doc`). [Part 2](extending-more.md) covers readable forms, tunes, declared blocks, copies, grouped and settled edits and the host. The design behind it is in `docs/spec/extension.md` and the files beside it.

## Contents

- [A block type](#a-block-type)
- [Giving the types to an editor](#giving-the-types-to-an-editor)
- [Drawing a block without text](#drawing-a-block-without-text)
- [A block with text](#a-block-with-text)
- [Commands](#commands)
- [Keys and typed prefixes](#keys-and-typed-prefixes)
- [Faults and limits](#faults-and-limits)
- [Data and versions](#data-and-versions)
- Part 2: [readable forms, tunes, declared blocks, copies, grouped and settled edits, the host](extending-more.md)

## A block type

A type is a `BlockSpec`: its name, a schema and, if it wants, rows for the insert menu. Its name is the app's namespace and one to three more segments, `acme.poll`. The schema says how the block holds text (`Inline` text with marks, `Plain` text, or `None`), which children it takes, and its properties: each a name, a type, a default and an optional rule. A value that does not fit is read as the default; an edit made here that writes one is refused.

```rust
use isonomic_editor::extend::*;

struct Poll;

impl BlockSpec for Poll {
    fn name(&self) -> &'static str {
        "acme.poll"
    }

    fn schema(&self) -> BlockSchema {
        let question = PropDef::new("question", PropType::Text, PropValue::Text(String::new()))
            .rule(PropRule::MaxBytes(200));
        let votes = PropDef::new("votes", PropType::Int, PropValue::Int(0))
            .rule(PropRule::Range { min: 0.0, max: 1_000_000.0 });
        BlockSchema::new("acme.poll", ContentKind::None, ChildPolicy::None).prop(question).prop(votes)
    }

    fn menu(&self) -> Vec<MenuEntry> {
        vec![MenuEntry::new("Poll", &["vote", "survey"], "acme.poll")]
    }
}

let set = Extensions::new().block(Poll).build().expect("a well-formed set");
# let _ = set;
```

`build` checks the whole set once and names the first fault (`ExtendError`): a name that breaks the rule, a type registered twice, a default that does not fit its own rule, a menu row for another type, a typed prefix that overlaps another rule's, a command misnamed, registered twice or one too many, a key refused or bound twice.

## Giving the types to an editor

The set goes in through `Options::extensions`; every editor made with those options knows the types, and `Editor::load` keeps them. A document made elsewhere may hold blocks of types this editor does not know: they are kept whole and drawn as one row naming the type.

```rust
# use isonomic_editor::extend::*;
# struct Poll;
# impl BlockSpec for Poll {
#     fn name(&self) -> &'static str { "acme.poll" }
#     fn schema(&self) -> BlockSchema { BlockSchema::new("acme.poll", ContentKind::None, ChildPolicy::None) }
# }
use isonomic_editor::{Editor, Options};

fn open(bytes: &[u8], cx: &mut isonomic_editor::ui::App) -> Result<Editor, isonomic_editor::Error> {
    let set = Extensions::new().block(Poll).build().expect("a well-formed set");
    Editor::open(bytes, Options::new(1).extensions(set), cx)
}
# let _ = open;
```

## Drawing a block without text

A type without text is drawn by its `BlockView`. `render` gets a read-only `BlockCx` for the call (the block and its properties, the document, the selection, focus, the mode, the theme's tokens, its depth, and the view's own state for the block) and returns an element. A view never changes the document itself: its event handlers keep a `BlockHandle` and edit through it (`set_prop`, `clear_prop`, `select`), each edit one transaction and one undo step.

```rust
use isonomic_editor::extend::*;
use isonomic_editor::ui::{
    AnyElement, App, InteractiveElement as _, IntoElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div,
};

struct Likes;

impl BlockSpec for Likes {
    fn name(&self) -> &'static str {
        "acme.likes"
    }
    fn schema(&self) -> BlockSchema {
        let count = PropDef::new("count", PropType::Int, PropValue::Int(0));
        BlockSchema::new("acme.likes", ContentKind::None, ChildPolicy::None).prop(count)
    }
}

struct LikesView;

impl BlockView for LikesView {
    fn render(&self, block: &BlockCx<'_>, _: &mut Window, _: &mut App) -> AnyElement {
        let count = block.prop("count").and_then(PropValue::as_int).unwrap_or(0);
        let handle = block.handle();
        div()
            .id("likes")
            .text_color(block.theme().foreground)
            .child(format!("{count} likes"))
            .on_click(move |_, _, cx| {
                handle.set_prop(cx, "count", count + 1);
            })
            .into_any_element()
    }
}

let set = Extensions::new().block_with_view(Likes, LikesView).build().expect("a well-formed set");
# let _ = set;
```

A view draws with the theme's tokens only. State that is not the document, such as a field being typed or a hover, is the view's own, under `block.state::<T>(cx)`: never saved, synced or undone.

## A block with text

A type with text gets the element of its text from `BlockCx::text` and places it anywhere in what it returns. The editor keeps the caret, selection, input methods, marks, undo and paste in it, with no code in the view; text the view does not place is drawn under what it returns. `hint` is what an empty block says while the caret is in it, and `frame` draws a bar or a fill down the block and the rows under it. The schema's `enter` says what Enter does in the text.

```rust
use isonomic_editor::extend::*;
use isonomic_editor::ui::{AnyElement, App, IntoElement as _, ParentElement as _, SharedString, Styled as _, Window, div};

struct Note;

impl BlockSpec for Note {
    fn name(&self) -> &'static str {
        "acme.note"
    }
    fn schema(&self) -> BlockSchema {
        BlockSchema::new("acme.note", ContentKind::Inline, ChildPolicy::Any).enter(Enter::Paragraph)
    }
}

struct NoteView;

impl BlockView for NoteView {
    fn render(&self, block: &BlockCx<'_>, _: &mut Window, _: &mut App) -> AnyElement {
        let row = div().flex().flex_row().gap_2().child("Note");
        match block.text() {
            Some(text) => row.child(div().flex_1().min_w_0().child(text)).into_any_element(),
            None => row.into_any_element(),
        }
    }

    fn hint(&self, _: &BlockCx<'_>) -> Option<SharedString> {
        Some("Write a note".into())
    }

    fn frame(&self, _: &BlockCx<'_>) -> Frame {
        Frame::Bar("blue".into())
    }
}

let set = Extensions::new().block_with_view(Note, NoteView).build().expect("a well-formed set");
# let _ = set;
```

## Commands

A command is a pure function from a `CommandCx` (the snapshot, the selection, the block it was run on, a source of new IDs) and plain-data arguments to an `Edit`, which the editor applies as one transaction and one undo step. It is named like a type, registered once, and run by name: with `Command::Custom` on the selection, from a block's handle on that block, from a view's menu rows, or by a key. A command that panics, makes no edit, says it cannot run, or is given arguments past 64 KiB or 64 levels changes nothing.

```rust
use isonomic_editor::extend::*;
use isonomic_editor::{Command, Editor};

struct Vote;

impl BlockCommand for Vote {
    fn name(&self) -> &str {
        "acme.poll.vote"
    }

    fn run(&self, cx: &mut CommandCx<'_>, args: &PropValue) -> Option<Edit> {
        let poll = cx.target()?;
        let votes = cx.document().block_ref(poll)?.prop("votes")?.as_int()?;
        Some(Edit::new().set_prop(poll, "votes", votes + args.as_int()?))
    }
}

fn add_vote(editor: &Editor, cx: &mut isonomic_editor::ui::App) -> bool {
    let args = CommandArgs::new(1_i64);
    editor.run(Command::Custom { name: "acme.poll.vote".into(), args }, cx)
}

let set = Extensions::new().command(Vote).build().expect("a well-formed set");
# let _ = (set, add_vote);
```

A view adds rows to its block's menu with `BlockView::menu`, each a `MenuItem` that runs a command on the block; a handle runs one with `BlockHandle::run(cx, name, args)`, or applies an edit with `BlockHandle::edit`, whose closure gets a `CommandCx` for the block and returns an `Edit`.

## Keys and typed prefixes

A key runs a command, in the whole editor or only while the selection is in a block of one type, which the command then gets as its target. It needs Control, the platform key or Function, since typing reaches the rest; Alt without the platform key or Function is refused too, as it types characters on many layouts. A refused key, or one bound twice, makes `build` return `ExtendError::Key`. A key the editor binds itself never reaches the app. A typed prefix turns a paragraph into the type, as `# ` makes a heading; its prefix may not start, or be started by, any other rule's.

```rust
use isonomic_editor::extend::*;

struct Callout;

impl BlockSpec for Callout {
    fn name(&self) -> &'static str {
        "acme.callout"
    }
    fn schema(&self) -> BlockSchema {
        let pinned = PropDef::new("pinned", PropType::Bool, PropValue::Bool(false));
        BlockSchema::new("acme.callout", ContentKind::Inline, ChildPolicy::Any).prop(pinned)
    }
    fn rules(&self) -> Vec<InputRule> {
        vec![InputRule::new("!! ", "acme.callout")]
    }
}

struct Pin;

impl BlockCommand for Pin {
    fn name(&self) -> &str {
        "acme.callout.pin"
    }
    fn run(&self, cx: &mut CommandCx<'_>, _: &PropValue) -> Option<Edit> {
        Some(Edit::new().set_prop(cx.target()?, "pinned", true))
    }
}

let set = Extensions::new()
    .block(Callout)
    .command(Pin)
    .key_in("acme.callout", "ctrl-shift-p", "acme.callout.pin", PropValue::Null)
    .build()
    .expect("a well-formed set");
# let _ = set;
```

## Faults and limits

No panic from app code leaves the editor. Each call of a view is timed by the editor's clock and runs behind a guard: a panic draws that block as an unknown block (a block with text as its text alone, still editable) until it changes; three panics, or calls over 50 ms in three frames in a row, suspend the type until `Editor::resume`. `Editor::faults` lists what happened, and subscribers hear `Change::Faulted` once per type and kind. In tests, give the editor a `ManualClock` with `ExtensionsBuilder::clock`. A custom block is held to every limit an editor holds any block to; no app can raise them.

## Data and versions

Canonical JSON, saved bytes, updates and the clipboard's typed payload never call app code, so a server, another app or an older version keeps every custom block. In Markdown a custom block is a tagged fence holding its canonical JSON, and reads back as itself. A type's schema has a version, `BlockSchema::version`, starting at 1. A block written under an older one reads through the spec's `migrate(from, props)`, which is pure and total, and is written back only with its first edit; a block from a newer version is shown but not edited. Only declared properties are checked: a key the schema does not declare is kept as it is, so a later version's properties survive an earlier app.

```rust
use isonomic_editor::extend::*;

struct Rating;

impl BlockSpec for Rating {
    fn name(&self) -> &'static str {
        "acme.rating"
    }

    fn schema(&self) -> BlockSchema {
        let stars = PropDef::new("stars", PropType::Int, PropValue::Int(0));
        let mut schema = BlockSchema::new("acme.rating", ContentKind::None, ChildPolicy::None).prop(stars);
        schema.version = 2;
        schema
    }

    // Version 1 kept the score out of ten as `score`.
    fn migrate(&self, from: u32, mut props: Props) -> Props {
        if from < 2 {
            if let Some(PropValue::Int(score)) = props.remove("score") {
                props.insert("stars".into(), PropValue::Int(score / 2));
            }
        }
        props
    }
}

let set = Extensions::new().block(Rating).build().expect("a well-formed set");
# let _ = set;
```
