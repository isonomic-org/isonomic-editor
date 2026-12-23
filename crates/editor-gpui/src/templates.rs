// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Templates (B51): blocks the app saved, put in as copies. The insert
//! menu lists the host's under a header of their own; choosing one asks
//! the host for its blocks.

use editor_commands as cmd;
use editor_model::{BlockId, Document, Selection};
use ui::Context;

use crate::host::TemplateHit;
use crate::menu::InsertMenu;
use crate::preset::Preset;
use crate::state::{EditorEvent, EditorState};
use crate::view::EditorView;

/// The header of the insert menu's templates.
pub const TEMPLATE_GROUP: &str = "Templates";
/// The most templates of a host's answer the menu keeps.
pub const MOST_TEMPLATES: usize = 200;
/// The longest a template's title is shown, in bytes.
const MOST_TITLE_BYTES: usize = 256;

impl InsertMenu {
    /// Holds the templates to those whose title has what was typed,
    /// those that start with it first.
    pub(crate) fn find_templates(&mut self, query: &str) {
        let query = query.trim().to_lowercase();
        let (mut first, mut rest) = (Vec::new(), Vec::new());
        for hit in &self.known {
            match hit.title.to_lowercase().find(&query) {
                Some(0) => first.push(hit.clone()),
                Some(_) => rest.push(hit.clone()),
                None => {}
            }
        }
        first.append(&mut rest);
        self.templates = first;
    }
}

impl EditorState {
    /// The given blocks and what is nested in them as a fragment, for
    /// the app to keep and put in later with
    /// [`EditorState::insert_fragment`]. `None` when none of them is in
    /// the document.
    pub fn fragment(&self, blocks: &[BlockId]) -> Option<Vec<u8>> {
        let doc = self.document();
        let blocks = blocks.iter().copied().filter(|id| doc.contains(*id)).collect();
        let fragment = cmd::copy_fragment(&doc, &Selection::Blocks(blocks))?;
        Some(editor_formats::to_json_string(&fragment).into_bytes())
    }

    /// Puts copies of a fragment's blocks in at the selection
    /// (`editor_commands::insert_template`). `false`, with nothing
    /// changed, when it is not a fragment, is over the limits, or the
    /// editor is read-only. A compact editor holds it to the types it
    /// offers, as a paste.
    pub fn insert_fragment(&mut self, fragment: &[u8], cx: &mut Context<Self>) -> bool {
        self.insert_fragment_at(&self.selection.clone(), fragment, cx)
    }

    /// As [`EditorState::insert_fragment`], at `at`. The selection goes
    /// to the copies only from the block they were asked for in.
    pub(crate) fn insert_fragment_at(
        &mut self,
        at: &Selection,
        fragment: &[u8],
        cx: &mut Context<Self>,
    ) -> bool {
        let doc = self.snapshot();
        let Some(fragment) = read(&doc, fragment, self) else { return false };
        let mut tx = cmd::insert_template(&doc, at, &fragment, self.store.ids());
        let block = |selection: &Selection| selection.head().map(|head| head.block);
        if let Some(tx) = &mut tx
            && *at != self.selection
            && block(at) != block(&self.selection)
        {
            tx.selection = None;
        }
        self.run_mapped(tx, true, cx)
    }

    /// Takes the host's templates, for the menu that asked for them.
    pub(crate) fn set_templates(
        &mut self,
        asked: u64,
        hits: Vec<TemplateHit>,
        cx: &mut Context<Self>,
    ) {
        let Some(menu) = self.menu.as_mut().filter(|menu| menu.asked == asked) else { return };
        menu.waiting = false;
        menu.known = hits
            .into_iter()
            .filter(|hit| !hit.id.is_empty() && !hit.title.trim().is_empty())
            .take(MOST_TEMPLATES)
            .map(|hit| TemplateHit::new(hit.id, cmd::cut_to(&hit.title, MOST_TITLE_BYTES)))
            .collect();
        self.follow_menu();
        cx.notify();
    }

    /// A template was chosen in the menu opened at `menu.from`: what was
    /// typed for it goes, and the view asks the host for its blocks.
    pub(crate) fn choose_template(
        &mut self,
        menu: &InsertMenu,
        id: String,
        cx: &mut Context<Self>,
    ) {
        let doc = self.snapshot();
        let tx = cmd::clear_menu_query(&doc, &self.selection, menu.from);
        if self.run(tx, cx) {
            cx.emit(EditorEvent::Template { block: menu.from.block, id });
        }
    }
}

/// A fragment as a document of the types `doc` knows, held to what
/// the document of `state` takes.
fn read(doc: &Document, bytes: &[u8], state: &EditorState) -> Option<Document> {
    if bytes.len() > doc.limits().paste_bytes {
        return None;
    }
    let text = std::str::from_utf8(bytes).ok()?;
    let limits = doc.limits().clone();
    let fragment = editor_formats::from_json(text, doc.registry().clone(), limits).ok()?;
    Some(match state.preset() == Preset::Compact || state.is_shared {
        true => cmd::restrict_fragment(&fragment, &|kind| state.takes(kind)),
        false => fragment,
    })
}

impl EditorView {
    /// Asks the host for its templates, for the menu that is opening.
    pub(crate) fn ask_templates(&mut self, asked: u64, cx: &mut Context<Self>) {
        let Some(host) = self.custom.host.clone() else { return };
        let answer = host.templates(cx);
        let task = cx.spawn(async move |this, cx| {
            let hits = answer.await;
            let _ = this.update(cx, |this, cx| {
                this.state.update(cx, |state, cx| state.set_templates(asked, hits, cx));
            });
        });
        // A menu opened later asks again, and drops this question.
        let before = self.custom.media.borrow_mut().templates.replace(task);
        drop(before);
    }

    /// Asks the host for template `id` and puts it in at `block`: in its
    /// place while it is an empty paragraph, otherwise after it. Nothing
    /// is put in when the block is gone by then. `false` with no host.
    pub(crate) fn fetch_template(
        &mut self,
        block: BlockId,
        id: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(host) = self.custom.host.clone() else { return false };
        let answer = host.template(id, cx);
        let task = cx.spawn(async move |this, cx| {
            let fragment = answer.await;
            let _ = this.update(cx, |this, cx| {
                let done = this.custom.media.borrow_mut().inserts.remove(&block);
                if let Some(fragment) = fragment {
                    let at = Selection::caret(block, 0);
                    this.state.update(cx, |state, cx| {
                        state.snapshot().contains(block)
                            && state.insert_fragment_at(&at, &fragment, cx)
                    });
                }
                drop(done);
            });
        });
        let before = self.custom.media.borrow_mut().inserts.insert(block, task);
        drop(before);
        true
    }
}
