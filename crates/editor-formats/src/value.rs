// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! One property value as canonical JSON text: map keys in order, no
//! space. Used for values handed around as text, such as a command's
//! arguments.

use editor_model::PropValue;

/// The deepest a value written or read here nests.
pub const MOST_TEXT_VALUE_LEVELS: usize = 64;

/// `value` as canonical JSON, or `None` when it nests deeper than
/// [`MOST_TEXT_VALUE_LEVELS`] or holds a number JSON cannot write.
pub fn value_to_json(value: &PropValue) -> Option<String> {
    if value.depth() > MOST_TEXT_VALUE_LEVELS || !finite(value) {
        return None;
    }
    serde_json::to_string(value).ok()
}

/// Whether every number in `value` is finite: JSON has no NaN and no
/// infinity. Walked without recursion.
fn finite(value: &PropValue) -> bool {
    let mut stack = vec![value];
    while let Some(value) = stack.pop() {
        match value {
            PropValue::Float(number) if !number.is_finite() => return false,
            PropValue::List(items) => stack.extend(items),
            PropValue::Map(map) => stack.extend(map.values()),
            _ => {}
        }
    }
    true
}

/// The value canonical JSON `text` holds, or `None` when it is not
/// JSON, holds more than one value, or nests deeper than
/// [`MOST_TEXT_VALUE_LEVELS`].
pub fn value_from_json(text: &str) -> Option<PropValue> {
    if crate::json::nesting(text) > MOST_TEXT_VALUE_LEVELS {
        return None;
    }
    let value: PropValue = serde_json::from_str(text).ok()?;
    (value.depth() <= MOST_TEXT_VALUE_LEVELS).then_some(value)
}
