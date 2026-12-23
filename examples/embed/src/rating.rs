// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The demo's own block type: a rating of one to five stars, a block
//! without text drawn by the app's view. A press on a star sets the
//! rating through the block's handle, as one undo step that the other
//! replica receives like any edit.

use isonomic_editor::extend::{
    BlockCx, BlockSchema, BlockSpec, BlockView, ChildPolicy, ContentKind, ExtendError, Extensions,
    MenuEntry, PropDef, PropRule, PropType, PropValue,
};
use isonomic_editor::ui::component::Disableable as _;
use isonomic_editor::ui::component::button::{Button, ButtonVariants as _};
use isonomic_editor::ui::component::h_flex;
use isonomic_editor::ui::{
    AnyElement, App, InteractiveElement as _, IntoElement as _, ParentElement as _, Styled as _,
    Window, div,
};

use crate::tally;

/// The type's name.
pub const RATING: &str = "demo.rating";

/// The most stars a rating has.
pub const MAX_STARS: i64 = 5;

/// The rating block's spec: one property, `stars`, from 0 to 5.
pub struct Rating;

impl BlockSpec for Rating {
    fn name(&self) -> &'static str {
        RATING
    }

    fn schema(&self) -> BlockSchema {
        let stars = PropDef::new("stars", PropType::Int, PropValue::Int(0))
            .rule(PropRule::Range { min: 0.0, max: MAX_STARS as f64 });
        BlockSchema::new(RATING, ContentKind::None, ChildPolicy::None).prop(stars)
    }

    fn menu(&self) -> Vec<MenuEntry> {
        vec![MenuEntry::new("Rating", &["stars"], RATING)]
    }
}

/// How a rating is drawn: its stars as buttons, and how many are set.
pub struct RatingView;

/// The stars a block of the type holds, from 0 to [`MAX_STARS`].
pub fn stars(block: &BlockCx<'_>) -> i64 {
    block.prop("stars").and_then(PropValue::as_int).unwrap_or(0).clamp(0, MAX_STARS)
}

impl BlockView for RatingView {
    fn render(&self, block: &BlockCx<'_>, _: &mut Window, _: &mut App) -> AnyElement {
        let set = stars(block);
        let muted = block.theme().muted_foreground;
        let mut row = h_flex().gap_1();
        for star in 1..=MAX_STARS {
            let handle = block.handle();
            let label = if star <= set { "\u{2605}" } else { "\u{2606}" };
            let button = Button::new(("star", star as usize))
                .ghost()
                .label(label)
                .disabled(block.is_read_only())
                .on_click(move |_, _, cx| {
                    handle.set_prop(cx, "stars", star);
                });
            // A name for tests to find the star by; it costs nothing
            // in a build without them.
            let named = div().debug_selector(move || format!("{RATING}-star-{star}"));
            row = row.child(named.child(button));
        }
        row.child(div().text_color(muted).child(format!("{set} of {MAX_STARS}"))).into_any_element()
    }
}

/// The demo's block types and engines, for both editors.
pub fn extensions() -> Result<Extensions, ExtendError> {
    Extensions::new()
        .block_with_view(Rating, RatingView)
        .embed(tally::TALLY, "Tally", tally::TallyView)
        .build()
}
