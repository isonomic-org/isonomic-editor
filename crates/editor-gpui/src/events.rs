// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_model::{BlockId, Selection};

#[cfg(doc)]
use crate::{EditorState, SubmitPolicy};

/// What an [`EditorState`] tells its observers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorEvent {
    /// The document changed.
    Edited,
    /// Only the selection moved.
    SelectionChanged,
    /// Enter was pressed under [`SubmitPolicy::Submit`]; the document
    /// did not change.
    Submitted,
    /// Updates from another replica were merged by
    /// [`EditorState::merge`]. Sent in place of [`EditorEvent::Edited`],
    /// so a host that forwards its edits does not send them back.
    Merged,
    /// An app's view of a block type faulted in a way it had not yet
    /// (B27). Sent once per type and kind of fault.
    Faulted(crate::guard::Fault),
    /// The insert menu made an empty image or file block, for the view
    /// to ask its host to fill (B29).
    Choose { block: BlockId, what: crate::host::Pick },
    /// The insert menu made an embed with nothing chosen for it.
    ChooseEmbed { block: BlockId },
    /// The insert menu made a button with no action, for the view to
    /// ask its host for one (B52).
    Press { block: BlockId },
    /// The insert menu opened, for the view to ask its host for
    /// templates; `asked` names the menu that takes the answer (B51).
    Templates { asked: u64 },
    /// Template `id` was chosen in the insert menu, opened in `block`.
    Template { block: BlockId, id: String },
    /// The mention menu's query changed, for the view to ask its host;
    /// `asked` names the answer the state takes (B29).
    MentionQuery { query: String, asked: u64 },
    /// The blocks of `selection` are to become a synced block, for the
    /// view to ask its host for a shared document (B53).
    Share { selection: Selection },
    /// The shared document of this ID, which a synced block shows, was
    /// changed here (B53). The page itself did not change.
    SharedEdited(String),
    /// The insert menu made an empty bookmark, whose address field the
    /// view gives the keyboard.
    Address { block: BlockId },
}
