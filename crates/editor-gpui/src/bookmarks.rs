// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bookmark blocks (B29): the field an empty one takes its address in,
//! and the preview the host gives for it, asked once and settled.

use std::cell::RefCell;
use std::rc::Rc;

use editor_blocks::{bookmark, media};
use editor_commands::Edit;
use editor_model::{Block, BlockId, Document, kinds};
use ui::base::input::{InputEvent, InputState};
use ui::{App, AppContext as _, Entity};

use crate::host::Hosted;
use crate::media::Media;
use crate::state::EditorState;

/// What an empty bookmark's field says.
pub const ADDRESS_HINT: &str = "Paste or type a link";

impl crate::view::EditorView {
    /// Whether empty bookmark `block` showed its address field.
    pub fn has_address_field(&self, block: BlockId) -> bool {
        self.custom.media.borrow().fields.contains_key(&block)
    }
}

impl Media {
    /// Takes out the previews of bookmarks whose address is no longer
    /// the one asked about, and the fields of blocks that are no longer
    /// empty bookmarks, to be let go outside the borrow.
    pub(crate) fn prune_bookmarks(&mut self, doc: &Document) -> Box<dyn std::any::Any> {
        let asked = |id: &BlockId, url: &str| doc.get(*id).is_some_and(|b| address(b) == Some(url));
        let gone: Vec<BlockId> = self
            .previews
            .iter()
            .filter(|(id, (url, _))| !asked(id, url))
            .map(|(id, _)| *id)
            .collect();
        let previews: Vec<_> = gone.iter().filter_map(|id| self.previews.remove(id)).collect();
        let empty =
            |id: &BlockId| doc.get(*id).is_some_and(|b| is_bookmark(b) && address(b).is_none());
        let gone: Vec<BlockId> = self.fields.keys().copied().filter(|id| !empty(id)).collect();
        let fields: Vec<_> = gone.iter().filter_map(|id| self.fields.remove(id)).collect();
        Box::new((previews, fields))
    }

    /// The field where the address of empty bookmark `block` is typed,
    /// made on first use. Enter sets the address, when it is a web
    /// address, as one undo step.
    pub fn address_field(
        this: &Rc<RefCell<Self>>,
        block: BlockId,
        state: &Entity<EditorState>,
        window: &mut ui::Window,
        cx: &mut App,
    ) -> Entity<InputState> {
        if let Some((field, _)) = this.borrow().fields.get(&block) {
            return field.clone();
        }
        let field = cx.new(|cx| InputState::new(window, cx).placeholder(ADDRESS_HINT));
        let state = state.downgrade();
        let entered = cx.subscribe(&field, move |field, event: &InputEvent, cx| {
            let InputEvent::PressEnter { .. } = event else { return };
            let typed = field.read(cx).value().to_string();
            let Some(url) = crate::openable(&typed) else { return };
            let _ = state.update(cx, |state, cx| {
                let edit = Edit::new().set_prop(block, bookmark::URL, url.as_str());
                state.apply_edit(Some(block), |_| Some(edit), cx)
            });
        });
        this.borrow_mut().fields.insert(block, (field.clone(), entered));
        field
    }

    /// Asks `host` once what `url` points at, for bookmark `block`, and
    /// settles the answer, held to its limits, into the block while
    /// `url` is still its address. A new address replaces the question.
    pub fn preview(
        this: &Rc<RefCell<Self>>,
        host: &Hosted,
        block: BlockId,
        url: &str,
        state: &Entity<EditorState>,
        cx: &mut App,
    ) {
        if this.borrow().previews.get(&block).is_some_and(|(asked, _)| asked == url) {
            return;
        }
        let future = host.preview_link(url);
        let (state, asked) = (state.downgrade(), url.to_owned());
        let task = cx.spawn(async move |cx| {
            let Some(preview) = future.await else { return };
            let _ = state.update(cx, |state, cx| {
                state.settle_edit(
                    block,
                    |edit| {
                        let still = edit.document().get(block).and_then(address) == Some(&*asked);
                        still.then(|| preview_edit(block, &asked, &preview))
                    },
                    cx,
                )
            });
        });
        let replaced = this.borrow_mut().previews.insert(block, (url.to_owned(), task));
        drop(replaced);
    }
}

/// A bookmark's address, when it has one.
pub(crate) fn address(block: &Block) -> Option<&str> {
    let url = block.props.get(bookmark::URL).and_then(|value| value.as_text());
    url.filter(|url| !url.is_empty())
}

fn is_bookmark(block: &Block) -> bool {
    block.kind.is(kinds::BOOKMARK)
}

/// The edit that writes a link's preview into bookmark `block`.
fn preview_edit(block: BlockId, url: &str, preview: &crate::host::LinkPreview) -> Edit {
    use editor_commands::cut_to;
    let fields = [
        (bookmark::TITLE, &preview.title, bookmark::MOST_TITLE_BYTES),
        (bookmark::DESCRIPTION, &preview.description, bookmark::MOST_DESCRIPTION_BYTES),
        (bookmark::SITE, &preview.site, bookmark::MOST_TITLE_BYTES),
    ];
    // Every field is written, empty where this preview has none, so
    // nothing of a preview for another address is left showing.
    let mut edit = Edit::new().set_prop(block, bookmark::PREVIEWED, url);
    for (key, value, most) in fields {
        let value = value.as_deref().map(|v| cut_to(v, most)).unwrap_or_default();
        edit = edit.set_prop(block, key, value.as_str());
    }
    let image = preview.image.as_deref().filter(|r| r.len() <= media::MOST_REFERENCE_BYTES);
    edit.set_prop(block, bookmark::IMAGE, image.unwrap_or_default())
}
