// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rows of image and file blocks (B29): the image the host gives
//! for the block's reference, or the file's name and size; while the
//! block is empty, how its upload goes, with Retry and Remove when it
//! failed, or a control to choose one. With no host, a placeholder.
//! Bookmark blocks: the address and the preview the host gave for it.

use editor_blocks::{bookmark, media};
use editor_commands::Edit;
use editor_model::{Block, BlockId, kinds};
use ui::base::PressableExt as _;
use ui::component::{ActiveTheme as _, PressTintExt as _};
use ui::prelude::FluentBuilder as _;
use ui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, WeakEntity,
    div, img,
};

use crate::custom::CustomRows;
use crate::host::Pick;
use crate::media::{Media, UploadStatus, reference, stored_of};
use crate::state::EditorState;
use crate::view::EditorView;

/// What an empty block says, by what it is waiting for.
pub const CHOOSE_IMAGE: &str = "Choose an image";
pub const CHOOSE_FILE: &str = "Choose a file";
pub const RETRY: &str = "Retry";
pub const REMOVE: &str = "Remove";

/// The row of image or file block `block`.
pub(crate) fn media_row(
    block: &Block,
    key: u64,
    rows: &CustomRows,
    state: &Entity<EditorState>,
    cx: &mut App,
) -> AnyElement {
    let image = block.kind.is(kinds::IMAGE);
    let name = block.props.get(media::NAME).and_then(|value| value.as_text()).unwrap_or_default();
    let Some(view) = rows.view.clone() else { return div().into_any_element() };
    let read_only = state.read(cx).is_read_only();
    let theme = cx.theme();
    let (muted, radius) = (theme.muted_foreground, theme.radius);
    let frame = div()
        .id(("media-block", key as usize))
        .w_full()
        .px_2()
        .py_1()
        .rounded(radius)
        .flex()
        .items_center()
        .gap_2();
    let placeholder = frame.bg(theme.muted).text_color(muted).text_sm();
    if let Some(reference) = reference(&block.props) {
        if image {
            let source = rows
                .host
                .as_ref()
                .and_then(|host| Media::image(&rows.media, host, reference, view, cx));
            return match source {
                Some(source) => div()
                    .id(("media-block", key as usize))
                    .w_full()
                    .child(img(source).max_w_full())
                    .into_any_element(),
                None => placeholder.child(label(name, "Image")).into_any_element(),
            };
        }
        let file = stored_of(&block.props);
        let size = file.as_ref().map(|file| size_text(file.bytes)).unwrap_or_default();
        let host = rows.host.clone();
        return placeholder
            .text_color(theme.foreground)
            .child(label(name, "File"))
            .child(div().text_color(muted).child(size))
            .when_some(host.zip(file), move |row, (host, file)| {
                row.pressable(true).on_click(move |_, _, cx| {
                    host.open_file(&file, cx);
                })
            })
            .into_any_element();
    }
    let id = block.id;
    let status = rows.media.borrow().status(id);
    let pending = rows.media.borrow().file_name(id).map(str::to_owned).unwrap_or_default();
    match status {
        Some(UploadStatus::Running(done)) => {
            let percent = (done * 100.0).round() as u32;
            placeholder.child(format!("Uploading {pending}… {percent}%")).into_any_element()
        }
        Some(UploadStatus::Waiting) => {
            placeholder.child(format!("Waiting to upload {pending}")).into_any_element()
        }
        Some(UploadStatus::Failed) => {
            let row = placeholder.child(format!("{pending} could not be uploaded"));
            if read_only {
                return row.into_any_element();
            }
            let retry = view.clone();
            let state = state.clone();
            row.child(control(("media-retry", key as usize), RETRY, cx, move |cx| {
                let _ = retry.update(cx, |view, cx| view.retry_upload(id, cx));
            }))
            .child(control(("media-remove", key as usize), REMOVE, cx, move |cx| {
                remove(&state, id, cx);
            }))
            .into_any_element()
        }
        _ if rows.host.is_none() || read_only => {
            placeholder.child(if image { "Image" } else { "File" }).into_any_element()
        }
        _ => {
            let (text, what) =
                if image { (CHOOSE_IMAGE, Pick::Image) } else { (CHOOSE_FILE, Pick::File) };
            placeholder
                .child(control(("media-choose", key as usize), text, cx, move |cx| {
                    choose(&view, id, what, cx);
                }))
                .into_any_element()
        }
    }
}

fn label(name: &str, otherwise: &'static str) -> SharedString {
    if name.is_empty() { otherwise.into() } else { name.to_owned().into() }
}

/// A file's size as people read it.
fn size_text(bytes: u64) -> String {
    match bytes {
        0 => String::new(),
        1..1_000 => format!("{bytes} B"),
        1_000..1_000_000 => format!("{} KB", bytes / 1_000),
        _ => format!("{:.1} MB", bytes as f64 / 1e6),
    }
}

/// A control in an empty block's row. Pressing it does not select the
/// block.
pub(crate) fn control(
    id: (&'static str, usize),
    text: &'static str,
    cx: &App,
    pressed: impl Fn(&mut App) + 'static,
) -> impl ui::IntoElement {
    div()
        .id(id)
        .px_2()
        .rounded(cx.theme().radius)
        .text_color(cx.theme().foreground)
        .underline()
        .pressable(true)
        .press_tint(cx)
        .child(text)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| pressed(cx))
}

fn choose(view: &WeakEntity<EditorView>, id: BlockId, what: Pick, cx: &mut App) {
    let _ = view.update(cx, |view, cx| view.choose_for(id, what, cx));
}

/// Removes a block whose upload failed, as one undo step.
fn remove(state: &Entity<EditorState>, id: BlockId, cx: &mut App) {
    state.update(cx, |state, cx| {
        state.apply_edit(Some(id), |_| Some(Edit::new().remove_block(id)), cx)
    });
}

/// The row of bookmark block `block`: a field for its address while it
/// has none (in an editor with a host), else its preview, or its
/// address until the preview arrives. A press opens the address as a
/// link does. The preview is asked for once, when the block has an
/// address and no title, and settled into it.
pub(crate) fn bookmark_row(
    block: &Block,
    key: u64,
    rows: &CustomRows,
    state: &Entity<EditorState>,
    window: &mut ui::Window,
    cx: &mut App,
) -> AnyElement {
    let text = |name: &str| block.props.get(name).and_then(|v| v.as_text()).unwrap_or_default();
    let url = text(bookmark::URL).to_owned();
    let read_only = state.read(cx).is_read_only();
    let theme = cx.theme();
    let (muted, radius, border) = (theme.muted_foreground, theme.radius, theme.border);
    let frame = div()
        .id(("bookmark-block", key as usize))
        .w_full()
        .px_3()
        .py_2()
        .rounded(radius)
        .border_1()
        .border_color(border)
        .flex()
        .flex_col();
    if url.is_empty() {
        let Some(input) =
            rows.host.as_ref().filter(|_| !read_only).map(|_| {
                crate::media::Media::address_field(&rows.media, block.id, state, window, cx)
            })
        else {
            return frame.text_color(muted).child("Bookmark").into_any_element();
        };
        let focus = rows.media.borrow().focus_field == Some(block.id);
        if focus {
            rows.media.borrow_mut().focus_field = None;
            ui::Focusable::focus_handle(&input, cx).focus(window, cx);
        }
        return frame
            .child(ui::component::input::Input::new(&input).appearance(false))
            .into_any_element();
    }
    // A preview is shown only for the address it was given for; a new
    // address is asked about. A read-only editor writes nothing, so it
    // asks nothing.
    let fresh = text(bookmark::PREVIEWED) == url;
    if let Some(host) = rows.host.as_ref().filter(|_| !fresh && !read_only) {
        crate::media::Media::preview(&rows.media, host, block.id, &url, state, cx);
    }
    let field = |name: &str| if fresh { text(name) } else { "" };
    let (title, description, site) =
        (field(bookmark::TITLE), field(bookmark::DESCRIPTION), field(bookmark::SITE));
    let shown = if title.is_empty() { url.clone() } else { title.to_owned() };
    let (host, state) = (rows.host.clone(), state.clone());
    frame
        .pressable(true)
        .press_tint(cx)
        .child(div().text_color(cx.theme().foreground).child(shown))
        .when(!description.is_empty(), |row| {
            row.child(div().text_sm().text_color(muted).child(description.to_owned()))
        })
        .child(div().text_xs().text_color(muted).child(if site.is_empty() {
            url.clone()
        } else {
            site.to_owned()
        }))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            crate::host::open_link(&state, host.as_ref(), &url, cx);
        })
        .into_any_element()
}
