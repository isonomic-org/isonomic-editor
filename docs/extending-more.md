# Adding block types, part 2

Continues [Adding block types](extending.md): how a block is written out for people, settings any block can carry, blocks declared as data, copies, edits that are one step or none, and what an editor asks the app for through its host. Every code block here is compiled as a test (`cargo test -p isonomic-editor --doc`).

## Contents

- [Readable forms](#readable-forms)
- [Registered tunes](#registered-tunes)
- [Declared blocks](#declared-blocks)
- [Copies](#copies)
- [Grouped and settled edits](#grouped-and-settled-edits)
- [The host](#the-host)

## Readable forms

Saved bytes, canonical JSON and the lossless Markdown never call app code. For people and other apps a type may give `Forms`: Markdown in the readable mode (`Editor::readable_markdown`, the plain text a copy puts on the clipboard), HTML and plain text. Each is optional; without one the default form is written. HTML from a form passes the same allow-list as any HTML the editor reads (`sanitize_html`): no script, no event attributes, links of the allowed schemes only.

```rust
use std::sync::Arc;
use isonomic_editor::extend::*;

struct PollForms;

impl Forms for PollForms {
    fn markdown(&self, block: BlockRef<'_>) -> Option<String> {
        let question = block.prop("question").and_then(PropValue::as_text).unwrap_or_default();
        Some(format!("**Poll:** {question}"))
    }

    fn html(&self, _: BlockRef<'_>) -> Option<String> {
        // The handler is stripped on the way out.
        Some(r#"<p onclick="steal()">A poll</p>"#.to_owned())
    }
}

struct Poll;

impl BlockSpec for Poll {
    fn name(&self) -> &'static str {
        "acme.poll"
    }

    fn schema(&self) -> BlockSchema {
        let question = PropDef::new("question", PropType::Text, PropValue::Text(String::new()));
        BlockSchema::new("acme.poll", ContentKind::None, ChildPolicy::None).prop(question)
    }

    fn forms(&self) -> Option<Arc<dyn Forms>> {
        Some(Arc::new(PollForms))
    }
}

assert!(!sanitize_html(r#"<p onclick="steal()">A poll</p>"#).contains("onclick"));
let set = Extensions::new().block(Poll).build().expect("a well-formed set");
# let _ = set;
```

## Registered tunes

A tune is a setting any block may carry, kept beside its properties: `TuneDef` names it, its type, default and the choices the block menu offers. A type takes all tunes, none, or a list (`BlockSchema::tunes` with `TunePolicy`). Setting one from the block menu is one step. Only the app's own views draw its tunes; the standard blocks ignore them.

```rust
use isonomic_editor::extend::*;

let status = TuneDef::new("acme.status", "Status", PropType::Text, PropValue::Text("open".into()))
    .choice("open", "Open")
    .choice("done", "Done");

struct Task;

impl BlockSpec for Task {
    fn name(&self) -> &'static str {
        "acme.task"
    }

    fn schema(&self) -> BlockSchema {
        BlockSchema::new("acme.task", ContentKind::Inline, ChildPolicy::None)
            .tunes(TunePolicy::Only(vec!["acme.status".into()]))
    }
}

let set = Extensions::new().tune(status).block(Task).build().expect("a well-formed set");
# let _ = set;
```

## Declared blocks

A block from a third party is data, not code: a manifest gives its schema, menu rows, Markdown choice and the tunes it takes as JSON, at an `API_LEVEL` (`docs/spec/manifest.md`). `read_manifest` reads the text into a spec, or names what is wrong with it (`ManifestError`): bad JSON, a field out of its limits, a level this editor does not have. It opens no file. Its view, if it has one, is the app's.

```rust
use isonomic_editor::extend::*;

let manifest = r#"{ "manifest": 1, "api_level": 1, "type": "acme.divider",
                   "content": "none", "children": "none" }"#;
let spec = read_manifest(manifest).expect("a good manifest");
let set = Extensions::new().block(spec).build().expect("a well-formed set");
# let _ = set;

assert!(read_manifest(r#"{ "manifest": 1, "api_level": 99, "type": "acme.x" }"#).is_err());
```

`tunes` says which registered tunes the type takes: `"all"` (the default), `"none"`, or a list of names, each a standard tune's or an app's, each once, at most `MOST_ONLY_TUNES`. It came with API level 2, so a manifest that gives it names level 2 or more. A misnamed or repeated name is refused as `ManifestError::Tune`.

```rust
use isonomic_editor::extend::*;

let manifest = r#"{ "manifest": 1, "api_level": 2, "type": "acme.note",
                   "content": "inline", "children": "none", "tunes": ["background"] }"#;
let spec = read_manifest(manifest).expect("a good manifest");
assert_eq!(spec.schema().tunes, TunePolicy::Only(vec!["background".into()]));

let twice = manifest.replace(r#"["background"]"#, r#"["background", "background"]"#);
assert_eq!(read_manifest(&twice).err(), Some(ManifestError::Tune("background".into())));
```

A menu row may name the `group` the insert menu shows it under, from API level 3; without one it shows under `OTHER_GROUP`. In code, `MenuEntry::group` does the same; the standard rows are under `BASIC_GROUP`, `ADVANCED_GROUP` and `MEDIA_GROUP`.

```rust
use isonomic_editor::extend::*;

let manifest = r#"{ "manifest": 1, "api_level": 3, "type": "acme.poll", "content": "none",
                   "children": "none", "menu": [{ "title": "Poll", "group": "Forms" }] }"#;
let spec = read_manifest(manifest).expect("a good manifest");
assert_eq!(spec.menu()[0].header(), "Forms");

let early = manifest.replace(r#""api_level": 3"#, r#""api_level": 2"#);
assert_eq!(read_manifest(&early).err(), Some(ManifestError::Field("menu.group".into())));
assert_eq!(MenuEntry::new("Vote", &[], "acme.poll").header(), OTHER_GROUP);
```

## Copies

A pasted or duplicated block keeps its properties, unless its type says otherwise: `duplicate` clears what must not exist twice, a vote count or an ID the app keeps elsewhere. The original is left alone, and the editor's own `$` keys stay as they were.

```rust
use isonomic_editor::extend::*;

struct Poll;

impl BlockSpec for Poll {
    fn name(&self) -> &'static str {
        "acme.poll"
    }

    fn schema(&self) -> BlockSchema {
        let votes = PropDef::new("votes", PropType::Int, PropValue::Int(0));
        BlockSchema::new("acme.poll", ContentKind::None, ChildPolicy::None).prop(votes)
    }

    // A copy starts with no votes.
    fn duplicate(&self, props: &mut Props) {
        props.remove("votes");
    }
}

let set = Extensions::new().block(Poll).build().expect("a well-formed set");
# let _ = set;
```

## Grouped and settled edits

From a view's event handlers, `BlockHandle::edit` applies an `Edit` as one undo step. `edit_grouped(cx, key, ...)` joins a run of edits with the same key on the same block, with nothing else changed here between them, into one step: a slider being dragged, a field written on each keystroke. `settle` applies an edit that is no undo step of its own, for a result the person did not make by hand; undoing the step that made the block takes the settled facts with it.

```rust
use isonomic_editor::extend::*;

fn dragged(handle: &BlockHandle, value: i64, cx: &mut isonomic_editor::ui::App) -> bool {
    let id = handle.id();
    handle.edit_grouped(cx, "acme.level", |_| Some(Edit::new().set_prop(id, "level", value)))
}

fn arrived(handle: &BlockHandle, title: String, cx: &mut isonomic_editor::ui::App) -> bool {
    let id = handle.id();
    handle.settle(cx, |_| Some(Edit::new().set_prop(id, "title", title)))
}
# let _ = (dragged, arrived);
```

## The host

The editor never opens an address, reads a path or fetches anything. What needs the outside goes through `host::Host`, given with `ExtensionsBuilder::host`. Every method has a default that denies, so a host is written only as far as the app has something to offer. Calls come on the main thread and return at once; those that act at once get the app context; the work is in a `HostFuture`, which the editor drops when it is no longer wanted. A call or future that panics counts as a denial, and is reported as `FaultKind::Host`.

- **Links.** With a host, a command-click on a web or mail link goes to `open_link` instead of the platform.
- **Images and files.** The insert menu's Image and File rows call `pick`; each file goes to `store`, which reports `Progress` and gives back a `Stored` reference. The reference, never the bytes, is settled into the block. Image blocks are drawn from `image`; a click on a file block calls `open_file`. Pasted images and files, and files dropped from outside, go in the same way: an empty block each where they were pasted or dropped, one undo step for all, then `store`. At most 32 come in at once, and a pasted image of more than 32 MiB is left out. Without a host a paste reads its text as before.
- **Mentions.** Typing `@` asks `search_mentions` once per kind (`user`, `page`, `date` and the app's, `ExtensionsBuilder::mention_kind`), dropping older searches. A choice is saved with its label, so documents read without a host still show it; a click calls `open_mention`. Dates need no host: `@` offers Today, Tomorrow, Yesterday and a typed `2026-12-09` (or `2026-12-09T14:30`), saved as a mention of kind `date` with the ISO date as its ID and drawn as `9 Dec 2026`; today comes from `ExtensionsBuilder::calendar`, the machine's clock in UTC by default, so an app that knows the person's time zone gives its own. Page links are mentions of kind `page`. A mention in view shows the label `mention` gives for it, asked once per kind and ID while the editor lives and never written into the document; `None` keeps the saved label.
- **Bookmarks.** A bookmark block's preview comes from `preview_link`, asked once for its address and kept in the block.

- **Templates.** Each time the insert menu opens, `templates` gives the ones it lists, by ID and title; choosing one asks `template` for its bytes, which `Editor::fragment` made. `Command::InsertFragment` puts one in without the menu.
- **Buttons.** A pressed button whose action is no command of the app's goes to `action`, also in a read-only editor. The name and arguments come from the document, so check them. `ExtensionsBuilder::buttons` offers Button in the insert menu, which asks `pick_button`.
- **Synced blocks.** `shared_open` gives the document a synced block shows, as `Editor::save` wrote it, with a replica number for this editor; `keeps_shared` and `shared_create` let people make them. See [`synced-blocks.md`](synced-blocks.md).
- **Embeds.** `pick_embed` lets the person choose what a new embed shows, and `open_embed` opens one in the app; see below.

```rust
use isonomic_editor::extend::Extensions;
use isonomic_editor::host::*;
use isonomic_editor::ui::App;

struct AppHost;

impl Host for AppHost {
    fn open_link(&self, url: &str, _: &mut App) -> bool {
        url.starts_with("https://example.org/")
    }

    fn store(&self, file: Incoming, progress: Progress, _: &mut App) -> HostFuture<Result<Stored, HostError>> {
        progress.set(1.0);
        let stored = Stored::new(format!("files/{}", file.name), file.name, file.mime);
        Box::pin(std::future::ready(Ok(stored)))
    }

    fn search_mentions(&self, kind: &str, query: &str) -> HostFuture<Vec<MentionHit>> {
        let hits = match kind {
            "user" if "ada".starts_with(query) => vec![MentionHit::new("user", "u1", "Ada")],
            _ => Vec::new(),
        };
        Box::pin(std::future::ready(hits))
    }

    fn mention(&self, kind: &str, id: &str) -> HostFuture<Option<MentionHit>> {
        let renamed = (kind == "user" && id == "u1").then(|| MentionHit::new(kind, id, "Ada L."));
        Box::pin(std::future::ready(renamed))
    }

    fn preview_link(&self, _: &str) -> HostFuture<Option<LinkPreview>> {
        none()
    }
}

let set = Extensions::new()
    .host(AppHost)
    .mention_kind("acme.ticket", "Tickets")
    .calendar(isonomic_editor::extend::SystemCalendar)
    .build()
    .expect("a well-formed set");
# let _ = set;
```

## Embeds

An embed is a standard block that shows something another engine of the app's holds: a grid, a board, a view. The document keeps the engine's name, the app's own reference, and a title and plain text that stand for it elsewhere (B50 in `docs/spec/embeds.md`). The app that links both engines writes an `EmbedView` and registers it with `ExtensionsBuilder::embed`. The editor depends on no engine.

- `render` draws the reference in the row. Keep the engine's own view in `EmbedCx::state`, which lasts as long as the block is shown.
- `focus` gives what takes the keyboard. While it is inside, no key changes the document; Escape gives it back to the editor with the block selected, unless the engine takes Escape itself.
- When what is embedded changes, call `EmbedHandle::describe` with its title and text, from an event handler or a task and not from `render`. It is no undo step, and writes only when something changed.
- `Host::pick_embed` is asked when a person inserts one from the insert menu, and `Host::open_embed` when they open the card shown where no view draws it. Without a host the menu has no rows for embeds; `Command::InsertEmbed` works either way.

```rust
use isonomic_editor::Embed;
use isonomic_editor::extend::*;
use isonomic_editor::host::{Host, HostFuture};
use isonomic_editor::ui::{AnyElement, App, IntoElement as _, ParentElement as _, Window, div};

struct Boards;

impl EmbedView for Boards {
    fn render(&self, embed: &EmbedCx<'_>, _: &mut Window, _: &mut App) -> AnyElement {
        div().child(format!("Board {}", embed.reference())).into_any_element()
    }
}

struct AppHost;

impl Host for AppHost {
    fn pick_embed(&self, engine: &str, _: &mut App) -> HostFuture<Option<Embed>> {
        let chosen = Embed::new(engine, "board-7").title("Roadmap").fallback("3 cards");
        Box::pin(std::future::ready(Some(chosen)))
    }
}

let set = Extensions::new()
    .embed("board", "Board", Boards)
    .host(AppHost)
    .build()
    .expect("a well-formed set");
# let _ = set;
```
