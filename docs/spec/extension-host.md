# Isonomic Editor: Extension API, part 2: limits, versions and host

Continues [part 1](extension.md) (B23 to B26).

## B27. Limits and faults

**Data.** A custom block is held to every limit of B19, unchanged: 256 properties and as many tunes, together no more bytes than a block's text may hold (1 MiB), values nested at most 64 levels, the ceiling for what arrives from elsewhere. No app can raise them for its type.

**Declarations**, checked by `Extensions::build`:

| Limit | Value |
|---|---|
| Block types an app registers | 1,024 |
| Declared properties per type | 64 |
| Types in a `ChildPolicy::Only` list | 64 |
| Tunes, commands and keys an app registers | 1,024 each |
| Insert menu rows and input rules per type | 16 each |
| A manifest's text; keywords of a menu row | 64 KiB; 16, of 128 bytes each |
| Prefix of an input rule | 16 bytes |
| Name of a type, tune, command or mention kind | 64 bytes |
| Menu title | 128 bytes |

**At run time.**

| Limit | Value | Past it |
|---|---|---|
| Block menu rows from a view | 32 | The rest are not shown |
| Command arguments | 64 KiB as `PropValue::size` counts them (text and key bytes, 8 per number), nested 64 levels; no NaN or infinity | The command does not run |
| Output of a form (B25) | The text limit, 1 MiB | The default form is written |
| A reference from the host | 2,048 bytes | The result is treated as a failure |
| Title, description of a link preview; label and detail of a mention | 512 bytes, 2,048 bytes, 256 bytes, 512 bytes | Cut on a grapheme boundary |
| A mention's ID; its icon name | 2,048 bytes; 64 bytes | The hit is dropped; the icon is dropped |
| Mention hits shown, of all kinds together | 50 | The rest are dropped |
| Uploads running at once, per editor | 16 | The others wait their turn |
| Mentions (kind and ID) an editor asks `mention` about | 4,096 | The others show their saved label |
| Images and files from one paste or drop; bytes of one pasted image | 32; 32 MiB | The rest are left out; the image is left out |

**Render budget.** `render` runs on the drawing thread for each custom row in view, each frame. Its budget is 1 ms a row on the reference machine of B16, so a screen of custom blocks still fits a frame. The editor times each call with the clock it is given (a fixed one in tests):

- Over 1 ms: counted. `Editor::faults` reports the count per type; nothing else happens.
- Over 50 ms: a *strike*. Strikes in three different frames in a row for one type suspend that type in that editor: its blocks are drawn as unknown blocks, or, for a type with text, as their text alone and still editable, with their data untouched, until `Editor::resume(kind)` or until the editor is made again. `Extensions::keep_slow_views` turns suspension for slowness off; panics always suspend. Tests advance the clock they give the editor by hand, so a suspension test needs no real time.

The editor cannot stop a hook that never returns. Hooks are native code the app compiled in, and are trusted to end; a block from a third party runs no native code at all (B30).

**Faults.** No panic from app code leaves the editor. Every call into a spec, view, command, form or host runs behind a guard that catches the unwind. Spec, command, form, migration and host hooks get only shared, immutable data, so a caught panic leaves nothing half-changed. View hooks get the framework's window and app context; the guard catches a panic in the call itself and falls back as below, but a panic that leaves the framework's own state inconsistent, or one raised later while the returned element is laid out, painted or handles an event, is not guaranteed to be recoverable. (A build that aborts on panic cannot be guarded; such an app accepts that its own panics end it.)

| Where the fault is | What the editor does |
|---|---|
| `render`, `menu`, `frame`, `hint`, `label`, `activate` panic | That block is drawn as an unknown block, or, for a type with text, as its text alone and still editable, until its revision changes. `hint` and `frame` may be asked more than once a frame. Three panics for one type suspend the type, as above |
| A hook calls the `Editor` from inside the call | The framework refuses the re-entrant call by panicking; the guard counts it as a panic |
| `Command::run` or a handle's closure panics | Nothing is applied; `run` returns `false` |
| An `Edit` breaks a rule of the store | Refused whole; the document is unchanged; `false` |
| `migrate` panics, or returns properties over a limit | The block reads as stored and is drawn as an unknown block; it is not edited |
| `duplicate` or `convert_from` panics | The paste or duplicate keeps the properties as copied; the conversion is not offered |
| A form panics | The default form is written |
| A host call panics, or its future fails | As if the host had denied it (B29) |

Each fault is recorded once per type and kind of fault. `Editor::faults(cx)` lists them, and subscribers get `Change::Faulted`, so an app can log them. A suspended or faulted block is still saved, synced, copied and exported exactly: a fault costs the view, never the data.

## B28. Versions

**A type's version** is the `version` of its schema, a number from 1. A block records the version it was last written under in the reserved property `$version`, absent when it is 1. Being a property, it travels in saved bytes, updates, canonical JSON, tagged fences and pastes with no change to any format, and through apps and builds that know nothing of it.

**When to raise it.** Only when an older app must not edit the block. Adding a property with a default, adding a choice, loosening a rule: no new version. The older app keeps the keys it does not know (B23).

**Change shape under a new key.** Properties merge key by key, last writer wins, so two replicas on different app versions can write the same block at once. A key whose meaning or shape changes takes a new name; the old key stays as older apps wrote it. Reading stays total either way: a value that does not fit reads as the default.

**Migration.** `BlockSpec::migrate(from, props)` gives the properties as the current version reads them. It is pure, deterministic and total, and covers every earlier version.

- It runs on read, when a block's `$version` is lower than the registered one. The view caches the result by block ID and revision.
- It is never written back on load, so opening an old document on two machines makes no edits.
- The first local edit to such a block writes it: the transaction that sets a property also sets every key migration changed, and `$version`. Two replicas on the same app version that upgrade the same block write the same values and converge. `migrate` must accept properties that already hold keys of a later version, written by a concurrent upgrade from a newer app, and leave those keys as they are. The upgrade writes only the keys whose migrated value differs from the stored one; keys migration drops are left in place, not cleared. "First local edit" means the first local transaction that sets a property or tune of the block; moves and text edits do not upgrade it. A `$version` that is not a whole number of at least 1 reads as 1. A user's write to a key that migration also writes can be lost to a concurrent upgrade, as any two writes to one key are (last writer wins).

**A block newer than the app** (`$version` higher than registered) is drawn as an unknown block that says a newer version is needed; its children stay editable, as under an unknown type. It moves, copies, deletes and round-trips; nothing in it is edited or migrated. Setting a mark or a tune over a selection that holds it skips it and changes the rest; turning such a selection into another type is refused whole. A local transaction may set `$version` only to the registered version.

**A type the app stopped registering** is an unknown type (B23). Bringing it back loses nothing.

**The crate.** `isonomic-editor` follows semantic versioning.

- The extension API comes in minor versions of 1.x. It was built behind the cargo feature `extend-preview`; with step 14 of B31 the feature is gone and the API is additive-only.
- Stable from then on, under `isonomic_editor::extend` and `isonomic_editor::host`: `Extensions` and its builder, `RegisterError`, `BlockSpec`, `BlockSchema`, `ContentKind`, `ChildPolicy`, `TunePolicy`, `Enter`, `PropDef`, `PropType`, `PropRule`, `PropValue`, `Props`, `TuneDef`, `MenuEntry`, `InputRule`, `Forms`, `BlockRef`, `BlockView`, `BlockCx`, `BlockHandle`, `MenuItem`, `Frame`, `Command::Custom` with `CommandArgs`, `BlockCommand`, `CommandCx`, `Edit`, `Fault`, `Host` and its data types. In `isonomic_editor::model`, beside the document's types, the reader of rich text (`RichText`, `Span`, `InlineAtom`, B4). A key's scope is given with `ExtensionsBuilder::key` (the whole editor) or `key_in` (blocks of one type) rather than a `Scope` value. The full list is in `docs/api.md` ("What is stable") and is named by a test.
- Names given once: `BlockSpec::name`, `MenuEntry`'s title, keywords and type, and the keystroke of a key are `&'static str` by design. They are set when the set is built and never change while it lives; a declared block's manifest keeps its strings for the life of the app.
- How they stay stable: traits gain only methods with defaults; structs and enums are `#[non_exhaustive]` and built through constructors and setters; `BlockCx`, `CommandCx` and `BlockRef` are opaque and read through methods.
- Elements a view returns are the UI framework's, reached through `isonomic_editor::ui`. That re-export follows the component library pin; a pin that changes how elements are written, or changes `AnyElement`, `Window` or `App`, is a minor version and is announced in the changelog.
- Data: canonical JSON stays `isonomic.doc/1`. Saved bytes and updates written by any 1.x are read by every later 1.x. Bytes written by a later 1.x with custom blocks are read by an earlier one, which keeps the blocks as unknown types. (Version 1.0 draws an unknown type as editable text; typing there changes its text and nothing else.)
- `extend::API_LEVEL` is a number that goes up with each addition a declared block (B30) can use. A manifest names the level it needs; one that needs more than the editor has is refused when it is read.

## B29. Host

The editor never opens a URL, reads a path or fetches anything. What needs the outside goes through one trait the app implements. Every method has a default that denies, so a host is written only as far as the app has something to offer.

```rust
// editor-gpui, re-exported as isonomic_editor::host
pub trait Host: 'static {
    fn image(&self, _reference: &str) -> ImageLoad { ImageLoad::Denied }
    fn store(&self, _file: Incoming, _progress: Progress, _cx: &mut App) -> HostFuture<Result<Stored, HostError>> { deny() }
    fn pick(&self, _what: Pick, _cx: &mut App) -> HostFuture<Vec<Incoming>> { none() }
    fn open_file(&self, _file: &Stored, _cx: &mut App) -> bool { false }
    fn open_link(&self, _url: &str, _cx: &mut App) -> bool { false }
    fn preview_link(&self, _url: &str) -> HostFuture<Option<LinkPreview>> { none() }
    fn search_mentions(&self, _kind: &str, _query: &str) -> HostFuture<Vec<MentionHit>> { none() }
    fn mention(&self, _kind: &str, _id: &str) -> HostFuture<Option<MentionHit>> { none() }
    fn open_mention(&self, _kind: &str, _id: &str, _cx: &mut App) -> bool { false }
}
pub type HostFuture<T> = Pin<Box<dyn Future<Output = T> + 'static>>;
```

**Rules for every call.**

- Calls come on the main thread and return at once; those that act at once (`store`, `pick` and the `open_` calls) get the app context, so a host can open a window or a dialog. The work is in the future, which the host runs wherever it likes. The editor polls it on the main thread and names no runtime.
- Dropping a future cancels it. The editor drops one when its block is removed, its menu closes, or a newer query replaces it.
- A result for a block that is gone is dropped. Every result is held to the limits of B27 before it reaches the document.
- The document holds *references*, never bytes: a reference is a string the host issued and only the host can read. The headless crates treat it as text.
- With no host, images and files show placeholders, `@` opens no menu, and nothing is uploaded. Links are the one exception: an editor with no host opens links of the allowed schemes through the platform, as 1.0 does; an editor with a host sends every link to `open_link`.

**Images and files in** (a paste, a drop, the insert menu's Image and File rows, which call `pick`).

1. The editor makes `Incoming { name, mime, source }`, where the source is the bytes the clipboard gave or the path the platform gave. The editor never reads the path.
2. It inserts the image or file block at once, without a reference, as one undo step. The preview and the progress bar are view state on this replica; other replicas see an empty image block until step 4.
3. It calls `store`. The host reports progress through `Progress::set(0.0..=1.0)`.
4. On `Ok(Stored { reference, name, mime, bytes, width, height })` the editor settles the reference and the facts into the block's properties (B26): no undo step of its own.
5. On an error the block stays, empty, and its row offers Retry and Remove. An app closed in mid-upload leaves an empty block that offers to choose again. Redo after the facts were settled brings the block back with its file. An upload undone while it runs is dropped with its future, and redo brings back an empty block that offers to choose again. When the menu made the block from an empty paragraph, undo makes it that paragraph again; facts already settled stay on it as properties it does not declare, and come back with redo.

**Paste and drop.** A paste reads the clipboard's files when it holds any; when it holds no text, its images; otherwise, and for a copy from an editor, its text as before (a copied file's text is its name; a copied table's text beside its picture is the table). Images are named `image.png` (by their format) and typed by it; a file is named and typed by its path alone (by its extension; one not known is `application/octet-stream`), and the path is never read. A type starting `image/` makes an image block, any other a file block, in the order given. A paste puts them where a paste puts blocks: in place of a selected range, before or after the caret's block, or in place of an empty paragraph. Files dragged in from outside show the drop line of a block drag (before or after a row) while over the editor, and go in there when let go, selected; a drop with no place brings nothing in. Either is one undo step for all the blocks; each then goes to `store` as in step 3, at most 16 at once. With no host, in a read-only editor, or where the document or a compact editor takes no image or file blocks, nothing comes in this way and nothing changes: a paste reads its text as before, and a drag from outside shows no line.

**Images out.** For each image block in view the editor asks `image(reference)`: `Ready(source)`, `Pending(future)` or `Denied` (a placeholder). It keeps the answer per reference while the editor lives. `open_file` is called for a click on a file block.

**Export.** `to_html` and `to_markdown` take an optional function from a reference to an address. Without one, or where it gives none, an image is written as its name and a file as its name: a reference is never written into an export as if it were an address.

**Links.** A click that opens a link (B11) first passes the scheme allow-list (`https`, `http`, `mailto`), then goes to `open_link`. A link to a block of this document is followed by the editor itself; one to a block that is not here goes to the host when its address passes the list. The host gets the address as the list gives it (a bare domain with `https://` before it). When it declines, nothing opens.

**Faults.** Every call, every poll of a host's future and every drop of one runs behind a guard, as does letting go of a host that is replaced with what it gave. A panic counts as a denial (for `store`, a failure to retry) and is recorded as `FaultKind::Host` with a count and an empty type name; `Editor::faults` lists it and `Change::Faulted` tells it once.

**Built:** step 10, the trait, its data types, `ExtensionsBuilder::host`, `open_link`. Step 11: `store`, `pick`, `image`, `open_file`; `image` and `file` blocks (`editor_blocks::media`: `reference` of at most 2,048 bytes, `name`, `mime`, `bytes`, an image's `width`, `height`); Image and File menu rows, only with a host; guarded futures; `BlockCx::host`; host faults; at most 16 uploads at once; more files from one `pick` go into new blocks after it, one more undo step. Step 12: the mention menu and atoms, `mention_kind`, the `bookmark` block. After step 14: live labels from `mention`; paste and drop. Not yet: a preview while uploading, the export's reference function.

**Bookmarks.** `preview_link` feeds the bookmark block (`url`; its address is typed in its row): asked once for an address its `previewed` property does not name, `LinkPreview { title, description, site, image }` is settled into it with `previewed`, held to B27, while the address is unchanged, so other replicas need no host. A changed or undone address drops the question; a read-only editor asks nothing. The image is a reference.

**Mentions.** Typing `@` opens the mention menu when the host answers at all.

- Each change of the query calls `search_mentions(kind, query)` for each mention kind and drops the calls before it, as closing the menu does; hits are grouped by kind, each held to the kind it was asked for, and one whose ID is empty or over 2,048 bytes is dropped. The kinds are `user`, `page`, `date` and those the app registers with `Extensions::mention_kind(name, title)` (`acme.ticket`), named by the rule of B23.
- Choosing a `MentionHit { kind, id, label, detail, icon }` inserts an inline atom holding kind, ID and label. The label is saved, so exports and an editor without a host still show it.
- `mention(kind, id)` lets the view show the current label (a renamed person). What it returns is drawn, not written: a rename never edits documents, and the saved label stays what exports, copies and an editor without a host show. The editor asks for a mention in a row being drawn, once per kind and ID while it lives (also when it is read-only), and keeps the answer: many mentions of one ID ask once, and one scrolled into view asks then. The answer's label is cut to 256 bytes; `None`, an empty label, a panic or a future that never ends keeps the saved label. An answer that changes a label draws again only the rows that hold that mention. A mention with an empty ID, an ID over 2,048 bytes or a kind over 64 is not asked. A new host forgets the answers and drops the questions under way. Past 4,096 different mentions an editor asks no more (B27).
- `open_mention` is called for a click. The atom is `mention` with `kind`, `id` and `label`, held to B27 when it is chosen here. One that arrives in a document, a paste or an update is kept as it came, within B19, and its label is drawn cut to 256 bytes; normalization does not cut it (a known gap); `@` opens the menu at the start or after a space, outside code.

**Custom blocks** do not need the trait for their own work: a view is the app's code and calls the app's services itself, then writes results with `settle` or `edit`. `BlockCx::host()` is there so an app's block can store a file the same way the standard blocks do. The `embed` call sketched in B13 is gone: a block that hosts another engine is a `BlockView` registered by the adapter.

B30 (crates) and B31 (build plan) continue in [part 3](extension-plan.md).
