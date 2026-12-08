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
}

impl Change {
    pub(crate) fn of(event: &EditorEvent) -> Self {
        match event {
            EditorEvent::Edited => Change::Edited,
            EditorEvent::SelectionChanged => Change::Selection,
            EditorEvent::Submitted => Change::Submitted,
            EditorEvent::Merged => Change::Merged,
        }
    }

    /// Whether the document may differ from before.
    pub fn is_document(&self) -> bool {
        matches!(self, Change::Edited | Change::Merged | Change::Loaded)
    }
}
