// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Buttons: a block that does something when it is pressed. The
//! document keeps what it says and which action it names; what the
//! action does is the editor's, or the app's.

use crate::embed::{MOST_ENGINE_BYTES, cut, is_engine_name};
use crate::{BlockRef, PropValue, Props, kinds};

/// The names of a button block's properties.
pub const LABEL: &str = "label";
pub const ACTION: &str = "action";
pub const ARGS: &str = "args";

/// The longest label kept, in bytes.
pub const MOST_LABEL_BYTES: usize = 512;
/// The longest action name, in bytes.
pub const MOST_ACTION_BYTES: usize = MOST_ENGINE_BYTES;

/// The editor's own action: puts the template whose ID is `args`, a
/// text, in below the button.
pub const INSERT_TEMPLATE: &str = "insert_template";

/// What a button block says and does.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ActionButton {
    pub label: String,
    /// The name of the action: [`INSERT_TEMPLATE`], a command of the
    /// app's, or a name its host knows. A segment or an app's name.
    pub action: String,
    /// What the action is given: one plain value.
    pub args: PropValue,
}

impl ActionButton {
    /// A button for `action`, with no arguments.
    pub fn new(label: impl Into<String>, action: impl Into<String>) -> Self {
        Self { label: label.into(), action: action.into(), args: PropValue::Null }
    }

    pub fn args(mut self, args: impl Into<PropValue>) -> Self {
        self.args = args.into();
        self
    }

    /// What `block` says, if it is a button. A property that does not
    /// fit its definition reads as empty.
    pub fn of(block: BlockRef<'_>) -> Option<Self> {
        if !block.block().kind.is(kinds::BUTTON) {
            return None;
        }
        let text = |name| block.prop(name).and_then(PropValue::as_text).unwrap_or_default();
        let args = block.prop(ARGS).cloned().unwrap_or(PropValue::Null);
        Some(Self { label: text(LABEL).to_owned(), action: text(ACTION).to_owned(), args })
    }

    /// Whether the action's name can be one. A long label is cut
    /// instead.
    pub fn fits(&self) -> bool {
        is_engine_name(&self.action)
    }

    /// The properties of its block: those that are not empty, the label
    /// cut to its limit.
    pub fn to_props(&self) -> Props {
        let label = cut(&self.label, MOST_LABEL_BYTES);
        let mut props = Props::new();
        for (name, text) in [(LABEL, label), (ACTION, self.action.as_str())] {
            if !text.is_empty() {
                props.insert(name.to_owned(), PropValue::Text(text.to_owned()));
            }
        }
        if self.args != PropValue::Null {
            props.insert(ARGS.to_owned(), self.args.clone());
        }
        props
    }
}
