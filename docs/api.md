# Embedding the editor

An app embeds the editor through one crate, `isonomic-editor`. It gives an `Editor`: a handle over one document and the view that draws it. Everything an app needs to show, edit, save and sync a document goes through that handle. The other crates in this repository are how the editor is built; they are not part of the stable surface, and an app should not depend on them.

This guide covers version 1.0.0. Every code block in it is compiled as a test (`cargo test -p isonomic-editor --doc`), so what is shown here builds. A working app that uses all of it is in `examples/embed` (`cargo run -p embed`). The checklist for taking the editor into an app, with the limits in force and the known issues, is [`integration.md`](integration.md).

## Contents

- [Adding the dependency](#adding-the-dependency)
- [Showing an editor](#showing-an-editor)
- [Saving and opening](#saving-and-opening)
- [Syncing replicas](#syncing-replicas)
- [Live editing](live.md), a guide of its own
- [Hearing about changes](#hearing-about-changes)
- [Commands](#commands)
- [Selection](#selection)
- [Modes and read-only](#modes-and-read-only)
- [Reading the document](#reading-the-document)
- [Theme](#theme)
- [Tables](api-more.md#tables), in the guide's [second part](api-more.md)
- [Errors and limits](api-more.md#errors-and-limits)
- [An app's own block types](api-more.md#an-apps-own-block-types)
- [What is stable](api-more.md#what-is-stable)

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

Over a network, `Editor::link` does all of this over a transport the app gives, resending what is lost and showing carets: see [`live.md`](live.md). To do it by hand, keep the last version each peer reported and send `updates_since` that version after each edit; when a peer connects, ask for its version first. A second replica usually starts from the first one's saved bytes (`Editor::open` with its own replica number).

Undo is local: undoing in one replica takes back only that replica's edits, and the result syncs like any edit. A read-only editor still merges updates; what is read-only is the editor, not the document.

Other people's carets and selections travel beside the document. After the selection moves, send `Editor::presence_update(name, seq, cx)` to the other replicas with your own events, where `seq` grows with each update; each replica takes it in with `Editor::receive_presence(bytes, now, cx)`, where `now` is your clock in milliseconds. The editor draws each peer's selection and caret in a color of its own, and they follow edits like the rest of the text. `Editor::peers` lists them, `Editor::expire_presence(now, timeout, cx)` forgets the ones not heard from in a while, and `Editor::remove_peer` the one that left. None of it is written to the document or its history: presence changes no version, saves nothing and is never undone.

## Hearing about changes

`subscribe` calls back after each `Change` until the returned `Subscription` is dropped. Keep it alongside the editor.

| Change | When |
|---|---|
| `Edited` | The document changed here: typing, a command, undo or redo. Forward this one. |
| `Merged` | `apply_update` merged updates from another replica. Sent also when the updates held nothing new, so compare `version` before and after if a redraw or save costs much. |
| `Loaded` | `load` put another document in place. |
| `Selection` | Only the selection moved. |
| `Submitted` | Enter in a `Mode::Compact` editor; the document did not change. |
| `SharedEdited(id)` | The shared document of a synced block changed here, not the page. |
| `Folded` | Which toggles are collapsed changed. Not an edit (see below). |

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

### Keeping collapsed toggles

Whether a toggle is collapsed belongs to the view: it is not in `save`, not sent to other replicas, and every toggle starts open. An app that wants a user's toggles to stay as they were left keeps them itself: `collapsed_toggles` lists them in document order after each `Change::Folded`, and `set_collapsed_toggles` puts them back after `open` or `load`. A block ID is written as text with `to_string` and read back with `parse`; IDs of blocks that are gone or no longer toggles are passed over. Putting them back sends `Folded` too when it changed anything, and moves the caret out of a toggle it collapses, to the end of the toggle's text.

```rust
use isonomic_editor::model::BlockId;
use isonomic_editor::ui::{App, Subscription};
use isonomic_editor::{Change, Editor};

fn keep_folds(editor: &Editor, cx: &mut App) -> Subscription {
    editor.subscribe(cx, |editor, change, cx| {
        if *change == Change::Folded {
            let ids: Vec<String> =
                editor.collapsed_toggles(cx).iter().map(|id| id.to_string()).collect();
            // Hand the IDs to the app's per-user storage.
            let _ = ids;
        }
    })
}

fn put_folds_back(editor: &Editor, saved: &[String], cx: &mut App) {
    let ids = saved.iter().filter_map(|id| id.parse::<BlockId>().ok());
    editor.set_collapsed_toggles(ids, cx);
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

The commands are `InsertText`, `Newline`, `Backspace`, `Delete`, `Indent`, `Outdent`, `ToggleMark` (bold, italic, underline, strike, code, highlight), `ToggleTodo`, `ReplaceText`, `Undo`, `Redo`, `SelectAll`, `PasteHtml`, `InsertEmbed`, `InsertButton`, `InsertFragment` (blocks `Editor::fragment` saved, put in as copies), and `TurnIntoSynced`, `InsertSynced` and `Unsync` (`docs/synced-blocks.md`). A mark toggled at a caret applies to the next characters typed. Keys, typing shortcuts and pointer gestures are in `docs/keys.md`.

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

`markdown`, `plain_text`, `html` and `json` (the canonical JSON form) give the document as text, for export, previews, search indexes or the clipboard of the app's own menus. `selection_html` gives the selection as HTML, as a copy gives it to other apps.

The editor's copy and cut keys put the selection on the platform clipboard as Markdown text with the editor's own payload attached, and as HTML beside it, so other apps take the structure and marks. Its paste key reads the payload when there is one, otherwise HTML copied elsewhere through the allow-list (`docs/spec/integration.md`, HTML), otherwise the text as Markdown. An app that reaches HTML another way pastes it with `Command::PasteHtml`, and can put `selection_html` on its clipboard beside the text when its own menus copy. `document` gives the block tree itself (`isonomic_editor::model::Document`), to walk blocks by ID.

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

The guide goes on in [its second part](api-more.md): tables, errors and limits, an app's own block types, and what is stable.
