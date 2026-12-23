# Integrating the editor

How an app takes the editor in, end to end, as of version 1.0.0. The calls themselves, with examples that are compiled as tests, are in [`api.md`](api.md); this page is the checklist around them: what to set up, where the bytes go, what the app must do itself, the limits it can count on and what is known not to work yet. `examples/embed` does all of it in one small app.

## 1. Setup

1. Depend on the `isonomic-editor` crate only, pinned to a commit or the `v1.0.0` tag:

   ```toml
   [dependencies]
   isonomic-editor = { git = "https://github.com/isonomic-org/isonomic-editor", tag = "v1.0.0" }
   ```

   The tag is made on the release commit once it is merged; until then pin `rev = "<commit>"`. The other crates in this repository are how the editor is built and may change in any version.
2. Use the UI framework through `isonomic_editor::ui`, not as a dependency of its own, so the app and the editor link one copy. An app that uses the framework's derive macros or test attribute adds `use isonomic_editor::ui as gpui;` at its crate root.
3. An app that takes the component library `isonomic-ui` from a local copy by path, rather than from git, makes the editor use that copy too, so one copy is linked (two copies refuse to resolve). Name the git source exactly as `crates/ui/Cargo.toml` writes it, in the app's workspace manifest:

   ```toml
   [patch."https://github.com/isonomic-org/isonomic-ui-kit"]
   isonomic-ui = { path = "../isonomic-ui/crates/ui" }
   ```

   The editor names the component library by its current address, `isonomic-ui-kit`. An app that still names the former address, `https://github.com/isonomic-org/isonomic-ui` (which redirects), patches that one too, with the same path: each address is its own source to cargo, and one left unpatched links a second copy. The local copy must be at the editor's pinned commit (`2512428`) or a later one that keeps the parts the editor uses, which were added there. The replication crates the editor builds with are pinned by `editor-store`, so a host needs no lock pins of its own for them.
   For right-to-left text, take the framework from the same commit of the library too, since a patch counts only in the app's own workspace. The feature `bidi-direction` of `isonomic-editor` needs it:

   ```toml
   [patch.crates-io]
   gpui-pre = { git = "https://github.com/isonomic-org/isonomic-ui-kit", rev = "<the pinned commit>" }
   gpui-pre-macros = { git = "https://github.com/isonomic-org/isonomic-ui-kit", rev = "<the pinned commit>" }
   ```
4. Build needs the framework's system packages: on Linux the windowing, font and Vulkan development packages; on macOS, Xcode (its Metal shader compiler is used). The toolchain is the one `rust-toolchain.toml` names.
5. Call `isonomic_editor::init(cx)` once, before the first editor is made. It registers the key bindings and sets up the component library unless the app already did.
6. Make an `Editor` (`new`, `from_markdown` or `open`), put `editor.element(cx)` in a view inside a container that scrolls, and `focus` it.
7. Give the person's calendar with `ExtensionsBuilder::calendar`. The mention menu's Today, Tomorrow and Yesterday come from it, and the default, `SystemCalendar`, gives the day in UTC, which is not the person's day near midnight in most time zones.

## 2. Loading and saving

- `Editor::open(bytes, options, cx)` opens saved bytes; `Editor::from_markdown` starts from Markdown; `Editor::new` from an empty document.
- `editor.save(cx)` gives the document and its history as bytes. The app stores them wherever it keeps documents, keyed by its own document ID; the editor touches no file, network or database.
- `editor.load(bytes, replica, cx)` replaces the shown document in the same element and keeps every subscription (it sends `Change::Loaded`).
- A save on every `Change` whose `is_document()` is true is a simple autosave; debounce it in the app if saves are costly.
- Opening runs on the calling thread. A document of tens of thousands of blocks takes a few hundred milliseconds, so open such documents before the window shows.
- Bytes that are not a saved document give `Error::Open` and change nothing.
- Opening reads no table cell: the view reads the rows it draws, and the rest in the background, a slice a frame. Until that read is done, a host callback that looks at the document (`CommandCx::document()`, `Edit::document()`, a block view's document) may see a row not read yet as empty cells; `Editor::document(cx)` and every export (`markdown`, `html`, `plain_text`, `json`, `save`) always hold every cell.

## 3. Sync

- Each copy of a document that edits it gets its own replica number (`Options::new(replica)`). Two live copies never share one, and a number is not used again for a document once its edits may have been lost. The app, or its server, hands them out.
- The exchange is two opaque byte strings: the receiver's `Version` and the sender's `updates_since(&version)`, merged with `apply_update`. Any transport works; updates may arrive late, twice or out of order.
- Forward on `Change::Edited` only. Merges send `Change::Merged`, so two replicas forwarding to each other do not echo.
- Updates are not checked against the document they came from. Keep each document's bytes apart.
- A second replica usually starts from the first one's saved bytes, opened with its own replica number.
- Undo is per replica: it takes back this replica's edits only.

## 4. Commands

`editor.run(Command, cx)` does from the app's own buttons and menus what the keyboard does: text, newline, deletion, indentation, marks, to-dos, replacing a range of a block's text, undo, redo, select all. It returns whether the document changed. Keys and gestures handled by the editor itself are listed in [`keys.md`](keys.md).

## 5. Events

`editor.subscribe(cx, callback)` calls back after each `Change` until the returned `Subscription` is dropped: `Edited`, `Merged`, `Loaded`, `Selection` and `Submitted` (Enter in a compact editor). The enum may gain cases in a minor version, so match with a wildcard arm.

## 6. Modes and theming

- `Mode::Document` is a full page; `Mode::Compact` is for comments and composers. Read-only is set apart from the mode and still merges updates.
- The editor has no colors, sizes or durations of its own: it draws with the component library's theme, so an app that themes itself themes the editor. `isonomic_editor::theme` switches light and dark (`set_appearance`), edits the theme (`update`) and reads it (`current`).

## 7. Limits

Documents, pastes and updates may come from other people, so the editor holds them to limits. Going past one degrades (the excess is cut off, left out or refused) and never panics. In 1.0.0 the limits are the defaults below and an app cannot change them through this crate.

| Limit | Default |
|---|---|
| Blocks per document | 50,000 |
| Nesting depth | 32 |
| Text per block | 1 MiB |
| Mark runs per block | 10,000 |
| Nesting of a property, tune or atom attribute value | 64 levels |
| Properties per block | 256 properties and as many tunes; together no more bytes than a block's text (1 MiB) |
| Paste | 16 MiB |
| Tables | 10,000 rows and 200 columns per table; 50,000 filled cells per table and 200,000 per document; 64 KiB of text per cell. Past them rows and columns are left out and cells held back, and the table is flagged (`Document::over_limit`). A table's first edit of a cell is refused once its replica holds 200,000 cell objects |

A document past 50,000 blocks opens with the blocks past the limit left out of the view; they stay in the replicated document and are not lost. Documents of that size are better split into pages.

The limits on text, marks and properties bind edits made in this editor. A block that another replica or saved bytes take past one is shown as that replica holds it, so every replica shows the same text; `Document::over_limit` names the limit, and an edit here that would make the block larger is refused. A property, tune or atom attribute value nested past 64 levels is refused when an edit here would hold it; one from another replica, saved bytes or an import is left out of the view on its own, the block and its text kept and flagged by `Document::over_limit`. A block past four times one of these limits is left out of the view, with what is under it, until another replica cuts it down; it stays in the replicated document.

## 8. Known issues

Found by the stress, integration and end-to-end tests. None of them panics in a release build or corrupts saved bytes; the ones marked *data* put or leave text in an unexpected place.

| Area | Issue | Tracked in |
|---|---|---|
| Speed | A change to the tree from another replica, an undo or redo of one, or a block removed or moved here, while any block is left out for a limit reads the whole document again (tens to hundreds of milliseconds at 10,000 to 100,000 blocks). Undoing thousands of marks in one block takes most of a second. Replace-all in one block and commands on a selection of tens of thousands of blocks now grow about linearly (tens of milliseconds for thousands of matches or 10,000 blocks); replace-all of more than 100,000 matches in a block near 1 MiB still takes seconds. Pasting many blocks near the start of a long document grows faster than linear (seconds for 100,000 blocks); a fix changes how the model holds a block's children and is planned after 1.0. | #136 |
| Sync | When two replicas add the trailing empty paragraph at the same moment, the document ends with two empty paragraphs. Removing one could lose text typed into it, so both are kept in 1.0; a fix needs a mark on the repair-made paragraph in the saved document and is planned with the next change to the saved format. | #134 |
| Sync | *data*: Undoing the removal of a block brings it back as it was removed: text another replica typed into it that arrived between the removal and the undo is taken back with it, on every replica (text that arrives after the undo is kept). Replicas end the same. Kept in 1.x until sync between replicas is designed. | spec B5 |
| Compatibility | An editor from before tables (1.0.0-rc.8 and earlier) keeps a table whole in saved bytes and updates, with no bound, and shows it as an unknown block named `table` (the earliest releases as an empty line of text); a duplicate or paste of it made there has no rows. Reading canonical JSON, it holds a block's properties to 1 MiB, so it leaves out a table whose JSON is larger, as it leaves out any block past a limit: about 10,000 filled cells of a few words. It reads a Markdown pipe table as paragraphs of text. A table it read from canonical JSON into a live document reaches this version as an unknown block, kept whole and not editable; written out as canonical JSON and read here, it is a table again. | spec B42 |
| Sync | An undo or a redo can fail to return after some long runs of table edits, undos, redos and syncs on two replicas (two seeded runs of 150 steps show it); the editor then stops responding. The loop is inside the replication library, not in the editor, and no ordinary editing has been seen to reach it. | BUG-20 |
| Languages | Without the patch of step 3, or on the optional faster backend, a right-to-left paragraph longer than one row wraps wrongly. | R4 in `requests.md` |
| Platforms | The end-to-end suite runs headless every night on Linux and Windows and passes there; on Linux it also runs in a virtual display. On macOS it passes headless when run by hand (all 121 scenarios on 2026-12-13, with screenshots from the Metal renderer); it is not part of the nightly run there. Input methods have been tested only with simulated compositions. | #98 |

Fixed since 1.0.0-rc.1: a transaction applied by the app that changes nothing no longer records an undo step, a refused transaction no longer takes back part of the edit before it, and a replica that reopens or imports its own saved bytes no longer hands out the ID of a block it deleted (#86, #87, #88). Replace-all, bulk marks and commands on large block selections now grow about linearly (#84, #85). The format toolbar no longer opens over the search field for the match the search selected (#95). Blocks pasted with the caret at the start of a block go in before it (#97). When another replica splits the block the caret is in, before the caret, the caret follows its text into the new block (#96). Undo and redo of a structural change, and imports, follow the changes block by block instead of reading the whole document again (#89). A block's properties and tunes have a byte limit (#91).

Fixed since 1.0.0-rc.2: copying or duplicating a block selection that holds both a block and one of its children copies the block once, with the child under it (#93). A nested paste that would go past the depth limit goes in, with the blocks past the limit lifted to the deepest level allowed (#94). A remote edit to a block left out for the block or depth limit no longer reads the whole document again (#90), and a block inserted after a left-out block lands where it was put (#51). A block another replica takes past a content limit is held as that replica holds it, flagged by `Document::over_limit`, cannot grow here, and is left out past four times the limit; replicas never show different text for it (#50). A paragraph whose text starts with a block marker (`- `, `+ `, `1. `, `# `, `> `, `---`) is written to Markdown with the marker escaped, so it reads back as the same paragraph (#61). Empty headings and empty list items, to-dos included, keep their type through Markdown, also at the end of a document (#63, #64). Text that is both bold and italic, or has one inside or next to the other, keeps its marks through Markdown (#59). The Markdown reader keeps code lines indented less than their fence (#68), keeps a tagged fence that holds no readable block as a code block (#70), never lets a fence's ID displace a later block (#67), and reads in about linear time (#71). A Markdown or plain-text paragraph over the text limit is cut to the limit instead of dropped (#92).

Fixed since 1.0.0-rc.3: the store underneath can open saved bytes under limits other than the defaults (`Store::open_with_limits`, #133); this crate still opens under the defaults. A local edit that makes room for a block left out for the limit on blocks or depth brings it in at once (#127). Recording an undo step no longer adds up the whole history (#135). Building rich text from runs whose lengths overflow is refused instead of panicking (#57). Find matches a word-final sigma whatever its case (#53). Text operations and anchors refuse offsets inside a grapheme cluster, and an input method can still replace part of one (#48). The store's change summary names the span of text that changed in each block (`Changes::text`, #162); this crate does not expose it yet. Anchors have a versioned byte form, `Anchor::encode` and `Store::decode_anchor`, so a caret can travel to another replica (#163); this crate does not expose it yet. An anchor always resolves to a grapheme boundary, also when a remote edit joined the text around it into one grapheme (#167). HTML export writes a heading level below 1 as `<h1>` (#43), an atom with its label (#46), and a block with children as a `<div>` so no block is nested inside a `<p>` (#47). A mark that starts or ends on a space is written to Markdown with the space outside its delimiters, so it reads back as the mark; the space reads back unmarked (#128). The canonical JSON reader takes time about linear in a block's marks and atoms (#49) and reads documents written under a raised depth limit; property, tune and atom attribute values nest at most 64 levels, an edit past that is refused and a value past it from elsewhere is left out with its block kept and flagged, so whatever the writer writes reads back (#45). Markdown and plain text can be read under the caller's limits (`from_markdown_with_limits`, `from_plain_text_with_limits`), which also name the blocks that were cut, and paste reads them under the document's limits (BUG-18).

Fixed since 1.0.0-rc.4: Markdown list items nested past the depth limit are read at the deepest level allowed instead of dropped, in a paste too (#157). The Markdown reader reads every divider form (`----`, `- - -`, `* * *`) as a divider (#156), in the place it was written, also right after a paragraph line (#144). The Markdown reader takes a non-breaking space at the start of a line as text, not indent, before any marker (#150), and a line such as `#Tag` continues the paragraph above it (#153). Empty paragraphs survive Markdown, written as a line `&nbsp;` (#145); `Editor::markdown` leaves out the empty paragraph a document ends with after a block with no text, or as its only block. HTML export writes line breaks in block text as `<br>` (#154) and matches link schemes in any case (#159). Text pasted into a code block goes in as written (#151). Markdown link addresses keep `%29` as written (#152), and an address with a space or a parenthesis is written in angle brackets and reads back the same (#155). Code text keeps its backticks through Markdown (#158), and a lone pair of backticks reads as text (#149). Markdown bold that ends in italic (`**bold *both***`) reads as written (#147), and underscores inside a word stay as text (#148). A line break inside a paragraph keeps through Markdown (#146). Deeply nested values from other replicas are handled without unbounded recursion; one past the nesting limit is left out with its block kept and flagged, however deep it is.

Fixed since 1.0.0-rc.5: List items indented with tabs nest in Markdown as items indented with spaces do (#184). Blocks carried in a Markdown fence keep their structure also when deeply nested with deep values (#183). In Markdown, a delimiter inside code that sits in bold, italic, strikethrough, underline or highlight no longer closes the mark (#185). Blocks dragged by their handle scroll the rows when held past the top or bottom. The block menu sets a block's background (a tune, kept in canonical JSON). A Compact editor grows and shrinks with its text. The block menu sets how a block's text sits in its width (a tune, kept in canonical JSON).

Fixed since 1.0.0-rc.6: Up and Down in the block menu scroll the row they move to into view when the menu is shorter than its rows, so Enter never acts on a row that does not show (#197). Marks and tunes set over a selection that holds a block from a newer version of its type skip that block and change the rest instead of refusing the whole selection (#217).

Since 1.0.0-rc.8 the extension API (custom block types, an app's commands, keys and tunes, and the host interface for images, files, mentions and links) is part of the stable surface, without a cargo feature; see [`extending.md`](extending.md).

Changed since 1.0.0-rc.8: typing `@` opens the mention menu at once with dates, with or without a host, so `@` then Enter puts in a date instead of a new line: without a host, today's; with one, the first hit, which before the host answers is today. Escape closes the menu first.

Changed since 1.0.0-rc.8: the standard set holds a `table` type. The insert menu offers a table, and a pipe table in loaded or pasted Markdown becomes a table block, which the view draws as rows of cells. The table's commands run by name with `Command::Custom`. A command whose edit only moves the selection (Tab to a cell that is there, or an app command that returns only a selection) now moves it; `Editor::run` still returns `false` for it, as nothing in the document changed, and makes no undo step.

Not in 1.0: opening a long document in the background through this crate, presence and remote carets, and configurable limits.

## 9. Checking an integration

- `cargo test -p isonomic-editor` runs the crate's tests and the examples in `api.md`.
- `cargo test -p embed` builds the demo app and drives it in a headless window: typing on one side shows on the other, Save and Load round-trip through a file, the read-only and light or dark switches work.
- `cargo run -p embed [path]` opens the demo in a window.
