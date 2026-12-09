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
    #[cfg(feature = "extend-preview")]
    Faulted(crate::extend::Fault),
}

impl Change {
    /// The change an event of the state is, if it is one an app
    /// hears of.
    pub(crate) fn of(event: &EditorEvent) -> Option<Self> {
        Some(match event {
            EditorEvent::Edited => Change::Edited,
            EditorEvent::SelectionChanged => Change::Selection,
            EditorEvent::Submitted => Change::Submitted,
            EditorEvent::Merged => Change::Merged,
            #[cfg(feature = "extend-preview")]
            EditorEvent::Faulted(fault) => Change::Faulted(fault.clone()),
            #[cfg(not(feature = "extend-preview"))]
            EditorEvent::Faulted(_) => return None,
            // The view fills the block; it is no change of its own.
            EditorEvent::Choose { .. }
            | EditorEvent::MentionQuery { .. }
            | EditorEvent::Address { .. } => return None,
        })
    }

    /// Whether the document may differ from before.
    pub fn is_document(&self) -> bool {
        matches!(self, Change::Edited | Change::Merged | Change::Loaded)
    }
}
