// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The standard tunes, registered with the standard blocks: a block's
//! background and how its text sits in its width.

use editor_model::{PropType, PropValue, Registry, TuneDef};

use crate::{ALIGN_TUNE, ALIGNMENTS, BACKGROUND_TUNE, BACKGROUNDS};

/// What the block menu calls the backgrounds, in the order of
/// [`BACKGROUNDS`].
pub const BACKGROUND_TITLES: [&str; 6] = ["Red", "Yellow", "Green", "Blue", "Magenta", "Cyan"];

/// What the block menu calls the alignments, in the order of
/// [`ALIGNMENTS`].
pub const ALIGN_TITLES: [&str; 4] = ["Align start", "Align center", "Align end", "Justify"];

/// The standard tunes, in the order the block menu shows them.
pub fn standard_tunes() -> Vec<TuneDef> {
    let text = |name: &str, title| {
        TuneDef::new(name, title, PropType::Text, PropValue::Text(String::new()))
    };
    let align = ALIGNMENTS
        .iter()
        .zip(ALIGN_TITLES)
        .fold(text(ALIGN_TUNE, "Alignment"), |tune, (value, title)| tune.choice(*value, title));
    let background = BACKGROUNDS
        .iter()
        .zip(BACKGROUND_TITLES)
        .fold(text(BACKGROUND_TUNE, "Background"), |tune, (value, title)| {
            tune.choice(*value, title)
        });
    vec![align, background]
}

/// Registers the standard tunes in `registry`, once.
pub(crate) fn register_standard_tunes(registry: &mut Registry) {
    for tune in standard_tunes() {
        if registry.tune(tune.name()).is_none() {
            // The standard tunes are well formed; a second call skips them.
            let _ = registry.register_tune(tune);
        }
    }
}
