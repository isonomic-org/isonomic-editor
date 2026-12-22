// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_model::synced::{FALLBACK, MOST_FALLBACK_BYTES, MOST_SHARED_BYTES, SHARED};
use editor_model::{ChildPolicy, ContentKind, PropDef, PropRule, PropType, PropValue, kinds};

use crate::{Standard, spec};

/// A synced block: no text and no children of its own, what
/// [`editor_model::synced`] says. It has no menu row: one is made from
/// blocks that are there.
pub(crate) fn synced() -> Standard {
    let text = |name, most| {
        PropDef::new(name, PropType::Text, PropValue::Text(String::new()))
            .rule(PropRule::MaxBytes(most))
    };
    let mut spec = spec(kinds::SYNCED, ContentKind::None, ChildPolicy::None, Vec::new());
    spec.props = vec![text(SHARED, MOST_SHARED_BYTES), text(FALLBACK, MOST_FALLBACK_BYTES)];
    spec
}
