// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_model::button::{ACTION, ARGS, LABEL, MOST_ACTION_BYTES, MOST_LABEL_BYTES};
use editor_model::{ChildPolicy, ContentKind, PropDef, PropRule, PropType, PropValue, kinds};

use crate::{ADVANCED_GROUP, MenuEntry, Standard, spec};

/// A button block: no text, no children, what [`editor_model::button`]
/// says. It has no menu row of its own: an app whose host can choose
/// what a button does asks for [`button_entry`].
pub(crate) fn button() -> Standard {
    let text = |name, most| {
        PropDef::new(name, PropType::Text, PropValue::Text(String::new()))
            .rule(PropRule::MaxBytes(most))
    };
    let mut spec = spec(kinds::BUTTON, ContentKind::None, ChildPolicy::None, Vec::new());
    spec.props = vec![
        text(LABEL, MOST_LABEL_BYTES),
        text(ACTION, MOST_ACTION_BYTES),
        PropDef::new(ARGS, PropType::Any, PropValue::Null),
    ];
    spec
}

/// The insert menu's row for a button (B52).
pub fn button_entry() -> MenuEntry {
    MenuEntry::new("Button", &["action", "press"], kinds::BUTTON).group(ADVANCED_GROUP)
}
