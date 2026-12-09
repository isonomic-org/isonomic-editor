// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bookmark blocks (B29): the field an empty one takes its address in,
//! and the preview the host gives for it, asked once and settled.

use std::cell::RefCell;
use std::rc::Rc;

use editor_blocks::{bookmark, media};
use editor_commands::Edit;
use editor_model::BlockId;
use ui::base::input::{InputEvent, InputState};
use ui::{App, AppContext as _, Entity};

use crate::host::Hosted;
use crate::media::Media;
use crate::state::EditorState;

/// What an empty bookmark's field says.
pub const ADDRESS_HINT: &str = "Paste or type a link";

impl Media {
    /// Takes out the previews and address fields of blocks `keep` says
    /// are no longer bookmarks, to be let go outside the borrow.
    pub(crate) fn prune_bookmarks(
        &mut self,
        keep: impl Fn(BlockId) -> bool,
    ) -> Box<dyn std::any::Any> {
        let gone: Vec<BlockId> = self.previews.keys().copied().filter(|id| !keep(*id)).collect();
        let previews: Vec<_> = gone.iter().filter_map(|id| self.previews.remove(id)).collect();
        let gone: Vec<BlockId> = self.fields.keys().copied().filter(|id| !keep(*id)).collect();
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
    /// settles the answer, held to its limits, into the block.
    pub fn preview(
        this: &Rc<RefCell<Self>>,
        host: &Hosted,
        block: BlockId,
        url: &str,
        state: &Entity<EditorState>,
        cx: &mut App,
    ) {
        if this.borrow().previews.contains_key(&block) {
            return;
        }
        let future = host.preview_link(url);
        let state = state.downgrade();
        let task = cx.spawn(async move |cx| {
            let Some(preview) = future.await else { return };
            let _ = state.update(cx, |state, cx| {
                state.settle_edit(block, |_| Some(preview_edit(block, &preview)), cx)
            });
        });
        this.borrow_mut().previews.insert(block, Some(task));
    }
}

/// The edit that writes a link's preview into bookmark `block`.
fn preview_edit(block: BlockId, preview: &crate::host::LinkPreview) -> Edit {
    use editor_commands::cut_to;
    let fields = [
        (bookmark::TITLE, &preview.title, bookmark::MOST_TITLE_BYTES),
        (bookmark::DESCRIPTION, &preview.description, bookmark::MOST_DESCRIPTION_BYTES),
        (bookmark::SITE, &preview.site, bookmark::MOST_TITLE_BYTES),
    ];
    let mut edit = Edit::new();
    for (key, value, most) in fields {
        if let Some(value) = value.as_deref().filter(|v| !v.is_empty()) {
            edit = edit.set_prop(block, key, cut_to(value, most).as_str());
        }
    }
    let image = preview.image.as_deref().filter(|r| r.len() <= media::MOST_REFERENCE_BYTES);
    if let Some(image) = image.filter(|r| !r.is_empty()) {
        edit = edit.set_prop(block, bookmark::IMAGE, image);
    }
    edit
}
