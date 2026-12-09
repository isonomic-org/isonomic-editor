// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The block menu's tunes: how a block's text sits in its width, and
//! its background. Each shows as a strip of small rows under the menu's
//! "Block" heading.

use editor_blocks::{ALIGN_TUNE, ALIGNMENTS, BACKGROUND_TUNE, BACKGROUNDS};
use editor_model::{Block, PropValue};
use ui::base::PressableExt as _;
use ui::component::{ActiveTheme as _, PressTintExt as _};
use ui::prelude::FluentBuilder as _;
use ui::{
    AnyElement, Context, Div, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Styled as _, div,
};

use crate::block_menu::BlockAction;
use crate::view::EditorView;

/// The names the block menu gives the alignments, in the order of
/// [`editor_blocks::ALIGNMENTS`].
const ALIGN_TITLES: [&str; 4] = ["Align start", "Align center", "Align end", "Justify"];

/// What the alignment rows show in their strip.
const ALIGN_LABELS: [&str; 4] = ["Start", "Center", "End", "Justify"];

/// The names the block menu gives the backgrounds, in the order of
/// [`editor_blocks::BACKGROUNDS`].
const BACKGROUND_TITLES: [&str; 6] = ["Red", "Yellow", "Green", "Blue", "Magenta", "Cyan"];

/// Whether `block`'s text is aligned: text with marks is; code keeps
/// its own layout.
pub(crate) fn aligns(block: &Block) -> bool {
    matches!(block.content, editor_model::Content::Inline(_))
}

/// The tune rows of the block menu: the alignments when `aligns`, then
/// no background and each background.
pub(crate) fn tune_rows(aligns: bool) -> impl Iterator<Item = (&'static str, BlockAction)> {
    let aligns = ALIGN_TITLES
        .iter()
        .enumerate()
        .filter(move |_| aligns)
        .map(|(at, title)| (*title, BlockAction::Align(at)));
    let none = std::iter::once(("No background", BlockAction::Background(None)));
    let named = BACKGROUND_TITLES.iter().enumerate();
    aligns.chain(none).chain(named.map(|(at, title)| (*title, BlockAction::Background(Some(at)))))
}

/// The value a tune row writes: the tune and its new value, none to
/// clear it. Start is written as no alignment.
pub(crate) fn tune_value(action: BlockAction) -> Option<(&'static str, Option<PropValue>)> {
    let text = |name: &&str| PropValue::Text((*name).to_owned());
    match action {
        BlockAction::Align(at) => {
            Some((ALIGN_TUNE, ALIGNMENTS.get(at).filter(|_| at > 0).map(text)))
        }
        BlockAction::Background(color) => {
            Some((BACKGROUND_TUNE, color.and_then(|at| BACKGROUNDS.get(at)).map(text)))
        }
        _ => None,
    }
}

/// Whether a tune row is what `block` has now: ringed in its strip.
pub(crate) fn is_current(block: Option<&Block>, action: BlockAction) -> bool {
    let named = |tune: &str| block.and_then(|block| block.tunes.get(tune)?.as_text());
    match action {
        BlockAction::Align(at) => {
            let now = named(ALIGN_TUNE).and_then(|name| ALIGNMENTS.iter().position(|a| *a == name));
            now.unwrap_or(0) == at
        }
        BlockAction::Background(color) => {
            let now = named(BACKGROUND_TUNE)
                .and_then(|name| BACKGROUNDS.iter().position(|known| *known == name));
            now == color
        }
        _ => false,
    }
}

/// One tune row in its strip: an alignment's label, or a background,
/// "None" or a letter on that color. Ringed when it is the block's or a
/// key moved to it. `None` for a row that is not a tune.
pub(crate) fn tune_chip(
    index: usize,
    action: BlockAction,
    ringed: bool,
    cx: &mut Context<EditorView>,
) -> Option<AnyElement> {
    let theme = cx.theme();
    let (radius, ring, popover) = (theme.radius, theme.ring, theme.popover);
    let (label, fill) = match action {
        BlockAction::Align(at) => (*ALIGN_LABELS.get(at)?, None),
        BlockAction::Background(color) => {
            let fill = color
                .and_then(|at| BACKGROUNDS.get(at))
                .and_then(|name| crate::colors::background_color(name, cx));
            (if color.is_some() { "A" } else { "None" }, fill)
        }
        _ => return None,
    };
    let chip = div()
        .id(("block-menu-row", index))
        .px_2()
        .py_1()
        .rounded(radius)
        .border_1()
        .border_color(if ringed { ring } else { popover })
        .when_some(fill, |this, fill| this.bg(fill))
        .pressable(true)
        .press_tint(cx)
        .child(label)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.press_block_action(action, cx);
            }),
        );
    Some(chip.into_any_element())
}

/// A strip of tune rows side by side.
pub(crate) fn strip(chips: Vec<AnyElement>) -> Div {
    div().px_3().py_1().flex().flex_row().flex_wrap().gap_1().children(chips)
}
