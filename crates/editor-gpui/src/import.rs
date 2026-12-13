// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A new document imported from another app's export.

use editor_blocks::Specs;
use editor_formats::{Format, FormatError, Unknown};
use editor_model::{Intent, Selection, Transaction};
use ui::Context;

use crate::EditorState;

impl EditorState {
    /// A document of the types `specs` holds, imported from `text` read
    /// as `format` under the default limits, with what the editor does
    /// not have (`editor_formats::import`). Every block takes a fresh
    /// ID, also those read from canonical JSON. Input past the paste
    /// limit, and canonical JSON that cannot be read, are refused.
    pub fn imported_with(
        specs: Specs,
        text: &str,
        format: Format,
        replica: u64,
        cx: &mut Context<Self>,
    ) -> Result<(Self, Vec<Unknown>), FormatError> {
        let mut state = Self::new_with(specs, replica, cx);
        let doc = state.store.snapshot();
        let (registry, limits) = (doc.registry().clone(), doc.limits().clone());
        let mut ids = editor_model::SeqIds::new(1);
        let read = editor_formats::import(text, format, registry, &mut ids, limits)?;
        let Some(&first) = doc.root().first() else { return Ok((state, read.unknown)) };
        let caret = Selection::caret(first, 0);
        let ids = state.store.ids();
        if let Some(tx) = editor_commands::insert_fragment(&doc, &caret, &read.doc, ids) {
            let tx = Transaction { selection: None, intent: Intent::Command, ..tx };
            let _ = state.store.apply_unrecorded(&tx);
        }
        state.settle();
        Ok((state, read.unknown))
    }
}
