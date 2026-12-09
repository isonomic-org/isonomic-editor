# Embedding the editor

An app embeds the editor through one crate, `isonomic-editor`. It gives an `Editor`: a handle over one document and the view that draws it. Everything an app needs to show, edit, save and sync a document goes through that handle. The other crates in this repository are how the editor is built; they are not part of the stable surface, and an app should not depend on them.

This guide covers version 1.0.0-rc.8. Every code block in it is compiled as a test (`cargo test -p isonomic-editor --doc`), so what is shown here builds. A working app that uses all of it is in `examples/embed` (`cargo run -p embed`). The checklist for taking the editor into an app, with the limits in force and the known issues, is [`integration.md`](integration.md).

## Contents

- [Adding the dependency](#adding-the-dependency)
- [Showing an editor](#showing-an-editor)
- [Saving and opening](#saving-and-opening)
- [Syncing replicas](#syncing-replicas)
- [Hearing about changes](#hearing-about-changes)
- [Commands](#commands)
- [Selection](#selection)
- [Modes and read-only](#modes-and-read-only)
- [Reading the document](#reading-the-document)
- [Theme](#theme)
- [Errors and limits](#errors-and-limits)
- [What is stable](#what-is-stable)

## Adding the dependency

```toml
[dependencies]
isonomic-editor = { git = "https://github.com/isonomic-org/isonomic-editor", rev = "<commit>" }
```

Pin a commit. The editor is drawn with a UI framework that the crate re-exports as `isonomic_editor::ui`; use that path rather than adding the framework yourself, so the app and the editor link one copy. The framework's system dependencies are needed to build (on Linux the usual windowing, font and Vulkan development packages).

If the app uses the framework's derive macros or its test attribute, add this at the crate root, because they expand to paths under the name `gpui`:

```rust
use isonomic_editor::ui as gpui;
# fn main() {}
```

## Showing an editor

Call `isonomic_editor::init` once at start-up. It sets up the editor's key bindings, and the component library too unless the app already has. Then make an `Editor` and put its element in a view.

```rust,no_run
use isonomic_editor::ui::{
    self, AppContext as _, Context, IntoElement, Render, Window, WindowOptions,
};
use isonomic_editor::{Editor, Options};

struct Notes {
    editor: Editor,
}

impl Render for Notes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.editor.element(cx)
    }
}

fn main() {
    ui::application().with_assets(ui::assets::Assets).run(|cx| {
        isonomic_editor::init(cx);
        let _ = ui::open_window(WindowOptions::default(), cx, |window, cx| {
            let editor = Editor::from_markdown("# Notes\n\nStart here.\n", Options::new(1), cx);
            editor.focus(window, cx);
            cx.new(|_| Notes { editor })
        });
    });
}
```

`Editor::new` makes an empty document, `Editor::from_markdown` a new one from Markdown, and `Editor::open` one from saved bytes. `Editor` is a cheap handle: clone it to keep it in several places; clones point at the same editor. Calls that change it take `&mut App` and calls that read it `&App`; any `Context` or window context gives either.

The element fills the width it is given and is as tall as the document, so put it in a container that scrolls (`overflow_y_scroll`) when the document may be longer than the window.

**The replica number.** `Options::new(replica)` takes a number that identifies this copy of the document among every copy that edits it. Two copies that edit the same document must have different numbers, and a number is never used again for that document after its edits may have been lost (for example after reloading an older save while other copies kept editing). A server or the app's own storage usually hands them out.

## Saving and opening

`save` gives the document and its history as bytes. Keep them anywhere: a file, a database row, a blob store. `open` reads them back into a new editor; `load` puts them in place of the document an editor shows, in the same element and keeping every subscription.

```rust
use isonomic_editor::ui::App;
use isonomic_editor::{Editor, Error, Options};

fn save_and_reopen(editor: &Editor, cx: &mut App) -> Result<Editor, Error> {
    let bytes: Vec<u8> = editor.save(cx)?;
    // ... write the bytes somewhere, read them back later ...
    Editor::open(&bytes, Options::new(2), cx)
}

fn revert(editor: &Editor, saved: &[u8], fresh_replica: u64, cx: &mut App) -> Result<(), Error> {
    // Sends Change::Loaded to the editor's subscribers.
    editor.load(saved, fresh_replica, cx)
}
# fn main() {}
```

Bytes that are not a saved document give `Error::Open` and change nothing. Opening reads on the calling thread; a very long document (tens of thousands of blocks) takes a few hundred milliseconds, so read such documents before the window shows.

## Syncing replicas

Replicas exchange two kinds of opaque bytes: a `Version`, which says what a replica has seen, and updates, which carry what the other side is missing. Any transport can carry them, in any order and more than once: replicas that have merged the same updates show the same document.

1. The receiving side sends its version: `editor.version(cx)`; `Version::as_bytes` and `Version::from_bytes` move it over the wire.
2. The sending side answers with `editor.updates_since(&version, cx)`.
3. The receiving side merges them with `editor.apply_update(&updates, cx)`.

Updates are not checked against the document they came from: updates or saved bytes of another document merge that document's blocks in. Keep each document's bytes apart, keyed by the app's own document ID.

Merged text keeps the local selection on its text: text another replica put in before the caret, or right at it, moves the caret on. Forward on `Change::Edited` only. `apply_update` sends `Change::Merged` instead, so two replicas that forward each other's edits never echo them back and forth. Two editors in one window keep in step like this:

```rust
use isonomic_editor::ui::{App, Subscription};
use isonomic_editor::{Change, Editor};

/// Sends what `from` edits to `to`.
fn forward(from: &Editor, to: &Editor, cx: &mut App) -> Subscription {
    let to = to.clone();
    from.subscribe(cx, move |from, change, cx| {
        if *change == Change::Edited {
            if let Ok(updates) = from.updates_since(&to.version(cx), cx) {
                let _ = to.apply_update(&updates, cx);
            }
        }
    })
}

fn keep_in_step(a: &Editor, b: &Editor, cx: &mut App) -> [Subscription; 2] {
    [forward(a, b, cx), forward(b, a, cx)]
}
# fn main() {}
```

Over a network, keep the last version each peer reported and send `updates_since` that version after each edit; when a peer connects, ask for its version first. A second replica usually starts from the first one's saved bytes (`Editor::open` with its own replica number).

Undo is local: undoing in one replica takes back only that replica's edits, and the result syncs like any edit. A read-only editor still merges updates; what is read-only is the editor, not the document.

## Hearing about changes

`subscribe` calls back after each `Change` until the returned `Subscription` is dropped. Keep it alongside the editor.

| Change | When |
|---|---|
| `Edited` | The document changed here: typing, a command, undo or redo. Forward this one. |
| `Merged` | `apply_update` merged updates from another replica. Sent also when the updates held nothing new, so compare `version` before and after if a redraw or save costs much. |
| `Loaded` | `load` put another document in place. |
| `Selection` | Only the selection moved. |
| `Submitted` | Enter in a `Mode::Compact` editor; the document did not change. |

`Change::is_document` is true for the first three. The enum may gain cases, so match with a wildcard arm.

```rust
use isonomic_editor::ui::{App, Subscription};
use isonomic_editor::{Change, Editor};

fn autosave(editor: &Editor, cx: &mut App) -> Subscription {
    editor.subscribe(cx, |editor, change, cx| {
        if change.is_document() {
            if let Ok(bytes) = editor.save(cx) {
                // Hand the bytes to the app's storage.
                let _ = bytes;
            }
        }
    })
}

fn send_on_enter(composer: &Editor, cx: &mut App) -> Subscription {
    composer.subscribe(cx, |composer, change, cx| match change {
        Change::Submitted => {
            let message = composer.markdown(cx);
            let _ = message;
        }
        _ => {}
    })
}
# fn main() {}
```

## Commands

Everything a person does at the keyboard goes through the editor already. `run` does the same from the app, for its own buttons and menus. Each edit is one undo step, and in a read-only editor edits, undo and redo do nothing. `run` returns `true` when the command changed the document and `false` when it changed nothing: the editor is read-only, the edit was refused, there was nothing to undo or redo, or the command only moves the selection or arms a mark.

```rust
use isonomic_editor::ui::App;
use isonomic_editor::{Command, Editor, Mark};

fn toolbar_bold(editor: &Editor, cx: &mut App) {
    editor.run(Command::ToggleMark(Mark::Bold), cx);
}

fn insert_signature(editor: &Editor, cx: &mut App) {
    editor.run(Command::Newline, cx);
    editor.run(Command::InsertText("Sent from my notes".into()), cx);
}

fn undo_button(editor: &Editor, cx: &mut App) -> bool {
    editor.can_undo(cx) && editor.run(Command::Undo, cx)
}
# fn main() {}
```

`ReplaceText` puts plain text into a block without going through the selection, for text the app fills in: a template, a mention, a correction. Its range is in UTF-8 bytes; an empty range inserts. The selection stays on the text it was on, so a person typing elsewhere in the block keeps their place; text put in right at the caret goes before it. A range past the text or inside a character, a block that holds no text, or text over the document's limits does nothing, and `run` returns `false`.

```rust
use isonomic_editor::ui::App;
use isonomic_editor::{Command, Editor};

/// Puts `prefix` at the start of the first block.
fn prefix_first_block(editor: &Editor, prefix: &str, cx: &mut App) {
    let doc = editor.document(cx);
    if let Some(&block) = doc.root().first() {
        let with = prefix.to_owned();
        editor.run(Command::ReplaceText { block, range: 0..0, with }, cx);
    }
}
# fn main() {}
```

The commands are `InsertText`, `Newline`, `Backspace`, `Delete`, `Indent`, `Outdent`, `ToggleMark` (bold, italic, underline, strike, code, highlight), `ToggleTodo`, `ReplaceText`, `Undo`, `Redo` and `SelectAll`. A mark toggled at a caret applies to the next characters typed. Keys, typing shortcuts and pointer gestures are in `docs/keys.md`.

## Selection

`selection` reads the selection and `select` sets it. A text position is a block's ID and a byte offset into its UTF-8 text, on a character boundary. A selection that points at no text is put back on the document's first text.

```rust
use isonomic_editor::model::{Position, Selection};
use isonomic_editor::ui::App;
use isonomic_editor::Editor;

fn caret_at_end_of_first_block(editor: &Editor, cx: &mut App) {
    let doc = editor.document(cx);
    let Some(&first) = doc.flat().first() else { return };
    let end = doc.get(first).map_or(0, |block| block.content.text().len());
    editor.select(Selection::caret(first, end), cx);
}

fn caret_block(editor: &Editor, cx: &App) -> Option<Position> {
    match editor.selection(cx) {
        Selection::Text { head, .. } => Some(head),
        _ => None,
    }
}
# fn main() {}
```

Block IDs are stable: a block keeps its ID for its whole life, across saves and on every replica, and an ID is never given to another block.

## Modes and read-only

`Mode::Document`, the default, is a full page: every block type, a handle beside each block that opens its menu, and Enter splits a block. `Mode::Compact` is for comments and message composers: text, lists, to-dos, quotes and code only, no block handle, and Enter sends `Change::Submitted` (Shift-Enter splits). A compact editor is as tall as its text and grows and shrinks with it; to hold it to a height, put it in a parent that scrolls.

Read-only is separate from the mode: a read-only editor can be selected and copied from, shows no handle, menu or toolbar, and refuses edits. Turning read-only off gives back the mode it had.

```rust
use isonomic_editor::ui::App;
use isonomic_editor::{Editor, Mode, Options};

fn comment_box(cx: &mut App) -> Editor {
    Editor::new(Options::new(7).mode(Mode::Compact), cx)
}

fn viewer(saved: &[u8], cx: &mut App) -> Option<Editor> {
    Editor::open(saved, Options::new(8).read_only(true), cx).ok()
}

fn toggle_editing(editor: &Editor, cx: &mut App) {
    let read_only = editor.is_read_only(cx);
    editor.set_read_only(!read_only, cx);
}
# fn main() {}
```

## Reading the document

`markdown`, `plain_text`, `html` and `json` (the canonical JSON form) give the document as text, for export, previews, search indexes or the clipboard of the app's own menus. `document` gives the block tree itself (`isonomic_editor::model::Document`), to walk blocks by ID.

```rust
use isonomic_editor::ui::App;
use isonomic_editor::Editor;

fn word_count(editor: &Editor, cx: &App) -> usize {
    editor.plain_text(cx).split_whitespace().count()
}
# fn main() {}
```

`model::RichText` reads a block's or a table cell's rich text: `spans` gives the text in stretches with their marks (an inline atom, such as a mention, is a stretch of its own), `ranges` where one mark holds, and `atoms` the inline atoms with their attributes. Offsets are UTF-8 bytes of `text`.

```rust
use isonomic_editor::model::{Document, MarkKind, RichText};

/// Every link's text and address, and every mention's label, in
/// paragraphs and in table cells.
fn links_and_mentions(doc: &Document) -> Vec<String> {
    let mut out = Vec::new();
    for block in doc.flat().into_iter().filter_map(|id| doc.get(id)) {
        let mut texts: Vec<RichText<'_>> = RichText::of_block(block).into_iter().collect();
        if let Some(table) = block.content.table() {
            texts.extend(table.filled_cells().into_iter().map(|(_, text)| RichText::new(text)));
        }
        for text in texts {
            for (range, url) in text.ranges(MarkKind::Link) {
                out.push(format!("{} <{}>", &text.text()[range], url.unwrap_or_default()));
            }
            let labels = text.atoms().filter(|atom| atom.kind() == "mention");
            out.extend(labels.filter_map(|atom| Some(format!("@{}", atom.attr("label")?.as_text()?))));
        }
    }
    out
}
# fn main() {}
```

## Theme

The editor draws with the component library's theme and has no colors, sizes or durations of its own, so an app that themes itself themes the editor. `isonomic_editor::theme` holds the calls for it; every window redraws after each.

```rust
use isonomic_editor::theme::{self, Appearance};
use isonomic_editor::ui::App;

fn follow_system_dark_mode(dark: bool, cx: &mut App) {
    theme::set_appearance(if dark { Appearance::Dark } else { Appearance::Light }, cx);
}

fn rounder_corners(cx: &mut App) {
    theme::update(cx, |theme| theme.radius = theme.radius * 2.0);
}
# fn main() {}
```

`theme::current` reads the theme in use, for an app that draws around the editor in the same tokens.

## Errors and limits

Every fallible call returns `Result<_, isonomic_editor::Error>`, and nothing changes when it fails: `Error::Open` for bytes that are not a saved document, `Error::Save` when the document cannot be written out, and `Error::Update` for bytes that are not updates or a version. No input panics: documents, pastes and updates from other people are held to the editor's limits (blocks per document, text per block, nesting depth and others), and one that goes past a limit is cut down or refused rather than crashing the app.

## An app's own block types

An app adds block types of its own, and gives the editor a host for what needs the outside, through `isonomic_editor::extend` and `isonomic_editor::host`. The guide, with compiled examples, is [`extending.md`](extending.md) and [its second part](extending-more.md). In short: implement `extend::BlockSpec` for each type (a name `namespace.name`, a schema, insert menu rows), and `extend::BlockView` to draw it; register commands, keys, typed prefixes, tunes and declared blocks; check the set once with `Extensions::new()...build()`, which names the first fault; give it to every editor with `Options::extensions`. A view never changes the document itself: its event handlers keep a `BlockHandle` and edit through it, one undo step per edit (or grouped, or settled with no step). Every call into app code is guarded: a panic or a slow view costs the view, never the data, and is reported by `Editor::faults` and `Change::Faulted`. With `ExtensionsBuilder::host`, links, images, files, mentions and link previews go through the app's `host::Host`, whose every method denies by default.

## What is stable

From 1.0, everything this crate names keeps working across minor versions: `Editor` and its methods, `Options`, `Mode`, `Change`, `Command`, `Mark`, `Version`, `Error`, the `theme` module, the `model` types, `init`, and the `extend` and `host` modules. Enums, `Options` and the structs of `extend` and `host` are `#[non_exhaustive]`: new cases and fields may come in a minor version, so match with a wildcard arm and build values with their constructors and setters (`Options::new`, `BlockSchema::new`, `PropDef::new`, `MenuEntry::new`, `TuneDef::new`, `Stored::new`, `MentionHit::new`, ...). Traits (`BlockSpec`, `BlockView`, `BlockCommand`, `Forms`, `Host`) gain only methods with defaults. `BlockCx`, `CommandCx` and `BlockRef` are opaque and read through their methods. Saved bytes and updates from 1.0 stay readable by later 1.x versions.

The stable names of `extend`: `Extensions`, `ExtensionsBuilder`, `ExtendError`, `RegisterError`, `CommandError`, `KeyError`, `ManifestError`, `BlockSpec`, `BlockSchema`, `BlockKind`, `ContentKind`, `ChildPolicy`, `TunePolicy`, `Enter`, `PropDef`, `PropType`, `PropRule`, `PropValue`, `Props`, `TuneDef`, `TuneChoice`, `MenuEntry`, `InputRule`, `Forms`, `sanitize_html`, `BlockRef`, `BlockView`, `BlockCx`, `BlockSelection`, `BlockHandle`, `MenuItem`, `Frame`, `Preset`, `BlockCommand`, `CommandCx`, `CommandArgs`, `Edit`, `Fault`, `FaultKind`, `Clock`, `SystemClock`, `ManualClock`, `DeclaredSpec`, `read_manifest`, `API_LEVEL`, `MANIFEST_FORMAT`, and the limits named `MOST_*`, `RENDER_BUDGET`, `RENDER_STRIKE` and `STRIKES_TO_SUSPEND`. Of `host`: `Host`, `Hosted` (the editor's opaque handle on the host, as `BlockCx::host` gives it), `HostFuture`, `deny`, `none`, `HostError`, `ImageLoad`, `Incoming`, `Source`, `Stored`, `Progress`, `Pick`, `LinkPreview`, `MentionHit`. With them, `Command::Custom`, `Change::Faulted`, the marks an `Edit` adds or removes, `model::TextMark` and `model::MarkKind`, what its table methods take, `model::TableDraft` and `model::ColumnSetting`, and the reader of rich text, `model::RichText`, `model::Span` and `model::InlineAtom`. Items marked `#[doc(hidden)]` are not covered: they are the crates' own plumbing (such as `Document::apply`, `InlineText::from_runs`, `CommandCx::new`, `BlockRef::new`) and may change in any release. A test names each one (`crates/isonomic-editor/tests/stable_names.rs`).

Not in 1.0, and planned: opening a long document in the background without holding up the first frame, which the crates underneath already do and this crate does not yet offer; live mention labels from `Host::mention`, which is not asked yet (a mention shows the label saved with it); paste and drop of images and files; dates and page links as atoms of their own; presence and remote carets; and the agent tools. The view crate's other public items (its state, its view and their methods) are not covered and may change.
