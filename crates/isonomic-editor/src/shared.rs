// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The shared documents of an editor's synced blocks (B53), for the app
//! that keeps them, and the forms of a document people read, which write
//! what its synced blocks show.

use std::collections::HashMap;

use editor_gpui::EditorState;
use editor_model::{BlockId, Document};
use ui::{App, Entity};

use crate::editor::{Editor, Version};
use crate::error::Error;

impl Editor {
    /// The IDs of the shared documents open in this editor: those its
    /// synced blocks have shown so far, and those made here.
    pub fn shared_documents(&self, cx: &App) -> Vec<String> {
        self.read(cx, |state| state.open_shared().map(|(id, _)| id.to_owned()).collect())
    }

    /// The synced block the caret is in, if it is in one: what is typed,
    /// and commands on the selection, go to its shared document then.
    /// [`Editor::selection`] is that block meanwhile.
    pub fn inside_synced(&self, cx: &App) -> Option<BlockId> {
        self.read(cx, |state| state.inside_synced())
    }

    fn shared(&self, id: &str, cx: &App) -> Option<Entity<EditorState>> {
        self.read(cx, |state| state.shared(id).cloned())
    }

    /// Shared document `id` as bytes, for `Host::shared_open` to give
    /// back. An app saves it after [`crate::Change::SharedEdited`].
    /// [`Error::NotOpen`] when it is not open here.
    pub fn shared_save(&self, id: &str, cx: &App) -> Result<Vec<u8>, Error> {
        let shared = self.shared(id, cx).ok_or(Error::NotOpen)?;
        shared.read(cx).save().map_err(|error| Error::Save(error.to_string()))
    }

    /// What this replica has seen of shared document `id`; `None` when it
    /// is not open here.
    pub fn shared_version(&self, id: &str, cx: &App) -> Option<Version> {
        let shared = self.shared(id, cx)?;
        Some(Version::from_bytes(shared.read(cx).store().version()))
    }

    /// Everything of shared document `id` that a replica at `version` is
    /// missing, as [`Editor::updates_since`].
    pub fn shared_updates_since(
        &self,
        id: &str,
        version: &Version,
        cx: &App,
    ) -> Result<Vec<u8>, Error> {
        let shared = self.shared(id, cx).ok_or(Error::NotOpen)?;
        let updates = shared.read(cx).store().export_since(version.as_bytes());
        updates.map_err(|error| Error::Update(error.to_string()))
    }

    /// Merges updates of shared document `id` from another replica, as
    /// [`Editor::apply_update`]. Sends no change: every synced block that
    /// shows it draws it anew.
    pub fn shared_apply_update(&self, id: &str, updates: &[u8], cx: &mut App) -> Result<(), Error> {
        let shared = self.shared(id, cx).ok_or(Error::NotOpen)?;
        let merged = shared.update(cx, |shared, cx| shared.merge(updates, cx));
        merged.map(|_| ()).map_err(|error| Error::Update(error.to_string()))
    }

    /// Writes into each synced block a copy of what its shared document
    /// says now, for readers that cannot open it, with no undo step.
    /// `true`, with [`crate::Change::Edited`], when any was out of date.
    /// An app calls it before it saves the page.
    pub fn refresh_fallbacks(&self, cx: &mut App) -> bool {
        self.state(cx).update(cx, |state, cx| state.refresh_fallbacks(cx))
    }

    /// The document with its synced blocks' content put in their place,
    /// each as it is now where it is open.
    fn shown<R>(&self, cx: &App, write: impl FnOnce(&Document) -> R) -> R {
        let live: HashMap<String, Document> = self.read(cx, |state| state.live_shared(cx));
        let doc = self.document(cx);
        write(&editor_formats::expand_synced(&doc, &|id| live.get(id).cloned()))
    }

    /// The document's text, an app's blocks through their type's plain
    /// text form where they have one.
    pub fn plain_text(&self, cx: &App) -> String {
        let forms = self.specs(cx).forms().clone();
        self.shown(cx, |doc| editor_formats::to_plain_text_with(doc, &forms))
    }

    /// The document as HTML, an app's blocks through their type's HTML
    /// form, held to the allow-list, where they have one.
    pub fn html(&self, cx: &App) -> String {
        let forms = self.specs(cx).forms().clone();
        self.shown(cx, |doc| editor_formats::to_html_with(doc, &forms))
    }

    /// Markdown for people: an app's blocks through their type's form
    /// where they have one, which does not read back as the block.
    /// [`Editor::markdown`] is lossless.
    pub fn readable_markdown(&self, cx: &App) -> String {
        let forms = self.specs(cx).forms().clone();
        let readable = editor_formats::MarkdownMode::Readable;
        self.shown(cx, |doc| editor_formats::to_markdown_with(doc, readable, &forms))
    }
}
