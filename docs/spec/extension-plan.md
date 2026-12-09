# Isonomic Editor: Extension API, part 3: crates and build plan

Continues [part 2](extension-host.md) (B27 to B29).

## B30. Crates

| Piece | Crate | Why there |
|---|---|---|
| Name rule, `BlockSchema`, `PropDef`, `PropRule`, `TuneDef`, `Registry` (types and tunes), fitting and total reads, `$version` | `editor-model` | Plain data, used by everything |
| Checked writes, grouped and settled transactions | `editor-store` | Only the store applies change |
| `Command`, `CommandCx`, `Edit`, input rules from specs, `enter`, upgrade on first edit | `editor-commands` | Pure functions to transactions |
| `Forms`, `BlockRef`, the Markdown mode, HTML through the allow-list, the reference function | `editor-formats` | Text in and out; no view |
| `BlockSpec`, the standard set, the headless half of `Extensions` (specs and commands), the manifest reader, the guard | `editor-blocks` | Where specs already live |
| `BlockView`, `BlockCx`, `BlockHandle`, the unknown block, budgets and suspension, `Host` and its flows | `editor-gpui` | It draws: the view crate is where the UI framework is reached, through `ui` |
| `Extensions` builder, `Options::extensions`, `Command::Custom` with `CommandArgs`, `Change::Faulted`, `Editor::faults`, the `extend` and `host` modules | `isonomic-editor` | The stable surface; an app depends on nothing else |

The headless crates stay headless: a spec, a command or a form may be used by a server or an agent with no view linked. The headless half of a set can be built alone (`editor_blocks::Specs`), and gives the registry, the forms and the commands.

**Declared blocks.** A block from a third party is a manifest (B6): its schema, menu rows and Markdown choice as data, at an `API_LEVEL`. `editor-blocks` reads the text of a manifest into a `BlockSpec`; it is given the text and opens no file. The format is in [`manifest.md`](manifest.md). Its view is not code in this repository: the adapter that joins the editor and the views engine implements `BlockView` over the block's properties and is registered where both are linked (B18). The SDK's `editor` module re-exports `isonomic-editor`; filling it is a request to that repository.

## B31. Build plan

Small pull requests, in order; each has its tests and leaves the editor working.

| | Change | Tested by |
|---|---|---|
| 1 | Name rule; `Registry::register` returns a result; `PropRule`; total reads (`BlockRef::prop`) | Unit tests: names, duplicates, defaults that do not fit, reads of bad values |
| 2 | Checked writes in `Store::apply`; `$version`; migration on read; upgrade on the first edit | Property test: replicas on three app versions, upgrading the same block concurrently, converge and never panic; a refused write changes nothing |
| 3 | The unknown block: its row, block-only selection, no typing, no conversion; every text command checks `is_known` (`Registry::edits_text`), while `Registry::content` keeps saying how its text is stored; a changelog line, since 1.0 apps see unknown types change | View tests and an end-to-end scenario; `docs/FEATURES.md` row 6 |
| 4 | `Extensions`, `Options::extensions`; the registry, insert menu and turn-into rows come from the set instead of the standard set alone | A custom type inserted from the menu, saved, reopened with and without registration |
| 5 | `BlockView`, `BlockCx`, `BlockHandle` for blocks without text; the guard; suspension | A view that panics and one that is slow (fixed clock) fall back; an example block in `examples/embed` |
| 6 | The text slot for `Inline` and `Plain`; `enter`; `hint`; `frame` | Typing, input method, marks, undo and paste inside a custom text block |
| 7 | `BlockCommand`, `Edit`, `Command::Custom` with `CommandArgs`, block menu rows, keys, input rules, `edit_grouped`, `settle` | Undo steps counted per case; a panicking command changes nothing |
| 8 | `Forms`, the readable Markdown mode, HTML through the allow-list, `duplicate` | Fixtures under `corpus/fixtures/`; unsafe markup from a form is stripped |
| 9 | The tune registry and the block menu's tunes | A tune set, synced and undone |
| 10 | `Host` with deny-all defaults; links through it | A fake host; no host keeps today's behaviour |
| 11 | `store`, `pick`, `image`; the image and file blocks | Fake host: success, failure, retry, block removed in mid-upload |
| 12 | Mentions and link previews; the bookmark block | Fake host: replaced queries are dropped; labels survive without a host |
| 13 | The manifest reader | Fixtures: good manifests, damaged ones, one over each limit, one at a higher level |
| 14 | Freeze: the guide in `docs/api.md` with compiled examples, an authoring guide, `extend-preview` removed | The doc tests; a check that the stable names exist |

Steps 1 to 3 change no public surface and can go in at once. Steps 10 to 12 depend only on step 4.

All fourteen steps are built. With step 14 the `extend-preview` feature is gone; the guide is `docs/extending.md` with `docs/extending-more.md`, compiled as doc tests, and `crates/isonomic-editor/tests/stable_names.rs` names every stable name.
