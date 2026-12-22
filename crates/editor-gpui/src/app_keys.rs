// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An app's keys (B24): a keystroke that runs one of its commands, in
//! the whole editor or only in blocks of one type. The editor's own
//! bindings come first: a key one of them takes never reaches these.

use std::fmt;
use std::rc::Rc;

use editor_model::{BlockKind, PropValue, Selection};
use ui::{Context, KeyDownEvent, Keystroke, Window};

use crate::view::EditorView;

/// The most keys an app registers (B27).
pub const MOST_KEYS: usize = 1024;

/// One key: its keystroke, the type it is limited to, and the command
/// with its arguments.
#[derive(Clone, Debug)]
struct AppKey {
    keystroke: Keystroke,
    kind: Option<BlockKind>,
    command: String,
    args: PropValue,
}

/// Why a key was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum KeyError {
    /// Not a keystroke the UI framework reads.
    Keystroke(String),
    /// A keystroke that typing may reach: without Control, the platform
    /// key or Function, or with Alt and no platform key or Function
    /// (on many layouts Option, and Control with Alt, type characters).
    Unmodified(String),
    /// The same keystroke twice for the same scope.
    Twice(String),
    /// More than [`MOST_KEYS`].
    TooMany,
}

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Keystroke(key) => write!(f, "{key:?} is not a keystroke"),
            Self::Unmodified(key) => write!(f, "{key:?} needs a modifier"),
            Self::Twice(key) => write!(f, "{key:?} is bound twice"),
            Self::TooMany => write!(f, "more than {MOST_KEYS} keys"),
        }
    }
}

impl std::error::Error for KeyError {}

/// An app's keys, checked when made. Cheap to clone.
#[derive(Clone, Debug, Default)]
pub struct AppKeys {
    keys: Rc<Vec<AppKey>>,
}

/// What a key is given as: its keystroke (`"ctrl-shift-p"`), the type
/// it is limited to, the command's name and its arguments.
pub type KeySpec = (&'static str, Option<BlockKind>, String, PropValue);

impl AppKeys {
    /// `keys`, or the first one refused.
    pub fn new(keys: Vec<KeySpec>) -> Result<Self, KeyError> {
        if keys.len() > MOST_KEYS {
            return Err(KeyError::TooMany);
        }
        let mut out: Vec<AppKey> = Vec::new();
        for (source, kind, command, args) in keys {
            let keystroke =
                Keystroke::parse(source).map_err(|_| KeyError::Keystroke(source.into()))?;
            let held = keystroke.modifiers;
            let types = !(held.control || held.platform || held.function)
                || (held.alt && !held.platform && !held.function);
            if types {
                return Err(KeyError::Unmodified(source.into()));
            }
            if out.iter().any(|key| key.kind == kind && same(&key.keystroke, &keystroke)) {
                return Err(KeyError::Twice(source.into()));
            }
            out.push(AppKey { keystroke, kind, command, args });
        }
        Ok(Self { keys: Rc::new(out) })
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// The key for `pressed` in a block of `kind`: one limited to that
    /// type first, then one for the whole editor.
    fn find(&self, pressed: &Keystroke, kind: Option<&BlockKind>) -> Option<&AppKey> {
        let matches = |key: &&AppKey| same(&key.keystroke, pressed);
        let scoped = self.keys.iter().filter(matches).find(|key| key.kind.as_ref() == kind);
        scoped.or_else(|| self.keys.iter().filter(matches).find(|key| key.kind.is_none()))
    }
}

fn same(a: &Keystroke, b: &Keystroke) -> bool {
    a.modifiers == b.modifiers && a.key.eq_ignore_ascii_case(&b.key)
}

impl EditorView {
    /// Gives the view an app's keys, replacing those it had.
    pub fn set_keys(&mut self, keys: AppKeys) {
        self.custom.keys = keys;
    }

    /// A key no binding of the editor took: runs the app's command for
    /// it, on the block the selection is in for a key of that block's
    /// type. A read-only editor runs none.
    pub(crate) fn app_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Nor is one pressed inside a synced block, whose view heard it.
        if self.selected_synced(cx).is_some_and(|id| self.synced_has_focus(id, window, cx)) {
            return;
        }
        if self.space_button(event, cx) {
            return;
        }
        let keys = self.custom.keys.clone();
        if keys.is_empty() {
            return;
        }
        // A key pressed inside an embed is not the document's.
        if self.selected_embed(cx).is_some_and(|id| self.embed_has_focus(id, window, cx)) {
            return;
        }
        let state = self.state.read(cx);
        if state.is_read_only() {
            return;
        }
        let doc = state.snapshot();
        let block = match state.selection() {
            Selection::Blocks(blocks) => blocks.first().copied(),
            selection => selection.head().map(|at| at.block),
        };
        let kind = block.and_then(|id| doc.get(id)).map(|block| block.kind.clone());
        // A key that typed a character of its own is text, not a key.
        let pressed = &event.keystroke;
        if pressed.key_char.as_ref().is_some_and(|typed| !typed.eq_ignore_ascii_case(&pressed.key))
            && !pressed.modifiers.platform
        {
            return;
        }
        let Some(key) = keys.find(pressed, kind.as_ref()) else { return };
        cx.stop_propagation();
        let target = key.kind.as_ref().and(block);
        let (command, args) = (key.command.clone(), key.args.clone());
        self.state.update(cx, |state, cx| state.run_command(&command, &args, target, cx));
    }
}
