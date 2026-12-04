// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How image, file and bookmark blocks are drawn. An image is the
//! host's picture, or a placeholder while it loads or when the host
//! cannot show it. A file and a bookmark are a card that opens what
//! they point at through the host; each shows the pointing hand and
//! takes the hover and press wash.

use editor_model::{Block, BlockId, kinds};
use ui::base::PressableExt as _;
use ui::component::{ActiveTheme as _, Icon, IconName, PressTintExt as _, Sizable as _};
use ui::prelude::FluentBuilder as _;
use ui::{
    AnyElement, App, Entity, ImageSource, InteractiveElement as _, IntoElement as _, MouseButton,
    ObjectFit, ParentElement as _, StatefulInteractiveElement as _, Styled as _, StyledImage as _,
    div, img,
};

use crate::host::ImageLoad;
use crate::media::{file_size, open_block, text_prop};
use crate::state::EditorState;

/// What an image the host cannot show says.
pub const IMAGE_UNAVAILABLE: &str = "Image unavailable";
/// What an image still loading says.
pub const IMAGE_LOADING: &str = "Loading image";

/// The element for a media block, or `None` for any other type.
pub(crate) fn media_block(
    block: &Block,
    key: u64,
    state: &Entity<EditorState>,
    cx: &App,
) -> Option<AnyElement> {
    Some(match block.kind.as_str() {
        kinds::IMAGE => image(block, key, state, cx),
        kinds::FILE => {
            let name = match text_prop(block, "name") {
                "" => "File",
                name => name,
            };
            let size = block.props.get("size").and_then(|v| v.as_int()).unwrap_or(0);
            let detail = (size > 0).then(|| file_size(size as u64));
            card(block.id, key, IconName::File, name, detail, state, cx)
        }
        kinds::BOOKMARK => {
            let url = text_prop(block, "url");
            let title = match text_prop(block, "title") {
                "" => url,
                title => title,
            };
            let description = text_prop(block, "description");
            let detail = match description {
                "" => (title != url).then(|| url.to_owned()),
                description => Some(description.to_owned()),
            };
            card(block.id, key, IconName::Globe, title, detail, state, cx)
        }
        _ => return None,
    })
}

fn image(block: &Block, key: u64, state: &Entity<EditorState>, cx: &App) -> AnyElement {
    let src = text_prop(block, "src");
    let load = match src {
        "" => ImageLoad::Unavailable,
        src => state.read(cx).host().resolve_image(src),
    };
    let theme = cx.theme();
    let frame = div().id(("editor-image", key as usize)).py_1().rounded(theme.radius);
    let say = match load {
        ImageLoad::Ready(image) => {
            let picture =
                img(ImageSource::Image(image)).max_w_full().object_fit(ObjectFit::Contain);
            return frame.child(picture).into_any_element();
        }
        ImageLoad::Loading => IMAGE_LOADING,
        ImageLoad::Unavailable => IMAGE_UNAVAILABLE,
    };
    let alt = text_prop(block, "alt");
    frame
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_3()
        .py_2()
        .bg(theme.muted)
        .text_color(theme.muted_foreground)
        .child(Icon::new(IconName::Frame).small())
        .child(div().child(say))
        .when_some((!alt.is_empty()).then(|| alt.to_owned()), |row, alt| {
            row.child(div().child(alt))
        })
        .into_any_element()
}

/// A file or a bookmark: its icon, its name and a line under it. A
/// press opens it through the host.
fn card(
    id: BlockId,
    key: u64,
    icon: IconName,
    title: &str,
    detail: Option<String>,
    state: &Entity<EditorState>,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let state = state.clone();
    let text = div()
        .flex()
        .flex_col()
        .min_w_0()
        .child(div().truncate().child(title.to_owned()))
        .when_some(detail, |text, detail| {
            text.child(div().truncate().text_sm().text_color(theme.muted_foreground).child(detail))
        });
    div()
        .id(("editor-media-card", key as usize))
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_3()
        .py_2()
        .border_1()
        .border_color(theme.border)
        .rounded(theme.radius)
        .pressable(true)
        .press_tint(cx)
        .child(div().flex_none().text_color(theme.muted_foreground).child(Icon::new(icon).small()))
        .child(text)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| open_block(&state, id, cx))
        .into_any_element()
}
