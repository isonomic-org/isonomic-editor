# Synced blocks in an app

A synced block shows a shared document: a document of its own that any number of places can show. People edit it in place, and every place that shows it changes. The editor draws, edits and merges shared documents; the app keeps them. How they behave is in B53 of the specification (`docs/spec/synced.md`).

## What the app keeps

One record per shared document: an ID the app chooses, and the bytes the editor saves for it. Keep them as you keep pages. A page refers to a shared document by ID, so the ID must stay good for as long as a page may refer to it.

```rust
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use isonomic_editor::extend::Extensions;
use isonomic_editor::host::{Host, HostFuture, NewShared, SharedDoc};
use isonomic_editor::ui::App;
use isonomic_editor::{Change, Editor, Options};

#[derive(Default)]
struct Shelf {
    docs: RefCell<HashMap<String, Vec<u8>>>,
    replicas: Cell<u64>,
}

impl Shelf {
    /// A number no other replica of any shared document has used.
    fn replica(&self) -> u64 {
        self.replicas.set(self.replicas.get() + 1);
        self.replicas.get()
    }
}

struct AppHost(Rc<Shelf>);

impl Host for AppHost {
    fn keeps_shared(&self) -> bool {
        true
    }

    fn shared_create(&self, _: &mut App) -> HostFuture<Option<NewShared>> {
        let id = format!("shared-{}", self.0.docs.borrow().len() + 1);
        let made = NewShared::new(id, self.0.replica());
        Box::pin(async move { Some(made) })
    }

    fn shared_open(&self, id: &str, _: &mut App) -> HostFuture<Option<SharedDoc>> {
        let bytes = self.0.docs.borrow().get(id).cloned();
        let given = bytes.map(|bytes| SharedDoc::new(self.0.replica(), bytes));
        Box::pin(async move { given })
    }
}

fn open(shelf: Rc<Shelf>, cx: &mut App) -> Editor {
    let extensions = Extensions::new().host(AppHost(shelf.clone())).build().expect("a sound set");
    let editor = Editor::new(Options::new(1).extensions(extensions), cx);
    let saves = editor.subscribe(cx, move |editor, change, cx| {
        if let Change::SharedEdited(id) = change
            && let Ok(bytes) = editor.shared_save(id, cx)
        {
            shelf.docs.borrow_mut().insert(id.clone(), bytes);
        }
    });
    saves.detach();
    editor
}
```

- **`keeps_shared`** turns on the menu rows that make synced blocks. A host that says no can still show the ones a page has.
- **`shared_create`** gives an ID and a replica number for a new shared document. The editor fills it and sends `Change::SharedEdited`, after which the app saves it.
- **`shared_open`** gives the saved bytes and a replica number. Answer `None` for a document that is gone or that the person may not see: the block then shows the copy the page keeps and offers to try again.

A replica number belongs to one editor over one shared document, by the same rule as `Options::replica`.

## Saving

Save a shared document on `Change::SharedEdited`, by the ID it gives; the page did not change then. Before you save a page, call `Editor::refresh_fallbacks`: it writes the current text of each shared document into the page, for readers that cannot open it.

## Keeping replicas in step

Shared documents sync apart from the page. After `SharedEdited(id)`, send `shared_updates_since(id, &version, cx)` to the other replicas of that document, and take theirs in with `shared_apply_update(id, &updates, cx)`. That sends no change, so nothing echoes. When a page is open in two editors of one app, each has its own replica of the shared document, and the app carries updates between them in the same way.

## Commands

`Command::TurnIntoSynced` moves the selected blocks into a new shared document, once the host has given an ID. `Command::InsertSynced(id)` shows a shared document at the selection. `Command::Unsync(block)` puts copies of the content in the block's place. While the caret is in a synced block (`Editor::inside_synced`), commands on the selection act on its shared document.
