// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The block menu's tunes: how a block's text sits in its width, and
//! its background. Each shows as a strip of small rows under the menu's
//! "Block" heading.

use editor_blocks::{ALIGN_TUNE, ALIGNMENTS, BACKGROUND_TUNE, BACKGROUNDS};
use editor_model::{Block, BlockKind, PropType, PropValue, Registry};
use std::cell::Cell;
use ui::base::PressableExt as _;
use ui::component::{ActiveTheme as _, PressTintExt as _};
use ui::prelude::FluentBuilder as _;
use ui::{
    AnyElement, Context, Div, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, ScrollHandle, SharedString, Styled as _, div,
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

/// How far the open block menu has scrolled, and the row last
/// scrolled into view, so each key that moves to another row shows it.
#[derive(Default)]
pub(crate) struct MenuScroll {
    pub(crate) handle: ScrollHandle,
    pub(crate) shown: Cell<Option<usize>>,
}

/// How a tune row is marked in its strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    None,
    /// What the block has now.
    Current,
    /// The row a key moved to, which Enter does.
    Chosen,
}

impl Mark {
    pub(crate) fn of(chosen: bool, current: bool) -> Self {
        match (chosen, current) {
            (true, _) => Mark::Chosen,
            (false, true) => Mark::Current,
            (false, false) => Mark::None,
        }
    }
}

/// Whether `block`'s text is aligned: text with marks is; code keeps
/// its own layout.
pub(crate) fn aligns(block: &Block) -> bool {
    matches!(block.content, editor_model::Content::Inline(_))
}

/// The tune rows of the block menu: the alignments when `aligns`, then
/// no background and each background when `backgrounds`.
pub(crate) fn tune_rows(
    aligns: bool,
    backgrounds: bool,
) -> impl Iterator<Item = (&'static str, BlockAction)> {
    let aligns = ALIGN_TITLES
        .iter()
        .enumerate()
        .filter(move |_| aligns)
        .map(|(at, title)| (*title, BlockAction::Align(at)));
    let none = std::iter::once(("No background", BlockAction::Background(None)));
    let named = BACKGROUND_TITLES.iter().enumerate();
    let named = named.map(|(at, title)| (*title, BlockAction::Background(Some(at))));
    aligns.chain(none.chain(named).filter(move |_| backgrounds))
}

/// Whether `name` is one of the standard tunes the editor draws.
fn standard(name: &str) -> bool {
    name == ALIGN_TUNE || name == BACKGROUND_TUNE
}

/// The rows of an app's registered tunes that a block of `kind` takes,
/// after the standard ones: a switch for a `Bool` tune, one row per
/// choice for any other.
pub(crate) fn app_tune_rows(
    registry: &Registry,
    kind: &BlockKind,
) -> Vec<(SharedString, BlockAction)> {
    let mut rows = Vec::new();
    for (at, tune) in registry.tunes().iter().enumerate() {
        if standard(tune.name()) || !registry.takes_tune(kind, tune.name()) {
            continue;
        }
        if tune.def.ty == PropType::Bool {
            rows.push((SharedString::from(tune.title.clone()), BlockAction::Tune(at, None)));
        }
        for (choice, option) in tune.choices.iter().enumerate() {
            let title = format!("{}: {}", tune.title, option.title);
            rows.push((SharedString::from(title), BlockAction::Tune(at, Some(choice))));
        }
    }
    rows
}

/// What an app's tune row writes on `block`: a switch turns over, a
/// choice is set, or cleared when the block has it already.
pub(crate) fn app_tune_value(
    registry: &Registry,
    block: &Block,
    action: BlockAction,
) -> Option<(String, Option<PropValue>)> {
    let BlockAction::Tune(at, choice) = action else { return None };
    let tune = registry.tunes().get(at)?;
    let now = current(tune, block);
    let wanted = match choice {
        None => PropValue::Bool(!now.as_bool().unwrap_or(false)),
        // A choice the block has already goes back to the default.
        Some(choice) => {
            let value = tune.choices.get(choice)?.value.clone();
            if *now == value { tune.def.default.clone() } else { value }
        }
    };
    // The default is written as no value at all.
    let value = (wanted != tune.def.default).then_some(wanted);
    Some((tune.name().to_owned(), value))
}

/// What `block` has for `tune`: what it holds when that fits, else the
/// default.
fn current<'a>(tune: &'a editor_model::TuneDef, block: &'a Block) -> &'a PropValue {
    block.tunes.get(tune.name()).filter(|value| tune.fits(value)).unwrap_or(&tune.def.default)
}

/// Whether an app's tune row is what `block` has now: checked.
pub(crate) fn app_tune_on(registry: &Registry, block: Option<&Block>, action: BlockAction) -> bool {
    let (Some(block), BlockAction::Tune(at, choice)) = (block, action) else { return false };
    let Some(tune) = registry.tunes().get(at) else { return false };
    let now = current(tune, block);
    match choice {
        None => now.as_bool().unwrap_or(false),
        Some(choice) => tune.choices.get(choice).is_some_and(|option| option.value == *now),
    }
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
/// "None" or a letter on that color. Ringed in the muted color when it
/// is the block's, and in the ring color when a key moved to it. `None`
/// for a row that is not a tune.
pub(crate) fn tune_chip(
    index: usize,
    action: BlockAction,
    mark: Mark,
    cx: &mut Context<EditorView>,
) -> Option<AnyElement> {
    let theme = cx.theme();
    let radius = theme.radius;
    let edge = match mark {
        Mark::None => theme.popover,
        Mark::Current => theme.muted_foreground,
        Mark::Chosen => theme.ring,
    };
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
        .debug_selector(move || format!("block-menu-row-{index}"))
        .px_2()
        .py_1()
        .rounded(radius)
        .border_1()
        .border_color(edge)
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
