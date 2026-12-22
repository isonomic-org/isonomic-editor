// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_gpui::EditorEvent;

/// What an [`crate::Editor`] tells its subscribers.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Change {
    /// The document changed here: by typing, a [`crate::Command`] or
    /// undo. This is the one to forward to other replicas.
    Edited,
    /// Updates from another replica were merged by
    /// [`crate::Editor::apply_update`]. Not to be forwarded back.
    Merged,
    /// [`crate::Editor::load`] put another document in place.
    Loaded,
    /// Only the selection moved.
    Selection,
    /// Enter was pressed in a [`crate::Mode::Compact`] editor; the
    /// document did not change.
    Submitted,
    /// An app's block view faulted in a way it had not yet: once per
    /// type and kind of fault. [`crate::Editor::faults`] has the counts.
    Faulted(crate::extend::Fault),
    /// Which toggles are collapsed changed: by a click, a key, the
    /// selection opening one, an edit turning one into another kind, or
    /// [`crate::Editor::set_collapsed_toggles`] when it changed any.
    /// Not an edit; for an app that keeps
    /// [`crate::Editor::collapsed_toggles`] for its user.
    Folded,
    /// The shared document of this ID, shown by a synced block, was
    /// changed here. The page's own document did not change.
    SharedEdited(String),
}

impl Change {
    /// The change an event of the state is, if it is one an app
    /// hears of.
    pub(crate) fn of(event: &EditorEvent) -> Option<Self> {
        Some(match event {
            EditorEvent::Edited => Change::Edited,
            EditorEvent::SelectionChanged => Change::Selection,
            EditorEvent::Submitted => Change::Submitted,
            EditorEvent::SharedEdited(id) => Change::SharedEdited(id.clone()),
            EditorEvent::Merged => Change::Merged,
            EditorEvent::Faulted(fault) => Change::Faulted(fault.clone()),
            // The view fills the block; it is no change of its own.
            EditorEvent::Choose { .. }
            | EditorEvent::ChooseEmbed { .. }
            | EditorEvent::Press { .. }
            | EditorEvent::Share { .. }
            | EditorEvent::Templates { .. }
            | EditorEvent::Template { .. }
            | EditorEvent::MentionQuery { .. }
            | EditorEvent::Address { .. } => return None,
        })
    }

    /// Whether the document may differ from before.
    pub fn is_document(&self) -> bool {
        matches!(self, Change::Edited | Change::Merged | Change::Loaded)
    }
}
